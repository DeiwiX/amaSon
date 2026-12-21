//! Rutas HTTP de los servicios por punto de entrega (hoja del cliente, 21 dic 2026; ADR-0027),
//! relativas a `/api/v1/reparto`. La clave de un servicio es (punto, número): la ruta lleva los
//! dos, `/servicios/{punto_id}/{codigo}`.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::NaiveDate;
use nucleo::ErrorNucleo;
use reparto::servicio::ServicioReparto;
use reparto::servicios::{DatosServicioEntrada, FiltroListadoServicios, PaginaServicios, Servicio};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::anulable;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};

pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/servicios", get(listar_servicios).post(crear_servicio))
        .route(
            "/servicios/{punto_id}/{codigo}",
            get(consultar_servicio)
                .patch(modificar_servicio)
                .delete(eliminar_servicio),
        )
}

fn servicio(estado: &EstadoApp) -> ServicioReparto {
    ServicioReparto::new(estado.pool.clone())
}

/// La clave del servicio en la ruta: el punto y el número tienen que ser números (si no, 422).
fn clave(punto_id: &str, codigo: &str) -> Result<(u64, u32), ErrorApi> {
    let punto = punto_id
        .trim()
        .parse()
        .map_err(|_| ErrorNucleo::validacion("punto_id", "debe ser un número"))?;
    let numero = codigo
        .trim()
        .parse()
        .map_err(|_| ErrorNucleo::validacion("codigo", "debe ser un número desde 1"))?;
    Ok((punto, numero))
}

fn id_opcional(campo: &str, texto: Option<&str>) -> Result<Option<u64>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            t.parse().map_err(|_| {
                ErrorApi(ErrorNucleo::validacion(
                    campo,
                    "debe ser un identificador numérico",
                ))
            })
        })
        .transpose()
}

fn fecha_opcional(campo: &str, texto: Option<&str>) -> Result<Option<NaiveDate>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            NaiveDate::parse_from_str(t, "%Y-%m-%d").map_err(|_| {
                ErrorApi(ErrorNucleo::validacion(
                    campo,
                    "debe ser una fecha AAAA-MM-DD",
                ))
            })
        })
        .transpose()
}

fn anulable_id(
    campo: &str,
    valor: &Option<Option<String>>,
) -> Result<Option<Option<u64>>, ErrorApi> {
    match valor {
        None => Ok(None),
        Some(None) => Ok(Some(None)),
        Some(Some(t)) => Ok(Some(id_opcional(campo, Some(t))?)),
    }
}

/// Filtros del listado de servicios.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaServicios {
    /// Orden (ADR-0010): `fecha`, `punto`, `codigo`, `tipo` o `vehiculo`, separados por comas y con
    /// `-` delante para el orden inverso. Por defecto, los más recientes primero.
    pub orden: Option<String>,
    /// Identificador del punto de entrega.
    pub punto_id: Option<String>,
    pub vehiculo_id: Option<String>,
    pub ruta_fija_id: Option<String>,
    /// Desde esta fecha (`AAAA-MM-DD`), incluida.
    pub desde: Option<String>,
    /// Hasta esta fecha (`AAAA-MM-DD`), incluida.
    pub hasta: Option<String>,
    /// Página, desde 1.
    pub pagina: Option<u32>,
    /// Tamaño de página, hasta 200. Por defecto, 50.
    pub tam: Option<u32>,
}

/// Servicio en un punto de entrega: una pasada de un camión para entregar o recoger.
#[derive(Debug, Serialize, ToSchema)]
pub struct ServicioApi {
    /// Identificador del punto, como texto. Con `codigo`, la clave del servicio.
    pub punto_id: String,
    #[schema(example = "PUN-000001")]
    pub punto_codigo: String,
    pub punto_nombre: String,
    /// Número del servicio dentro de su punto: 1, 2, 3...
    #[schema(example = 1)]
    pub codigo: u32,
    /// `AAAA-MM-DD`.
    pub fecha: String,
    /// `entrega`, `recogida` o `entrega_y_recogida`.
    pub tipo: String,
    pub vehiculo_id: String,
    pub matricula: String,
    /// `furgoneta` o `monovolumen`.
    pub tipo_vehiculo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruta_fija_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruta_fija_codigo: Option<String>,
    /// Ruta del día en la que se hizo, si la hay.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruta_id: Option<String>,
    /// Número del viaje del día (`MLG-F-000001`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruta_codigo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observaciones: Option<String>,
}

impl From<Servicio> for ServicioApi {
    fn from(s: Servicio) -> Self {
        Self {
            punto_id: s.punto_id.to_string(),
            punto_codigo: s.punto_codigo,
            punto_nombre: s.punto_nombre,
            codigo: s.codigo,
            fecha: s.fecha.to_string(),
            tipo: s.tipo,
            vehiculo_id: s.vehiculo_id.to_string(),
            matricula: s.matricula,
            tipo_vehiculo: s.tipo_vehiculo,
            ruta_fija_id: s.ruta_fija_id.map(|r| r.to_string()),
            ruta_fija_codigo: s.ruta_fija_codigo,
            ruta_id: s.ruta_id.map(|r| r.to_string()),
            ruta_codigo: s.ruta_codigo,
            observaciones: s.observaciones,
        }
    }
}

/// Página del listado de servicios.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaServiciosApi {
    pub datos: Vec<ServicioApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

impl From<PaginaServicios> for PaginaServiciosApi {
    fn from(p: PaginaServicios) -> Self {
        Self {
            datos: p.datos.into_iter().map(Into::into).collect(),
            pagina: p.pagina,
            tam: p.tam,
            total: p.total,
        }
    }
}

/// Datos de un servicio. En el alta, `punto_id` y `vehiculo_id` son obligatorios; sin `codigo`
/// se da el siguiente número del punto, sin `fecha` es hoy y sin `ruta_fija_id` se toma la del
/// vehículo si pasa por el punto. En una modificación, lo que no se envía no se toca y `null`
/// quita la ruta; el punto y el número no cambian.
#[derive(Deserialize, ToSchema)]
pub struct PeticionServicio {
    pub punto_id: Option<String>,
    /// Número dentro del punto (desde 1).
    pub codigo: Option<u32>,
    /// `AAAA-MM-DD`.
    pub fecha: Option<String>,
    /// `entrega`, `recogida` o `entrega_y_recogida` (por defecto).
    pub tipo: Option<String>,
    pub vehiculo_id: Option<String>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub ruta_fija_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub ruta_id: Option<Option<String>>,
    pub observaciones: Option<String>,
}

fn datos(p: &PeticionServicio) -> Result<DatosServicioEntrada<'_>, ErrorApi> {
    Ok(DatosServicioEntrada {
        punto_id: id_opcional("punto_id", p.punto_id.as_deref())?,
        codigo: p.codigo,
        fecha: fecha_opcional("fecha", p.fecha.as_deref())?,
        tipo: p.tipo.as_deref(),
        vehiculo_id: id_opcional("vehiculo_id", p.vehiculo_id.as_deref())?,
        ruta_fija_id: anulable_id("ruta_fija_id", &p.ruta_fija_id)?,
        ruta_id: anulable_id("ruta_id", &p.ruta_id)?,
        observaciones: p.observaciones.as_deref(),
    })
}

/// Servicios, del más reciente al más antiguo (permiso `reparto.rutas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/servicios",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaServicios),
    responses(
        (status = 200, description = "Página de servicios", body = PaginaServiciosApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Filtro, página u orden no válidos", body = crate::error::Problema)
    )
)]
pub async fn listar_servicios(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaServicios>,
) -> Result<Json<PaginaServiciosApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_servicios(
            &actual.sesion.sujeto,
            &FiltroListadoServicios {
                orden: c.orden.as_deref(),
                punto_id: id_opcional("punto_id", c.punto_id.as_deref())?,
                vehiculo_id: id_opcional("vehiculo_id", c.vehiculo_id.as_deref())?,
                ruta_fija_id: id_opcional("ruta_fija_id", c.ruta_fija_id.as_deref())?,
                desde: fecha_opcional("desde", c.desde.as_deref())?,
                hasta: fecha_opcional("hasta", c.hasta.as_deref())?,
                pagina: c.pagina.unwrap_or(1),
                tam: c.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(pagina.into()))
}

/// Un servicio por su clave (permiso `reparto.rutas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/reparto/servicios/{punto_id}/{codigo}",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("punto_id" = String, Path, description = "Identificador del punto de entrega"),
        ("codigo" = String, Path, description = "Número del servicio dentro del punto")
    ),
    responses(
        (status = 200, description = "El servicio", body = ServicioApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 422, description = "El punto o el número de la ruta no son números", body = crate::error::Problema)
    )
)]
pub async fn consultar_servicio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((punto_id, codigo)): Path<(String, String)>,
) -> Result<Json<ServicioApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (punto_id, codigo) = clave(&punto_id, &codigo)?;
    let s = servicio(&estado)
        .consultar_servicio(&actual.sesion.sujeto, punto_id, codigo)
        .await?;
    Ok(Json(s.into()))
}

/// Da de alta un servicio en un punto (permiso `reparto.rutas_crear`).
#[utoipa::path(
    post,
    path = "/api/v1/reparto/servicios",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionServicio,
    responses(
        (status = 201, description = "Servicio creado", body = ServicioApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ese número ya existe en el punto", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido (punto, vehículo o ruta que no existen o están de baja, ruta que no pasa por el punto...); `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_servicio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionServicio>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let s = servicio(&estado)
        .crear_servicio(&actual.sesion.sujeto, &datos(&p)?)
        .await?;
    Ok((StatusCode::CREATED, Json(ServicioApi::from(s))).into_response())
}

/// Modifica un servicio (permiso `reparto.rutas_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/reparto/servicios/{punto_id}/{codigo}",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("punto_id" = String, Path, description = "Identificador del punto de entrega"),
        ("codigo" = String, Path, description = "Número del servicio dentro del punto")
    ),
    request_body = PeticionServicio,
    responses(
        (status = 200, description = "Servicio modificado", body = ServicioApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, se intenta cambiar la clave o no hay cambios", body = crate::error::Problema)
    )
)]
pub async fn modificar_servicio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((punto_id, codigo)): Path<(String, String)>,
    Cuerpo(p): Cuerpo<PeticionServicio>,
) -> Result<Json<ServicioApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (punto_id, codigo) = clave(&punto_id, &codigo)?;
    let s = servicio(&estado)
        .modificar_servicio(&actual.sesion.sujeto, punto_id, codigo, &datos(&p)?)
        .await?;
    Ok(Json(s.into()))
}

/// Borra un servicio (permiso `reparto.rutas_eliminar`). El contador del punto baja solo.
#[utoipa::path(
    delete,
    path = "/api/v1/reparto/servicios/{punto_id}/{codigo}",
    tag = "reparto",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("punto_id" = String, Path, description = "Identificador del punto de entrega"),
        ("codigo" = String, Path, description = "Número del servicio dentro del punto")
    ),
    responses(
        (status = 204, description = "Servicio borrado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 422, description = "El punto o el número de la ruta no son números", body = crate::error::Problema)
    )
)]
pub async fn eliminar_servicio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((punto_id, codigo)): Path<(String, String)>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (punto_id, codigo) = clave(&punto_id, &codigo)?;
    servicio(&estado)
        .eliminar_servicio(&actual.sesion.sujeto, punto_id, codigo)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
