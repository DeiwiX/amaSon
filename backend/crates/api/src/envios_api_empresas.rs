//! Rutas HTTP de la API de Logística para empresas (RL2 §3, §6.5) **[PROPUESTA · RL2]**
//! **[PROVISIONAL · PI-121, PI-123]**. Se montan dentro de `/api/v1/envios`.
//!
//! - `/credenciales-api`: Logística emite, lista y revoca credenciales (con sesión).
//! - `/externo/...`: lo que usa la empresa con su clave en la cabecera `X-Api-Key`, sin sesión.
//!
//! Solo en la red local, como el resto del servidor (RNF-18). Las reglas están en
//! [`envios::api_empresas`].

use axum::extract::FromRequestParts;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, handler::Handler, middleware};
use envios::api_empresas::{CredencialApi, EmpresaApi};
use envios::particulares::NuevoEnvioParticular;
use envios::servicio::ServicioEnvios;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::envios_particulares::{
    ConsultaPagina, DireccionNuevaApi, FichaEnvioApi, PaginaEnvios, PeticionEnvioApi, pagina,
};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};

/// Cabecera con la clave de la API.
pub const CABECERA_CLAVE: &str = "x-api-key";

/// Rutas de la API para empresas, relativas a `/api/v1/envios`.
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let limite = || middleware::from_fn_with_state(limites.seguimiento.clone(), limitar);
    Router::new()
        .route(
            "/credenciales-api",
            get(listar_credenciales).post(emitir_credencial),
        )
        .route(
            "/credenciales-api/{id}/revocacion",
            post(revocar_credencial),
        )
        .route(
            "/externo/envios",
            get(listar_envios_externo.layer(limite()))
                .post(contratar_envio_externo.layer(limite())),
        )
        .route(
            "/externo/envios/{codigo_seguimiento}",
            get(consultar_envio_externo.layer(limite())),
        )
}

fn servicio(estado: &EstadoApp) -> ServicioEnvios {
    ServicioEnvios::new(estado.pool.clone())
}

fn instante(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// Empresa autenticada con la clave de `X-Api-Key`. Se comprueba antes de leer el cuerpo: sin
/// clave válida la respuesta es siempre 401.
pub struct Empresa(pub EmpresaApi);

impl FromRequestParts<EstadoApp> for Empresa {
    type Rejection = ErrorApi;

    async fn from_request_parts(
        partes: &mut Parts,
        estado: &EstadoApp,
    ) -> Result<Self, Self::Rejection> {
        let clave = partes
            .headers
            .get(CABECERA_CLAVE)
            .and_then(|v| v.to_str().ok())
            .ok_or(ErrorApi(ErrorNucleo::NoAutenticado))?;
        Ok(Empresa(
            servicio(estado).autenticar_empresa(clave.trim()).await?,
        ))
    }
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Credencial de la API (sin la clave).
#[derive(Debug, Serialize, ToSchema)]
pub struct CredencialApiApi {
    pub id: String,
    pub cliente_id: String,
    pub nombre: String,
    /// Primeros 8 caracteres de la clave, para reconocerla.
    pub prefijo: String,
    /// `activa` o `revocada`.
    pub estado: String,
    pub ultimo_uso_en: Option<String>,
    pub creado_en: String,
    pub revocada_en: Option<String>,
}

impl From<CredencialApi> for CredencialApiApi {
    fn from(c: CredencialApi) -> Self {
        Self {
            id: c.id.to_string(),
            cliente_id: c.cliente_id.to_string(),
            nombre: c.nombre,
            prefijo: c.prefijo,
            estado: c.estado,
            ultimo_uso_en: c.ultimo_uso_en.map(instante),
            creado_en: instante(c.creado_en),
            revocada_en: c.revocada_en.map(instante),
        }
    }
}

/// Credencial recién emitida: la clave solo se enseña esta vez.
#[derive(Debug, Serialize, ToSchema)]
pub struct CredencialEmitidaApi {
    pub credencial: CredencialApiApi,
    /// Clave para la cabecera `X-Api-Key`. Guárdala: no se puede volver a consultar.
    pub clave: String,
}

/// Datos de una credencial nueva.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCredencial {
    /// Empresa cliente, con cuenta del portal.
    pub cliente_id: String,
    /// Para qué la usa (hasta 100 caracteres).
    #[schema(example = "ERP de la tienda")]
    pub nombre: String,
}

/// Filtro de credenciales.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaCredenciales {
    /// Solo las de este cliente.
    pub cliente_id: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Credenciales (Logística)
// ---------------------------------------------------------------------------------------------

/// Credenciales de la API para empresas, sin las claves (permiso `envios.credenciales_api_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/envios/credenciales-api",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaCredenciales),
    responses(
        (status = 200, description = "Credenciales", body = [CredencialApiApi]),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn listar_credenciales(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaCredenciales>,
) -> Result<Json<Vec<CredencialApiApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let cliente_id = match c.cliente_id.as_deref() {
        Some(t) => match t.parse() {
            Ok(id) => Some(id),
            Err(_) => return Ok(Json(Vec::new())),
        },
        None => None,
    };
    let lista = servicio(&estado)
        .listar_credenciales(&actual.sesion.sujeto, cliente_id)
        .await?;
    Ok(Json(lista.into_iter().map(Into::into).collect()))
}

/// Emite una credencial para una empresa cliente con cuenta del portal, tras aprobar su
/// expediente (permiso `envios.credenciales_api_gestionar`; PI-123). La clave se enseña una vez.
#[utoipa::path(
    post,
    path = "/api/v1/envios/credenciales-api",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionCredencial,
    responses(
        (status = 201, description = "Credencial emitida, con su clave", body = CredencialEmitidaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "El cliente no tiene cuenta del portal o ya tiene 5 credenciales activas", body = crate::error::Problema),
        (status = 422, description = "Cliente o nombre no válidos", body = crate::error::Problema)
    )
)]
pub async fn emitir_credencial(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionCredencial>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let cliente_id = p.cliente_id.parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            "cliente_id",
            "no es un cliente de alta",
        ))
    })?;
    let emitida = servicio(&estado)
        .emitir_credencial(&actual.sesion.sujeto, cliente_id, &p.nombre)
        .await?;
    let cuerpo = CredencialEmitidaApi {
        credencial: emitida.credencial.into(),
        clave: emitida.clave,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Revoca una credencial: deja de valer al momento (permiso `envios.credenciales_api_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/envios/credenciales-api/{id}/revocacion",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la credencial")),
    responses(
        (status = 200, description = "Credencial revocada", body = CredencialApiApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba revocada", body = crate::error::Problema)
    )
)]
pub async fn revocar_credencial(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<CredencialApiApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("credencial".into())))?;
    let c = servicio(&estado)
        .revocar_credencial(&actual.sesion.sujeto, id)
        .await?;
    Ok(Json(c.into()))
}

// ---------------------------------------------------------------------------------------------
// API externa (empresas, con clave)
// ---------------------------------------------------------------------------------------------

/// Contrata un envío para la empresa de la clave, igual que en el portal (etiqueta `particular`):
/// recogida, destinatario, destino, tipo y peso. Solo en la red local (RNF-18).
#[utoipa::path(
    post,
    path = "/api/v1/envios/externo/envios",
    tag = "envios",
    security(("clave_api" = [])),
    request_body = PeticionEnvioApi,
    responses(
        (status = 201, description = "Envío contratado", body = FichaEnvioApi),
        (status = 401, description = "Sin clave o clave no válida", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos; `campo` dice cuál", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn contratar_envio_externo(
    State(estado): State<EstadoApp>,
    Empresa(empresa): Empresa,
    Cuerpo(p): Cuerpo<PeticionEnvioApi>,
) -> Result<Response, ErrorApi> {
    let direccion_recogida_id = p
        .direccion_recogida_id
        .as_deref()
        .map(|t| {
            t.parse().map_err(|_| {
                ErrorApi(ErrorNucleo::validacion(
                    "direccion_recogida_id",
                    "no es una de tus direcciones",
                ))
            })
        })
        .transpose()?;
    let ficha = servicio(&estado)
        .contratar_envio_api(
            &empresa,
            &NuevoEnvioParticular {
                tipo_paquete: &p.tipo_paquete,
                peso_g: p.peso_g,
                direccion_recogida_id,
                recogida_nueva: p.recogida.as_ref().map(DireccionNuevaApi::datos),
                destinatario_nombre: &p.destinatario.nombre,
                destinatario_telefono: p.destinatario.telefono.as_deref(),
                destinatario_email: p.destinatario.email.as_deref(),
                destino: p.destino.datos(),
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(FichaEnvioApi::from(ficha))).into_response())
}

/// Envíos de la empresa de la clave, del más reciente al más antiguo.
#[utoipa::path(
    get,
    path = "/api/v1/envios/externo/envios",
    tag = "envios",
    security(("clave_api" = [])),
    params(ConsultaPagina),
    responses(
        (status = 200, description = "Página de envíos propios", body = PaginaEnvios),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin clave o clave no válida", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn listar_envios_externo(
    State(estado): State<EstadoApp>,
    Empresa(empresa): Empresa,
    Consulta(c): Consulta<ConsultaPagina>,
) -> Result<Json<PaginaEnvios>, ErrorApi> {
    let p = servicio(&estado)
        .listar_envios_api(&empresa, c.pagina.unwrap_or(1), c.tam.unwrap_or(50))
        .await?;
    Ok(Json(pagina(p)))
}

/// Un envío de la empresa de la clave, con su historial.
#[utoipa::path(
    get,
    path = "/api/v1/envios/externo/envios/{codigo_seguimiento}",
    tag = "envios",
    security(("clave_api" = [])),
    params(("codigo_seguimiento" = String, Path, description = "Código de seguimiento (AMS-2026-000123)")),
    responses(
        (status = 200, description = "Envío con su historial", body = FichaEnvioApi),
        (status = 401, description = "Sin clave o clave no válida", body = crate::error::Problema),
        (status = 404, description = "No existe o no es de la empresa", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn consultar_envio_externo(
    State(estado): State<EstadoApp>,
    Empresa(empresa): Empresa,
    Path(codigo): Path<String>,
) -> Result<Json<FichaEnvioApi>, ErrorApi> {
    let ficha = servicio(&estado)
        .consultar_envio_api(&empresa, codigo.trim())
        .await?;
    Ok(Json(ficha.into()))
}
