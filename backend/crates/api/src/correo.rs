//! Rutas HTTP de `correo` (propuesta, ADR-0010): el buzón de cada trabajador.
//!
//! Las reglas (a quién se puede escribir, qué se entrega y dónde) están en
//! [`correo::mensajes`]; aquí solo se valida el formato y se traduce el resultado.

use axum::extract::{Path, State};
use axum::handler::Handler;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, middleware};
use chrono::SecondsFormat;
use correo::dominio::Carpeta;
use correo::mensajes::{CorreoExterno, FiltroCarpeta, Mensaje, NuevoCorreo, Persona};
use correo::servicio::ServicioCorreo;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};

/// Rutas del módulo, relativas a `/api/v1/correo`. La entrada pública lleva límite de
/// peticiones por IP (RF-98, RF-99, QA-02).
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let limite_entrada = middleware::from_fn_with_state(limites.correo_entrada.clone(), limitar);
    Router::new()
        .route(
            "/entrada",
            post(recibir_correo_externo.layer(limite_entrada)),
        )
        .route("/buzon", get(consultar_buzon))
        .route("/destinatarios", get(buscar_destinatarios))
        .route("/mensajes", get(listar_mensajes).post(enviar_mensaje))
        .route(
            "/mensajes/{id}",
            get(leer_mensaje)
                .patch(marcar_mensaje)
                .delete(enviar_a_papelera),
        )
        .route("/mensajes/{id}/restaurar", post(restaurar_mensaje))
        .route("/mensajes/{id}/hilo", get(consultar_hilo))
}

fn servicio(estado: &EstadoApp) -> ServicioCorreo {
    ServicioCorreo::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("correo".into())))
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Carpeta del buzón.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CarpetaApi {
    Entrada,
    Enviados,
    Papelera,
}

impl From<CarpetaApi> for Carpeta {
    fn from(c: CarpetaApi) -> Self {
        match c {
            CarpetaApi::Entrada => Carpeta::Entrada,
            CarpetaApi::Enviados => Carpeta::Enviados,
            CarpetaApi::Papelera => Carpeta::Papelera,
        }
    }
}

/// El buzón del trabajador.
#[derive(Debug, Serialize, ToSchema)]
pub struct BuzonApi {
    /// Su dirección de correo corporativo.
    #[schema(example = "ana.lopez@amason.example")]
    pub direccion: String,
    pub nombre: String,
    /// Correos sin leer en la bandeja de entrada.
    pub no_leidos: u64,
}

/// Remitente o destinatario.
#[derive(Debug, Serialize, ToSchema)]
pub struct PersonaApi {
    pub correo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nombre: Option<String>,
}

impl From<Persona> for PersonaApi {
    fn from(p: Persona) -> Self {
        Self {
            correo: p.correo,
            nombre: p.nombre,
        }
    }
}

/// Filtro de la búsqueda de destinatarios.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaDestinatarios {
    /// Texto contenido en el nombre o en el correo.
    pub buscar: Option<String>,
}

/// Filtros y página de una carpeta.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMensajes {
    /// Carpeta. Por defecto, `entrada`.
    pub carpeta: Option<CarpetaApi>,
    /// `true` para ver solo los no leídos.
    pub no_leidos: Option<bool>,
    /// Texto contenido en el asunto, el texto o los participantes.
    pub buscar: Option<String>,
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
}

/// Correo que se quiere enviar.
#[derive(Deserialize, ToSchema)]
pub struct PeticionEnviar {
    /// Direcciones de los destinatarios: trabajadores o colaboradores validados.
    pub para: Vec<String>,
    /// Destinatarios en copia.
    #[serde(default)]
    pub cc: Vec<String>,
    /// Hasta 255 caracteres; puede ir vacío.
    #[serde(default)]
    pub asunto: String,
    /// Texto del correo, sin formato.
    pub cuerpo: String,
    /// Identificador del correo del propio buzón al que se responde.
    pub responde_a: Option<String>,
}

/// Correo que alguien de fuera escribe a un trabajador (formulario «Escribir a amaSón»).
#[derive(Deserialize, ToSchema)]
pub struct PeticionCorreoExterno {
    /// Nombre o razón social de quien escribe.
    pub nombre: String,
    /// Su dirección de correo.
    pub email: String,
    pub telefono: Option<String>,
    /// Dirección del trabajador al que escribe.
    pub para: String,
    #[serde(default)]
    pub asunto: String,
    pub cuerpo: String,
}

/// Correo recién enviado.
#[derive(Debug, Serialize, ToSchema)]
pub struct MensajeEnviado {
    /// Identificador de la copia que queda en «enviados», como texto.
    pub id: String,
}

/// Cambios sobre un correo. Lo que no se envía no se toca.
#[derive(Deserialize, ToSchema)]
pub struct PeticionMarcar {
    pub leido: Option<bool>,
    pub destacado: Option<bool>,
}

/// Un correo del buzón.
#[derive(Debug, Serialize, ToSchema)]
pub struct MensajeApi {
    /// Identificador, como texto.
    pub id: String,
    /// Identificador de la conversación: lo comparten un correo y sus respuestas.
    pub hilo: String,
    /// `true` si lo envió el titular del buzón.
    pub saliente: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub de: Option<PersonaApi>,
    pub para: Vec<PersonaApi>,
    pub cc: Vec<PersonaApi>,
    pub asunto: String,
    /// Comienzo del texto, en una línea.
    pub extracto: String,
    /// Texto completo. En los listados no viene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cuerpo: Option<String>,
    /// Momento del envío, en UTC (RFC 3339).
    pub momento: String,
    /// `entrada`, `enviados` o `papelera`.
    pub carpeta: String,
    pub leido: bool,
    pub destacado: bool,
}

impl From<Mensaje> for MensajeApi {
    fn from(m: Mensaje) -> Self {
        Self {
            id: m.id.to_string(),
            hilo: m.hilo,
            saliente: m.saliente,
            de: m.de.map(Into::into),
            para: m.para.into_iter().map(Into::into).collect(),
            cc: m.cc.into_iter().map(Into::into).collect(),
            asunto: m.asunto,
            extracto: m.extracto,
            cuerpo: m.cuerpo,
            momento: m.momento.to_rfc3339_opts(SecondsFormat::Millis, true),
            carpeta: m.carpeta,
            leido: m.leido,
            destacado: m.destacado,
        }
    }
}

/// Página de una carpeta.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaMensajes {
    pub datos: Vec<MensajeApi>,
    pub pagina: u32,
    pub tam: u32,
    /// Correos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Recibe un correo de fuera de amaSón. Ruta pública: no exige sesión (PI-86).
///
/// El correo de un colaborador validado se entrega al trabajador al que va dirigido (RF-96). El
/// de un remitente no registrado no se entrega: entra en la cola de solicitudes de
/// colaboración (RF-98). La respuesta es la misma en los dos casos, para no revelar quién está
/// registrado ni qué direcciones existen.
#[utoipa::path(
    post,
    path = "/api/v1/correo/entrada",
    tag = "correo",
    request_body = PeticionCorreoExterno,
    responses(
        (status = 202, description = "Correo recibido"),
        (status = 409, description = "El remitente ya tiene una solicitud pendiente con demasiados mensajes", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema),
        (status = 429, description = "Demasiados correos desde la misma IP (**[PROVISIONAL]** por defecto, 5 por minuto y 30 por hora); `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn recibir_correo_externo(
    State(estado): State<EstadoApp>,
    Cuerpo(peticion): Cuerpo<PeticionCorreoExterno>,
) -> Result<StatusCode, ErrorApi> {
    servicio(&estado)
        .recibir_externo(&CorreoExterno {
            nombre: &peticion.nombre,
            email: &peticion.email,
            telefono: peticion.telefono.as_deref(),
            para: &peticion.para,
            asunto: &peticion.asunto,
            cuerpo: &peticion.cuerpo,
        })
        .await?;
    Ok(StatusCode::ACCEPTED)
}

/// Devuelve el buzón del trabajador: su dirección y cuántos correos tiene sin leer
/// (permiso `correo.mi_buzon_usar`).
///
/// El buzón se crea solo la primera vez que se consulta (RF-95).
#[utoipa::path(
    get,
    path = "/api/v1/correo/buzon",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Buzón del trabajador", body = BuzonApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn consultar_buzon(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<BuzonApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let buzon = servicio(&estado).mi_buzon(&actual.sesion.sujeto).await?;
    Ok(Json(BuzonApi {
        direccion: buzon.direccion,
        nombre: buzon.nombre,
        no_leidos: buzon.no_leidos,
    }))
}

/// Busca trabajadores a los que escribir, por nombre o correo (permiso `correo.mi_buzon_usar`).
///
/// Devuelve como mucho 20, ordenados por nombre, sin el propio usuario.
#[utoipa::path(
    get,
    path = "/api/v1/correo/destinatarios",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaDestinatarios),
    responses(
        (status = 200, description = "Trabajadores que coinciden", body = [PersonaApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 422, description = "Texto de búsqueda demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn buscar_destinatarios(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaDestinatarios>,
) -> Result<Json<Vec<PersonaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let personas = servicio(&estado)
        .buscar_destinatarios(&actual.sesion.sujeto, consulta.buscar.as_deref())
        .await?;
    Ok(Json(personas.into_iter().map(Into::into).collect()))
}

/// Lista una carpeta del buzón, del correo más reciente al más antiguo
/// (permiso `correo.mi_buzon_usar`).
#[utoipa::path(
    get,
    path = "/api/v1/correo/mensajes",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaMensajes),
    responses(
        (status = 200, description = "Página de correos, sin el texto completo", body = PaginaMensajes),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango", body = crate::error::Problema)
    )
)]
pub async fn listar_mensajes(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaMensajes>,
) -> Result<Json<PaginaMensajes>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_carpeta(
            &actual.sesion.sujeto,
            &FiltroCarpeta {
                carpeta: consulta.carpeta.map_or(Carpeta::Entrada, Into::into),
                solo_no_leidos: consulta.no_leidos.unwrap_or(false),
                buscar: consulta.buscar.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaMensajes {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Envía un correo (permiso `correo.mi_buzon_usar`).
///
/// Se puede escribir a otros trabajadores y a colaboradores validados (RF-95, RN-19); a un
/// contacto de confianza que no es colaborador, solo con el permiso `correo.externo_usar`
/// (RN-20). Si algún destinatario no se admite, no se envía a nadie.
#[utoipa::path(
    post,
    path = "/api/v1/correo/mensajes",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionEnviar,
    responses(
        (status = 201, description = "Correo enviado", body = MensajeEnviado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo o sin permiso para ese destinatario", body = crate::error::Problema),
        (status = 409, description = "El buzón propio o el de un destinatario no está activo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido o un destinatario no se admite; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn enviar_mensaje(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionEnviar>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let responde_a = match peticion.responde_a.as_deref() {
        None => None,
        Some(texto) => Some(texto.parse::<u64>().map_err(|_| {
            ErrorApi(ErrorNucleo::validacion(
                "responde_a",
                "ese correo no está en tu buzón",
            ))
        })?),
    };
    let id = servicio(&estado)
        .enviar(
            &actual.sesion.sujeto,
            &NuevoCorreo {
                para: &peticion.para,
                cc: &peticion.cc,
                asunto: &peticion.asunto,
                cuerpo: &peticion.cuerpo,
                responde_a,
            },
        )
        .await?;
    let cuerpo = MensajeEnviado { id: id.to_string() };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Devuelve un correo del buzón con su texto completo (permiso `correo.mi_buzon_usar`).
///
/// Consultarlo no lo marca como leído.
#[utoipa::path(
    get,
    path = "/api/v1/correo/mensajes/{id}",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del correo")),
    responses(
        (status = 200, description = "El correo", body = MensajeApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 404, description = "El correo no está en su buzón", body = crate::error::Problema)
    )
)]
pub async fn leer_mensaje(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<MensajeApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let mensaje = servicio(&estado)
        .leer(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(mensaje.into()))
}

/// Devuelve la conversación de un correo: los del buzón que comparten hilo, del más antiguo al
/// más reciente y sin los de la papelera (permiso `correo.mi_buzon_usar`).
#[utoipa::path(
    get,
    path = "/api/v1/correo/mensajes/{id}/hilo",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de un correo de la conversación")),
    responses(
        (status = 200, description = "Correos de la conversación, con su texto", body = [MensajeApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 404, description = "El correo no está en su buzón", body = crate::error::Problema)
    )
)]
pub async fn consultar_hilo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<Vec<MensajeApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let mensajes = servicio(&estado)
        .hilo(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(mensajes.into_iter().map(Into::into).collect()))
}

/// Marca un correo como leído o no leído, o como destacado o no
/// (permiso `correo.mi_buzon_usar`).
#[utoipa::path(
    patch,
    path = "/api/v1/correo/mensajes/{id}",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del correo")),
    request_body = PeticionMarcar,
    responses(
        (status = 204, description = "Correo marcado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 404, description = "El correo no está en su buzón", body = crate::error::Problema),
        (status = 422, description = "No se indica ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn marcar_mensaje(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionMarcar>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .marcar(
            &actual.sesion.sujeto,
            id_de(&id)?,
            peticion.leido,
            peticion.destacado,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Envía un correo a la papelera (permiso `correo.mi_buzon_usar`).
///
/// No lo borra: se puede restaurar.
#[utoipa::path(
    delete,
    path = "/api/v1/correo/mensajes/{id}",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del correo")),
    responses(
        (status = 204, description = "Correo en la papelera"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 404, description = "El correo no está en su buzón", body = crate::error::Problema),
        (status = 409, description = "Ya estaba en la papelera", body = crate::error::Problema)
    )
)]
pub async fn enviar_a_papelera(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .enviar_a_papelera(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Saca un correo de la papelera y lo devuelve a su carpeta (permiso `correo.mi_buzon_usar`).
#[utoipa::path(
    post,
    path = "/api/v1/correo/mensajes/{id}/restaurar",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del correo")),
    responses(
        (status = 204, description = "Correo restaurado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 404, description = "El correo no está en su buzón", body = crate::error::Problema),
        (status = 409, description = "No estaba en la papelera", body = crate::error::Problema)
    )
)]
pub async fn restaurar_mensaje(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .restaurar(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
