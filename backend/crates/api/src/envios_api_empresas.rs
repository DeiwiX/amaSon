//! Rutas HTTP de la API para empresas (RF-147, RL2 §3, §6.5) **[PROPUESTA · RL2]**
//! **[PROVISIONAL · PI-121, PI-123]**, dentro de `/api/v1/envios`. Rescatado de la PR 100.
//!
//! - `/credenciales-api`: Logística emite, lista y revoca claves (con sesión).
//! - `/externo/envios…`: lo que usa la empresa con su clave en la cabecera `X-Api-Key`, sin
//!   sesión. Son los mismos envíos directos que «Mis envíos» (RF-145), con la cuenta del portal
//!   de la empresa.
//!
//! Solo en la red local, como el resto del servidor (RNF-18). Las reglas están en
//! [`envios::api_empresas`] y [`envios::directos`].

use axum::extract::{FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, handler::Handler, middleware};
use envios::api_empresas::{CredencialApi, EmpresaApi};
use envios::servicio::ServicioEnvios;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::envios_directos::{
    ConsultaMisEnvios, FichaEnvioDirectoApi, PaginaEnviosDirectos, PeticionCancelacionEnvio,
    PeticionEnvioDirecto, id_de,
};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};

/// Cabecera con la clave de la API.
pub const CABECERA_CLAVE: &str = "x-api-key";

/// Rutas relativas a `/api/v1/envios`.
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    // Lo que entra con clave lleva el mismo límite por IP que el seguimiento público.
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
            "/externo/envios/{id}",
            get(consultar_envio_externo.layer(limite())),
        )
        .route(
            "/externo/envios/{id}/pago",
            post(pagar_envio_externo.layer(limite())),
        )
        .route(
            "/externo/envios/{id}/cancelacion",
            post(cancelar_envio_externo.layer(limite())),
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
    #[schema(example = "ERP de la tienda")]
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

/// Credencial recién emitida: la clave sale aquí una sola vez.
#[derive(Debug, Serialize, ToSchema)]
pub struct CredencialEmitidaApi {
    #[serde(flatten)]
    pub credencial: CredencialApiApi,
    /// La clave en claro. No se vuelve a enseñar: guárdala en un sitio seguro.
    pub clave: String,
}

/// Petición para emitir una clave.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCredencial {
    /// Cliente de alta con cuenta del portal.
    pub cliente_id: String,
    #[schema(example = "ERP de la tienda")]
    pub nombre: String,
}

/// Filtro del listado de credenciales.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaCredenciales {
    /// Solo las de este cliente.
    pub cliente_id: Option<String>,
}

fn cliente_id(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .trim()
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::validacion("cliente_id", "no es un cliente")))
}

// ---------------------------------------------------------------------------------------------
// Claves (Logística, con sesión)
// ---------------------------------------------------------------------------------------------

/// Claves de la API, de un cliente o de todos (permiso `envios.credenciales_api_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/envios/credenciales-api",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaCredenciales),
    responses(
        (status = 200, description = "Credenciales, sin las claves", body = [CredencialApiApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Cliente no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_credenciales(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaCredenciales>,
) -> Result<Json<Vec<CredencialApiApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let cliente = c.cliente_id.as_deref().map(cliente_id).transpose()?;
    let lista = servicio(&estado)
        .listar_credenciales(&actual.sesion.sujeto, cliente)
        .await?;
    Ok(Json(lista.into_iter().map(Into::into).collect()))
}

/// Emite una clave para una empresa cliente de alta con cuenta del portal (permiso
/// `envios.credenciales_api_gestionar`; **[PROVISIONAL · PI-123]**). La clave se enseña solo en
/// esta respuesta; como mucho 5 activas por empresa.
#[utoipa::path(
    post,
    path = "/api/v1/envios/credenciales-api",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionCredencial,
    responses(
        (status = 201, description = "Clave emitida", body = CredencialEmitidaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Sin cuenta del portal o con 5 claves activas", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn emitir_credencial(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionCredencial>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let emitida = servicio(&estado)
        .emitir_credencial(&actual.sesion.sujeto, cliente_id(&p.cliente_id)?, &p.nombre)
        .await?;
    let cuerpo = CredencialEmitidaApi {
        credencial: emitida.credencial.into(),
        clave: emitida.clave,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Revoca una clave: deja de valer al momento y no se borra (RNF-08).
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
    let id: u64 = id
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("credencial".into())))?;
    let c = servicio(&estado)
        .revocar_credencial(&actual.sesion.sujeto, id)
        .await?;
    Ok(Json(c.into()))
}

// ---------------------------------------------------------------------------------------------
// Envíos de la empresa (con clave)
// ---------------------------------------------------------------------------------------------

/// Contrata un envío directo con la clave de la empresa (RF-145, RF-147). Queda pendiente de
/// pago (simulado, **[PROVISIONAL · PI-112]**).
#[utoipa::path(
    post,
    path = "/api/v1/envios/externo/envios",
    tag = "envios",
    security(("clave_api" = [])),
    request_body = PeticionEnvioDirecto,
    responses(
        (status = 201, description = "Envío contratado", body = FichaEnvioDirectoApi),
        (status = 401, description = "Clave ausente, revocada o no válida", body = crate::error::Problema),
        (status = 403, description = "La cuenta de la empresa no puede contratar envíos", body = crate::error::Problema),
        (status = 409, description = "La empresa no tiene ficha de cliente de alta", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos o sin tarifa; `campo` dice cuál", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn contratar_envio_externo(
    State(estado): State<EstadoApp>,
    Empresa(e): Empresa,
    Cuerpo(p): Cuerpo<PeticionEnvioDirecto>,
) -> Result<Response, ErrorApi> {
    let ficha = servicio(&estado)
        .contratar_envio_directo(&e.sujeto, &p.como_dominio())
        .await?;
    Ok((StatusCode::CREATED, Json(FichaEnvioDirectoApi::from(ficha))).into_response())
}

/// Envíos directos de la empresa, del más reciente al más antiguo.
#[utoipa::path(
    get,
    path = "/api/v1/envios/externo/envios",
    tag = "envios",
    security(("clave_api" = [])),
    params(ConsultaMisEnvios),
    responses(
        (status = 200, description = "Página de envíos", body = PaginaEnviosDirectos),
        (status = 401, description = "Clave ausente, revocada o no válida", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn listar_envios_externo(
    State(estado): State<EstadoApp>,
    Empresa(e): Empresa,
    Consulta(c): Consulta<ConsultaMisEnvios>,
) -> Result<Json<PaginaEnviosDirectos>, ErrorApi> {
    let pagina = servicio(&estado)
        .mis_envios_directos(
            &e.sujeto,
            c.pagina.unwrap_or(1),
            c.tam.unwrap_or(50),
            c.orden.as_deref(),
        )
        .await?;
    Ok(Json(PaginaEnviosDirectos {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Ficha de un envío de la empresa con su historial. 404 si no es suyo.
#[utoipa::path(
    get,
    path = "/api/v1/envios/externo/envios/{id}",
    tag = "envios",
    security(("clave_api" = [])),
    params(("id" = String, Path, description = "Identificador del envío (de su orden)")),
    responses(
        (status = 200, description = "Ficha del envío", body = FichaEnvioDirectoApi),
        (status = 401, description = "Clave ausente, revocada o no válida", body = crate::error::Problema),
        (status = 404, description = "No existe o no es de la empresa", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn consultar_envio_externo(
    State(estado): State<EstadoApp>,
    Empresa(e): Empresa,
    Path(id): Path<String>,
) -> Result<Json<FichaEnvioDirectoApi>, ErrorApi> {
    let ficha = servicio(&estado)
        .mi_envio_directo(&e.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(ficha.into()))
}

/// Paga un envío de la empresa con el pago simulado (**[PROVISIONAL · PI-112, RNF-18]**).
#[utoipa::path(
    post,
    path = "/api/v1/envios/externo/envios/{id}/pago",
    tag = "envios",
    security(("clave_api" = [])),
    params(("id" = String, Path, description = "Identificador del envío (de su orden)")),
    responses(
        (status = 200, description = "Envío pagado", body = FichaEnvioDirectoApi),
        (status = 401, description = "Clave ausente, revocada o no válida", body = crate::error::Problema),
        (status = 404, description = "No existe o no es de la empresa", body = crate::error::Problema),
        (status = 409, description = "Ya está pagado o cancelado", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn pagar_envio_externo(
    State(estado): State<EstadoApp>,
    Empresa(e): Empresa,
    Path(id): Path<String>,
) -> Result<Json<FichaEnvioDirectoApi>, ErrorApi> {
    let ficha = servicio(&estado)
        .pagar_envio_directo(&e.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(ficha.into()))
}

/// Cancela un envío de la empresa antes de que se recoja (RN-10).
#[utoipa::path(
    post,
    path = "/api/v1/envios/externo/envios/{id}/cancelacion",
    tag = "envios",
    security(("clave_api" = [])),
    params(("id" = String, Path, description = "Identificador del envío (de su orden)")),
    request_body = PeticionCancelacionEnvio,
    responses(
        (status = 200, description = "Envío cancelado", body = FichaEnvioDirectoApi),
        (status = 401, description = "Clave ausente, revocada o no válida", body = crate::error::Problema),
        (status = 404, description = "No existe o no es de la empresa", body = crate::error::Problema),
        (status = 409, description = "Ya se ha recogido", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn cancelar_envio_externo(
    State(estado): State<EstadoApp>,
    Empresa(e): Empresa,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionCancelacionEnvio>,
) -> Result<Json<FichaEnvioDirectoApi>, ErrorApi> {
    let ficha = servicio(&estado)
        .cancelar_envio_directo(&e.sujeto, id_de(&id)?, p.motivo.as_deref())
        .await?;
    Ok(Json(ficha.into()))
}
