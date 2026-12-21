//! Rutas HTTP de `reparto` (propuesta, ADR-0010): zonas, planificación del día, rutas con sus
//! paradas, acciones de la ruta (iniciar, intento, cerrar), «Mis rutas», el seguimiento del
//! cliente con sesión, paradas añadidas y movidas a mano, decisiones pendientes, alertas y
//! posiciones, y el interruptor del simulador (ADR-0023).
//!
//! Las reglas (quién puede, planificador, estados, auditoría) están en el módulo [`reparto`];
//! aquí solo se valida el formato y se traduce el resultado. Los identificadores van como texto;
//! las fechas, como `AAAA-MM-DD`, y los instantes, en RFC 3339 (UTC).

use axum::extract::{DefaultBodyLimit, Path, State};
use axum::handler::Handler;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use nucleo::ErrorNucleo;
use reparto::alertas::Alerta;
use reparto::insercion::{Decision, ParadaAnadida};
use reparto::planificacion::ResumenPlanificacion;
use reparto::rutas::{Parada, Ruta, SeguimientoCliente};
use reparto::servicio::ServicioReparto;
use reparto::zonas::{DatosZona, Zona};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::terceros::ConsultaBaja;

/// Rutas del módulo, relativas a `/api/v1/reparto`.
/// Cuerpo máximo de un intento o una lectura con la foto del justificante (5 MiB en base64,
/// más los demás datos).
const LIMITE_CON_FOTO: usize = 8 * 1024 * 1024;

pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/zonas", get(listar_zonas).post(crear_zona))
        .route(
            "/zonas/{id}",
            patch(modificar_zona).delete(dar_de_baja_zona),
        )
        .route("/zonas/{id}/reactivar", post(reactivar_zona))
        .route("/planificar", post(planificar))
        .route("/rutas", get(rutas_del_dia))
        .route("/rutas/{id}", get(consultar_ruta).patch(cambiar_repartidor))
        .route("/ordenes-sin-ruta", get(ordenes_sin_ruta))
        .route("/rutas/{id}/iniciar", post(iniciar_ruta))
        .route("/rutas/{id}/cerrar", post(cerrar_ruta))
        .route(
            "/paradas/{id}/intentos",
            post(registrar_intento.layer(DefaultBodyLimit::max(LIMITE_CON_FOTO))),
        )
        .route("/mis-rutas", get(mis_rutas))
        .route("/mi-ruta", get(hoja_bultos))
        .route(
            "/lecturas",
            post(registrar_lectura.layer(DefaultBodyLimit::max(LIMITE_CON_FOTO))),
        )
        .route("/seguimiento/{numero}", get(seguimiento))
        .route("/rutas/{id}/paradas", post(anadir_parada))
        .route("/paradas/{id}", patch(mover_parada))
        .route("/paradas/{id}/justificante", get(foto_justificante))
        .route("/decisiones", get(listar_decisiones))
        .route("/decisiones/{id}/aceptar", post(aceptar_decision))
        .route("/decisiones/{id}/posponer", post(posponer_decision))
        .route("/alertas", get(listar_alertas))
        .route("/alertas/{id}/ver", post(ver_alerta))
        .route("/alertas/{id}/cerrar", post(cerrar_alerta))
        .route("/posiciones", post(registrar_posicion))
        .route(
            "/simulador",
            get(consultar_simulador).put(cambiar_simulador),
        )
        .merge(crate::reparto_servicios::rutas())
}

fn servicio(estado: &EstadoApp) -> ServicioReparto {
    ServicioReparto::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

fn fecha_de(campo: &str, texto: Option<&str>) -> Result<NaiveDate, ErrorApi> {
    match texto.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(Utc::now().date_naive()),
        Some(t) => NaiveDate::parse_from_str(t, "%Y-%m-%d").map_err(|_| {
            ErrorApi(ErrorNucleo::validacion(
                campo,
                "debe ser una fecha AAAA-MM-DD",
            ))
        }),
    }
}

// ---------------------------------------------------------------------------------------------
// Zonas
// ---------------------------------------------------------------------------------------------

/// Zona de reparto: grupo de códigos postales (PI-28).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ZonaApi {
    pub id: String,
    /// `MLG-CENTRO`.
    pub codigo: String,
    pub nombre: String,
    pub codigos_postales: Vec<String>,
    pub de_alta: bool,
}

impl From<Zona> for ZonaApi {
    fn from(z: Zona) -> Self {
        Self {
            id: z.id.to_string(),
            codigo: z.codigo,
            nombre: z.nombre,
            codigos_postales: z.codigos_postales,
            de_alta: z.de_alta,
        }
    }
}

/// Datos de una zona nueva.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NuevaZonaApi {
    /// De 2 a 20 letras sin tildes, cifras o guiones; se guarda en mayúsculas.
    pub codigo: String,
    pub nombre: String,
    /// Códigos postales de cinco cifras.
    pub codigos_postales: Vec<String>,
}

/// Cambios de una zona (el código no cambia).
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CambiosZonaApi {
    pub nombre: String,
    pub codigos_postales: Vec<String>,
}

/// Zonas de reparto, de alta primero (permiso `reparto.rutas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/zonas",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Zonas", body = Vec<ZonaApi>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn listar_zonas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<Vec<ZonaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let zonas = servicio(&estado)
        .listar_zonas(&actual.sesion.sujeto)
        .await?;
    Ok(Json(zonas.into_iter().map(Into::into).collect()))
}

/// Crea una zona (permiso `reparto.zonas_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/zonas",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = NuevaZonaApi,
    responses(
        (status = 201, description = "Zona creada", body = ZonaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya hay una zona con ese código", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos", body = crate::error::Problema)
    )
)]
pub async fn crear_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(c): Cuerpo<NuevaZonaApi>,
) -> Result<(StatusCode, Json<ZonaApi>), ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let zona = servicio(&estado)
        .crear_zona(
            &actual.sesion.sujeto,
            &DatosZona {
                codigo: &c.codigo,
                nombre: &c.nombre,
                codigos_postales: &c.codigos_postales,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(zona.into())))
}

/// Cambia el nombre y los códigos postales de una zona (permiso `reparto.zonas_gestionar`).
#[utoipa::path(
    patch,
    path = "/api/v1/reparto/zonas/{id}",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la zona")),
    request_body = CambiosZonaApi,
    responses(
        (status = 200, description = "Zona cambiada", body = ZonaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos", body = crate::error::Problema)
    )
)]
pub async fn modificar_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(c): Cuerpo<CambiosZonaApi>,
) -> Result<Json<ZonaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "zona de reparto")?;
    let zona = servicio(&estado)
        .modificar_zona(
            &actual.sesion.sujeto,
            id,
            &DatosZona {
                codigo: "",
                nombre: &c.nombre,
                codigos_postales: &c.codigos_postales,
            },
        )
        .await?;
    Ok(Json(zona.into()))
}

/// Da de baja una zona, con motivo (permiso `reparto.zonas_gestionar`; PI-98).
#[utoipa::path(
    delete,
    path = "/api/v1/reparto/zonas/{id}",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la zona"), ConsultaBaja),
    responses(
        (status = 200, description = "Zona dada de baja", body = ZonaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja", body = crate::error::Problema),
        (status = 422, description = "Falta el motivo", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(c): Consulta<ConsultaBaja>,
) -> Result<Json<ZonaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "zona de reparto")?;
    let zona = servicio(&estado)
        .cambiar_alta_zona(&actual.sesion.sujeto, id, false, c.motivo.as_deref())
        .await?;
    Ok(Json(zona.into()))
}

/// Reactiva una zona dada de baja (permiso `reparto.zonas_gestionar`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/zonas/{id}/reactivar",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la zona")),
    responses(
        (status = 200, description = "Zona reactivada", body = ZonaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de alta", body = crate::error::Problema)
    )
)]
pub async fn reactivar_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<ZonaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "zona de reparto")?;
    let zona = servicio(&estado)
        .cambiar_alta_zona(&actual.sesion.sujeto, id, true, None)
        .await?;
    Ok(Json(zona.into()))
}

// ---------------------------------------------------------------------------------------------
// Planificación y rutas
// ---------------------------------------------------------------------------------------------

/// Día que se planifica.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct PlanificarApi {
    /// `AAAA-MM-DD`; sin ella, hoy.
    pub fecha: Option<String>,
}

/// Resultado de planificar un día.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PlanificacionApi {
    #[schema(value_type = String, format = Date)]
    pub fecha: NaiveDate,
    /// Rutas creadas.
    pub rutas: Vec<String>,
    pub paradas: u32,
    /// Órdenes que no caben en ninguna furgoneta: quedan para otro día.
    pub sin_hueco: Vec<String>,
    /// Órdenes cuyo código postal no tiene coordenadas: hay que darlo de alta.
    pub sin_coordenadas: Vec<String>,
}

impl PlanificacionApi {
    fn desde(r: ResumenPlanificacion, fecha: NaiveDate) -> Self {
        let ids = |v: Vec<u64>| v.into_iter().map(|i| i.to_string()).collect();
        Self {
            fecha: r.fecha.unwrap_or(fecha),
            rutas: ids(r.rutas),
            paradas: r.paradas,
            sin_hueco: ids(r.sin_hueco),
            sin_coordenadas: ids(r.sin_coordenadas),
        }
    }
}

/// Planifica las rutas de un día (permiso `reparto.rutas_crear`).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/planificar",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PlanificarApi,
    responses(
        (status = 201, description = "Día planificado", body = PlanificacionApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ese día ya tiene rutas, o no hay almacén o furgonetas", body = crate::error::Problema),
        (status = 422, description = "Fecha no válida", body = crate::error::Problema)
    )
)]
pub async fn planificar(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(c): Cuerpo<PlanificarApi>,
) -> Result<(StatusCode, Json<PlanificacionApi>), ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let fecha = fecha_de("fecha", c.fecha.as_deref())?;
    let r = servicio(&estado)
        .planificar(&actual.sesion.sujeto, fecha)
        .await?;
    Ok((StatusCode::CREATED, Json(PlanificacionApi::desde(r, fecha))))
}

/// Parada de una ruta.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ParadaApi {
    pub id: String,
    pub orden: u16,
    /// `entrega`, `recogida` o `recogida_devolucion`.
    pub tipo: String,
    pub orden_id: Option<String>,
    pub orden_codigo: Option<String>,
    pub destinatario: Option<String>,
    pub direccion: Option<String>,
    pub codigo_postal: Option<String>,
    pub latitud: Option<f64>,
    pub longitud: Option<f64>,
    #[schema(value_type = Option<String>, format = DateTime, nullable)]
    pub hora_estimada: Option<DateTime<Utc>>,
    #[schema(value_type = Option<String>, format = DateTime, nullable)]
    pub hora_real: Option<DateTime<Utc>>,
    /// `pendiente`, `completada`, `fallida` o `anulada`.
    pub estado: String,
    /// Tiene foto del justificante de una entrega fallida; se abre con
    /// `GET /reparto/paradas/{id}/justificante` (solo `reparto.pruebas_entrega_ver`).
    pub justificante: bool,
}

impl From<Parada> for ParadaApi {
    fn from(p: Parada) -> Self {
        Self {
            id: p.id.to_string(),
            orden: p.orden,
            tipo: p.tipo,
            orden_id: p.orden_id.map(|i| i.to_string()),
            orden_codigo: p.orden_codigo,
            destinatario: p.destinatario,
            direccion: p.direccion,
            codigo_postal: p.codigo_postal,
            latitud: p.latitud,
            longitud: p.longitud,
            hora_estimada: p.hora_estimada,
            hora_real: p.hora_real,
            estado: p.estado,
            justificante: p.con_justificante,
        }
    }
}

/// Ruta de un día con sus paradas.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RutaApi {
    pub id: String,
    #[schema(value_type = String, format = Date)]
    pub fecha: NaiveDate,
    pub vehiculo_id: String,
    pub repartidor_id: String,
    pub zona_id: Option<String>,
    /// Número del servicio por base y tipo de vehículo (`MLG-F-000001`).
    #[schema(example = "MLG-F-000001")]
    pub codigo_servicio: Option<String>,
    /// `planificada`, `en_curso`, `finalizada` o `cancelada`.
    pub estado: String,
    pub distancia_estimada_m: Option<u32>,
    pub duracion_estimada_s: Option<u32>,
    #[schema(value_type = Option<String>, format = DateTime, nullable)]
    pub inicio_real: Option<DateTime<Utc>>,
    #[schema(value_type = Option<String>, format = DateTime, nullable)]
    pub fin_real: Option<DateTime<Utc>>,
    /// Sube con cada cambio (RF-132).
    pub version: u32,
    pub paradas: Vec<ParadaApi>,
}

impl From<Ruta> for RutaApi {
    fn from(r: Ruta) -> Self {
        Self {
            id: r.id.to_string(),
            fecha: r.fecha,
            vehiculo_id: r.vehiculo_id.to_string(),
            repartidor_id: r.repartidor_id.to_string(),
            zona_id: r.zona_id.map(|i| i.to_string()),
            codigo_servicio: r.codigo_servicio,
            estado: r.estado,
            distancia_estimada_m: r.distancia_estimada_m,
            duracion_estimada_s: r.duracion_estimada_s,
            inicio_real: r.inicio_real,
            fin_real: r.fin_real,
            version: r.version,
            paradas: r.paradas.into_iter().map(Into::into).collect(),
        }
    }
}

/// Filtro de las rutas del día.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaRutas {
    /// `AAAA-MM-DD`; sin ella, hoy.
    pub fecha: Option<String>,
}

/// Rutas de un día con sus paradas (permiso `reparto.rutas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/rutas",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaRutas),
    responses(
        (status = 200, description = "Rutas del día", body = Vec<RutaApi>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Fecha no válida", body = crate::error::Problema)
    )
)]
pub async fn rutas_del_dia(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaRutas>,
) -> Result<Json<Vec<RutaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let fecha = fecha_de("fecha", c.fecha.as_deref())?;
    let rutas = servicio(&estado)
        .rutas_del_dia(&actual.sesion.sujeto, fecha)
        .await?;
    Ok(Json(rutas.into_iter().map(Into::into).collect()))
}

/// Una ruta con sus paradas (permiso `reparto.rutas_ver`; el repartidor, las suyas con
/// `reparto.mis_rutas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/rutas/{id}",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta")),
    responses(
        (status = 200, description = "Ruta", body = RutaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es suya", body = crate::error::Problema)
    )
)]
pub async fn consultar_ruta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<RutaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "ruta")?;
    let ruta = servicio(&estado).ruta(&actual.sesion.sujeto, id).await?;
    Ok(Json(ruta.into()))
}

/// Repartidor nuevo de una ruta planificada.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CambioRepartidorApi {
    /// Ficha de empleado del repartidor (RR. HH.).
    pub repartidor_id: String,
}

/// Cambia el repartidor de una ruta que aún no ha empezado; la ruta pasa a su furgoneta de Flota
/// (permiso `reparto.rutas_modificar`, RF-37, RF-38).
#[utoipa::path(
    patch,
    path = "/api/v1/reparto/rutas/{id}",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta")),
    request_body = CambioRepartidorApi,
    responses(
        (status = 200, description = "Ruta al día", body = RutaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe la ruta", body = crate::error::Problema),
        (status = 409, description = "La ruta ya empezó, o el repartidor está ausente u ocupado ese día", body = crate::error::Problema),
        (status = 422, description = "No es un repartidor", body = crate::error::Problema)
    )
)]
pub async fn cambiar_repartidor(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(c): Cuerpo<CambioRepartidorApi>,
) -> Result<Json<RutaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "ruta")?;
    let repartidor = id_campo("repartidor_id", &c.repartidor_id)?;
    let ruta = servicio(&estado)
        .cambiar_repartidor(&actual.sesion.sujeto, id, repartidor)
        .await?;
    Ok(Json(ruta.into()))
}

/// Orden lista en el centro y sin ruta.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OrdenSinRutaApi {
    pub orden_id: String,
    pub codigo: String,
    pub destinatario: String,
    pub codigo_postal: String,
    pub localidad: String,
    /// Paquetes listos en el centro.
    pub paquetes: u32,
}

/// Órdenes con paquetes listos en el centro y sin parada pendiente: las que se pueden añadir a
/// mano a una ruta (permiso `reparto.rutas_ver`, RF-132).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/ordenes-sin-ruta",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Órdenes sin ruta", body = Vec<OrdenSinRutaApi>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn ordenes_sin_ruta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<Vec<OrdenSinRutaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ordenes = servicio(&estado)
        .ordenes_sin_ruta(&actual.sesion.sujeto)
        .await?;
    Ok(Json(
        ordenes
            .into_iter()
            .map(|o| OrdenSinRutaApi {
                orden_id: o.orden_id.to_string(),
                codigo: o.codigo,
                destinatario: o.destinatario,
                codigo_postal: o.codigo_postal,
                localidad: o.localidad,
                paquetes: o.paquetes,
            })
            .collect(),
    ))
}

/// Inicia una ruta planificada (permiso `reparto.rutas_modificar`, o su repartidor con
/// `reparto.mis_entregas_registrar`).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/rutas/{id}/iniciar",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta")),
    responses(
        (status = 200, description = "Ruta en curso", body = RutaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No está planificada", body = crate::error::Problema)
    )
)]
pub async fn iniciar_ruta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<RutaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "ruta")?;
    let ruta = servicio(&estado)
        .iniciar_ruta(&actual.sesion.sujeto, id)
        .await?;
    Ok(Json(ruta.into()))
}

/// Cierra una ruta en curso: lo no entregado vuelve al centro (permiso
/// `reparto.rutas_modificar`, o su repartidor con `reparto.mis_entregas_registrar`).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/rutas/{id}/cerrar",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta")),
    responses(
        (status = 200, description = "Ruta finalizada", body = RutaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No está en curso", body = crate::error::Problema)
    )
)]
pub async fn cerrar_ruta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<RutaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "ruta")?;
    let ruta = servicio(&estado)
        .cerrar_ruta(&actual.sesion.sujeto, id)
        .await?;
    Ok(Json(ruta.into()))
}

/// Intento de entrega o recogida.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct IntentoApi {
    /// `entregado`, `ausente`, `rechazado`, `sin_firma`, `direccion_erronea` u `otro`.
    pub resultado: String,
    /// Hasta 255 caracteres; obligatorias con `sin_firma` (PI-53).
    pub observaciones: Option<String>,
    /// Obligatoria en una entrega hecha (`entregado` en una parada de entrega, RN-02).
    pub prueba: Option<PruebaEntregaApi>,
    /// Solo en una entrega fallida: foto del justificante como data URL (JPEG, PNG o WebP,
    /// hasta 5 MB). Se guarda en la gestión documental y se avisa a Flota.
    pub justificante: Option<String>,
}

/// Prueba de entrega: quién recibe, su documento y su firma (RN-02, PI-48, PI-51, PI-52).
/// **[PROVISIONAL · PI-112]** Pendiente de validación legal: el servidor guarda el documento solo
/// enmascarado y la firma como documento; nunca devuelve el número completo.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PruebaEntregaApi {
    /// Nombre de quien recibe (de 2 a 150 caracteres).
    pub nombre: String,
    pub es_destinatario: bool,
    /// Obligatoria si recibe otra persona: cómo consta la autorización (PI-51).
    pub autorizacion: Option<String>,
    /// `dni`, `nie` o `pasaporte`.
    pub documento_tipo: String,
    pub documento_numero: String,
    /// Firma en PNG: `data:image/png;base64,...` (hasta unos 512 KiB).
    pub firma: String,
}

impl PruebaEntregaApi {
    fn datos(&self) -> reparto::rutas::DatosPrueba<'_> {
        reparto::rutas::DatosPrueba {
            receptor_nombre: &self.nombre,
            es_destinatario: self.es_destinatario,
            autorizacion: self.autorizacion.as_deref(),
            documento_tipo: &self.documento_tipo,
            documento_numero: &self.documento_numero,
            firma: &self.firma,
        }
    }
}

/// Registra el intento en una parada (permiso `reparto.rutas_modificar`, o el repartidor de la
/// ruta con `reparto.mis_entregas_registrar`). Devuelve la ruta al día.
#[utoipa::path(
    post,
    path = "/api/v1/reparto/paradas/{id}/intentos",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la parada")),
    request_body = IntentoApi,
    responses(
        (status = 200, description = "Intento registrado", body = RutaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "La ruta no está en curso o la parada no está pendiente", body = crate::error::Problema),
        (status = 422, description = "Resultado no válido o falta la prueba de la entrega", body = crate::error::Problema)
    )
)]
pub async fn registrar_intento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(c): Cuerpo<IntentoApi>,
) -> Result<Json<RutaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "parada")?;
    let (ruta, aviso) = servicio(&estado)
        .registrar_intento(
            &actual.sesion.sujeto,
            id,
            &c.resultado,
            c.observaciones.as_deref(),
            c.prueba.as_ref().map(PruebaEntregaApi::datos).as_ref(),
            c.justificante.as_deref(),
            &crate::docs::almacen(),
        )
        .await?;
    avisar_a_flota(&estado, &actual.sesion.sujeto, aviso).await;
    Ok(Json(ruta.into()))
}

/// Tras una entrega fallida: anuncia el aviso de la campana y envía el correo a Flota por el SMTP
/// propio, desde el buzón de quien la registra (hoja del cliente, 21 dic 2026, bloque 6). Un
/// fallo del correo no deshace el intento, que ya está guardado: queda en el registro del
/// servidor, y si el SMTP no responde el correo espera en la cola (RNF-08).
async fn avisar_a_flota(
    estado: &EstadoApp,
    actor: &ident::permisos::Sujeto,
    aviso: Option<reparto::rutas::AvisoFlota>,
) {
    let Some(aviso) = aviso else {
        return;
    };
    if estado.modulo_activo(::notif::CODIGO) {
        ::notif::interfaz::anunciar(&estado.eventos, &aviso.usuarios);
    }
    if estado.modulo_activo(::correo::CODIGO)
        && let Err(e) = crate::correo::servicio(estado)
            .enviar_aviso_por_smtp(
                actor,
                &aviso.usuarios,
                &aviso.asunto,
                &aviso.texto,
                &aviso.message_id,
            )
            .await
    {
        tracing::warn!(error = %e, "no se ha podido enviar el correo de la entrega fallida a Flota");
    }
}

/// Foto del justificante de una entrega fallida de la parada (hoja del cliente, 21 dic 2026,
/// bloque 6). Solo quien tiene `reparto.pruebas_entrega_ver` sobre Logística: a los demás,
/// también al repartidor que la hizo, 403 y queda en la auditoría. Cada apertura se apunta.
/// **[PROVISIONAL · PI-112]**
#[utoipa::path(
    get,
    path = "/api/v1/reparto/paradas/{id}/justificante",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la parada")),
    responses(
        (status = 200, description = "La foto (JPEG, PNG o WebP)", content_type = "image/*", body = Vec<u8>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe la parada o no tiene foto", body = crate::error::Problema)
    )
)]
pub async fn foto_justificante(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "parada")?;
    let foto = servicio(&estado)
        .justificante_de_parada(&actual.sesion.sujeto, &crate::docs::almacen(), id)
        .await?;
    let tipo = HeaderValue::from_str(&foto.tipo_mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut r = (StatusCode::OK, foto.contenido).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, tipo);
    h.insert(
        header::CONTENT_DISPOSITION,
        crate::docs::disposicion(&foto.nombre),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(r)
}

/// Rutas del repartidor de la cuenta desde hace una semana (permiso `reparto.mis_rutas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/mis-rutas",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Sus rutas", body = Vec<RutaApi>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La cuenta no está enlazada a ninguna ficha", body = crate::error::Problema)
    )
)]
pub async fn mis_rutas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<Vec<RutaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let rutas = servicio(&estado).mis_rutas(&actual.sesion.sujeto).await?;
    Ok(Json(rutas.into_iter().map(Into::into).collect()))
}

// ---------------------------------------------------------------------------------------------
// Escaneo de bultos del repartidor
// ---------------------------------------------------------------------------------------------

/// Bulto de la hoja de ruta.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct BultoRutaApi {
    pub codigo_qr: String,
    /// Código de la orden de envío.
    pub envio: String,
    /// `preparado`, `en_reparto`, `recibido`, `problema`, `registrado`, `devuelto_almacen` o
    /// `cancelado` (`envios_estado`).
    pub estado: String,
    /// `entregar` o `recoger`.
    pub accion: String,
    pub intentos: u8,
}

/// Parada de la hoja de ruta por bultos.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ParadaBultosApi {
    pub orden: u16,
    /// `entrega`, `recogida` o `recogida_devolucion`.
    pub tipo: String,
    pub destinatario: String,
    pub direccion: String,
    pub bultos: Vec<BultoRutaApi>,
}

/// Hoja de ruta del día por bultos (RF-49).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MiRutaApi {
    pub id: String,
    #[schema(value_type = String, format = Date)]
    pub fecha: NaiveDate,
    /// Matrícula de la furgoneta, o `—`.
    pub vehiculo: String,
    /// `planificada`, `en_curso`, `finalizada`.
    pub estado: String,
    /// Número del servicio por base y tipo de vehículo (p. ej. `MLG-F-000001`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codigo_servicio: Option<String>,
    pub paradas: Vec<ParadaBultosApi>,
}

impl From<reparto::bultos::HojaBultos> for MiRutaApi {
    fn from(h: reparto::bultos::HojaBultos) -> Self {
        Self {
            id: h.id.to_string(),
            fecha: h.fecha,
            vehiculo: h.vehiculo,
            estado: h.estado,
            codigo_servicio: h.codigo_servicio,
            paradas: h
                .paradas
                .into_iter()
                .map(|p| ParadaBultosApi {
                    orden: p.orden,
                    tipo: p.tipo,
                    destinatario: p.destinatario,
                    direccion: p.direccion,
                    bultos: p
                        .bultos
                        .into_iter()
                        .map(|b| BultoRutaApi {
                            codigo_qr: b.codigo_qr,
                            envio: b.envio,
                            estado: b.estado.into(),
                            accion: b.accion,
                            intentos: b.intentos,
                        })
                        .collect(),
                })
                .collect(),
        }
    }
}

/// Hoja de ruta por bultos del repartidor de la cuenta: la ruta en curso, la de hoy o la próxima
/// (permiso `reparto.mis_rutas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/mi-ruta",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Hoja de ruta", body = MiRutaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "Hoy no tiene ruta o la cuenta no está enlazada a una ficha", body = crate::error::Problema)
    )
)]
pub async fn hoja_bultos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<MiRutaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let hoja = servicio(&estado).hoja_bultos(&actual.sesion.sujeto).await?;
    Ok(Json(hoja.into()))
}

/// Lectura del QR de un bulto.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct LecturaApi {
    pub codigo_qr: String,
    /// `cargar`, `entregar`, `no_entregado`, `recoger` o `devolver_almacen`.
    pub accion: String,
    /// Con `no_entregado`: `ausente`, `rechazado`, `sin_firma`, `direccion_erronea` u `otro`.
    pub resultado: Option<String>,
    /// Con `entregar`: quién recibe, su documento y su firma (RN-02).
    pub receptor: Option<PruebaEntregaApi>,
    /// Hasta 255 caracteres; obligatorias con `sin_firma` (PI-53).
    pub observaciones: Option<String>,
    /// Con `no_entregado`: foto del justificante como data URL (JPEG, PNG o WebP, hasta 5 MB).
    pub justificante: Option<String>,
}

/// Resultado de la lectura.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct RespuestaLecturaApi {
    pub codigo_qr: String,
    pub envio: String,
    pub estado: String,
    #[schema(value_type = String, format = DateTime)]
    pub momento: DateTime<Utc>,
    /// Número de intento, si la lectura lo es (máximo 2, PI-50).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub intento: Option<u8>,
    /// Aviso para el repartidor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aviso: Option<String>,
    /// Documento del receptor, enmascarado (`DNI ****678Z`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documento: Option<String>,
}

/// Registra la lectura del QR de un bulto de la ruta de hoy (permiso
/// `reparto.mis_entregas_registrar`): cargar, entregar con la prueba, intento fallido, recoger o
/// vuelta al almacén (RF-21, RF-25, RN-02).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/lecturas",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = LecturaApi,
    responses(
        (status = 200, description = "Lectura registrada", body = RespuestaLecturaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El bulto no existe o no va en su ruta de hoy", body = crate::error::Problema),
        (status = 409, description = "La acción no toca en el estado del bulto o la ruta no está en curso", body = crate::error::Problema),
        (status = 422, description = "Faltan datos o no son válidos", body = crate::error::Problema)
    )
)]
pub async fn registrar_lectura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(c): Cuerpo<LecturaApi>,
) -> Result<Json<RespuestaLecturaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let l = servicio(&estado)
        .registrar_lectura(
            &actual.sesion.sujeto,
            &reparto::bultos::DatosLectura {
                codigo_qr: &c.codigo_qr,
                accion: &c.accion,
                resultado: c.resultado.as_deref(),
                receptor: c.receptor.as_ref().map(PruebaEntregaApi::datos),
                observaciones: c.observaciones.as_deref(),
                justificante: c.justificante.as_deref(),
            },
            &crate::docs::almacen(),
        )
        .await?;
    avisar_a_flota(&estado, &actual.sesion.sujeto, l.aviso_flota.clone()).await;
    Ok(Json(RespuestaLecturaApi {
        codigo_qr: l.codigo_qr,
        envio: l.envio,
        estado: l.estado.into(),
        momento: l.momento,
        intento: l.intento,
        aviso: l.aviso,
        documento: l.documento,
    }))
}

/// Seguimiento del envío para su comprador con sesión: sin posición (D-05).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SeguimientoClienteApi {
    pub orden_codigo: String,
    /// Estado de la orden de envío.
    pub estado: String,
    /// Paradas que el repartidor hará antes de la suya, si va en una ruta.
    pub paradas_antes: Option<u32>,
    #[schema(value_type = Option<String>, format = DateTime, nullable)]
    pub hora_estimada: Option<DateTime<Utc>>,
    #[schema(value_type = String, format = Date)]
    pub plazo_entrega: NaiveDate,
}

impl From<SeguimientoCliente> for SeguimientoClienteApi {
    fn from(s: SeguimientoCliente) -> Self {
        Self {
            orden_codigo: s.orden_codigo,
            estado: s.estado.como_texto().to_string(),
            paradas_antes: s.paradas_antes,
            hora_estimada: s.hora_estimada,
            plazo_entrega: s.plazo_entrega,
        }
    }
}

/// Seguimiento del envío de un pedido suyo (permiso `reparto.mi_seguimiento_ver`, RN-26).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/seguimiento/{numero}",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("numero" = String, Path, description = "Número del pedido")),
    responses(
        (status = 200, description = "Seguimiento", body = SeguimientoClienteApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es suyo", body = crate::error::Problema)
    )
)]
pub async fn seguimiento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(numero): Path<String>,
) -> Result<Json<SeguimientoClienteApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let s = servicio(&estado)
        .seguimiento_cliente(&actual.sesion.sujeto, &numero)
        .await?;
    Ok(Json(s.into()))
}

// ---------------------------------------------------------------------------------------------
// Paradas a mano y decisiones (RF-132, RN-25, PI-108)
// ---------------------------------------------------------------------------------------------

fn id_campo(campo: &str, texto: &str) -> Result<u64, ErrorApi> {
    texto.trim().parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            campo,
            "debe ser un identificador numérico",
        ))
    })
}

/// Orden que se añade a una ruta.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct NuevaParadaApi {
    pub orden_id: String,
}

/// Ruta tras añadir una parada; `fuera_de_ruta` si se avisa pero se permite (RN-25).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ParadaAnadidaApi {
    pub ruta: RutaApi,
    pub fuera_de_ruta: bool,
}

impl From<ParadaAnadida> for ParadaAnadidaApi {
    fn from(p: ParadaAnadida) -> Self {
        Self {
            ruta: p.ruta.into(),
            fuera_de_ruta: p.fuera_de_ruta,
        }
    }
}

/// Añade a mano la parada de una orden lista (o por recoger) a una ruta planificada o en curso,
/// en el hueco que menos la alarga (permiso `reparto.rutas_modificar`, RF-132). Si queda fuera
/// de ruta se avisa sin impedirlo (RN-25).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/rutas/{id}/paradas",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta")),
    request_body = NuevaParadaApi,
    responses(
        (status = 201, description = "Parada añadida", body = ParadaAnadidaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe la ruta o la orden", body = crate::error::Problema),
        (status = 409, description = "La ruta está cerrada o la orden no está lista", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos", body = crate::error::Problema)
    )
)]
pub async fn anadir_parada(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(c): Cuerpo<NuevaParadaApi>,
) -> Result<(StatusCode, Json<ParadaAnadidaApi>), ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ruta = id_de(&id, "ruta")?;
    let orden = id_campo("orden_id", &c.orden_id)?;
    let r = servicio(&estado)
        .anadir_parada(&actual.sesion.sujeto, ruta, orden)
        .await?;
    Ok((StatusCode::CREATED, Json(r.into())))
}

/// Nueva posición de una parada pendiente en su ruta.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct MoverParadaApi {
    /// Número de orden de otra parada pendiente de la misma ruta.
    pub orden: u16,
}

/// Mueve una parada pendiente a otra posición de su ruta y avisa al repartidor (permiso
/// `reparto.rutas_modificar`, RF-132, PI-107).
#[utoipa::path(
    patch,
    path = "/api/v1/reparto/paradas/{id}",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la parada")),
    request_body = MoverParadaApi,
    responses(
        (status = 200, description = "Ruta al día", body = RutaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "La parada no está pendiente o la ruta está cerrada", body = crate::error::Problema),
        (status = 422, description = "Posición no válida", body = crate::error::Problema)
    )
)]
pub async fn mover_parada(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(c): Cuerpo<MoverParadaApi>,
) -> Result<Json<RutaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "parada")?;
    let ruta = servicio(&estado)
        .mover_parada(&actual.sesion.sujeto, id, c.orden)
        .await?;
    Ok(Json(ruta.into()))
}

/// Envío que no cabe en ninguna ruta en marcha sin quedar fuera de ruta (RN-25, PI-108).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DecisionApi {
    pub id: String,
    pub orden_id: String,
    pub orden_codigo: Option<String>,
    /// La ruta que menos se alarga.
    pub ruta_propuesta_id: Option<String>,
    pub coste_m: Option<u32>,
    pub coste_pct: Option<f64>,
    pub motivo: String,
    /// `pendiente`, `aceptada` o `pospuesta`.
    pub estado: String,
    #[schema(value_type = String, format = DateTime)]
    pub creada_en: DateTime<Utc>,
}

impl From<Decision> for DecisionApi {
    fn from(d: Decision) -> Self {
        Self {
            id: d.id.to_string(),
            orden_id: d.orden_id.to_string(),
            orden_codigo: d.orden_codigo,
            ruta_propuesta_id: d.ruta_propuesta_id.map(|i| i.to_string()),
            coste_m: d.coste_m,
            coste_pct: d.coste_pct,
            motivo: d.motivo,
            estado: d.estado,
            creada_en: d.creada_en,
        }
    }
}

/// Filtro de las decisiones.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaDecisiones {
    /// `true` para ver también las resueltas (las 200 más recientes).
    pub todas: Option<bool>,
}

/// Decisiones pendientes (o todas) (permiso `reparto.rutas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/decisiones",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaDecisiones),
    responses(
        (status = 200, description = "Decisiones", body = Vec<DecisionApi>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn listar_decisiones(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaDecisiones>,
) -> Result<Json<Vec<DecisionApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let lista = servicio(&estado)
        .listar_decisiones(&actual.sesion.sujeto, !c.todas.unwrap_or(false))
        .await?;
    Ok(Json(lista.into_iter().map(Into::into).collect()))
}

/// Ruta en la que se acepta un envío pendiente.
#[derive(Debug, Clone, Default, Deserialize, ToSchema)]
pub struct AceptarDecisionApi {
    /// Sin ella, la ruta propuesta.
    pub ruta_id: Option<String>,
}

/// Acepta un envío pendiente en una ruta, aunque quede fuera de ruta (permiso
/// `reparto.rutas_modificar`, RN-25).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/decisiones/{id}/aceptar",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la decisión")),
    request_body = AceptarDecisionApi,
    responses(
        (status = 200, description = "Envío metido en la ruta", body = ParadaAnadidaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya está resuelta, la ruta está cerrada o la orden ya no está lista", body = crate::error::Problema),
        (status = 422, description = "Falta la ruta", body = crate::error::Problema)
    )
)]
pub async fn aceptar_decision(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(c): Cuerpo<AceptarDecisionApi>,
) -> Result<Json<ParadaAnadidaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "decisión")?;
    let ruta = c
        .ruta_id
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| id_campo("ruta_id", t))
        .transpose()?;
    let r = servicio(&estado)
        .aceptar_decision(&actual.sesion.sujeto, id, ruta)
        .await?;
    Ok(Json(r.into()))
}

/// Pasa un envío pendiente al día siguiente (permiso `reparto.rutas_modificar`).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/decisiones/{id}/posponer",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la decisión")),
    responses(
        (status = 200, description = "Pospuesta", body = DecisionApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya está resuelta", body = crate::error::Problema)
    )
)]
pub async fn posponer_decision(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<DecisionApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "decisión")?;
    let d = servicio(&estado)
        .posponer_decision(&actual.sesion.sujeto, id)
        .await?;
    Ok(Json(d.into()))
}

// ---------------------------------------------------------------------------------------------
// Alertas y posiciones (RF-41, RN-14, PI-35, PI-36, PI-38)
// ---------------------------------------------------------------------------------------------

/// Alerta de una ruta.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct AlertaApi {
    pub id: String,
    pub ruta_id: String,
    /// `desviacion` o `fuera_de_ruta`.
    pub tipo: String,
    #[schema(value_type = String, format = DateTime)]
    pub momento: DateTime<Utc>,
    /// Km de desvío (el máximo del episodio).
    pub valor: Option<f64>,
    /// `abierta`, `vista` o `cerrada`.
    pub estado: String,
    pub atendida_por: Option<String>,
    #[schema(value_type = Option<String>, format = DateTime, nullable)]
    pub atendida_en: Option<DateTime<Utc>>,
}

impl From<Alerta> for AlertaApi {
    fn from(a: Alerta) -> Self {
        Self {
            id: a.id.to_string(),
            ruta_id: a.ruta_id.to_string(),
            tipo: a.tipo,
            momento: a.momento,
            valor: a.valor,
            estado: a.estado,
            atendida_por: a.atendida_por.map(|i| i.to_string()),
            atendida_en: a.atendida_en,
        }
    }
}

/// Filtro de las alertas.
#[derive(Debug, Clone, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaAlertas {
    /// `abierta`, `vista` o `cerrada`; sin él, todas (las 200 más recientes).
    pub estado: Option<String>,
}

/// Alertas de las rutas, las abiertas primero (permiso `reparto.alertas_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/alertas",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaAlertas),
    responses(
        (status = 200, description = "Alertas", body = Vec<AlertaApi>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Estado no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_alertas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaAlertas>,
) -> Result<Json<Vec<AlertaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let lista = servicio(&estado)
        .listar_alertas(&actual.sesion.sujeto, c.estado.as_deref())
        .await?;
    Ok(Json(lista.into_iter().map(Into::into).collect()))
}

/// Marca una alerta como vista (permiso `reparto.alertas_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/alertas/{id}/ver",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la alerta")),
    responses(
        (status = 200, description = "Alerta vista", body = AlertaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya está cerrada", body = crate::error::Problema)
    )
)]
pub async fn ver_alerta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<AlertaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "alerta")?;
    let a = servicio(&estado)
        .atender_alerta(&actual.sesion.sujeto, id, false)
        .await?;
    Ok(Json(a.into()))
}

/// Cierra una alerta: el siguiente desvío abrirá otra (permiso `reparto.alertas_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/alertas/{id}/cerrar",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la alerta")),
    responses(
        (status = 200, description = "Alerta cerrada", body = AlertaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya está cerrada", body = crate::error::Problema)
    )
)]
pub async fn cerrar_alerta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<AlertaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "alerta")?;
    let a = servicio(&estado)
        .atender_alerta(&actual.sesion.sujeto, id, true)
        .await?;
    Ok(Json(a.into()))
}

/// Posición del móvil del repartidor en su ruta en curso [PROVISIONAL · PI-112].
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct PosicionApi {
    pub ruta_id: String,
    pub latitud: f64,
    pub longitud: f64,
    pub velocidad_kmh: Option<f64>,
}

/// Resultado de registrar una posición.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PosicionRegistradaApi {
    /// Alerta de desvío abierta por esta posición, si la hay.
    pub alerta_id: Option<String>,
}

/// Posición del móvil del repartidor de una ruta en curso (permiso
/// `reparto.mis_entregas_registrar`, solo su ruta). Preparado para el GPS del móvil (PI-33); hoy
/// lo usa el simulador por la interfaz [PROVISIONAL · PI-112].
#[utoipa::path(
    post,
    path = "/api/v1/reparto/posiciones",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PosicionApi,
    responses(
        (status = 201, description = "Posición registrada", body = PosicionRegistradaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso o no es su ruta", body = crate::error::Problema),
        (status = 404, description = "No existe la ruta", body = crate::error::Problema),
        (status = 409, description = "La ruta no está en curso", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos", body = crate::error::Problema)
    )
)]
pub async fn registrar_posicion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(c): Cuerpo<PosicionApi>,
) -> Result<(StatusCode, Json<PosicionRegistradaApi>), ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ruta = id_campo("ruta_id", &c.ruta_id)?;
    let alerta = servicio(&estado)
        .registrar_posicion(
            &actual.sesion.sujeto,
            ruta,
            c.latitud,
            c.longitud,
            c.velocidad_kmh,
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(PosicionRegistradaApi {
            alerta_id: alerta.map(|i| i.to_string()),
        }),
    ))
}

// ---------------------------------------------------------------------------------------------
// Simulador (ADR-0023, PR 6 del plan)
// ---------------------------------------------------------------------------------------------

/// Estado del simulador del reparto.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct SimuladorApi {
    /// Este servidor trae el simulador (`AMASON_SIMULADOR=si`). Si no, encenderlo no mueve nada.
    pub disponible: bool,
    /// Encendido (`simulador.activo`). Arranca apagado.
    pub activo: bool,
    /// Multiplicador del reloj: 1, 10, 60… (de 1 a 1000).
    pub velocidad: u32,
    /// Solo toca las órdenes creadas desde este instante (RFC 3339, UTC); nulo si nunca se ha
    /// encendido.
    #[schema(value_type = Option<String>, format = DateTime, nullable)]
    pub desde: Option<DateTime<Utc>>,
    /// Minutos que tarda en prepararse una orden (a x1).
    pub minutos_preparacion: f64,
    /// Probabilidad de que el destinatario esté ausente (0 a 1).
    pub prob_ausente: f64,
}

impl From<simulador::EstadoSimulador> for SimuladorApi {
    fn from(e: simulador::EstadoSimulador) -> Self {
        Self {
            disponible: e.disponible,
            activo: e.activo,
            velocidad: e.velocidad,
            desde: e.desde,
            minutos_preparacion: e.minutos_preparacion,
            prob_ausente: e.prob_ausente,
        }
    }
}

/// Cambios del simulador; lo que no se manda no cambia.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub struct CambioSimuladorApi {
    /// Encender (`true`) o apagar (`false`). La primera vez que se enciende se fija `desde`.
    pub activo: Option<bool>,
    /// Multiplicador, de 1 a 1000.
    pub velocidad: Option<u32>,
}

/// Estado del simulador del reparto (permiso `reparto.rutas_ver`; ADR-0023).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/simulador",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Estado del simulador", body = SimuladorApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn consultar_simulador(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<SimuladorApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let e = simulador::control::consultar(&estado.pool, &actual.sesion.sujeto).await?;
    Ok(Json(e.into()))
}

/// Enciende o apaga el simulador y cambia su velocidad (permiso `ident.parametros_gestionar`;
/// ADR-0023, D-08, D-10). Al encenderlo por primera vez fija `desde`: solo toca las órdenes
/// creadas a partir de entonces. Cada cambio queda en la auditoría.
#[utoipa::path(
    put,
    path = "/api/v1/reparto/simulador",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = CambioSimuladorApi,
    responses(
        (status = 200, description = "Estado del simulador tras el cambio", body = SimuladorApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Velocidad fuera de 1 a 1000", body = crate::error::Problema)
    )
)]
pub async fn cambiar_simulador(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(c): Cuerpo<CambioSimuladorApi>,
) -> Result<Json<SimuladorApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let e = simulador::control::cambiar(
        &estado.pool,
        &actual.sesion.sujeto,
        simulador::control::CambioSimulador {
            activo: c.activo,
            velocidad: c.velocidad,
        },
    )
    .await?;
    Ok(Json(e.into()))
}
