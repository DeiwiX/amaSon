//! Rutas HTTP de `reparto` (propuesta, ADR-0010): zonas, planificación del día, rutas con sus
//! paradas, acciones de la ruta (iniciar, intento, cerrar), «Mis rutas» y el seguimiento del
//! cliente con sesión (ADR-0023).
//!
//! Las reglas (quién puede, planificador, estados, auditoría) están en el módulo [`reparto`];
//! aquí solo se valida el formato y se traduce el resultado. Los identificadores van como texto;
//! las fechas, como `AAAA-MM-DD`, y los instantes, en RFC 3339 (UTC).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use nucleo::ErrorNucleo;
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
        .route("/rutas/{id}", get(consultar_ruta))
        .route("/rutas/{id}/iniciar", post(iniciar_ruta))
        .route("/rutas/{id}/cerrar", post(cerrar_ruta))
        .route("/paradas/{id}/intentos", post(registrar_intento))
        .route("/mis-rutas", get(mis_rutas))
        .route("/seguimiento/{numero}", get(seguimiento))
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
    /// `entregado`, `ausente`, `rechazado`, `direccion_erronea` u `otro`.
    pub resultado: String,
    /// Hasta 255 caracteres.
    pub observaciones: Option<String>,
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
        (status = 422, description = "Resultado no válido", body = crate::error::Problema)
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
    let ruta = servicio(&estado)
        .registrar_intento(
            &actual.sesion.sujeto,
            id,
            &c.resultado,
            c.observaciones.as_deref(),
        )
        .await?;
    Ok(Json(ruta.into()))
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
