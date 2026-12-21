//! Rutas HTTP de `correo` (propuesta, ADR-0010): el buzón de cada trabajador.
//!
//! Las reglas (a quién se puede escribir, qué se entrega y dónde) están en
//! [`correo::mensajes`]; aquí solo se valida el formato y se traduce el resultado.

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::handler::Handler;
use axum::http::StatusCode;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router, middleware};
use chrono::SecondsFormat;
use correo::borradores::{Borrador, FicheroAdjunto, MAXIMO_ADJUNTOS_BYTES};
use correo::buzones::EstadoBuzon;
use correo::dominio::Carpeta;
use correo::filtro::{AccionRegla, Condicion};
use correo::mensajes::{CorreoExterno, FiltroCarpeta, Mensaje, NuevoCorreo, Persona};
use correo::reglas::{CambiosRegla, NuevaRegla, ReglaFiltro};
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
        .route("/mensajes/{id}/mover", post(mover_mensaje))
        .route("/mensajes/{id}/hilo", get(consultar_hilo))
        .route("/carpetas", get(totales_por_carpeta))
        .route("/buzones", get(listar_buzones).post(crear_buzon))
        .route("/buzones/personales", post(crear_buzon_personal))
        .route("/buzones/{id}", axum::routing::patch(cambiar_estado_buzon))
        .route("/borradores", post(crear_borrador))
        .route("/borradores/{id}", put(modificar_borrador))
        .route("/borradores/{id}/enviar", post(enviar_borrador))
        .route(
            "/borradores/{id}/adjuntos",
            post(adjuntar.layer(DefaultBodyLimit::max(LIMITE_ADJUNTO))),
        )
        .route(
            "/borradores/{id}/adjuntos/{documento}",
            axum::routing::delete(quitar_adjunto),
        )
        .route(
            "/mensajes/{id}/adjuntos/{documento}",
            get(descargar_adjunto),
        )
        .route("/reglas", get(listar_reglas).post(crear_regla))
        .route(
            "/reglas/{id}",
            axum::routing::patch(modificar_regla).delete(borrar_regla),
        )
}

pub(crate) fn servicio(estado: &EstadoApp) -> ServicioCorreo {
    ServicioCorreo::new(estado.pool.clone())
        .con_cuenta_publica(estado.correo_publico.clone())
        .con_entrega_interna(estado.correo_interno.clone())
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
#[derive(Debug, Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CarpetaApi {
    Entrada,
    Enviados,
    Borradores,
    /// Correo quitado de la entrada o de enviados sin borrarlo (RF-93, validado el 16 dic 2026).
    Archivo,
    /// Correo externo que el filtro considera spam (RF-99).
    Spam,
    Papelera,
}

impl From<CarpetaApi> for Carpeta {
    fn from(c: CarpetaApi) -> Self {
        match c {
            CarpetaApi::Entrada => Carpeta::Entrada,
            CarpetaApi::Enviados => Carpeta::Enviados,
            CarpetaApi::Borradores => Carpeta::Borradores,
            CarpetaApi::Archivo => Carpeta::Archivo,
            CarpetaApi::Spam => Carpeta::Spam,
            CarpetaApi::Papelera => Carpeta::Papelera,
        }
    }
}

impl From<Carpeta> for CarpetaApi {
    fn from(c: Carpeta) -> Self {
        match c {
            Carpeta::Entrada => CarpetaApi::Entrada,
            Carpeta::Enviados => CarpetaApi::Enviados,
            Carpeta::Borradores => CarpetaApi::Borradores,
            Carpeta::Archivo => CarpetaApi::Archivo,
            Carpeta::Spam => CarpetaApi::Spam,
            Carpeta::Papelera => CarpetaApi::Papelera,
        }
    }
}

/// El buzón del trabajador.
#[derive(Debug, Serialize, ToSchema)]
pub struct BuzonApi {
    /// Su dirección de correo corporativo.
    #[schema(example = "ana.lopez@amason.example")]
    pub direccion: String,
    /// Dirección a la que le escriben desde fuera, cuando el correo sale por una cuenta real
    /// (`AMASON_CORREO_CUENTA`). Si no viene, desde fuera se usa `direccion`.
    /// Correo con el exterior decidido el 16 dic 2026 (PI-86).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "amason.erp+ana.lopez@gmail.com")]
    pub direccion_externa: Option<String>,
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

/// Buzón con el que se trabaja (RF-93).
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaBuzon {
    /// Identificador de un buzón de departamento (ver `GET /correo/buzones`). Sin él, el propio.
    pub buzon: Option<String>,
}

/// Identificador de buzón: uno que no es un número no puede existir (404).
fn buzon_de(texto: Option<&str>) -> Result<Option<u64>, ErrorApi> {
    texto
        .map(|t| {
            t.parse()
                .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("buzón".into())))
        })
        .transpose()
}

/// Filtros y página de una carpeta.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMensajes {
    /// Identificador de un buzón de departamento. Sin él, el propio (RF-93).
    pub buzon: Option<String>,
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
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `momento`, `asunto`, `leido`, `destacado`.
    /// Sin él, del más reciente al más antiguo.
    pub orden: Option<String>,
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
    /// Buzón de departamento desde el que se escribe (RF-93). Sin él, el propio.
    pub desde: Option<String>,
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
    /// `entrada`, `enviados`, `borradores`, `archivo`, `spam` o `papelera`.
    pub carpeta: String,
    /// `true` si es un borrador (en «borradores» o descartado a la papelera).
    pub borrador: bool,
    pub leido: bool,
    pub destacado: bool,
    /// Ficheros adjuntos; se descargan con `GET /correo/mensajes/{id}/adjuntos/{documento}`.
    pub adjuntos: Vec<AdjuntoApi>,
    /// Solo en la copia de «enviados» de un correo con destinatarios de fuera: cómo va su
    /// envío por SMTP (`pendiente`, `enviado` o `error`). Sin servidor SMTP configurado se queda
    /// en `pendiente` (PI-86).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub envio_externo: Option<String>,
}

/// Fichero adjunto a un correo.
#[derive(Debug, Serialize, ToSchema)]
pub struct AdjuntoApi {
    /// Identificador del documento, como texto.
    pub id: String,
    pub nombre: String,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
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
            borrador: m.borrador,
            leido: m.leido,
            destacado: m.destacado,
            adjuntos: m
                .adjuntos
                .into_iter()
                .map(|a| AdjuntoApi {
                    id: a.documento_id.to_string(),
                    nombre: a.nombre,
                    tipo_mime: a.tipo_mime,
                    tamano_bytes: a.tamano_bytes,
                })
                .collect(),
            envio_externo: m.envio_externo,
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
        (status = 422, description = "JSON, tipo de contenido o datos no válidos", body = crate::error::Problema),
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
        direccion_externa: buzon.direccion_externa,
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
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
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
                buzon: buzon_de(consulta.buzon.as_deref())?,
                carpeta: consulta.carpeta.map_or(Carpeta::Entrada, Into::into),
                solo_no_leidos: consulta.no_leidos.unwrap_or(false),
                buscar: consulta.buscar.as_deref(),
                orden: consulta.orden.as_deref(),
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
                desde: buzon_de(peticion.desde.as_deref())?,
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
    params(ConsultaBuzon, ("id" = String, Path, description = "Identificador del correo")),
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
    Consulta(c): Consulta<ConsultaBuzon>,
    Path(id): Path<String>,
) -> Result<Json<MensajeApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let mensaje = servicio(&estado)
        .leer(
            &actual.sesion.sujeto,
            buzon_de(c.buzon.as_deref())?,
            id_de(&id)?,
        )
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
    params(ConsultaBuzon, ("id" = String, Path, description = "Identificador de un correo de la conversación")),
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
    Consulta(c): Consulta<ConsultaBuzon>,
    Path(id): Path<String>,
) -> Result<Json<Vec<MensajeApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let mensajes = servicio(&estado)
        .hilo(
            &actual.sesion.sujeto,
            buzon_de(c.buzon.as_deref())?,
            id_de(&id)?,
        )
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
    params(ConsultaBuzon, ("id" = String, Path, description = "Identificador del correo")),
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
    Consulta(c): Consulta<ConsultaBuzon>,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionMarcar>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .marcar(
            &actual.sesion.sujeto,
            buzon_de(c.buzon.as_deref())?,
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
    params(ConsultaBuzon, ("id" = String, Path, description = "Identificador del correo")),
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
    Consulta(c): Consulta<ConsultaBuzon>,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .enviar_a_papelera(
            &actual.sesion.sujeto,
            buzon_de(c.buzon.as_deref())?,
            id_de(&id)?,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Saca un correo de la papelera y lo devuelve a su carpeta (permiso `correo.mi_buzon_usar`).
#[utoipa::path(
    post,
    path = "/api/v1/correo/mensajes/{id}/restaurar",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaBuzon, ("id" = String, Path, description = "Identificador del correo")),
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
    Consulta(c): Consulta<ConsultaBuzon>,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .restaurar(
            &actual.sesion.sujeto,
            buzon_de(c.buzon.as_deref())?,
            id_de(&id)?,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Carpetas, archivo y spam
// ---------------------------------------------------------------------------------------------

/// Correos de una carpeta.
#[derive(Debug, Serialize, ToSchema)]
pub struct TotalCarpetaApi {
    pub carpeta: CarpetaApi,
    pub total: u64,
    pub no_leidos: u64,
}

/// Carpeta a la que se mueve un correo.
#[derive(Deserialize, ToSchema)]
pub struct PeticionMover {
    /// Lo recibido: `entrada`, `archivo` o `spam`. Lo enviado: `enviados` o `archivo`.
    pub carpeta: CarpetaApi,
}

/// Cuántos correos hay en cada carpeta del buzón y cuántos sin leer
/// (permiso `correo.mi_buzon_usar`). Vienen todas las carpetas, también las vacías.
#[utoipa::path(
    get,
    path = "/api/v1/correo/carpetas",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaBuzon),
    responses(
        (status = 200, description = "Totales de cada carpeta", body = [TotalCarpetaApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema)
    )
)]
pub async fn totales_por_carpeta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaBuzon>,
) -> Result<Json<Vec<TotalCarpetaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let totales = servicio(&estado)
        .totales(&actual.sesion.sujeto, buzon_de(c.buzon.as_deref())?)
        .await?;
    Ok(Json(
        totales
            .into_iter()
            .map(|t| TotalCarpetaApi {
                carpeta: t.carpeta.into(),
                total: t.total,
                no_leidos: t.no_leidos,
            })
            .collect(),
    ))
}

/// Mueve un correo entre la entrada (o «enviados»), el archivo y el spam
/// (permiso `correo.mi_buzon_usar`).
///
/// Sacar un correo del spam a la entrada es marcarlo como «no es spam». Los borradores y lo que
/// está en la papelera no se mueven así.
#[utoipa::path(
    post,
    path = "/api/v1/correo/mensajes/{id}/mover",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaBuzon, ("id" = String, Path, description = "Identificador del correo")),
    request_body = PeticionMover,
    responses(
        (status = 204, description = "Correo movido"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 404, description = "El correo no está en su buzón", body = crate::error::Problema),
        (status = 409, description = "Ya está en esa carpeta, o es un borrador o está en la papelera", body = crate::error::Problema),
        (status = 422, description = "Ese correo no puede ir a esa carpeta", body = crate::error::Problema)
    )
)]
pub async fn mover_mensaje(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaBuzon>,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionMover>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .mover_a_carpeta(
            &actual.sesion.sujeto,
            buzon_de(c.buzon.as_deref())?,
            id_de(&id)?,
            peticion.carpeta.into(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Borradores
// ---------------------------------------------------------------------------------------------

/// Contenido de un borrador. Todo puede ir vacío; los destinatarios se comprueban al enviarlo.
#[derive(Deserialize, ToSchema)]
pub struct PeticionBorrador {
    #[serde(default)]
    pub para: Vec<String>,
    #[serde(default)]
    pub cc: Vec<String>,
    #[serde(default)]
    pub asunto: String,
    #[serde(default)]
    pub cuerpo: String,
    /// Identificador del correo del propio buzón al que responde. Al modificar, hay que
    /// volver a enviarlo si se quiere conservar.
    pub responde_a: Option<String>,
    /// Buzón de departamento en el que se guarda (RF-93). Sin él, el propio. Al modificar se
    /// usa para localizar el borrador.
    pub desde: Option<String>,
}

fn responde_a(texto: Option<&str>) -> Result<Option<u64>, ErrorApi> {
    match texto {
        None => Ok(None),
        Some(t) => t.parse::<u64>().map(Some).map_err(|_| {
            ErrorApi(ErrorNucleo::validacion(
                "responde_a",
                "ese correo no está en tu buzón",
            ))
        }),
    }
}

/// Guarda un borrador nuevo (permiso `correo.mi_buzon_usar`).
#[utoipa::path(
    post,
    path = "/api/v1/correo/borradores",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionBorrador,
    responses(
        (status = 201, description = "Borrador guardado", body = MensajeEnviado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 409, description = "El buzón no está activo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_borrador(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionBorrador>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_borrador(
            &actual.sesion.sujeto,
            &Borrador {
                para: &p.para,
                cc: &p.cc,
                asunto: &p.asunto,
                cuerpo: &p.cuerpo,
                responde_a: responde_a(p.responde_a.as_deref())?,
                desde: buzon_de(p.desde.as_deref())?,
            },
        )
        .await?;
    let cuerpo = MensajeEnviado { id: id.to_string() };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Sustituye el contenido de un borrador (permiso `correo.mi_buzon_usar`).
#[utoipa::path(
    put,
    path = "/api/v1/correo/borradores/{id}",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del borrador")),
    request_body = PeticionBorrador,
    responses(
        (status = 204, description = "Borrador guardado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema),
        (status = 404, description = "No está en su buzón", body = crate::error::Problema),
        (status = 409, description = "No es un borrador o está en la papelera", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn modificar_borrador(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionBorrador>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_borrador(
            &actual.sesion.sujeto,
            id_de(&id)?,
            &Borrador {
                para: &p.para,
                cc: &p.cc,
                asunto: &p.asunto,
                cuerpo: &p.cuerpo,
                responde_a: responde_a(p.responde_a.as_deref())?,
                desde: buzon_de(p.desde.as_deref())?,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Envía un borrador (permiso `correo.mi_buzon_usar`), con las mismas reglas que un correo
/// nuevo. El borrador desaparece y el correo queda en «enviados».
#[utoipa::path(
    post,
    path = "/api/v1/correo/borradores/{id}/enviar",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaBuzon, ("id" = String, Path, description = "Identificador del borrador")),
    responses(
        (status = 201, description = "Correo enviado; `id` es la copia de «enviados»", body = MensajeEnviado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo o sin permiso para ese destinatario", body = crate::error::Problema),
        (status = 404, description = "No está en su buzón", body = crate::error::Problema),
        (status = 409, description = "No es un borrador, o un buzón no está activo", body = crate::error::Problema),
        (status = 422, description = "Falta algo (destinatario, texto) o un destinatario no se admite", body = crate::error::Problema)
    )
)]
pub async fn enviar_borrador(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaBuzon>,
    Path(id): Path<String>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .enviar_borrador(
            &actual.sesion.sujeto,
            buzon_de(c.buzon.as_deref())?,
            id_de(&id)?,
        )
        .await?;
    let cuerpo = MensajeEnviado { id: id.to_string() };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

// ---------------------------------------------------------------------------------------------
// Reglas del filtro (RF-99)
// ---------------------------------------------------------------------------------------------

/// Qué hace una regla.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccionReglaApi {
    /// A la carpeta de spam (si el remitente no está registrado, no abre solicitud).
    ASpam,
    /// A la entrada aunque parezca spam.
    Permitir,
    /// Se entrega archivado.
    Archivar,
    /// Se entrega como leído; se suma a las demás acciones.
    MarcarLeido,
    /// No se entrega ni abre solicitud.
    Bloquear,
}

impl From<AccionReglaApi> for AccionRegla {
    fn from(a: AccionReglaApi) -> Self {
        match a {
            AccionReglaApi::ASpam => AccionRegla::ASpam,
            AccionReglaApi::Permitir => AccionRegla::Permitir,
            AccionReglaApi::Archivar => AccionRegla::Archivar,
            AccionReglaApi::MarcarLeido => AccionRegla::MarcarLeido,
            AccionReglaApi::Bloquear => AccionRegla::Bloquear,
        }
    }
}

impl From<AccionRegla> for AccionReglaApi {
    fn from(a: AccionRegla) -> Self {
        match a {
            AccionRegla::ASpam => AccionReglaApi::ASpam,
            AccionRegla::Permitir => AccionReglaApi::Permitir,
            AccionRegla::Archivar => AccionReglaApi::Archivar,
            AccionRegla::MarcarLeido => AccionReglaApi::MarcarLeido,
            AccionRegla::Bloquear => AccionReglaApi::Bloquear,
        }
    }
}

/// Condición de una regla: se cumple si se cumplen todos los criterios indicados (al menos uno).
#[derive(Debug, Default, Deserialize, Serialize, ToSchema)]
pub struct CondicionApi {
    /// Dirección exacta del remitente.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remitente: Option<String>,
    /// Dominio del remitente, con sus subdominios.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dominio: Option<String>,
    /// Texto contenido en el asunto (sin distinguir mayúsculas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asunto: Option<String>,
    /// Texto contenido en el cuerpo (sin distinguir mayúsculas).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texto: Option<String>,
}

impl CondicionApi {
    fn validar(&self) -> Result<Condicion, ErrorApi> {
        Ok(Condicion::nueva(
            self.remitente.as_deref(),
            self.dominio.as_deref(),
            self.asunto.as_deref(),
            self.texto.as_deref(),
        )?)
    }
}

/// Una regla del filtro.
#[derive(Debug, Serialize, ToSchema)]
pub struct ReglaApi {
    pub id: String,
    pub nombre: String,
    /// Ausente si la condición guardada no se entiende (la regla no se aplica).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condicion: Option<CondicionApi>,
    /// Ausente si la acción guardada no se entiende.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accion: Option<AccionReglaApi>,
    /// Orden de aplicación: menor primero.
    pub prioridad: i16,
    pub activa: bool,
    /// En UTC (RFC 3339).
    pub creada_en: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modificada_en: Option<String>,
}

impl From<ReglaFiltro> for ReglaApi {
    fn from(r: ReglaFiltro) -> Self {
        Self {
            id: r.id.to_string(),
            nombre: r.nombre,
            condicion: r.condicion.map(|c| CondicionApi {
                remitente: c.remitente,
                dominio: c.dominio,
                asunto: c.asunto,
                texto: c.texto,
            }),
            accion: r.accion.map(Into::into),
            prioridad: r.prioridad,
            activa: r.activa,
            creada_en: r.creada_en.to_rfc3339_opts(SecondsFormat::Millis, true),
            modificada_en: r
                .modificada_en
                .map(|m| m.to_rfc3339_opts(SecondsFormat::Millis, true)),
        }
    }
}

/// Regla nueva.
#[derive(Deserialize, ToSchema)]
pub struct PeticionRegla {
    /// Hasta 100 caracteres.
    pub nombre: String,
    pub condicion: CondicionApi,
    pub accion: AccionReglaApi,
    /// Entre 0 y 1000; menor se aplica antes. Por defecto, 100.
    pub prioridad: Option<i16>,
    /// Por defecto, `true`.
    pub activa: Option<bool>,
}

/// Cambios en una regla. Lo que no se envía no se toca.
#[derive(Deserialize, ToSchema)]
pub struct PeticionCambiosRegla {
    pub nombre: Option<String>,
    pub condicion: Option<CondicionApi>,
    pub accion: Option<AccionReglaApi>,
    pub prioridad: Option<i16>,
    pub activa: Option<bool>,
}

/// Regla recién creada.
#[derive(Debug, Serialize, ToSchema)]
pub struct ReglaCreada {
    pub id: String,
}

fn id_de_regla(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("regla".into())))
}

/// Lista las reglas del filtro del correo externo, por orden de aplicación
/// (permiso `correo.reglas_gestionar`, RF-99).
#[utoipa::path(
    get,
    path = "/api/v1/correo/reglas",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Reglas", body = [ReglaApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn listar_reglas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<Vec<ReglaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let reglas = servicio(&estado)
        .listar_reglas(&actual.sesion.sujeto)
        .await?;
    Ok(Json(reglas.into_iter().map(Into::into).collect()))
}

/// Crea una regla del filtro (permiso `correo.reglas_gestionar`, RF-99).
#[utoipa::path(
    post,
    path = "/api/v1/correo/reglas",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionRegla,
    responses(
        (status = 201, description = "Regla creada", body = ReglaCreada),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_regla(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionRegla>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_regla(
            &actual.sesion.sujeto,
            &NuevaRegla {
                nombre: &p.nombre,
                condicion: p.condicion.validar()?,
                accion: p.accion.into(),
                prioridad: p.prioridad,
                activa: p.activa,
            },
        )
        .await?;
    let cuerpo = ReglaCreada { id: id.to_string() };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Cambia una regla del filtro; para dejar de aplicarla sin borrarla, `activa: false`
/// (permiso `correo.reglas_gestionar`, RF-99).
#[utoipa::path(
    patch,
    path = "/api/v1/correo/reglas/{id}",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la regla")),
    request_body = PeticionCambiosRegla,
    responses(
        (status = 204, description = "Regla cambiada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn modificar_regla(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionCambiosRegla>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let condicion = p
        .condicion
        .as_ref()
        .map(CondicionApi::validar)
        .transpose()?;
    servicio(&estado)
        .modificar_regla(
            &actual.sesion.sujeto,
            id_de_regla(&id)?,
            &CambiosRegla {
                nombre: p.nombre.as_deref(),
                condicion,
                accion: p.accion.map(Into::into),
                prioridad: p.prioridad,
                activa: p.activa,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Borra una regla del filtro (permiso `correo.reglas_gestionar`, RF-99). Queda en la auditoría.
#[utoipa::path(
    delete,
    path = "/api/v1/correo/reglas/{id}",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la regla")),
    responses(
        (status = 204, description = "Regla borrada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn borrar_regla(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .borrar_regla(&actual.sesion.sujeto, id_de_regla(&id)?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Buzones de departamento (RF-93, PI-87)
// ---------------------------------------------------------------------------------------------

/// Departamento dueño de un buzón.
#[derive(Debug, Serialize, ToSchema)]
pub struct DepartamentoBuzonApi {
    pub codigo: String,
    pub nombre: String,
}

/// Un buzón con el que puede trabajar el usuario.
#[derive(Debug, Serialize, ToSchema)]
pub struct BuzonAccesibleApi {
    /// Identificador, como texto: es el parámetro `buzon` de las demás rutas.
    pub id: String,
    pub direccion: String,
    /// Ausente en el buzón personal.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub departamento: Option<DepartamentoBuzonApi>,
    /// `activo`, `suspendido` o `baja`.
    pub estado: String,
    /// Correos sin leer en la bandeja de entrada.
    pub no_leidos: u64,
}

/// Buzón de departamento nuevo.
#[derive(Deserialize, ToSchema)]
pub struct PeticionBuzon {
    /// Código del departamento, por ejemplo `VENT`.
    pub departamento: String,
    /// Dirección del buzón, por ejemplo `ventas@amason.example`.
    pub direccion: String,
}

/// Buzón personal que crea administración (hoja del cliente, bloque 5).
#[derive(Deserialize, ToSchema)]
pub struct PeticionBuzonPersonal {
    /// Identificador de la cuenta de empleado, como texto.
    #[schema(example = "42")]
    pub usuario_id: String,
}

/// Buzón personal recién creado.
#[derive(Debug, Serialize, ToSchema)]
pub struct BuzonPersonalApi {
    /// Identificador del buzón, como texto.
    pub id: String,
    /// Su dirección: el correo corporativo de la cuenta.
    pub direccion: String,
}

impl From<::correo::buzones::BuzonPersonal> for BuzonPersonalApi {
    fn from(b: ::correo::buzones::BuzonPersonal) -> Self {
        Self {
            id: b.id.to_string(),
            direccion: b.direccion,
        }
    }
}

/// Estado de un buzón.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoBuzonApi {
    Activo,
    Suspendido,
    Baja,
}

/// Cambio de estado de un buzón.
#[derive(Deserialize, ToSchema)]
pub struct PeticionEstadoBuzon {
    pub estado: EstadoBuzonApi,
}

/// Buzones con los que puede trabajar el usuario: el suyo (si ya existe) y los de sus
/// departamentos (permisos `correo.mi_buzon_usar` y `correo.buzon_departamento_usar`, RF-93).
#[utoipa::path(
    get,
    path = "/api/v1/correo/buzones",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Buzones accesibles", body = [BuzonAccesibleApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo", body = crate::error::Problema)
    )
)]
pub async fn listar_buzones(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<Vec<BuzonAccesibleApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let buzones = servicio(&estado).mis_buzones(&actual.sesion.sujeto).await?;
    Ok(Json(
        buzones
            .into_iter()
            .map(|b| BuzonAccesibleApi {
                id: b.id.to_string(),
                direccion: b.direccion,
                departamento: b.departamento.map(|d| DepartamentoBuzonApi {
                    codigo: d.codigo,
                    nombre: d.nombre,
                }),
                estado: b.estado,
                no_leidos: b.no_leidos,
            })
            .collect(),
    ))
}

/// Crea el buzón de un departamento (permiso `correo.cuentas_gestionar`, RF-93, PI-87).
#[utoipa::path(
    post,
    path = "/api/v1/correo/buzones",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionBuzon,
    responses(
        (status = 201, description = "Buzón creado", body = MensajeEnviado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "La dirección es de un trabajador o de otro buzón", body = crate::error::Problema),
        (status = 422, description = "Departamento o dirección no válidos", body = crate::error::Problema)
    )
)]
pub async fn crear_buzon(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionBuzon>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_buzon_de_departamento(&actual.sesion.sujeto, &p.departamento, &p.direccion)
        .await?;
    let cuerpo = MensajeEnviado { id: id.to_string() };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Crea el buzón personal de una cuenta de empleado que aún no lo tiene (permiso
/// `correo.cuentas_gestionar`; hoja del cliente, bloque 5). Hasta ahora solo se creaba la
/// primera vez que hacía falta (RF-95). Al dar de alta la cuenta se puede crear a la vez
/// (`crear_buzon` en `POST /ident/usuarios`).
#[utoipa::path(
    post,
    path = "/api/v1/correo/buzones/personales",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionBuzonPersonal,
    responses(
        (status = 201, description = "Buzón creado", body = BuzonPersonalApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya tiene buzón, o su dirección es de un buzón de departamento", body = crate::error::Problema),
        (status = 422, description = "La cuenta no existe, no es de empleado o está de baja", body = crate::error::Problema)
    )
)]
pub async fn crear_buzon_personal(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionBuzonPersonal>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let usuario_id: u64 = p.usuario_id.trim().parse().map_err(|_| {
        ErrorNucleo::validacion("usuario_id", "debe ser el identificador de una cuenta")
    })?;
    let buzon = servicio(&estado)
        .crear_buzon_personal(&actual.sesion.sujeto, usuario_id)
        .await?;
    Ok((StatusCode::CREATED, Json(BuzonPersonalApi::from(buzon))).into_response())
}

/// Activa, suspende o da de baja un buzón, personal o de departamento
/// (permiso `correo.cuentas_gestionar`, PI-87). Su correo se conserva (RNF-08).
#[utoipa::path(
    patch,
    path = "/api/v1/correo/buzones/{id}",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del buzón")),
    request_body = PeticionEstadoBuzon,
    responses(
        (status = 204, description = "Estado cambiado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba en ese estado", body = crate::error::Problema)
    )
)]
pub async fn cambiar_estado_buzon(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionEstadoBuzon>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = buzon_de(Some(&id))?.unwrap_or_default();
    servicio(&estado)
        .cambiar_estado_de_buzon(
            &actual.sesion.sujeto,
            id,
            match p.estado {
                EstadoBuzonApi::Activo => EstadoBuzon::Activo,
                EstadoBuzonApi::Suspendido => EstadoBuzon::Suspendido,
                EstadoBuzonApi::Baja => EstadoBuzon::Baja,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Adjuntos (guardados en la gestión documental)
// ---------------------------------------------------------------------------------------------

/// Tamaño máximo de una subida de adjunto: el total que admite un correo (PI-88).
pub const LIMITE_ADJUNTO: usize = MAXIMO_ADJUNTOS_BYTES as usize;

/// Datos de un adjunto que se sube.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaAdjunto {
    /// Nombre del fichero, con su extensión.
    pub nombre: String,
    /// Buzón de departamento del borrador. Sin él, el propio.
    pub buzon: Option<String>,
}

/// Adjunta un fichero a un borrador (RF-93, PI-88).
///
/// El fichero va tal cual en el cuerpo, con su tipo en `Content-Type`, y su nombre en la URL. Se
/// guarda en la gestión documental. Un correo admite hasta 20 adjuntos y 25 MB en total (PI-88,
/// validado el 16 dic 2026). Para enviar adjuntos se usa siempre un borrador.
#[utoipa::path(
    post,
    path = "/api/v1/correo/borradores/{id}/adjuntos",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del borrador"), ConsultaAdjunto),
    request_body(content = crate::docs::Fichero, description = "Contenido del fichero", content_type = "application/octet-stream"),
    responses(
        (status = 201, description = "Adjuntado; `id` es el del documento", body = MensajeEnviado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin correo corporativo o sin acceso al buzón", body = crate::error::Problema),
        (status = 404, description = "El borrador no está en el buzón", body = crate::error::Problema),
        (status = 409, description = "No es un borrador o el buzón no está activo", body = crate::error::Problema),
        (status = 413, description = "El fichero supera el máximo", body = crate::error::Problema),
        (status = 422, description = "Nombre no válido, fichero vacío o demasiados adjuntos", body = crate::error::Problema)
    )
)]
pub async fn adjuntar(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(c): Consulta<ConsultaAdjunto>,
    cabeceras: HeaderMap,
    cuerpo: Result<Bytes, BytesRejection>,
) -> Result<Response, Response> {
    actual
        .exigir_contrasena_cambiada()
        .map_err(IntoResponse::into_response)?;
    let datos = match cuerpo {
        Ok(b) => b,
        Err(r) if r.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            return Err(crate::error::problema(
                StatusCode::PAYLOAD_TOO_LARGE,
                "demasiado_grande",
                "Los adjuntos de un correo no pueden pasar de 25 MB en total",
                Some("adjunto".into()),
            ));
        }
        Err(r) => {
            return Err(crate::error::problema(
                r.status(),
                "cuerpo_no_valido",
                &r.body_text(),
                Some("adjunto".into()),
            ));
        }
    };
    let resultado: Result<u64, ErrorApi> = async {
        Ok(servicio(&estado)
            .adjuntar(
                &actual.sesion.sujeto,
                buzon_de(c.buzon.as_deref())?,
                id_de(&id)?,
                &crate::docs::almacen(),
                &FicheroAdjunto {
                    nombre: &c.nombre,
                    tipo_mime: crate::docs::tipo_de(&cabeceras),
                    contenido: &datos,
                },
            )
            .await?)
    }
    .await;
    match resultado {
        Ok(doc) => Ok((
            StatusCode::CREATED,
            Json(MensajeEnviado {
                id: doc.to_string(),
            }),
        )
            .into_response()),
        Err(e) => Err(e.into_response()),
    }
}

/// Quita un adjunto de un borrador. El documento se conserva en la gestión documental (RNF-08).
#[utoipa::path(
    delete,
    path = "/api/v1/correo/borradores/{id}/adjuntos/{documento}",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador del borrador"),
        ("documento" = String, Path, description = "Identificador del documento adjunto"),
        ConsultaBuzon
    ),
    responses(
        (status = 204, description = "Adjunto quitado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin acceso al buzón", body = crate::error::Problema),
        (status = 404, description = "El borrador o el adjunto no existen", body = crate::error::Problema),
        (status = 409, description = "No es un borrador", body = crate::error::Problema)
    )
)]
pub async fn quitar_adjunto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaBuzon>,
    Path((id, documento)): Path<(String, String)>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let documento = documento
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("adjunto".into())))?;
    servicio(&estado)
        .quitar_adjunto(
            &actual.sesion.sujeto,
            buzon_de(c.buzon.as_deref())?,
            id_de(&id)?,
            documento,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Descarga un adjunto de un correo del buzón: quien ve el correo ve sus adjuntos. Se comprueba
/// la huella del fichero (RNF-08).
#[utoipa::path(
    get,
    path = "/api/v1/correo/mensajes/{id}/adjuntos/{documento}",
    tag = "correo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador del correo"),
        ("documento" = String, Path, description = "Identificador del documento adjunto"),
        ConsultaBuzon
    ),
    responses(
        (status = 200, description = "Contenido, con su tipo en Content-Type y su nombre en Content-Disposition", content_type = "application/octet-stream", body = crate::docs::Fichero),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin acceso al buzón", body = crate::error::Problema),
        (status = 404, description = "El correo o el adjunto no existen", body = crate::error::Problema)
    )
)]
pub async fn descargar_adjunto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaBuzon>,
    Path((id, documento)): Path<(String, String)>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let documento = documento
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("adjunto".into())))?;
    let (ficha, contenido) = servicio(&estado)
        .descargar_adjunto(
            &actual.sesion.sujeto,
            buzon_de(c.buzon.as_deref())?,
            id_de(&id)?,
            documento,
            &crate::docs::almacen(),
        )
        .await?;
    let tipo = HeaderValue::from_str(&ficha.tipo_mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut r = (StatusCode::OK, contenido).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, tipo);
    h.insert(
        header::CONTENT_DISPOSITION,
        crate::docs::disposicion(&ficha.nombre),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(r)
}
