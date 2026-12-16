//! Vendedores externos del Marketplace: alta con aprobación manual, ofertas, compras divididas
//! por vendedor con su comisión y valoraciones (RL2 §3, §5, §6.1, §6.5) **[PROPUESTA · RL2]**.
//!
//! - **Solicitud de alta:** pública (RL2 §3: «onboarding contractual»). Queda `pendiente`.
//! - **Aprobar, rechazar, suspender y reactivar:** Ventas, con `marketplace.vendedores_gestionar`.
//!   Al aprobar se le asigna la cuenta de comercio con la que entra y su comisión.
//!   **[PROVISIONAL · PI-123]** Hasta entonces la cuenta no puede publicar ni vender.
//! - **Colaborador (PI-119):** el vendedor tiene su ficha aquí y el punto de recogida la suya en
//!   `puntos`; si comparten CIF se enseña y, al aprobar, se propone la misma cuenta de comercio.
//!   No hay tabla ni controlador común.
//! - **Ofertas:** el vendedor activo publica precio y existencias sobre un artículo del catálogo
//!   (`marketplace.mis_ofertas_gestionar`, rol COMERCIO).
//! - **Comprar ofertas:** un pedido comercial y una orden de envío por vendedor, en la misma
//!   transacción (RN-22, RNF-08). La orden sale del vendedor (**[PROVISIONAL · PI-120]**), con
//!   recogida en su local. Cada pedido deja una venta con la comisión de amaSón.
//! - **Valorar:** el comprador puntúa de 1 a 5 una compra suya ya entregada.

use chrono::Utc;
use envios::interfaz::{DireccionDestino, NuevaOrden, Origen};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use pedidos::interfaz::{LineaMarketplace, PedidoMarketplace};
use serde_json::json;
use sqlx::MySqlConnection;
use terceros::interfaz as terceros_if;

use crate::dominio::{self, DIAS_PLAZO_VENDEDOR, EstadoVendedor};
use crate::repositorio::{self as repo, DatosVendedor, FilaOferta, FilaVendedor, FilaVenta};
use crate::servicio::{
    Pagina, ServicioMarketplace, denegar, desplazamiento, prohibido, validar_paginacion,
};
use crate::{CODIGO, permiso};

/// Entidades de la auditoría.
const ENTIDAD_VENDEDOR: &str = "marketplace_vendedor";
const ENTIDAD_OFERTA: &str = "marketplace_oferta";
const ENTIDAD_COMPRA: &str = "marketplace_compra";

/// Departamento que lleva a los vendedores.
pub const DEPARTAMENTO_VENTAS: &str = "VENT";

/// Vendedor tal y como lo ve Ventas.
#[derive(Debug, Clone)]
pub struct Vendedor {
    pub id: u64,
    pub codigo: String,
    pub razon_social: String,
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: Option<String>,
    pub usuario_id: Option<u64>,
    pub estado: String,
    /// Comisión en porcentaje (12.5 = 12,5 %).
    pub comision_pct: f64,
    pub motivo: Option<String>,
    pub creado_en: chrono::DateTime<Utc>,
}

impl From<FilaVendedor> for Vendedor {
    fn from(f: FilaVendedor) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            razon_social: f.razon_social,
            documento_fiscal: f.documento_fiscal,
            email: f.email,
            telefono: f.telefono,
            usuario_id: f.usuario_id,
            estado: f.estado,
            comision_pct: f64::from(f.comision_centesimas) / 100.0,
            motivo: f.motivo,
            creado_en: f.creado_en,
        }
    }
}

/// Ficha de un vendedor con lo que sabe de él el resto del sistema.
#[derive(Debug, Clone)]
pub struct FichaVendedor {
    pub vendedor: Vendedor,
    /// Punto de recogida con el mismo CIF, si lo hay (PI-119).
    pub punto: Option<puntos::interfaz::PuntoBreve>,
    pub resumen: ResumenVentas,
}

/// Totales de las ventas de un vendedor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResumenVentas {
    pub ventas: u64,
    pub total_cent: i64,
    pub comision_cent: i64,
    /// Lo que falta pagar al vendedor: total menos comisión de las no liquidadas.
    pub pendiente_liquidar_cent: i64,
    pub valoracion_media: Option<f64>,
}

fn resumen(ventas: &[FilaVenta]) -> ResumenVentas {
    let puntuaciones: Vec<f64> = ventas
        .iter()
        .filter_map(|v| v.puntuacion)
        .map(f64::from)
        .collect();
    ResumenVentas {
        ventas: ventas.len() as u64,
        total_cent: ventas.iter().map(|v| v.total_cent).sum(),
        comision_cent: ventas.iter().map(|v| v.comision_cent).sum(),
        pendiente_liquidar_cent: ventas
            .iter()
            .filter(|v| !v.liquidada)
            .map(|v| v.total_cent - v.comision_cent)
            .sum(),
        valoracion_media: (!puntuaciones.is_empty())
            .then(|| puntuaciones.iter().sum::<f64>() / puntuaciones.len() as f64),
    }
}

/// Oferta de un vendedor.
#[derive(Debug, Clone)]
pub struct Oferta {
    pub id: u64,
    pub vendedor_codigo: String,
    pub vendedor_nombre: String,
    pub articulo_id: u64,
    /// Sin impuestos.
    pub precio_venta_cent: i64,
    pub moneda: String,
    pub existencias: u32,
    pub estado: String,
    pub valoracion_media: Option<f64>,
    pub valoraciones: i64,
}

impl From<FilaOferta> for Oferta {
    fn from(f: FilaOferta) -> Self {
        Self {
            id: f.id,
            vendedor_codigo: f.vendedor_codigo,
            vendedor_nombre: f.vendedor_nombre,
            articulo_id: f.articulo_id,
            precio_venta_cent: f.precio_venta_cent,
            moneda: f.moneda,
            existencias: f.existencias,
            estado: f.estado,
            valoracion_media: f.valoracion_media,
            valoraciones: f.valoraciones,
        }
    }
}

/// Solicitud pública de alta como vendedor.
#[derive(Debug, Clone)]
pub struct SolicitudVendedor<'a> {
    pub razon_social: &'a str,
    pub documento_fiscal: &'a str,
    pub email: &'a str,
    pub telefono: Option<&'a str>,
}

/// Decisión de Ventas sobre un vendedor.
#[derive(Debug, Clone)]
pub enum Resolucion<'a> {
    /// Aprueba el alta con la cuenta de comercio (si no se da, la del punto con el mismo CIF) y
    /// la comisión en porcentaje (si no se da, la que tenga: 10 % por defecto).
    Aprobar {
        usuario_id: Option<u64>,
        comision_pct: Option<f64>,
    },
    Rechazar {
        motivo: &'a str,
    },
    Suspender {
        motivo: &'a str,
    },
    Reactivar,
}

/// Línea de una compra de ofertas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineaOferta {
    pub oferta_id: u64,
    pub cantidad: u32,
}

/// Pedido de un vendedor dentro de una compra dividida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedidoDeVendedor {
    pub vendedor_codigo: String,
    pub pedido_id: u64,
    pub pedido_codigo: String,
    pub orden_codigo: String,
    pub total_cent: i64,
    pub comision_cent: i64,
    pub moneda: String,
    pub plazo_entrega: chrono::NaiveDate,
}

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("vendedor".into())
}

fn texto(campo: &str, v: &str, max: usize) -> Resultado<String> {
    let t = v.trim();
    if t.is_empty() {
        return Err(ErrorNucleo::validacion(campo, "es obligatorio"));
    }
    if t.chars().count() > max {
        return Err(ErrorNucleo::validacion(
            campo,
            format!("admite hasta {max} caracteres"),
        ));
    }
    Ok(t.to_string())
}

fn gestiona(matriz: &ident::permisos::MatrizPermisos, actor: &Sujeto) -> bool {
    matriz
        .alcance(actor, permiso::VENDEDORES_GESTIONAR)
        .cubre(Some(DEPARTAMENTO_VENTAS))
}

async fn vendedor_activo_de(
    conexion: &mut MySqlConnection,
    actor: &Sujeto,
) -> Resultado<FilaVendedor> {
    let v = repo::vendedor_de_usuario(conexion, actor.usuario_id)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("vendedor de tu cuenta".into()))?;
    if v.estado != EstadoVendedor::Activo.como_texto() {
        return Err(ErrorNucleo::Conflicto(
            "tu alta como vendedor no está activa: Ventas tiene que aprobarla".into(),
        ));
    }
    Ok(v)
}

impl ServicioMarketplace {
    /// Solicitud pública de alta como vendedor (RL2 §3). Queda pendiente de aprobación.
    pub async fn solicitar_alta_vendedor(&self, s: &SolicitudVendedor<'_>) -> Resultado<Vendedor> {
        let razon_social = texto("razon_social", s.razon_social, 150)?;
        let cif = dominio::validar_documento_fiscal(s.documento_fiscal)?;
        let email = texto("email", s.email, 254)?.to_ascii_lowercase();
        if !email.contains('@') || email.contains(char::is_whitespace) {
            return Err(ErrorNucleo::validacion("email", "no es un correo válido"));
        }
        let telefono = match s.telefono.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => Some(texto("telefono", t, 20)?),
            None => None,
        };
        let mut tx = self.pool.begin().await?;
        if repo::existe_documento_fiscal(&mut tx, &cif).await? {
            return Err(ErrorNucleo::Conflicto(
                "ya hay una solicitud o un vendedor con ese CIF".into(),
            ));
        }
        let (id, codigo) = repo::crear_vendedor(
            &mut tx,
            &DatosVendedor {
                razon_social: &razon_social,
                documento_fiscal: &cif,
                email: &email,
                telefono: telefono.as_deref(),
            },
            None,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_VENDEDOR)
                .con_entidad_id(id)
                .con_despues(
                    json!({ "codigo": codigo, "documento_fiscal": cif, "estado": "pendiente" }),
                ),
        )
        .await?;
        let fila = repo::vendedor_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        tx.commit().await?;
        Ok(fila.into())
    }

    /// Vendedores para Ventas (permiso `marketplace.vendedores_gestionar`).
    pub async fn listar_vendedores(
        &self,
        actor: &Sujeto,
        estado: Option<&str>,
        pagina: u32,
        tam: u32,
    ) -> Resultado<Pagina<Vendedor>> {
        validar_paginacion(pagina, tam, dominio::TAM_MAXIMO)?;
        let estado = match estado.map(str::trim).filter(|t| !t.is_empty()) {
            Some(e) => Some(
                EstadoVendedor::desde_texto(e)
                    .ok_or_else(|| {
                        ErrorNucleo::validacion(
                            "estado",
                            "debe ser pendiente, activo, rechazado o suspendido",
                        )
                    })?
                    .como_texto(),
            ),
            None => None,
        };
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !gestiona(&matriz, actor) {
            return Err(prohibido(permiso::VENDEDORES_GESTIONAR));
        }
        let (filas, total) =
            repo::listar_vendedores(&mut conexion, estado, tam, desplazamiento(pagina, tam))
                .await?;
        Ok(Pagina {
            datos: filas.into_iter().map(Into::into).collect(),
            pagina,
            tam,
            total,
        })
    }

    /// Ficha de un vendedor con su punto de recogida, si lo es, y el resumen de sus ventas.
    pub async fn consultar_vendedor(&self, actor: &Sujeto, id: u64) -> Resultado<FichaVendedor> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !gestiona(&matriz, actor) {
            return Err(prohibido(permiso::VENDEDORES_GESTIONAR));
        }
        let fila = repo::vendedor_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let punto =
            puntos::interfaz::punto_por_documento_fiscal(&mut conexion, &fila.documento_fiscal)
                .await?;
        let ventas = repo::ventas_de_vendedor(&mut conexion, id).await?;
        Ok(FichaVendedor {
            vendedor: fila.into(),
            punto,
            resumen: resumen(&ventas),
        })
    }

    /// Aprueba, rechaza, suspende o reactiva a un vendedor (permiso
    /// `marketplace.vendedores_gestionar`). Queda en la auditoría.
    pub async fn resolver_vendedor(
        &self,
        actor: &Sujeto,
        id: u64,
        resolucion: &Resolucion<'_>,
    ) -> Resultado<FichaVendedor> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !gestiona(&matriz, actor) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_VENDEDOR,
                json!({ "vendedor_id": id }),
                permiso::VENDEDORES_GESTIONAR,
            )
            .await);
        }
        let fila = repo::vendedor_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let actual = EstadoVendedor::desde_texto(&fila.estado)
            .ok_or_else(|| ErrorNucleo::Interno(format!("estado desconocido: {}", fila.estado)))?;
        let (destino, usuario, comision, motivo) = match resolucion {
            Resolucion::Aprobar {
                usuario_id,
                comision_pct,
            } => {
                let usuario = match usuario_id {
                    Some(u) => *u,
                    None => puntos::interfaz::punto_por_documento_fiscal(
                        &mut tx,
                        &fila.documento_fiscal,
                    )
                    .await?
                    .and_then(|p| p.usuario_id)
                    .ok_or_else(|| {
                        ErrorNucleo::validacion(
                            "usuario_id",
                            "indica la cuenta de comercio con la que entrará el vendedor",
                        )
                    })?,
                };
                if interfaz::comercio_por_id(&mut tx, usuario).await?.is_none() {
                    return Err(ErrorNucleo::validacion(
                        "usuario_id",
                        "debe ser una cuenta de comercio que no esté de baja",
                    ));
                }
                if let Some(otro) = repo::vendedor_de_usuario(&mut tx, usuario).await?
                    && otro.id != id
                {
                    return Err(ErrorNucleo::Conflicto(format!(
                        "esa cuenta ya es la del vendedor {}",
                        otro.codigo
                    )));
                }
                let comision = comision_pct
                    .map(dominio::comision_en_centesimas)
                    .transpose()?;
                (EstadoVendedor::Activo, Some(usuario), comision, None)
            }
            Resolucion::Rechazar { motivo } => (
                EstadoVendedor::Rechazado,
                None,
                None,
                Some(texto("motivo", motivo, 255)?),
            ),
            Resolucion::Suspender { motivo } => (
                EstadoVendedor::Suspendido,
                None,
                None,
                Some(texto("motivo", motivo, 255)?),
            ),
            Resolucion::Reactivar => (EstadoVendedor::Activo, None, None, None),
        };
        if !actual.puede_pasar_a(destino) {
            return Err(ErrorNucleo::Conflicto(format!(
                "un vendedor {} no puede pasar a {}",
                actual.como_texto(),
                destino.como_texto()
            )));
        }
        repo::resolver_vendedor(
            &mut tx,
            id,
            destino.como_texto(),
            usuario,
            comision,
            motivo.as_deref(),
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_VENTAS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_VENDEDOR)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": actual.como_texto() }))
                .con_despues(json!({
                    "estado": destino.como_texto(),
                    "usuario_id": usuario,
                    "comision_centesimas": comision,
                    "motivo": motivo,
                })),
        )
        .await?;
        tx.commit().await?;
        self.consultar_vendedor(actor, id).await
    }

    /// Ofertas del vendedor de la cuenta (permiso `marketplace.mis_ofertas_gestionar`).
    pub async fn mis_ofertas(&self, actor: &Sujeto) -> Resultado<Vec<Oferta>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MIS_OFERTAS_GESTIONAR, None) {
            return Err(prohibido(permiso::MIS_OFERTAS_GESTIONAR));
        }
        // Un comercio que aún no es vendedor no tiene ofertas.
        let Some(v) = repo::vendedor_de_usuario(&mut conexion, actor.usuario_id).await? else {
            return Ok(Vec::new());
        };
        Ok(repo::ofertas(&mut conexion, Some(v.id), None)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Publica o actualiza una oferta del vendedor sobre un artículo del catálogo.
    pub async fn publicar_oferta(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        precio_venta_cent: i64,
        existencias: u32,
    ) -> Resultado<Oferta> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_OFERTAS_GESTIONAR, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_OFERTA,
                json!({ "articulo_id": articulo_id }),
                permiso::MIS_OFERTAS_GESTIONAR,
            )
            .await);
        }
        let v = vendedor_activo_de(&mut tx, actor).await?;
        if precio_venta_cent < 0 {
            return Err(ErrorNucleo::validacion(
                "precio_venta",
                "no puede ser negativo",
            ));
        }
        if existencias > 1_000_000 {
            return Err(ErrorNucleo::validacion(
                "existencias",
                "como mucho 1 000 000",
            ));
        }
        let articulo = ::catalogo::interfaz::articulo(&mut tx, articulo_id)
            .await?
            .filter(|a| a.estado == ::catalogo::interfaz::ESTADO_ALTA)
            .ok_or_else(|| {
                ErrorNucleo::validacion("articulo_id", "no es un artículo de alta del catálogo")
            })?;
        let id = repo::guardar_oferta(
            &mut tx,
            v.id,
            articulo.id,
            precio_venta_cent,
            &articulo.moneda,
            existencias,
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_OFERTA)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_despues(json!({
                    "vendedor_id": v.id,
                    "articulo_id": articulo.id,
                    "precio_venta_cent": precio_venta_cent,
                    "existencias": existencias,
                })),
        )
        .await?;
        let fila = repo::ofertas_por_ids(&mut tx, &[id], false)
            .await?
            .pop()
            .ok_or_else(|| ErrorNucleo::Interno("oferta recién guardada".into()))?;
        tx.commit().await?;
        Ok(fila.into())
    }

    /// Retira (da de baja) una oferta propia.
    pub async fn retirar_oferta(&self, actor: &Sujeto, oferta_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_OFERTAS_GESTIONAR, None) {
            return Err(prohibido(permiso::MIS_OFERTAS_GESTIONAR));
        }
        let v = repo::vendedor_de_usuario(&mut tx, actor.usuario_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("oferta".into()))?;
        let oferta = repo::ofertas_por_ids(&mut tx, &[oferta_id], true)
            .await?
            .pop()
            .filter(|o| o.vendedor_id == v.id)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("oferta".into()))?;
        repo::retirar_oferta(&mut tx, oferta.id, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Baja, ENTIDAD_OFERTA)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(oferta.id),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Ventas del vendedor de la cuenta, con sus totales y comisiones.
    pub async fn mis_ventas(&self, actor: &Sujeto) -> Resultado<ResumenVentas> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MIS_OFERTAS_GESTIONAR, None) {
            return Err(prohibido(permiso::MIS_OFERTAS_GESTIONAR));
        }
        let Some(v) = repo::vendedor_de_usuario(&mut conexion, actor.usuario_id).await? else {
            return Ok(ResumenVentas::default());
        };
        Ok(resumen(
            &repo::ventas_de_vendedor(&mut conexion, v.id).await?,
        ))
    }

    /// Ofertas vendibles de un artículo, de la más barata a la más cara (público).
    pub async fn ofertas_de_articulo(&self, articulo_id: u64) -> Resultado<Vec<Oferta>> {
        let mut conexion = self.pool.acquire().await?;
        Ok(repo::ofertas(&mut conexion, None, Some(articulo_id))
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Compra ofertas de vendedores externos (permiso `marketplace.comprar`): un pedido y una
    /// orden de envío por vendedor, en la misma transacción, con su venta y su comisión.
    pub async fn comprar_ofertas(
        &self,
        actor: &Sujeto,
        lineas: &[LineaOferta],
        direccion_entrega_id: Option<u64>,
    ) -> Resultado<Vec<PedidoDeVendedor>> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::COMPRAR, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_COMPRA,
                json!({ "cambio": "alta" }),
                permiso::COMPRAR,
            )
            .await);
        }
        if lineas.is_empty() || lineas.len() > dominio::MAXIMO_LINEAS {
            return Err(ErrorNucleo::validacion(
                "lineas",
                format!(
                    "una compra lleva entre 1 y {} ofertas",
                    dominio::MAXIMO_LINEAS
                ),
            ));
        }
        let mut juntas: Vec<LineaOferta> = Vec::new();
        for l in lineas {
            if l.cantidad == 0 || l.cantidad > dominio::MAXIMO_CANTIDAD {
                return Err(ErrorNucleo::validacion(
                    "lineas",
                    format!("la cantidad va de 1 a {}", dominio::MAXIMO_CANTIDAD),
                ));
            }
            match juntas.iter_mut().find(|j| j.oferta_id == l.oferta_id) {
                Some(j) => j.cantidad = j.cantidad.saturating_add(l.cantidad),
                None => juntas.push(*l),
            }
        }
        let cliente = terceros_if::cliente_de_usuario(&mut tx, actor.usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::Conflicto(
                    "tu cuenta no tiene ficha de cliente: pide a amaSón que la complete".into(),
                )
            })?;
        let direccion_id = match direccion_entrega_id {
            Some(d) => d,
            None => terceros_if::direccion_de_envio_preferida(&mut tx, cliente.id)
                .await?
                .ok_or_else(|| {
                    ErrorNucleo::validacion(
                        "direccion_entrega_id",
                        "no tienes ninguna dirección de entrega guardada",
                    )
                })?,
        };
        let direccion = terceros_if::direccion(&mut tx, direccion_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::validacion("direccion_entrega_id", "no es una de tus direcciones")
            })?;

        let ids: Vec<u64> = juntas.iter().map(|l| l.oferta_id).collect();
        let ofertas = repo::ofertas_por_ids(&mut tx, &ids, true).await?;
        // Agrupa por vendedor, conservando el orden de la primera aparición.
        let mut grupos: Vec<(u64, Vec<(&FilaOferta, u32)>)> = Vec::new();
        for (i, l) in juntas.iter().enumerate() {
            let n = i + 1;
            let o = ofertas
                .iter()
                .find(|o| o.id == l.oferta_id)
                .filter(|o| {
                    o.estado == "alta" && o.vendedor_estado == EstadoVendedor::Activo.como_texto()
                })
                .ok_or_else(|| {
                    ErrorNucleo::validacion(
                        "lineas",
                        format!("línea {n}: esa oferta ya no está a la venta"),
                    )
                })?;
            if o.existencias < l.cantidad {
                return Err(ErrorNucleo::validacion(
                    "lineas",
                    format!(
                        "línea {n}: el vendedor solo tiene {} unidades",
                        o.existencias
                    ),
                ));
            }
            match grupos.iter_mut().find(|(v, _)| *v == o.vendedor_id) {
                Some((_, ls)) => ls.push((o, l.cantidad)),
                None => grupos.push((o.vendedor_id, vec![(o, l.cantidad)])),
            }
        }

        let plazo = dominio::plazo_entrega(Utc::now().date_naive(), DIAS_PLAZO_VENDEDOR);
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_VENTAS).await?;
        let mut hechos = Vec::with_capacity(grupos.len());
        for (vendedor_id, ls) in &grupos {
            let lineas_pedido: Vec<LineaMarketplace> = ls
                .iter()
                .map(|(o, c)| LineaMarketplace {
                    articulo_id: o.articulo_id,
                    cantidad: *c,
                    precio_unitario_cent: Some(o.precio_venta_cent),
                })
                .collect();
            let pedido = pedidos::interfaz::crear_pedido_marketplace(
                &mut tx,
                &PedidoMarketplace {
                    cliente_id: cliente.id,
                    direccion_entrega_id: direccion_id,
                    lineas: &lineas_pedido,
                },
                actor.usuario_id,
            )
            .await?;
            let orden = envios::interfaz::crear_orden(
                &mut tx,
                &NuevaOrden {
                    pedido_id: pedido.id,
                    pedido_codigo: &pedido.codigo,
                    cliente_usuario_id: Some(actor.usuario_id),
                    origen: Origen::Vendedor,
                    almacen_id: None,
                    unidades: ls.iter().map(|(_, c)| *c).sum(),
                    destino: DireccionDestino {
                        destinatario: &cliente.nombre,
                        linea1: &direccion.linea1,
                        linea2: direccion.linea2.as_deref(),
                        codigo_postal: &direccion.codigo_postal,
                        localidad: &direccion.localidad,
                        provincia: &direccion.provincia,
                        pais: &direccion.pais,
                    },
                    direccion_destino_id: Some(direccion_id),
                    plazo_entrega: plazo,
                },
                actor.usuario_id,
            )
            .await?;
            for (o, c) in ls {
                repo::descontar_existencias(&mut tx, o.id, *c).await?;
            }
            let centesimas = ls[0].0.comision_centesimas;
            let comision = dominio::comision(pedido.importes.total, centesimas);
            repo::crear_venta(
                &mut tx,
                pedido.id,
                Some(*vendedor_id),
                actor.usuario_id,
                pedido.importes.total,
                comision,
                &pedido.moneda,
            )
            .await?;
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_COMPRA)
                    .con_usuario(actor.usuario_id)
                    .con_entidad_id(pedido.id)
                    .con_departamento(departamento)
                    .con_despues(json!({
                        "pedido_codigo": pedido.codigo,
                        "orden_codigo": orden.codigo,
                        "vendedor_id": vendedor_id,
                        "total_cent": pedido.importes.total,
                        "comision_cent": comision,
                        "pago": "ficticio",
                    })),
            )
            .await?;
            hechos.push(PedidoDeVendedor {
                vendedor_codigo: ls[0].0.vendedor_codigo.clone(),
                pedido_id: pedido.id,
                pedido_codigo: pedido.codigo,
                orden_codigo: orden.codigo,
                total_cent: pedido.importes.total,
                comision_cent: comision,
                moneda: pedido.moneda,
                plazo_entrega: plazo,
            });
        }
        tx.commit().await?;
        Ok(hechos)
    }

    /// Valora de 1 a 5 una compra propia ya entregada (permiso `marketplace.comprar`).
    pub async fn valorar_compra(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        puntuacion: u8,
        comentario: Option<&str>,
    ) -> Resultado<()> {
        let comentario = dominio::validar_valoracion(puntuacion, comentario)?;
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::COMPRAR, None) {
            return Err(prohibido(permiso::COMPRAR));
        }
        let venta = repo::venta_de_pedido(&mut tx, pedido_id)
            .await?
            .filter(|v| v.comprador_usuario_id == actor.usuario_id)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("compra".into()))?;
        if venta.puntuacion.is_some() {
            return Err(ErrorNucleo::Conflicto("ya has valorado esta compra".into()));
        }
        let entregada = envios::interfaz::estado_por_pedido(&mut tx, pedido_id)
            .await?
            .is_some_and(|o| o.estado == envios::interfaz::Estado::Entregada);
        if !entregada {
            return Err(ErrorNucleo::Conflicto(
                "podrás valorarla cuando te la hayan entregado".into(),
            ));
        }
        repo::crear_valoracion(
            &mut tx,
            venta.id,
            actor.usuario_id,
            puntuacion,
            comentario.as_deref(),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
