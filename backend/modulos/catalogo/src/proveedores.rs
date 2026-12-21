//! Proveedores de cada artículo (RF-113; PI-99).
//!
//! - Un artículo puede tenerlos varios, cada uno con su referencia, su precio de compra sin
//!   impuestos y su plazo de entrega; como mucho uno es el **preferente**, al que se comprará
//!   (PI-99). Marcar otro como preferente se lo quita al anterior.
//! - Se vinculan, se cambian y se desvinculan con `catalogo.articulos_modificar` sobre compras: son
//!   parte de la ficha del artículo. El proveedor debe existir en `terceros` y estar de alta para
//!   vincularlo. Lo desvinculado queda en la auditoría con todos sus datos (RNF-08).

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::articulos::ENTIDAD as ENTIDAD_ARTICULO;
use crate::dominio;
use crate::repositorio::{self as repo, DatosArticuloProveedor, FilaArticuloProveedor};
use crate::servicio::{DEPARTAMENTO_ARTICULOS, ServicioCatalogo, denegar, permitido};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "catalogo_articulo_proveedor";

/// Proveedor que sirve un artículo, con sus datos en `terceros`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProveedorDeArticulo {
    pub proveedor_id: u64,
    /// `PRV-000045`; vacío si el proveedor ya no existe.
    pub codigo: String,
    pub razon_social: String,
    /// Estado del proveedor: `alta` o `baja`.
    pub estado_proveedor: String,
    pub referencia_proveedor: Option<String>,
    /// Precio de compra sin impuestos, en céntimos. `None` si quien consulta no mantiene los
    /// artículos y sus proveedores (QA-21, RNF-05).
    pub precio_compra_cent: Option<i64>,
    pub moneda: String,
    pub plazo_entrega_dias: Option<u16>,
    pub preferente: bool,
}

/// Datos para vincular un proveedor a un artículo.
#[derive(Debug, Clone)]
pub struct NuevoProveedorDeArticulo<'a> {
    pub proveedor_id: u64,
    pub referencia_proveedor: Option<&'a str>,
    /// Precio de compra sin impuestos, en céntimos.
    pub precio_compra_cent: i64,
    pub moneda: &'a str,
    pub plazo_entrega_dias: Option<u16>,
    /// Por defecto, no. Si es el primer proveedor del artículo, pasa a ser el preferente.
    pub preferente: Option<bool>,
}

/// Cambios en la relación. Lo que va a `None` no se toca; `Some(None)` borra el dato.
#[derive(Debug, Clone, Default)]
pub struct CambiosProveedorDeArticulo<'a> {
    pub referencia_proveedor: Option<Option<&'a str>>,
    pub precio_compra_cent: Option<i64>,
    pub moneda: Option<&'a str>,
    pub plazo_entrega_dias: Option<Option<u16>>,
    /// Marcarlo como preferente se lo quita al que lo fuera.
    pub preferente: Option<bool>,
}

/// Proveedores de un artículo con su código y su razón social (primero el preferente). El precio
/// de compra solo va si `con_precio` (quien puede modificar artículos y sus proveedores).
pub(crate) async fn proveedores_con_nombre(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    con_precio: bool,
) -> Resultado<Vec<ProveedorDeArticulo>> {
    let filas = repo::proveedores_de_articulo(conexion, articulo_id).await?;
    let ids: Vec<u64> = filas.iter().map(|f| f.proveedor_id).collect();
    let fichas = terceros::interfaz::proveedores(conexion, &ids).await?;
    Ok(filas
        .into_iter()
        .map(|f| {
            let ficha = fichas.iter().find(|p| p.id == f.proveedor_id);
            ProveedorDeArticulo {
                proveedor_id: f.proveedor_id,
                codigo: ficha.map(|p| p.codigo.clone()).unwrap_or_default(),
                razon_social: ficha.map(|p| p.razon_social.clone()).unwrap_or_default(),
                estado_proveedor: ficha.map(|p| p.estado.clone()).unwrap_or_default(),
                referencia_proveedor: f.referencia_proveedor,
                precio_compra_cent: con_precio.then_some(f.precio_compra_cent),
                moneda: f.moneda,
                plazo_entrega_dias: f.plazo_entrega_dias,
                preferente: f.preferente,
            }
        })
        .collect())
}

fn para_auditoria(proveedor_id: u64, d: &DatosArticuloProveedor<'_>) -> Value {
    json!({
        "proveedor_id": proveedor_id,
        "referencia_proveedor": d.referencia_proveedor,
        "precio_compra_cent": d.precio_compra_cent,
        "moneda": d.moneda,
        "plazo_entrega_dias": d.plazo_entrega_dias,
        "preferente": d.preferente,
    })
}

fn datos_de(f: &FilaArticuloProveedor) -> DatosArticuloProveedor<'_> {
    DatosArticuloProveedor {
        referencia_proveedor: f.referencia_proveedor.as_deref(),
        precio_compra_cent: f.precio_compra_cent,
        moneda: &f.moneda,
        plazo_entrega_dias: f.plazo_entrega_dias,
        preferente: f.preferente,
    }
}

impl ServicioCatalogo {
    /// Comprueba el permiso de modificar artículos; si se deniega, lo apunta y devuelve el 403.
    async fn exigir_modificar<'c>(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        cambio: &str,
    ) -> Resultado<sqlx::Transaction<'c, sqlx::MySql>> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_MODIFICAR,
            DEPARTAMENTO_ARTICULOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_ARTICULO,
                Some(articulo_id),
                json!({ "cambio": cambio }),
                permiso::ARTICULOS_MODIFICAR,
            )
            .await);
        }
        if repo::articulo_por_id(&mut tx, articulo_id, true)
            .await?
            .is_none()
        {
            return Err(ErrorNucleo::NoEncontrado("artículo".into()));
        }
        Ok(tx)
    }

    /// Vincula un proveedor a un artículo (permiso `catalogo.articulos_modificar`; PI-99).
    ///
    /// Devuelve el identificador de la relación.
    pub async fn anadir_proveedor_de_articulo(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        datos: &NuevoProveedorDeArticulo<'_>,
    ) -> Resultado<u64> {
        let mut tx = self
            .exigir_modificar(actor, articulo_id, "anadir_proveedor")
            .await?;
        let referencia =
            dominio::texto_opcional("referencia_proveedor", datos.referencia_proveedor, 60)?;
        let precio = dominio::precio("precio_compra", datos.precio_compra_cent)?;
        let moneda = dominio::moneda("moneda", datos.moneda)?;
        match terceros::interfaz::proveedor(&mut tx, datos.proveedor_id).await? {
            None => {
                return Err(ErrorNucleo::validacion(
                    "proveedor_id",
                    "no existe ese proveedor",
                ));
            }
            Some(p) if p.estado != terceros::interfaz::ESTADO_ALTA => {
                return Err(ErrorNucleo::validacion(
                    "proveedor_id",
                    "el proveedor está dado de baja",
                ));
            }
            Some(_) => {}
        }
        if repo::articulo_proveedor(&mut tx, articulo_id, datos.proveedor_id, false)
            .await?
            .is_some()
        {
            return Err(ErrorNucleo::Conflicto(
                "ese proveedor ya sirve este artículo".into(),
            ));
        }
        let primero = repo::proveedores_de_articulo(&mut tx, articulo_id)
            .await?
            .is_empty();
        let preferente = datos.preferente.unwrap_or(primero);
        if preferente {
            repo::quitar_preferente(&mut tx, articulo_id, actor.usuario_id).await?;
        }
        let guardar = DatosArticuloProveedor {
            referencia_proveedor: referencia.as_deref(),
            precio_compra_cent: precio,
            moneda: &moneda,
            plazo_entrega_dias: datos.plazo_entrega_dias,
            preferente,
        };
        let id = repo::crear_articulo_proveedor(
            &mut tx,
            articulo_id,
            datos.proveedor_id,
            &guardar,
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ARTICULOS).await?;
        let mut despues = para_auditoria(datos.proveedor_id, &guardar);
        despues["articulo_id"] = json!(articulo_id);
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Cambia los datos de un proveedor de un artículo (permiso `catalogo.articulos_modificar`).
    pub async fn modificar_proveedor_de_articulo(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        proveedor_id: u64,
        cambios: &CambiosProveedorDeArticulo<'_>,
    ) -> Resultado<()> {
        let mut tx = self
            .exigir_modificar(actor, articulo_id, "modificar_proveedor")
            .await?;
        if cambios.referencia_proveedor.is_none()
            && cambios.precio_compra_cent.is_none()
            && cambios.moneda.is_none()
            && cambios.plazo_entrega_dias.is_none()
            && cambios.preferente.is_none()
        {
            return Err(ErrorNucleo::validacion(
                "precio_compra",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::articulo_proveedor(&mut tx, articulo_id, proveedor_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("proveedor del artículo".into()))?;
        let referencia = match cambios.referencia_proveedor {
            Some(r) => dominio::texto_opcional("referencia_proveedor", r, 60)?,
            None => actual.referencia_proveedor.clone(),
        };
        let precio = match cambios.precio_compra_cent {
            Some(p) => dominio::precio("precio_compra", p)?,
            None => actual.precio_compra_cent,
        };
        let moneda = match cambios.moneda {
            Some(m) => dominio::moneda("moneda", m)?,
            None => actual.moneda.clone(),
        };
        let preferente = cambios.preferente.unwrap_or(actual.preferente);
        if preferente && !actual.preferente {
            repo::quitar_preferente(&mut tx, articulo_id, actor.usuario_id).await?;
        }
        let despues = DatosArticuloProveedor {
            referencia_proveedor: referencia.as_deref(),
            precio_compra_cent: precio,
            moneda: &moneda,
            plazo_entrega_dias: cambios
                .plazo_entrega_dias
                .unwrap_or(actual.plazo_entrega_dias),
            preferente,
        };
        repo::modificar_articulo_proveedor(&mut tx, actual.id, &despues, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ARTICULOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(actual.id)
                .con_departamento(departamento)
                .con_antes(para_auditoria(proveedor_id, &datos_de(&actual)))
                .con_despues(para_auditoria(proveedor_id, &despues)),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Desvincula un proveedor de un artículo (permiso `catalogo.articulos_modificar`).
    ///
    /// Si era el preferente, el artículo se queda sin preferente hasta que se marque otro.
    pub async fn quitar_proveedor_de_articulo(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        proveedor_id: u64,
    ) -> Resultado<()> {
        let mut tx = self
            .exigir_modificar(actor, articulo_id, "quitar_proveedor")
            .await?;
        let actual = repo::articulo_proveedor(&mut tx, articulo_id, proveedor_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("proveedor del artículo".into()))?;
        repo::quitar_articulo_proveedor(&mut tx, actual.id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ARTICULOS).await?;
        let mut antes = para_auditoria(proveedor_id, &datos_de(&actual));
        antes["articulo_id"] = json!(articulo_id);
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(actual.id)
                .con_departamento(departamento)
                .con_antes(antes),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
