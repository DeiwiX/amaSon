//! Rutas HTTP de `envios` (propuesta, ADR-0010): bandeja de órdenes de envío de Logística y
//! seguimiento público por número de pedido (HU-17, HU-20, RF-26, PI-71) [PROPUESTA · RL2].
//!
//! Las reglas (quién puede, qué estados se encadenan, a quién se avisa) están en
//! [`envios::ordenes`] y [`envios::seguimiento`]; aquí solo se valida el formato y se traduce el
//! resultado.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router, handler::Handler, middleware};
use envios::dominio::{DestinoValido, EstadoOrden, Origen, Recorrido, TipoOrden};
use envios::ordenes::{EventoOrden, FichaOrden, FiltroOrdenes, Orden, Recogida};
use envios::seguimiento::SeguimientoPublico;
use envios::servicio::ServicioEnvios;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};

/// Rutas del módulo, relativas a `/api/v1/envios`.
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let limite_seguimiento = middleware::from_fn_with_state(limites.seguimiento.clone(), limitar);
    Router::new()
        .route("/ordenes", get(listar_ordenes))
        .route("/ordenes/{id}", get(consultar_orden))
        .route("/ordenes/{id}/estado", post(cambiar_estado_orden))
        .route(
            "/seguimiento/{numero_pedido}",
            get(seguimiento_publico.layer(limite_seguimiento)),
        )
}

fn servicio(estado: &EstadoApp) -> ServicioEnvios {
    ServicioEnvios::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("orden de envío".into())))
}

fn instante(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Estado de una orden de envío. Desde un almacén propio: `recibida` → `en_preparacion` →
/// `en_transito` → `en_reparto` → `entregada`; desde el vendedor: `recibida` →
/// `recogida_pendiente` → `recogida` → `en_transito` → `en_reparto` → `entregada`; una
/// devolución: `recibida` → `recogida_pendiente` → `recogida` → `en_transito` → `en_centro` →
/// `devuelta`; además `incidencia` y `cancelada` (**[PROVISIONAL] PI-112, PI-120, PI-122**).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoOrdenApi {
    Recibida,
    EnPreparacion,
    RecogidaPendiente,
    Recogida,
    EnTransito,
    EnReparto,
    Entregada,
    EnCentro,
    Devuelta,
    Incidencia,
    Cancelada,
}

impl From<EstadoOrdenApi> for EstadoOrden {
    fn from(e: EstadoOrdenApi) -> Self {
        match e {
            EstadoOrdenApi::Recibida => EstadoOrden::Recibida,
            EstadoOrdenApi::EnPreparacion => EstadoOrden::EnPreparacion,
            EstadoOrdenApi::RecogidaPendiente => EstadoOrden::RecogidaPendiente,
            EstadoOrdenApi::Recogida => EstadoOrden::Recogida,
            EstadoOrdenApi::EnTransito => EstadoOrden::EnTransito,
            EstadoOrdenApi::EnReparto => EstadoOrden::EnReparto,
            EstadoOrdenApi::Entregada => EstadoOrden::Entregada,
            EstadoOrdenApi::EnCentro => EstadoOrden::EnCentro,
            EstadoOrdenApi::Devuelta => EstadoOrden::Devuelta,
            EstadoOrdenApi::Incidencia => EstadoOrden::Incidencia,
            EstadoOrdenApi::Cancelada => EstadoOrden::Cancelada,
        }
    }
}

impl From<EstadoOrden> for EstadoOrdenApi {
    fn from(e: EstadoOrden) -> Self {
        match e {
            EstadoOrden::Recibida => EstadoOrdenApi::Recibida,
            EstadoOrden::EnPreparacion => EstadoOrdenApi::EnPreparacion,
            EstadoOrden::RecogidaPendiente => EstadoOrdenApi::RecogidaPendiente,
            EstadoOrden::Recogida => EstadoOrdenApi::Recogida,
            EstadoOrden::EnTransito => EstadoOrdenApi::EnTransito,
            EstadoOrden::EnReparto => EstadoOrdenApi::EnReparto,
            EstadoOrden::Entregada => EstadoOrdenApi::Entregada,
            EstadoOrden::EnCentro => EstadoOrdenApi::EnCentro,
            EstadoOrden::Devuelta => EstadoOrdenApi::Devuelta,
            EstadoOrden::Incidencia => EstadoOrdenApi::Incidencia,
            EstadoOrden::Cancelada => EstadoOrdenApi::Cancelada,
        }
    }
}

/// De dónde sale la mercancía; decide el recorrido (**[PROVISIONAL] PI-120**).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrigenApi {
    AlmacenPropio,
    Vendedor,
    /// Devolución: la mercancía sale de casa del comprador (**[PROVISIONAL] PI-112**).
    Cliente,
}

impl From<Origen> for OrigenApi {
    fn from(o: Origen) -> Self {
        match o {
            Origen::AlmacenPropio => OrigenApi::AlmacenPropio,
            Origen::Vendedor => OrigenApi::Vendedor,
            Origen::Cliente => OrigenApi::Cliente,
        }
    }
}

/// Recorrido de la orden: `desde_almacen`, `desde_vendedor` o `devolucion`
/// (**[PROVISIONAL] PI-112, PI-120**).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecorridoApi {
    DesdeAlmacen,
    DesdeVendedor,
    Devolucion,
}

/// Entrega al comprador o devolución (RF-73, **[PROVISIONAL] PI-112**).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoOrdenApi {
    Entrega,
    Devolucion,
}

impl From<TipoOrdenApi> for TipoOrden {
    fn from(t: TipoOrdenApi) -> Self {
        match t {
            TipoOrdenApi::Entrega => TipoOrden::Entrega,
            TipoOrdenApi::Devolucion => TipoOrden::Devolucion,
        }
    }
}

impl From<TipoOrden> for TipoOrdenApi {
    fn from(t: TipoOrden) -> Self {
        match t {
            TipoOrden::Entrega => TipoOrdenApi::Entrega,
            TipoOrden::Devolucion => TipoOrdenApi::Devolucion,
        }
    }
}

impl From<Recorrido> for RecorridoApi {
    fn from(r: Recorrido) -> Self {
        match r {
            Recorrido::DesdeAlmacen => RecorridoApi::DesdeAlmacen,
            Recorrido::DesdeVendedor => RecorridoApi::DesdeVendedor,
            Recorrido::Devolucion => RecorridoApi::Devolucion,
        }
    }
}

fn pasos(r: Recorrido) -> Vec<EstadoOrdenApi> {
    r.pasos().iter().map(|e| (*e).into()).collect()
}

/// Filtros combinables y página del listado de órdenes.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaOrdenes {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Solo entregas o solo devoluciones.
    pub tipo: Option<TipoOrdenApi>,
    pub estado: Option<EstadoOrdenApi>,
    /// Texto contenido en el código de la orden, el número de pedido, el destinatario, la
    /// localidad o el código postal.
    pub q: Option<String>,
}

/// Dirección de entrega copiada en la orden al admitirla.
#[derive(Debug, Serialize, ToSchema)]
pub struct DestinoApi {
    pub destinatario: String,
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    /// ISO 3166-1 alfa-2.
    pub pais: String,
}

impl From<DestinoValido> for DestinoApi {
    fn from(d: DestinoValido) -> Self {
        Self {
            destinatario: d.destinatario,
            linea1: d.linea1,
            linea2: d.linea2,
            codigo_postal: d.codigo_postal,
            localidad: d.localidad,
            provincia: d.provincia,
            pais: d.pais,
        }
    }
}

/// Orden de envío en el listado de la bandeja de Logística.
#[derive(Debug, Serialize, ToSchema)]
pub struct OrdenListado {
    /// Identificador, como texto.
    pub id: String,
    /// `ENV-2026-000123` (entrega) o `DEV-2026-000123` (devolución).
    pub codigo: String,
    pub tipo: TipoOrdenApi,
    /// En una devolución, la orden de entrega de la que sale, como texto.
    pub orden_origen_id: Option<String>,
    /// Motivo que dio el comprador al pedir la devolución.
    pub motivo: Option<String>,
    /// Pago del envío de vuelta (RF-57): `no_aplica`, `pendiente` o `simulado` (marcado como
    /// pagado sin cobro real, **[PROVISIONAL] PI-112**, RN-03).
    pub pago_vuelta: String,
    /// Pedido comercial que la origina, como texto (RN-22).
    pub pedido_id: String,
    /// `PED-2026-000123`.
    pub pedido_codigo: String,
    pub origen: OrigenApi,
    pub recorrido: RecorridoApi,
    /// Estados del recorrido, del primero al último (sin incidencia ni cancelación).
    pub pasos: Vec<EstadoOrdenApi>,
    /// Almacén propio de salida, como texto; vacío si la mercancía está en el vendedor.
    pub almacen_id: Option<String>,
    pub unidades: u32,
    pub destino: DestinoApi,
    /// Fecha comprometida de entrega (AAAA-MM-DD).
    #[schema(value_type = String, example = "2026-12-18")]
    pub plazo_entrega: String,
    pub estado: EstadoOrdenApi,
    /// Alta de la orden (ISO 8601, UTC).
    pub creada_en: String,
    /// Último cambio (ISO 8601, UTC); igual que `creada_en` si no ha cambiado.
    pub actualizada_en: String,
}

impl From<Orden> for OrdenListado {
    fn from(o: Orden) -> Self {
        Self {
            id: o.id.to_string(),
            codigo: o.codigo,
            tipo: o.tipo.into(),
            orden_origen_id: o.orden_origen_id.map(|i| i.to_string()),
            motivo: o.motivo,
            pago_vuelta: o.pago_vuelta,
            pedido_id: o.pedido_id.to_string(),
            pedido_codigo: o.pedido_codigo,
            origen: o.origen.into(),
            recorrido: o.recorrido.into(),
            pasos: pasos(o.recorrido),
            almacen_id: o.almacen_id.map(|a| a.to_string()),
            unidades: o.unidades,
            destino: o.destino.into(),
            plazo_entrega: o.plazo_entrega.to_string(),
            estado: o.estado.into(),
            creada_en: instante(o.creada_en),
            actualizada_en: instante(o.actualizada_en),
        }
    }
}

/// Página del listado de órdenes.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaOrdenes {
    pub datos: Vec<OrdenListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Órdenes que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Paso del historial de una orden (RF-25).
#[derive(Debug, Serialize, ToSchema)]
pub struct EventoOrdenApi {
    pub estado: EstadoOrdenApi,
    /// ISO 8601, UTC.
    pub momento: String,
    pub nota: Option<String>,
    /// Trabajador que hizo el cambio; vacío si lo provocó el cliente o el sistema.
    pub usuario_nombre: Option<String>,
}

impl From<EventoOrden> for EventoOrdenApi {
    fn from(e: EventoOrden) -> Self {
        Self {
            estado: e.estado.into(),
            momento: instante(e.momento),
            nota: e.nota,
            usuario_nombre: e.usuario_nombre,
        }
    }
}

/// Sitio donde Logística recoge la mercancía que custodia el vendedor (**[PROVISIONAL]
/// PI-119, PI-120**).
#[derive(Debug, Serialize, ToSchema)]
pub struct RecogidaApi {
    /// Vendedor (por ahora, el proveedor preferente del artículo), como texto.
    pub proveedor_id: Option<String>,
    /// En `destinatario`, quién entrega la mercancía.
    pub direccion: DestinoApi,
    pub telefono: Option<String>,
    pub unidades: u32,
}

impl From<Recogida> for RecogidaApi {
    fn from(r: Recogida) -> Self {
        Self {
            proveedor_id: r.proveedor_id.map(|p| p.to_string()),
            direccion: r.direccion.into(),
            telefono: r.telefono,
            unidades: r.unidades,
        }
    }
}

/// Ficha de una orden con su historial, del más antiguo al más reciente.
#[derive(Debug, Serialize, ToSchema)]
pub struct FichaOrdenApi {
    #[serde(flatten)]
    pub orden: OrdenListado,
    /// Dónde recoger la mercancía; vacío si sale de un almacén propio.
    pub recogidas: Vec<RecogidaApi>,
    /// Estados a los que puede pasar ahora, el paso siguiente primero; vacío si está cerrada.
    pub siguientes: Vec<EstadoOrdenApi>,
    pub eventos: Vec<EventoOrdenApi>,
}

impl From<FichaOrden> for FichaOrdenApi {
    fn from(f: FichaOrden) -> Self {
        Self {
            orden: f.orden.into(),
            recogidas: f.recogidas.into_iter().map(Into::into).collect(),
            siguientes: f.siguientes.into_iter().map(Into::into).collect(),
            eventos: f.eventos.into_iter().map(Into::into).collect(),
        }
    }
}

/// Cambio de estado de una orden.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionEstadoOrden {
    /// Estado al que pasa (`en_preparacion`, `en_transito`…). Si no existe, 422.
    #[schema(example = "en_preparacion")]
    pub estado: String,
    /// Explicación, hasta 255 caracteres. Obligatoria al abrir una incidencia.
    pub nota: Option<String>,
}

/// Destino que ve cualquiera: solo el código postal y la localidad.
#[derive(Debug, Serialize, ToSchema)]
pub struct DestinoPublicoApi {
    pub codigo_postal: String,
    pub localidad: String,
}

/// Paso del historial que ve cualquiera (sin notas internas).
#[derive(Debug, Serialize, ToSchema)]
pub struct PasoPublicoApi {
    pub estado: EstadoOrdenApi,
    /// ISO 8601, UTC.
    pub momento: String,
}

/// Seguimiento público de un pedido (RF-26, PI-71).
#[derive(Debug, Serialize, ToSchema)]
pub struct SeguimientoApi {
    /// `PED-2026-000123`.
    pub numero_pedido: String,
    /// `ENV-2026-000123`.
    pub orden_codigo: String,
    pub estado: EstadoOrdenApi,
    /// Estados del recorrido de la orden, del primero al último, para dibujar el camino.
    pub pasos: Vec<EstadoOrdenApi>,
    pub destino: DestinoPublicoApi,
    /// Fecha comprometida de entrega (AAAA-MM-DD).
    #[schema(value_type = String, example = "2026-12-18")]
    pub plazo_entrega: String,
    /// Del más antiguo al más reciente.
    pub eventos: Vec<PasoPublicoApi>,
}

impl From<SeguimientoPublico> for SeguimientoApi {
    fn from(s: SeguimientoPublico) -> Self {
        Self {
            numero_pedido: s.numero_pedido,
            orden_codigo: s.orden_codigo,
            estado: s.estado.into(),
            pasos: pasos(s.recorrido),
            destino: DestinoPublicoApi {
                codigo_postal: s.codigo_postal,
                localidad: s.localidad,
            },
            plazo_entrega: s.plazo_entrega.to_string(),
            eventos: s
                .eventos
                .into_iter()
                .map(|e| PasoPublicoApi {
                    estado: e.estado.into(),
                    momento: instante(e.momento),
                })
                .collect(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Lista las órdenes de envío, de la más reciente a la más antigua (permiso
/// `envios.ordenes_ver`; HU-17) **[PROPUESTA · RL2]**.
#[utoipa::path(
    get,
    path = "/api/v1/envios/ordenes",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaOrdenes),
    responses(
        (status = 200, description = "Página de órdenes, de la más reciente a la más antigua", body = PaginaOrdenes),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño o búsqueda fuera de rango", body = crate::error::Problema)
    )
)]
pub async fn listar_ordenes(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaOrdenes>,
) -> Result<Json<PaginaOrdenes>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_ordenes(
            &actual.sesion.sujeto,
            &FiltroOrdenes {
                tipo: consulta.tipo.map(Into::into),
                estado: consulta.estado.map(Into::into),
                q: consulta.q.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaOrdenes {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Ficha de una orden de envío con su historial (permiso `envios.ordenes_ver`; RF-25).
#[utoipa::path(
    get,
    path = "/api/v1/envios/ordenes/{id}",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la orden")),
    responses(
        (status = 200, description = "Ficha de la orden", body = FichaOrdenApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La orden no existe", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn consultar_orden(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FichaOrdenApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .consultar_orden(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(ficha.into()))
}

/// Pasa una orden de envío a otro estado (permiso `envios.ordenes_gestionar`) y deja el aviso
/// para el Marketplace, que avisa al comprador (HU-20, **[PROVISIONAL] PI-122**). Devuelve la
/// ficha actualizada.
#[utoipa::path(
    post,
    path = "/api/v1/envios/ordenes/{id}/estado",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la orden")),
    request_body = PeticionEstadoOrden,
    responses(
        (status = 200, description = "Estado cambiado; ficha actualizada", body = FichaOrdenApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La orden no existe", body = crate::error::Problema),
        (status = 409, description = "La orden no puede pasar a ese estado", body = crate::error::Problema),
        (status = 422, description = "Estado inexistente o falta la nota de una incidencia", body = crate::error::Problema)
    )
)]
pub async fn cambiar_estado_orden(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionEstadoOrden>,
) -> Result<Json<FichaOrdenApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .cambiar_estado_orden(
            &actual.sesion.sujeto,
            id_de(&id)?,
            &peticion.estado,
            peticion.nota.as_deref(),
        )
        .await?;
    // Una cancelación se anuncia para que el reparto anule la parada y avise al repartidor
    // (RF-55, RF-74, ADR-0023).
    if ficha.orden.estado == envios::interfaz::Estado::Cancelada {
        envios::interfaz::anunciar_cancelacion(&estado.eventos, ficha.orden.id);
    }
    // El aviso al comprador lo da el Marketplace cuando le llega el de Logística (PI-122).
    Ok(Json(ficha.into()))
}

/// Seguimiento público de un pedido por su número, sin sesión (RF-26, PI-71) **[PROPUESTA ·
/// RL2]**. Enseña el estado, el plazo, el código postal y la localidad de destino y los pasos
/// del historial; nunca el destinatario, la calle ni las notas internas.
#[utoipa::path(
    get,
    path = "/api/v1/envios/seguimiento/{numero_pedido}",
    tag = "envios",
    params(("numero_pedido" = String, Path, description = "Número del pedido (`PED-2026-000123`)")),
    responses(
        (status = 200, description = "Estado del envío del pedido", body = SeguimientoApi),
        (status = 404, description = "No hay ningún envío con ese número de pedido", body = crate::error::Problema),
        (status = 429, description = "Demasiadas consultas desde la misma IP (**[PROVISIONAL]** por defecto, 30 por minuto); `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn seguimiento_publico(
    State(estado): State<EstadoApp>,
    Path(numero_pedido): Path<String>,
) -> Result<Json<SeguimientoApi>, ErrorApi> {
    let seguimiento = servicio(&estado)
        .seguimiento_publico(&numero_pedido)
        .await?;
    Ok(Json(seguimiento.into()))
}
