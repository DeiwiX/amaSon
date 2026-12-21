//! Rutas HTTP del módulo `ident`: sesión, contraseñas y alta de usuarios. El listado, las bajas
//! y los roles están en [`gestion`].
//!
//! **Propuesta** pendiente de acordar con los responsables de API y frontend (ADR-0010). Aquí no
//! hay reglas de negocio: cada manejador valida el formato, llama a [`ident::servicio`] y traduce
//! el resultado.
//!
//! Cómo viaja la sesión (ADR-0009):
//! - **Web:** cookie `amason_sesion`, `HttpOnly` y `SameSite=Strict` (y `Secure` fuera de
//!   desarrollo). El JavaScript de la página no puede leerla.
//! - **Aplicación:** el token va en el cuerpo de la respuesta y vuelve en la cabecera
//!   `Authorization: Bearer <token>`.
//!
//! Protección frente a peticiones de otros sitios (CSRF): la cookie es `SameSite=Strict`, los
//! cuerpos solo se aceptan como `application/json` y el CORS de las aplicaciones (ADR-0014) no
//! admite credenciales, así que la cookie nunca viaja desde otro origen.

use std::net::SocketAddr;

use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, FromRequest, FromRequestParts, Path, Request, State};
use axum::handler::Handler;
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router, middleware};
use chrono::{DateTime, SecondsFormat, Utc};
use ident::servicio::{
    NuevoUsuario, Origen, Preferencias, SESION_EN_USO, ServicioIdent, SesionIniciada, SesionValida,
    TipoSesion, TipoUsuario,
};
use nucleo::ErrorNucleo;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::{ErrorApi, problema};
use crate::estado::EstadoApp;
use crate::limite::{LimitesPeticiones, limitar};

mod auditoria;
mod gestion;
mod parametros;
mod roles;
pub use auditoria::*;
pub use gestion::*;
pub use parametros::*;
pub use roles::*;

/// Nombre de la cookie de sesión web.
pub const COOKIE_SESION: &str = "amason_sesion";

/// Rutas del módulo, relativas a `/api/v1/ident`. El inicio de sesión lleva límite de peticiones
/// por IP (ADR-0009, QA-01).
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let limite_sesion = middleware::from_fn_with_state(limites.sesion.clone(), limitar);
    Router::new()
        .route(
            "/sesion",
            post(iniciar_sesion.layer(limite_sesion))
                .get(sesion_actual)
                .delete(cerrar_sesion),
        )
        .route("/sesion/renovar", post(renovar_sesion))
        .route("/sesion/cambiar-contrasena", post(cambiar_contrasena))
        .route("/usuarios", post(crear_usuario))
        .route(
            "/usuarios/{id}/restablecer-contrasena",
            post(restablecer_contrasena),
        )
        .merge(gestion::rutas())
        .merge(roles::rutas())
        .merge(auditoria::rutas())
        .merge(parametros::rutas())
}

// ---------------------------------------------------------------------------------------------
// Extractores
// ---------------------------------------------------------------------------------------------

/// Cuerpo JSON. Si no es válido, responde con un problema RFC 9457 en lugar de texto plano.
pub struct Cuerpo<T>(pub T);

impl<S, T> FromRequest<S> for Cuerpo<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Response;

    async fn from_request(peticion: Request, estado: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(peticion, estado).await {
            Ok(Json(valor)) => Ok(Cuerpo(valor)),
            Err(rechazo) if rechazo.status() == StatusCode::PAYLOAD_TOO_LARGE => Err(problema(
                StatusCode::PAYLOAD_TOO_LARGE,
                "demasiado_grande",
                "El cuerpo supera el tamaño máximo permitido",
                None,
            )),
            Err(rechazo) => Err(cuerpo_no_valido(&rechazo)),
        }
    }
}

fn cuerpo_no_valido(rechazo: &JsonRejection) -> Response {
    let (detalle, campo) = match rechazo {
        JsonRejection::JsonSyntaxError(_) => ("El cuerpo no es JSON válido".into(), None),
        JsonRejection::MissingJsonContentType(_) => {
            ("El cuerpo debe enviarse como application/json".into(), None)
        }
        JsonRejection::JsonDataError(error) => {
            let texto = error.body_text();
            let error = texto
                .strip_prefix("Failed to deserialize the JSON body into the target type: ")
                .unwrap_or_default();
            let (ruta, motivo) = error
                .split_once(": ")
                .filter(|(ruta, _)| {
                    !ruta.is_empty()
                        && ruta.bytes().all(|b| {
                            b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'[' | b']')
                        })
                })
                .unwrap_or(("", error));
            let ruta = (!ruta.is_empty() && ruta != ".").then_some(ruta);
            let campo_id = motivo
                .strip_prefix("missing field `")
                .map(|nombre| (nombre, "Falta el campo"))
                .or_else(|| {
                    motivo
                        .strip_prefix("duplicate field `")
                        .map(|nombre| (nombre, "Está repetido el campo"))
                })
                .and_then(|(nombre, detalle)| {
                    nombre.split_once('`').map(|(campo, _)| (campo, detalle))
                });
            if let Some((campo, detalle)) = campo_id {
                let campo = match ruta {
                    Some(ruta) => format!("{ruta}.{campo}"),
                    None => campo.to_owned(),
                };
                (format!("{detalle} «{campo}»"), Some(campo))
            } else if let Some(campo) = ruta {
                let detalle = if motivo.starts_with("invalid type: ") {
                    format!("El campo «{campo}» no tiene el tipo esperado")
                } else {
                    format!("El campo «{campo}» no tiene un valor válido")
                };
                (detalle, Some(campo.to_owned()))
            } else {
                ("El cuerpo JSON no tiene el formato esperado".into(), None)
            }
        }
        _ => ("No se ha podido leer el cuerpo de la petición".into(), None),
    };
    problema(
        StatusCode::UNPROCESSABLE_ENTITY,
        "cuerpo_no_valido",
        &detalle,
        campo,
    )
}

/// Dirección y programa del cliente, para la auditoría.
pub struct DatosCliente {
    pub ip: Option<String>,
    pub agente: Option<String>,
}

impl<S: Send + Sync> FromRequestParts<S> for DatosCliente {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(partes: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        // No se usa `X-Forwarded-For`: cualquiera puede falsificarla. Cuando haya un proxy
        // delante se configurará de forma explícita.
        let ip = partes
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip().to_string());
        let agente = partes
            .headers
            .get(header::USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        Ok(Self { ip, agente })
    }
}

/// Busca el token en `Authorization: Bearer` y, si no está, en la cookie de sesión.
pub(crate) fn token_de(cabeceras: &HeaderMap) -> Option<String> {
    let bearer = cabeceras
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim);
    if let Some(t) = bearer.filter(|t| !t.is_empty()) {
        return Some(t.to_string());
    }
    cabeceras
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|par| par.trim().split_once('='))
        .find(|(nombre, _)| *nombre == COOKIE_SESION)
        .map(|(_, valor)| valor.to_string())
}

/// Sesión comprobada de la petición. Usarlo como argumento de un manejador exige haber iniciado
/// sesión; si no, la respuesta es 401.
pub struct SesionActual {
    pub sesion: SesionValida,
}

impl SesionActual {
    /// Rechaza la operación si el usuario aún no ha cambiado su contraseña inicial.
    pub(crate) fn exigir_contrasena_cambiada(&self) -> Result<(), ErrorApi> {
        if self.sesion.debe_cambiar_clave {
            Err(ErrorApi(ErrorNucleo::Conflicto(
                "antes de continuar debes cambiar la contraseña inicial".into(),
            )))
        } else {
            Ok(())
        }
    }
}

impl FromRequestParts<EstadoApp> for SesionActual {
    type Rejection = ErrorApi;

    async fn from_request_parts(
        partes: &mut Parts,
        estado: &EstadoApp,
    ) -> Result<Self, Self::Rejection> {
        let token = token_de(&partes.headers).ok_or(ErrorNucleo::NoAutenticado)?;
        let sesion = servicio(estado).validar_sesion(&token, Utc::now()).await?;
        // Quién hace la petición, por si termina en una lectura denegada (crate::denegados).
        if let Some(ranura) = partes.extensions.get::<crate::denegados::RanuraActor>() {
            ranura.anotar(sesion.sujeto.usuario_id);
        }
        Ok(Self { sesion })
    }
}

pub(crate) fn servicio(estado: &EstadoApp) -> ServicioIdent {
    ServicioIdent::new(estado.pool.clone())
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Clase de sesión que se pide al entrar.
#[derive(Debug, Clone, Copy, Default, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoSesionApi {
    /// Navegador: la sesión viaja en una cookie.
    #[default]
    Web,
    /// Aplicación móvil o de escritorio: la sesión viaja en un token renovable.
    Aplicacion,
}

impl From<TipoSesionApi> for TipoSesion {
    fn from(t: TipoSesionApi) -> Self {
        match t {
            TipoSesionApi::Web => TipoSesion::Web,
            TipoSesionApi::Aplicacion => TipoSesion::Aplicacion,
        }
    }
}

/// Credenciales para iniciar sesión.
#[derive(Deserialize, ToSchema)]
pub struct PeticionSesion {
    /// Correo corporativo, o correo del cliente o del comercio.
    #[schema(example = "ana.ruiz@amason.example")]
    pub correo: String,
    #[schema(format = Password)]
    pub contrasena: String,
    /// Por defecto, `web`.
    #[serde(default)]
    pub tipo: TipoSesionApi,
    /// «Mantener la sesión iniciada» (RF-152). En web, con `true` la sesión dura como la de la
    /// aplicación y la cookie sobrevive al cierre del navegador; con `false` (o sin el campo) dura
    /// 8 horas y la cookie se borra al cerrarlo. En la aplicación lo aplica el propio equipo.
    #[serde(default)]
    pub mantener: bool,
    /// Identificador al azar que la aplicación guarda en el equipo (16 a 128 caracteres). Quien
    /// vuelve a entrar desde el mismo equipo sustituye su sesión anterior en lugar de recibir 409
    /// `sesion_en_uso` (RF-151). Opcional.
    #[serde(default)]
    pub equipo: Option<String>,
}

/// Usuario de la sesión.
#[derive(Debug, Serialize, ToSchema)]
pub struct UsuarioSesion {
    /// Identificador, como texto.
    pub id: String,
    pub nombre_visible: String,
}

/// Sesión recién iniciada o renovada.
#[derive(Serialize, ToSchema)]
pub struct RespuestaSesion {
    pub usuario: UsuarioSesion,
    /// Si es `true`, solo se permite consultar o cerrar la sesión y cambiar la contraseña.
    pub debe_cambiar_contrasena: bool,
    /// Caducidad en UTC (ISO 8601).
    pub expira_en: String,
    /// Token de la aplicación. En sesiones web no se envía: va en la cookie.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    /// Al iniciar sesión, lo mismo que devolvería `GET /ident/sesion` (roles y permisos), para
    /// que la aplicación no tenga que pedirlo aparte (RNF-03). No se envía al renovar el token.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sesion: Option<RespuestaSesionActual>,
}

/// Rol que tiene el usuario, opcionalmente en un departamento.
#[derive(Debug, Serialize, ToSchema)]
pub struct RolSesion {
    pub rol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub departamento: Option<String>,
}

/// Quién ha iniciado sesión y con qué roles.
#[derive(Debug, Serialize, ToSchema)]
pub struct RespuestaSesionActual {
    pub usuario: UsuarioSesion,
    pub correo: String,
    pub roles: Vec<RolSesion>,
    pub es_superadministrador: bool,
    pub debe_cambiar_contrasena: bool,
    /// Permisos que tiene ahora (códigos `modulo.dato_accion`, ordenados), para que la interfaz
    /// enseñe solo lo que puede usar. El servidor vuelve a comprobarlos en cada operación. Al
    /// superadministrador se le envía el catálogo entero.
    pub permisos: Vec<String>,
}

/// Cambio de la contraseña propia.
#[derive(Deserialize, ToSchema)]
pub struct PeticionCambioContrasena {
    #[schema(format = Password)]
    pub contrasena_actual: String,
    /// Entre 10 y 128 caracteres, distinta del correo y sin espacios al principio ni al final.
    #[schema(format = Password)]
    pub contrasena_nueva: String,
}

/// Clase de usuario.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoUsuarioApi {
    Interno,
    Cliente,
    Comercio,
}

impl From<TipoUsuarioApi> for TipoUsuario {
    fn from(t: TipoUsuarioApi) -> Self {
        match t {
            TipoUsuarioApi::Interno => TipoUsuario::Interno,
            TipoUsuarioApi::Cliente => TipoUsuario::Cliente,
            TipoUsuarioApi::Comercio => TipoUsuario::Comercio,
        }
    }
}

/// Alta de un usuario con su rol inicial.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoUsuario {
    #[schema(example = "luis.mora@amason.example")]
    pub correo: String,
    pub nombre_visible: String,
    pub tipo: TipoUsuarioApi,
    /// Código del rol inicial.
    #[schema(example = "VENTAS")]
    pub rol: String,
    /// Código del departamento en el que tendrá el rol.
    #[schema(example = "VENT")]
    pub departamento: Option<String>,
    /// El usuario tendrá que cambiarla en su primer acceso.
    #[schema(format = Password)]
    pub contrasena_inicial: String,
    /// Crear ya el buzón de correo de la cuenta (hoja del cliente, bloque 5). Solo para cuentas
    /// internas y con `correo.cuentas_gestionar`. Sin el campo, se crea si quien da el alta
    /// puede; con `true` y sin permiso, 403 y no se crea la cuenta; con `false`, el buzón se crea
    /// la primera vez que haga falta (RF-95).
    #[serde(default)]
    pub crear_buzon: Option<bool>,
}

/// Cuenta recién creada.
#[derive(Debug, Serialize, ToSchema)]
pub struct RespuestaUsuarioCreado {
    /// Identificador, como texto.
    pub id: String,
    /// Buzón de correo creado con la cuenta, si se ha creado.
    pub buzon: Option<crate::correo::BuzonPersonalApi>,
    /// Por qué no se ha podido crear el buzón que tocaba (la cuenta sí queda creada).
    pub aviso_buzon: Option<String>,
}

/// Recurso recién creado.
#[derive(Debug, Serialize, ToSchema)]
pub struct RespuestaCreado {
    /// Identificador, como texto.
    pub id: String,
}

/// Contraseña nueva que fija administración.
#[derive(Deserialize, ToSchema)]
pub struct PeticionRestablecer {
    #[schema(format = Password)]
    pub contrasena_nueva: String,
}

// ---------------------------------------------------------------------------------------------
// Cookie de sesión
// ---------------------------------------------------------------------------------------------

/// Cookie de sesión. Sin `segundos`, es de sesión del navegador: se borra al cerrarlo (RF-152).
fn cookie(valor: &str, segundos: Option<i64>, segura: bool) -> Option<HeaderValue> {
    let mut texto = format!("{COOKIE_SESION}={valor}; Path=/api; HttpOnly; SameSite=Strict");
    if let Some(segundos) = segundos {
        texto.push_str(&format!("; Max-Age={}", segundos.max(0)));
    }
    if segura {
        texto.push_str("; Secure");
    }
    HeaderValue::from_str(&texto).ok()
}

fn respuesta_de_sesion(
    sesion: SesionIniciada,
    actual: Option<RespuestaSesionActual>,
    tipo: TipoSesion,
    mantener: bool,
    ahora: DateTime<Utc>,
    cookies_seguras: bool,
) -> Response {
    let es_web = tipo == TipoSesion::Web;
    let cuerpo = RespuestaSesion {
        usuario: UsuarioSesion {
            id: sesion.usuario_id.to_string(),
            nombre_visible: sesion.nombre_visible.clone(),
        },
        debe_cambiar_contrasena: sesion.debe_cambiar_clave,
        expira_en: sesion
            .expira_en
            .to_rfc3339_opts(SecondsFormat::Millis, true),
        token: (!es_web).then(|| sesion.token.clone()),
        sesion: actual,
    };
    let mut respuesta = Json(cuerpo).into_response();
    let cabeceras = respuesta.headers_mut();
    // Ni la sesión ni el token deben quedar en cachés intermedias.
    cabeceras.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    if es_web {
        let segundos = mantener.then(|| (sesion.expira_en - ahora).num_seconds());
        if let Some(valor) = cookie(&sesion.token, segundos, cookies_seguras) {
            cabeceras.insert(header::SET_COOKIE, valor);
        }
    }
    respuesta
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Inicia sesión con correo y contraseña.
///
/// La respuesta de error es siempre la misma, exista o no la cuenta y esté o no bloqueada. Tras
/// cinco fallos seguidos la cuenta se bloquea quince minutos.
///
/// Una cuenta solo puede estar abierta en un equipo a la vez (parámetro `ident.sesion_unica`): con
/// la contraseña correcta, si la cuenta tiene otra sesión usada en los últimos minutos
/// (`ident.sesion_minutos_inactividad`, 5 por defecto), responde 409 con el código
/// `sesion_en_uso`. Las sesiones que llevan más tiempo sin usarse se cierran y se entra.
#[utoipa::path(
    post,
    path = "/api/v1/ident/sesion",
    tag = "ident",
    request_body = PeticionSesion,
    responses(
        (status = 200, description = "Sesión iniciada. En sesiones web, la cookie `amason_sesion` va en `Set-Cookie`", body = RespuestaSesion),
        (status = 401, description = "Correo o contraseña incorrectos", body = crate::error::Problema),
        (status = 409, description = "La cuenta ya está abierta en otro equipo (código `sesion_en_uso`)", body = crate::error::Problema),
        (status = 422, description = "JSON o tipo de contenido no válidos", body = crate::error::Problema),
        (status = 429, description = "Demasiados intentos desde la misma IP (**[PROVISIONAL]** por defecto, 10 por minuto); `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn iniciar_sesion(
    State(estado): State<EstadoApp>,
    cliente: DatosCliente,
    Cuerpo(peticion): Cuerpo<PeticionSesion>,
) -> Response {
    let tipo: TipoSesion = peticion.tipo.into();
    let ahora = Utc::now();
    let origen = Origen {
        tipo,
        ip: cliente.ip.as_deref(),
        agente: cliente.agente.as_deref(),
    };
    match servicio(&estado)
        .iniciar_sesion_con(
            &peticion.correo,
            &peticion.contrasena,
            origen,
            Preferencias {
                mantener: peticion.mantener,
                equipo: peticion.equipo.as_deref(),
            },
            ahora,
        )
        .await
    {
        Ok(sesion) => {
            // Si no se pudiera leer, la aplicación lo pide luego con GET /ident/sesion.
            let actual = match servicio(&estado).validar_sesion(&sesion.token, ahora).await {
                Ok(valida) => respuesta_sesion_actual(&estado, valida).await.ok(),
                Err(_) => None,
            };
            respuesta_de_sesion(
                sesion,
                actual,
                tipo,
                peticion.mantener,
                ahora,
                estado.cookies_seguras,
            )
        }
        Err(ErrorNucleo::NoAutenticado) => problema(
            StatusCode::UNAUTHORIZED,
            "credenciales_no_validas",
            "Correo o contraseña incorrectos.",
            None,
        ),
        Err(ErrorNucleo::Conflicto(motivo)) if motivo == SESION_EN_USO => problema(
            StatusCode::CONFLICT,
            SESION_EN_USO,
            "Esta cuenta ya está abierta en otro equipo y solo puede usarla una persona a la vez. \
             Cierra la sesión en ese equipo o, si se quedó abierta sin usar, espera unos minutos \
             y vuelve a intentarlo.",
            None,
        ),
        Err(otro) => ErrorApi(otro).into_response(),
    }
}

/// Devuelve quién ha iniciado sesión y con qué roles.
#[utoipa::path(
    get,
    path = "/api/v1/ident/sesion",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Sesión vigente", body = RespuestaSesionActual),
        (status = 401, description = "Sin sesión, caducada o cerrada", body = crate::error::Problema)
    )
)]
pub async fn sesion_actual(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<RespuestaSesionActual>, ErrorApi> {
    Ok(Json(respuesta_sesion_actual(&estado, actual.sesion).await?))
}

/// Quién es, sus roles y sus permisos, a partir de una sesión ya comprobada.
async fn respuesta_sesion_actual(
    estado: &EstadoApp,
    s: SesionValida,
) -> Result<RespuestaSesionActual, ErrorApi> {
    let permisos = servicio(estado).permisos_efectivos(&s.sujeto).await?;
    Ok(RespuestaSesionActual {
        usuario: UsuarioSesion {
            id: s.sujeto.usuario_id.to_string(),
            nombre_visible: s.nombre_visible,
        },
        correo: s.login,
        es_superadministrador: s.sujeto.es_superadministrador(),
        roles: s
            .sujeto
            .roles
            .into_iter()
            .map(|r| RolSesion {
                rol: r.rol,
                departamento: r.departamento,
            })
            .collect(),
        debe_cambiar_contrasena: s.debe_cambiar_clave,
        permisos,
    })
}

/// Cierra la sesión y borra la cookie. No falla si ya estaba cerrada.
#[utoipa::path(
    delete,
    path = "/api/v1/ident/sesion",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses((status = 204, description = "Sesión cerrada"))
)]
pub async fn cerrar_sesion(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
) -> Result<Response, ErrorApi> {
    if let Some(token) = token_de(&cabeceras) {
        servicio(&estado).cerrar_sesion(&token, Utc::now()).await?;
    }
    let mut respuesta = StatusCode::NO_CONTENT.into_response();
    if let Some(valor) = cookie("", Some(0), estado.cookies_seguras) {
        respuesta.headers_mut().insert(header::SET_COOKIE, valor);
    }
    Ok(respuesta)
}

/// Cambia el token de la aplicación por uno nuevo y alarga la sesión.
///
/// El token anterior deja de valer. Si alguien lo vuelve a presentar, la sesión se revoca.
#[utoipa::path(
    post,
    path = "/api/v1/ident/sesion/renovar",
    tag = "ident",
    security(("token_bearer" = [])),
    responses(
        (status = 200, description = "Token nuevo", body = RespuestaSesion),
        (status = 401, description = "Token no válido, caducado o de una sesión web", body = crate::error::Problema)
    )
)]
pub async fn renovar_sesion(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
) -> Result<Response, ErrorApi> {
    let token = token_de(&cabeceras).ok_or(ErrorNucleo::NoAutenticado)?;
    let ahora = Utc::now();
    let sesion = servicio(&estado).renovar_sesion(&token, ahora).await?;
    Ok(respuesta_de_sesion(
        sesion,
        None,
        TipoSesion::Aplicacion,
        true,
        ahora,
        estado.cookies_seguras,
    ))
}

/// Cambia la contraseña propia y cierra las demás sesiones del usuario.
///
/// Si era la contraseña inicial, es su primera entrada de verdad: recibe una sola vez la
/// bienvenida (18 dic 2026), el trabajador en su buzón corporativo y el cliente o el comercio en
/// la aplicación y en su correo (RN-20).
#[utoipa::path(
    post,
    path = "/api/v1/ident/sesion/cambiar-contrasena",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionCambioContrasena,
    responses(
        (status = 204, description = "Contraseña cambiada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 422, description = "La actual no es correcta o la nueva no cumple la política", body = crate::error::Problema)
    )
)]
pub async fn cambiar_contrasena(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionCambioContrasena>,
) -> Result<StatusCode, ErrorApi> {
    let era_inicial = servicio(&estado)
        .cambiar_clave(
            &actual.sesion,
            &peticion.contrasena_actual,
            &peticion.contrasena_nueva,
            Utc::now(),
        )
        .await?;
    if era_inicial {
        dar_bienvenida(&estado, actual.sesion.sujeto.usuario_id).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Da la bienvenida con los módulos que estén activos. Un fallo no deshace el cambio de
/// contraseña, que ya está hecho: queda en el registro del servidor.
async fn dar_bienvenida(estado: &EstadoApp, usuario_id: u64) {
    if estado.modulo_activo(::correo::CODIGO)
        && let Err(e) = ::correo::servicio::ServicioCorreo::new(estado.pool.clone())
            .dar_bienvenida(usuario_id)
            .await
    {
        tracing::warn!(usuario_id, error = %e, "no se ha podido dejar el correo de bienvenida");
    }
    if estado.modulo_activo(::notif::CODIGO) {
        match ::notif::servicio::ServicioNotif::new(estado.pool.clone())
            .dar_bienvenida(usuario_id)
            .await
        {
            Ok(Some(_)) => ::notif::interfaz::anunciar(&estado.eventos, &[usuario_id]),
            Ok(None) => {}
            Err(e) => {
                tracing::warn!(usuario_id, error = %e, "no se ha podido dar la bienvenida");
            }
        }
    }
}

/// Da de alta un usuario con su rol inicial (permiso `ident.usuarios_crear`).
///
/// Administración puede hacerlo en cualquier departamento y jefatura solo en el suyo. El usuario
/// tendrá que cambiar la contraseña en su primer acceso. Con una cuenta interna, quien tiene
/// `correo.cuentas_gestionar` crea a la vez su buzón de correo (hoja del cliente, bloque 5).
#[utoipa::path(
    post,
    path = "/api/v1/ident/usuarios",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoUsuario,
    responses(
        (status = 201, description = "Usuario creado", body = RespuestaUsuarioCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso para esa alta, o para crear el buzón pedido", body = crate::error::Problema),
        (status = 409, description = "El correo ya existe, o falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Dato no válido", body = crate::error::Problema)
    )
)]
pub async fn crear_usuario(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoUsuario>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let actor = &actual.sesion.sujeto;
    let interna = matches!(peticion.tipo, TipoUsuarioApi::Interno);
    let correo_activo = estado.modulo_activo(::correo::CODIGO);
    let correo = ::correo::servicio::ServicioCorreo::new(estado.pool.clone());
    // Con el buzón pedido expresamente, todo se comprueba antes de crear la cuenta.
    let crear_buzon = match peticion.crear_buzon {
        Some(true) => {
            if !interna {
                return Err(ErrorNucleo::validacion(
                    "crear_buzon",
                    "solo las cuentas de empleado tienen buzón corporativo",
                )
                .into());
            }
            if !correo_activo {
                return Err(ErrorNucleo::validacion(
                    "crear_buzon",
                    "el correo no está activo en este servidor",
                )
                .into());
            }
            correo.exigir_gestion_de_buzones(actor).await?;
            true
        }
        Some(false) => false,
        None => interna && correo_activo && correo.puede_gestionar_buzones(actor).await?,
    };
    let id = servicio(&estado)
        .crear_usuario(
            actor,
            &NuevoUsuario {
                login: &peticion.correo,
                nombre_visible: &peticion.nombre_visible,
                tipo: peticion.tipo.into(),
                rol: &peticion.rol,
                departamento: peticion.departamento.as_deref(),
                clave_inicial: &peticion.contrasena_inicial,
            },
        )
        .await
        .map_err(|e| match e {
            // El dominio llama «login» y «contrasena» a lo que el contrato llama «correo» y
            // «contrasena_inicial» (ADR-0010: `campo` es el de la petición).
            ErrorNucleo::Validacion { campo, mensaje } if campo == "login" => {
                ErrorNucleo::validacion("correo", mensaje)
            }
            ErrorNucleo::Validacion { campo, mensaje } if campo == "contrasena" => {
                ErrorNucleo::validacion("contrasena_inicial", mensaje)
            }
            otro => otro,
        })?;
    // La cuenta ya está creada: si el buzón falla, se dice y se puede crear después.
    let (buzon, aviso_buzon) = if crear_buzon {
        match correo.crear_buzon_personal(actor, id).await {
            Ok(b) => (Some(b.into()), None),
            Err(e) => {
                tracing::warn!(usuario_id = id, error = %e, "cuenta creada sin buzón");
                (None, Some(e.to_string()))
            }
        }
    } else {
        (None, None)
    };
    let cuerpo = RespuestaUsuarioCreado {
        id: id.to_string(),
        buzon,
        aviso_buzon,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Administración fija una contraseña nueva a un usuario (permiso
/// `ident.contrasenas_restablecer`). Se cierran las sesiones del usuario, que tendrá que
/// cambiarla al entrar.
#[utoipa::path(
    post,
    path = "/api/v1/ident/usuarios/{id}/restablecer-contrasena",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del usuario")),
    request_body = PeticionRestablecer,
    responses(
        (status = 204, description = "Contraseña restablecida"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El usuario no existe", body = crate::error::Problema),
        (status = 422, description = "La contraseña no cumple la política", body = crate::error::Problema)
    )
)]
pub async fn restablecer_contrasena(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionRestablecer>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    // Un identificador que no es un número no puede existir: 404, no 400.
    let id: u64 = id
        .parse()
        .map_err(|_| ErrorNucleo::NoEncontrado("usuario".into()))?;
    servicio(&estado)
        .restablecer_clave(
            &actual.sesion.sujeto,
            id,
            &peticion.contrasena_nueva,
            Utc::now(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cabeceras(pares: &[(header::HeaderName, &str)]) -> HeaderMap {
        let mut c = HeaderMap::new();
        for (nombre, valor) in pares {
            c.append(
                nombre.clone(),
                HeaderValue::from_str(valor).expect("cabecera"),
            );
        }
        c
    }

    #[test]
    fn token_de_bearer_o_de_cookie() {
        assert_eq!(token_de(&HeaderMap::new()), None);
        assert_eq!(
            token_de(&cabeceras(&[(header::AUTHORIZATION, "Bearer abc")])).as_deref(),
            Some("abc")
        );
        assert_eq!(
            token_de(&cabeceras(&[(
                header::COOKIE,
                "otra=1; amason_sesion=xyz; mas=2"
            )]))
            .as_deref(),
            Some("xyz")
        );
        // La cabecera de autorización tiene prioridad; un esquema distinto no cuenta.
        assert_eq!(
            token_de(&cabeceras(&[
                (header::AUTHORIZATION, "Bearer abc"),
                (header::COOKIE, "amason_sesion=xyz"),
            ]))
            .as_deref(),
            Some("abc")
        );
        assert_eq!(
            token_de(&cabeceras(&[(header::AUTHORIZATION, "Basic abc")])),
            None
        );
        assert_eq!(
            token_de(&cabeceras(&[(header::COOKIE, "amason_sesion_falsa=xyz")])),
            None
        );
    }

    #[test]
    fn atributos_de_la_cookie() {
        let c = cookie("tok", Some(60), true).expect("cookie");
        let c = c.to_str().expect("texto");
        assert_eq!(
            c,
            "amason_sesion=tok; Path=/api; HttpOnly; SameSite=Strict; Max-Age=60; Secure"
        );
        let local = cookie("", Some(-5), false).expect("cookie");
        assert_eq!(
            local.to_str().expect("texto"),
            "amason_sesion=; Path=/api; HttpOnly; SameSite=Strict; Max-Age=0"
        );
        // Sin «Mantener la sesión iniciada»: cookie de sesión del navegador (RF-152).
        let sin_mantener = cookie("tok", None, true).expect("cookie");
        assert_eq!(
            sin_mantener.to_str().expect("texto"),
            "amason_sesion=tok; Path=/api; HttpOnly; SameSite=Strict; Secure"
        );
    }
}
