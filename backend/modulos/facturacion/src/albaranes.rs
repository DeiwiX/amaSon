//! Albaranes (RF-07, RF-18; RN-22; PI-102; PI-66).
//!
//! - Un albarán recoge lo que sale de un pedido en cada salida; si el pedido sale en varias
//!   veces, cada albarán lleva solo lo enviado (entregas parciales, PI-102). Nunca se sirve más de
//!   lo pedido (lo comprueba también un disparador del modelo).
//! - Lo crean, entregan y anulan quienes tienen `facturacion.albaranes_gestionar` (Contabilidad).
//!   Mientras no exista la preparación en el almacén, se crean a mano **[PROVISIONAL · PI-102,
//!   HU-19]**: el albarán debería generarse solo al salir la mercancía.
//! - Consultan quienes tienen `facturacion.albaranes_ver`; Ventas, los de sus pedidos (P-09).
//! - Si el pedido ya está pagado, el albarán apunta a la factura del pedido (PI-66). Si no, queda
//!   pendiente y se factura al cierre del periodo del cliente o a mano.
//! - Un albarán con líneas ya facturadas no se anula.

use std::collections::BTreeMap;

use chrono::{NaiveDate, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::permiso;
use crate::repositorio::{self as repo, FilaAlbaran, FiltroAlbaranes};
use crate::servicio::{
    Contexto, Pagina, ServicioFacturacion, denegar, desplazamiento, sin_permiso, validar_paginacion,
};

const ENTIDAD: &str = "facturacion_albaran";

/// Albarán tal como se muestra en los listados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Albaran {
    pub id: u64,
    /// `ALB-2026-000123`.
    pub codigo: String,
    pub pedido_id: u64,
    pub pedido_codigo: String,
    pub fecha: NaiveDate,
    /// `emitido`, `entregado` o `anulado`.
    pub estado: String,
    pub factura_id: Option<u64>,
}

/// Línea de un albarán: lo servido de una línea del pedido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineaAlbaran {
    /// Número de línea del pedido, desde 1.
    pub linea: u16,
    pub articulo_id: u64,
    pub articulo_nombre: String,
    pub cantidad: u32,
}

/// Albarán con sus líneas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbaranDetalle {
    pub albaran: Albaran,
    pub lineas: Vec<LineaAlbaran>,
}

/// Línea que se sirve: número de línea del pedido (desde 1) y unidades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineaServida {
    pub linea: u16,
    pub cantidad: u32,
}

/// Albarán nuevo.
#[derive(Debug, Clone)]
pub struct NuevoAlbaran<'a> {
    pub pedido_id: u64,
    /// Fecha de salida; hoy si no se indica.
    pub fecha: Option<NaiveDate>,
    /// Lo que sale. Vacío: todo lo que queda por servir del pedido.
    pub lineas: &'a [LineaServida],
}

/// Filtro del listado de albaranes.
#[derive(Debug, Clone, Default)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub pedido_id: Option<u64>,
    pub factura_id: Option<u64>,
    pub facturado: Option<bool>,
    pub estado: Option<&'a str>,
}

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("albarán".into())
}

fn estado_valido(t: &str) -> Resultado<String> {
    match t.trim() {
        e @ ("emitido" | "entregado" | "anulado") => Ok(e.to_string()),
        _ => Err(ErrorNucleo::validacion(
            "estado",
            "debe ser emitido, entregado o anulado",
        )),
    }
}

async fn con_pedidos(
    conexion: &mut sqlx::MySqlConnection,
    filas: Vec<FilaAlbaran>,
) -> Resultado<Vec<Albaran>> {
    let ids: Vec<u64> = filas.iter().map(|f| f.pedido_id).collect();
    let codigos: BTreeMap<u64, String> = pedidos::interfaz::codigos_de_pedidos(conexion, &ids)
        .await?
        .into_iter()
        .collect();
    Ok(filas
        .into_iter()
        .map(|f| Albaran {
            pedido_codigo: codigos.get(&f.pedido_id).cloned().unwrap_or_default(),
            id: f.id,
            codigo: f.codigo,
            pedido_id: f.pedido_id,
            fecha: f.fecha,
            estado: f.estado,
            factura_id: f.factura_id,
        })
        .collect())
}

impl ServicioFacturacion {
    /// Página de albaranes (`facturacion.albaranes_ver`).
    pub async fn listar_albaranes(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
        pagina: u32,
        tam: u32,
    ) -> Resultado<Pagina<Albaran>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_ALBARANES)?;
        validar_paginacion(pagina, tam)?;
        let estado = filtro.estado.map(estado_valido).transpose()?;
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_albaranes(actor, permiso::ALBARANES_VER) {
            return Err(sin_permiso(permiso::ALBARANES_VER));
        }
        let (filas, total) = repo::listar_albaranes(
            &mut conexion,
            &FiltroAlbaranes {
                orden,
                pedido_id: filtro.pedido_id,
                factura_id: filtro.factura_id,
                facturado: filtro.facturado,
                estado,
                limite: tam,
                desplazamiento: desplazamiento(pagina, tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: con_pedidos(&mut conexion, filas).await?,
            pagina,
            tam,
            total,
        })
    }

    /// Un albarán con sus líneas (`facturacion.albaranes_ver`).
    pub async fn consultar_albaran(&self, actor: &Sujeto, id: u64) -> Resultado<AlbaranDetalle> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_albaranes(actor, permiso::ALBARANES_VER) {
            return Err(sin_permiso(permiso::ALBARANES_VER));
        }
        let fila = repo::albaran_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let lineas = repo::lineas_albaranes(&mut conexion, &[id]).await?;
        let de_pedido: Vec<u64> = lineas.iter().map(|l| l.pedido_linea_id).collect();
        let pedido_lineas: BTreeMap<u64, (u16, u64)> =
            pedidos::interfaz::lineas_para_facturar(&mut conexion, &de_pedido)
                .await?
                .into_iter()
                .map(|l| (l.id, (l.linea, l.articulo_id)))
                .collect();
        let articulos: Vec<u64> = pedido_lineas.values().map(|l| l.1).collect();
        let nombres: BTreeMap<u64, String> =
            ::catalogo::interfaz::articulos(&mut conexion, &articulos)
                .await?
                .into_iter()
                .map(|a| (a.id, a.nombre))
                .collect();
        let albaran = con_pedidos(&mut conexion, vec![fila])
            .await?
            .into_iter()
            .next()
            .ok_or_else(no_encontrado)?;
        Ok(AlbaranDetalle {
            albaran,
            lineas: lineas
                .into_iter()
                .map(|l| {
                    let (linea, articulo_id) = pedido_lineas
                        .get(&l.pedido_linea_id)
                        .copied()
                        .unwrap_or_default();
                    LineaAlbaran {
                        linea,
                        articulo_id,
                        articulo_nombre: nombres.get(&articulo_id).cloned().unwrap_or_default(),
                        cantidad: l.cantidad,
                    }
                })
                .collect(),
        })
    }

    /// Crea el albarán de una salida de un pedido (`facturacion.albaranes_gestionar`). Devuelve
    /// su identificador y su código.
    pub async fn crear_albaran(
        &self,
        actor: &Sujeto,
        datos: &NuevoAlbaran<'_>,
    ) -> Resultado<(u64, String)> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::ALBARANES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "pedido_id": datos.pedido_id }),
                permiso::ALBARANES_GESTIONAR,
            )
            .await);
        }
        let pedido = pedidos::interfaz::pedido_para_facturar(&mut tx, datos.pedido_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::validacion("pedido_id", "no existe ese pedido"))?;
        if pedido.estado == "cancelado" {
            return Err(ErrorNucleo::Conflicto(
                "el pedido está cancelado: no sale mercancía".into(),
            ));
        }
        let servido: BTreeMap<u64, u32> = repo::servido_por_linea(&mut tx, pedido.id)
            .await?
            .into_iter()
            .collect();
        let pendiente = |linea_id: u64| -> u32 {
            pedido
                .lineas
                .iter()
                .find(|l| l.id == linea_id)
                .map_or(0, |l| {
                    l.cantidad
                        .saturating_sub(servido.get(&linea_id).copied().unwrap_or(0))
                })
        };
        let lineas: Vec<(u64, u32)> = if datos.lineas.is_empty() {
            pedido
                .lineas
                .iter()
                .map(|l| (l.id, pendiente(l.id)))
                .filter(|(_, c)| *c > 0)
                .collect()
        } else {
            let mut vistas = std::collections::BTreeSet::new();
            let mut lineas = Vec::with_capacity(datos.lineas.len());
            for l in datos.lineas {
                let Some(linea_id) = pedido
                    .lineas
                    .iter()
                    .find(|p| p.linea == l.linea)
                    .map(|p| p.id)
                else {
                    return Err(ErrorNucleo::validacion(
                        "lineas",
                        "hay una línea que no es de este pedido",
                    ));
                };
                if !vistas.insert(linea_id) {
                    return Err(ErrorNucleo::validacion(
                        "lineas",
                        "una línea del pedido aparece dos veces",
                    ));
                }
                if l.cantidad == 0 {
                    return Err(ErrorNucleo::validacion(
                        "lineas",
                        "la cantidad debe ser mayor que cero",
                    ));
                }
                if l.cantidad > pendiente(linea_id) {
                    return Err(ErrorNucleo::Conflicto(
                        "se serviría más de lo que queda por servir del pedido".into(),
                    ));
                }
                lineas.push((linea_id, l.cantidad));
            }
            lineas
        };
        if lineas.is_empty() {
            return Err(ErrorNucleo::Conflicto(
                "el pedido ya está servido entero".into(),
            ));
        }
        let fecha = datos.fecha.unwrap_or_else(|| Utc::now().date_naive());
        // Pedido ya pagado: el albarán apunta a su factura (PI-66).
        let factura = repo::factura_de_pedido(&mut tx, pedido.id).await?;
        let (id, codigo) = repo::crear_albaran(
            &mut tx,
            pedido.id,
            fecha,
            factura.as_ref().map(|f| f.id),
            actor.usuario_id,
        )
        .await?;
        let ids_lineas = repo::crear_lineas_albaran(&mut tx, id, &lineas).await?;
        // La mercancía sale del almacén con el albarán si el envío no se la ha llevado ya
        // (RF-31, QA-25; decisión del 18 dic 2026). Sin existencias bastantes, no hay albarán.
        for ((linea_id, cantidad), linea_albaran_id) in lineas.iter().zip(&ids_lineas) {
            let Some(articulo_id) = pedido
                .lineas
                .iter()
                .find(|l| l.id == *linea_id)
                .map(|l| l.articulo_id)
            else {
                continue;
            };
            let ya_servido: u32 = pedido
                .lineas
                .iter()
                .filter(|l| l.articulo_id == articulo_id)
                .map(|l| servido.get(&l.id).copied().unwrap_or(0))
                .sum::<u32>()
                + lineas
                    .iter()
                    .take_while(|(l, _)| l != linea_id)
                    .filter(|(l, _)| {
                        pedido
                            .lineas
                            .iter()
                            .any(|p| p.id == *l && p.articulo_id == articulo_id)
                    })
                    .map(|(_, c)| *c)
                    .sum::<u32>();
            almacen::interfaz::registrar_salida_de_albaran(
                &mut tx,
                &almacen::interfaz::SalidaDeAlbaran {
                    pedido_id: pedido.id,
                    linea_albaran_id: *linea_albaran_id,
                    articulo_id,
                    cantidad: *cantidad,
                    ya_servido,
                    usuario_id: Some(actor.usuario_id),
                },
            )
            .await?;
        }
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Alta, ENTIDAD, id)
                .con_despues(json!({
                    "codigo": codigo,
                    "pedido": pedido.codigo,
                    "fecha": fecha,
                    "factura_id": factura.as_ref().map(|f| f.id),
                    "lineas": lineas
                        .iter()
                        .map(|(l, c)| json!({ "pedido_linea_id": l, "cantidad": c }))
                        .collect::<Vec<_>>(),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok((id, codigo))
    }

    /// Marca un albarán como entregado (`facturacion.albaranes_gestionar`).
    pub async fn entregar_albaran(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        self.cambiar_estado_albaran(actor, id, "entregado").await
    }

    /// Anula un albarán sin líneas facturadas (`facturacion.albaranes_gestionar`).
    pub async fn anular_albaran(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        self.cambiar_estado_albaran(actor, id, "anulado").await
    }

    async fn cambiar_estado_albaran(&self, actor: &Sujeto, id: u64, estado: &str) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::ALBARANES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "estado": estado }),
                permiso::ALBARANES_GESTIONAR,
            )
            .await);
        }
        // El permiso no depende del albarán: se mira antes de buscarlo (QA-63).
        let fila = repo::albaran_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if fila.estado == "anulado" {
            return Err(ErrorNucleo::Conflicto("el albarán está anulado".into()));
        }
        if fila.estado == estado {
            return Ok(());
        }
        if estado == "anulado"
            && (fila.factura_id.is_some()
                || repo::albaran_tiene_lineas_facturadas(&mut tx, id).await?)
        {
            return Err(ErrorNucleo::Conflicto(
                "el albarán ya está facturado: corrige la factura con una rectificativa".into(),
            ));
        }
        repo::cambiar_estado_albaran(&mut tx, id, estado, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Modificacion, ENTIDAD, id)
                .con_antes(json!({ "estado": fila.estado }))
                .con_despues(json!({ "estado": estado })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
