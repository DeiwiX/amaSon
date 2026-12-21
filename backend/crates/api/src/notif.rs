//! Rutas HTTP de `notif` (propuesta, ADR-0010): los avisos de cada usuario.
//!
//! Los avisos los crean otros módulos desde el servidor (`notif::interfaz`); aquí solo están las
//! rutas con que cada usuario consulta, marca como leídos y confirma los suyos. Las reglas están
//! en [`notif::avisos`]; aquí solo se valida el formato y se traduce el resultado.

use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, SecondsFormat, Utc};
use notif::avisos::{FiltroMisAvisos, Resumen};
use notif::dominio::Prioridad;
use notif::servicio::{Aviso, ServicioNotif};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, SesionActual};

/// Rutas del módulo, relativas a `/api/v1/notif`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/avisos", get(listar_avisos))
        .route("/avisos/resumen", get(consultar_resumen))
        .route("/avisos/leer-todos", post(marcar_todos_leidos))
        .route("/avisos/{id}", get(consultar_aviso))
        .route("/avisos/{id}/leer", post(marcar_leido))
        .route("/avisos/{id}/confirmar", post(confirmar_aviso))
}

fn servicio(estado: &EstadoApp) -> ServicioNotif {
    ServicioNotif::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("aviso".into())))
}

/// Avisa a las otras pantallas abiertas del usuario de que sus avisos han cambiado (canal
/// `/api/v1/eventos`).
fn anunciar_cambios(estado: &EstadoApp, actual: &SesionActual) {
    notif::interfaz::anunciar_cambios(&estado.eventos, &[actual.sesion.sujeto.usuario_id]);
}

fn momento(m: DateTime<Utc>) -> String {
    m.to_rfc3339_opts(SecondsFormat::Millis, true)
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Urgencia del aviso. Las críticas se muestran en cuanto llegan (RNF-12).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PrioridadApi {
    Normal,
    Critica,
}

impl From<PrioridadApi> for Prioridad {
    fn from(p: PrioridadApi) -> Self {
        match p {
            PrioridadApi::Normal => Prioridad::Normal,
            PrioridadApi::Critica => Prioridad::Critica,
        }
    }
}

impl From<Prioridad> for PrioridadApi {
    fn from(p: Prioridad) -> Self {
        match p {
            Prioridad::Normal => PrioridadApi::Normal,
            Prioridad::Critica => PrioridadApi::Critica,
        }
    }
}

/// Registro al que se refiere el aviso, para abrirlo desde él.
#[derive(Debug, Serialize, ToSchema)]
pub struct ReferenciaApi {
    /// Tabla del registro.
    #[schema(example = "envios_envio")]
    pub entidad: String,
    /// Su identificador, como texto.
    pub id: String,
}

/// Un aviso del usuario.
#[derive(Debug, Serialize, ToSchema)]
pub struct AvisoApi {
    /// Identificador, como texto.
    pub id: String,
    /// Qué ha pasado, con la forma `modulo.suceso`.
    #[schema(example = "envios.estado_cambiado")]
    pub evento: String,
    pub prioridad: PrioridadApi,
    pub titulo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cuerpo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referencia: Option<ReferenciaApi>,
    /// Hay que confirmar que se ha visto (RF-55, PI-107).
    pub requiere_confirmacion: bool,
    /// Momento del aviso, en UTC (RFC 3339).
    pub creado_en: String,
    /// Cuándo se leyó; no viene si está sin leer.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leido_en: Option<String>,
    /// Cuándo se confirmó; no viene si no se ha confirmado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirmado_en: Option<String>,
}

impl From<Aviso> for AvisoApi {
    fn from(a: Aviso) -> Self {
        Self {
            id: a.id.to_string(),
            evento: a.evento,
            prioridad: a.prioridad.into(),
            titulo: a.titulo,
            cuerpo: a.cuerpo,
            referencia: a.entidad.map(|(entidad, id)| ReferenciaApi {
                entidad,
                id: id.to_string(),
            }),
            requiere_confirmacion: a.requiere_confirmacion,
            creado_en: momento(a.creado_en),
            leido_en: a.leido_en.map(momento),
            confirmado_en: a.confirmado_en.map(momento),
        }
    }
}

/// Filtros y página de los avisos.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaAvisos {
    /// `true` para ver solo los no leídos.
    pub no_leidos: Option<bool>,
    /// `true` para ver solo los que esperan confirmación.
    pub sin_confirmar: Option<bool>,
    pub prioridad: Option<PrioridadApi>,
    /// Eventos que empiezan por este texto: `envios.` para todos los de envíos.
    pub evento: Option<String>,
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `creado_en`, `prioridad`, `titulo`, `leido_en`.
    /// Sin él, del más reciente al más antiguo.
    pub orden: Option<String>,
}

/// Página de avisos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaAvisos {
    pub datos: Vec<AvisoApi>,
    pub pagina: u32,
    pub tam: u32,
    /// Avisos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Recuento de los avisos del usuario.
#[derive(Debug, Serialize, ToSchema)]
pub struct ResumenAvisos {
    pub no_leidos: u64,
    /// Críticos sin leer: la aplicación los muestra en cuanto llegan (RNF-12).
    pub criticos_no_leidos: u64,
    /// Pendientes de confirmar (RF-55, PI-107).
    pub sin_confirmar: u64,
    /// Identificador del aviso más reciente, como texto: si cambia, hay avisos nuevos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ultimo_id: Option<String>,
}

impl From<Resumen> for ResumenAvisos {
    fn from(r: Resumen) -> Self {
        Self {
            no_leidos: r.no_leidos,
            criticos_no_leidos: r.criticos_no_leidos,
            sin_confirmar: r.sin_confirmar,
            ultimo_id: r.ultimo_id.map(|id| id.to_string()),
        }
    }
}

/// Avisos marcados como leídos.
#[derive(Debug, Serialize, ToSchema)]
pub struct AvisosMarcados {
    pub marcados: u64,
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Lista los avisos del usuario, del más reciente al más antiguo
/// (permiso `notif.mis_avisos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/notif/avisos",
    tag = "notif",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaAvisos),
    responses(
        (status = 200, description = "Página de avisos", body = PaginaAvisos),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño o evento fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_avisos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaAvisos>,
) -> Result<Json<PaginaAvisos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .mis_avisos(
            &actual.sesion.sujeto,
            &FiltroMisAvisos {
                solo_no_leidos: consulta.no_leidos.unwrap_or(false),
                solo_sin_confirmar: consulta.sin_confirmar.unwrap_or(false),
                prioridad: consulta.prioridad.map(Into::into),
                evento: consulta.evento.as_deref(),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaAvisos {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Cuenta los avisos sin leer, críticos y pendientes de confirmar del usuario
/// (permiso `notif.mis_avisos_ver`).
///
/// Consulta ligera pensada para preguntarla cada pocos segundos y mostrar al momento los avisos
/// críticos (RNF-12). Lo normal es recibirlo por el canal WebSocket `/api/v1/eventos`; esta ruta
/// queda para quien no pueda abrirlo.
#[utoipa::path(
    get,
    path = "/api/v1/notif/avisos/resumen",
    tag = "notif",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Recuento de avisos", body = ResumenAvisos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn consultar_resumen(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<ResumenAvisos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let resumen = servicio(&estado).mi_resumen(&actual.sesion.sujeto).await?;
    Ok(Json(resumen.into()))
}

/// Devuelve un aviso del usuario (permiso `notif.mis_avisos_ver`). No lo marca como leído.
#[utoipa::path(
    get,
    path = "/api/v1/notif/avisos/{id}",
    tag = "notif",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del aviso")),
    responses(
        (status = 200, description = "El aviso", body = AvisoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No es un aviso del usuario", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn consultar_aviso(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<AvisoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let aviso = servicio(&estado)
        .mi_aviso(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(aviso.into()))
}

/// Marca un aviso como leído (permiso `notif.mis_avisos_ver`). Si ya lo estaba, no cambia nada.
#[utoipa::path(
    post,
    path = "/api/v1/notif/avisos/{id}/leer",
    tag = "notif",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del aviso")),
    responses(
        (status = 200, description = "El aviso, ya leído", body = AvisoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No es un aviso del usuario", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn marcar_leido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<AvisoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let aviso = servicio(&estado)
        .marcar_leido(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    anunciar_cambios(&estado, &actual);
    Ok(Json(aviso.into()))
}

/// Marca como leídos todos los avisos del usuario (permiso `notif.mis_avisos_ver`).
///
/// Los que esperan confirmación no se marcan: hay que confirmarlos uno a uno (RF-55, PI-107).
#[utoipa::path(
    post,
    path = "/api/v1/notif/avisos/leer-todos",
    tag = "notif",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Cuántos avisos se han marcado", body = AvisosMarcados),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn marcar_todos_leidos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<AvisosMarcados>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let marcados = servicio(&estado)
        .marcar_todos_leidos(&actual.sesion.sujeto)
        .await?;
    anunciar_cambios(&estado, &actual);
    Ok(Json(AvisosMarcados { marcados }))
}

/// Confirma que el usuario ha visto un aviso que lo pedía, como una cancelación o un cambio de
/// ruta (permiso `notif.mis_avisos_ver`; RF-55, PI-107).
///
/// Lo da también por leído. Confirmar dos veces no cambia nada. Queda en la auditoría.
#[utoipa::path(
    post,
    path = "/api/v1/notif/avisos/{id}/confirmar",
    tag = "notif",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del aviso")),
    responses(
        (status = 200, description = "El aviso, confirmado", body = AvisoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No es un aviso del usuario", body = crate::error::Problema),
        (status = 409, description = "El aviso no necesita confirmación, o falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn confirmar_aviso(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<AvisoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let aviso = servicio(&estado)
        .confirmar(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    anunciar_cambios(&estado, &actual);
    Ok(Json(aviso.into()))
}
