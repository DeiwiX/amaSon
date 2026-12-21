//! Montaje del router y rutas transversales del núcleo.

use std::path::PathBuf;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;
use utoipa::{IntoParams, ToSchema};

use crate::error::{ErrorApi, problema};
use crate::estado::{EstadoApp, InfoModulo};
use crate::ident::Consulta;
use crate::limite::LimitesPeticiones;

/// Versión del servidor (la del workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Límite de tamaño del cuerpo por defecto (10 MiB). Las subidas de documentos tienen el suyo
/// (`crate::docs::LIMITE_SUBIDA`).
const LIMITE_CUERPO: usize = 10 * 1024 * 1024;

/// Construye el router completo de la API con los límites de peticiones por defecto
/// (**[PROVISIONAL]**, ver [`crate::limite`]).
pub fn router(estado: EstadoApp) -> Router {
    router_con_limites(estado, LimitesPeticiones::default())
}

/// Construye el router completo de la API con los límites de peticiones indicados
/// (QA-01, QA-02). El servidor los lee de la configuración; las pruebas pueden quitarlos.
pub fn router_con_limites(estado: EstadoApp, limites: LimitesPeticiones) -> Router {
    router_completo(estado, limites, None)
}

/// Como [`router_con_limites`] y, si se indica el directorio de actualizaciones, con las rutas
/// `/api/v1/app/escritorio` que reparten la versión nueva de la aplicación de escritorio
/// conectada (ADR-0019) y con la web publicada en su carpeta `web/` fuera de `/api` (ADR-0026)
/// [PROVISIONAL · PI-72]. Es el que monta el servidor.
pub fn router_completo(
    estado: EstadoApp,
    limites: LimitesPeticiones,
    directorio_actualizaciones: Option<PathBuf>,
) -> Router {
    let mut v1 = Router::new()
        .route("/salud", get(salud))
        .route("/modulos", get(modulos))
        .route("/eventos", get(crate::eventos::abrir_canal));
    if let Some(directorio) = directorio_actualizaciones.clone() {
        v1 = v1.nest("/app", crate::actualizaciones::rutas(directorio));
    }
    // Textos e imágenes de la aplicación (RF-139): tablas del núcleo, siempre presentes. Su
    // gestión necesita sesión y permisos, así que solo existe con `ident` activo.
    v1 = v1.nest(
        "/contenidos",
        crate::contenidos::rutas(estado.modulo_activo(::ident::CODIGO), &limites),
    );
    // Las rutas de cada módulo solo existen si el módulo está activo (ADR-0005).
    if estado.modulo_activo(::ident::CODIGO) {
        v1 = v1.nest("/ident", crate::ident::rutas(&limites));
    }
    if estado.modulo_activo(::docs::CODIGO) {
        let mut docs = crate::docs::rutas();
        // La zona de documentos de cada cliente necesita su ficha, que es de terceros (RF-150).
        if estado.modulo_activo(::terceros::CODIGO) {
            docs = docs.merge(crate::docs_zonas::rutas());
        }
        v1 = v1.nest("/docs", docs);
    }
    if estado.modulo_activo(::terceros::CODIGO) {
        v1 = v1.nest("/terceros", crate::terceros::rutas(&limites));
    }
    if estado.modulo_activo(::puntos::CODIGO) {
        v1 = v1.nest("/puntos", crate::puntos::rutas());
    }
    if estado.modulo_activo(::rrhh::CODIGO) {
        v1 = v1.nest("/rrhh", crate::rrhh::rutas());
    }
    if estado.modulo_activo(::flota::CODIGO) {
        v1 = v1.nest("/flota", crate::flota::rutas());
    }
    if estado.modulo_activo(::reparto::CODIGO) {
        v1 = v1.nest("/reparto", crate::reparto::rutas());
    }
    if estado.modulo_activo(::facturacion::CODIGO) {
        v1 = v1.nest("/facturacion", crate::facturacion::rutas());
    }
    if estado.modulo_activo(::correo::CODIGO) {
        v1 = v1.nest("/correo", crate::correo::rutas(&limites));
    }
    if estado.modulo_activo(::notif::CODIGO) {
        v1 = v1.nest("/notif", crate::notif::rutas());
    }
    if estado.modulo_activo(::catalogo::CODIGO) {
        v1 = v1.nest("/catalogo", crate::catalogo::rutas());
    }
    if estado.modulo_activo(::pedidos::CODIGO) {
        v1 = v1.nest("/pedidos", crate::pedidos::rutas());
    }
    if estado.modulo_activo(::almacen::CODIGO) {
        v1 = v1.nest("/almacen", crate::almacen::rutas());
    }
    if estado.modulo_activo(::compras::CODIGO) {
        v1 = v1.nest("/compras", crate::compras::rutas());
    }
    if estado.modulo_activo(::envios::CODIGO) {
        v1 = v1.nest("/envios", crate::envios::rutas(&limites));
    }
    if estado.modulo_activo(::marketplace::CODIGO) {
        v1 = v1.nest("/marketplace", crate::marketplace::rutas(&limites));
    }

    // Las lecturas denegadas (403) quedan en la auditoría (PI-94), sea cual sea el módulo.
    let v1 = v1.layer(axum::middleware::from_fn_with_state(
        estado.clone(),
        crate::denegados::apuntar_lecturas_denegadas,
    ));

    // Fuera de /api, la web que se publica junto al instalador de escritorio (ADR-0026)
    // [PROVISIONAL · PI-72]. Sin directorio de actualizaciones, todo lo demás es 404.
    let raiz = Router::new()
        .nest("/api/v1", v1)
        .method_not_allowed_fallback(metodo_no_permitido);
    let raiz = match directorio_actualizaciones {
        Some(directorio) => {
            let web = std::sync::Arc::new(directorio.join(crate::web::CARPETA));
            raiz.fallback(move |metodo: Method, uri: Uri| {
                let web = web.clone();
                async move { crate::web::servir(&web, &metodo, &uri).await }
            })
        }
        None => raiz.fallback(no_encontrado),
    };
    con_cabeceras_de_seguridad(
        raiz.layer(DefaultBodyLimit::max(LIMITE_CUERPO))
            .layer(PropagateRequestIdLayer::x_request_id())
            .layer(TraceLayer::new_for_http())
            .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
            .with_state(estado),
    )
}

/// Añade las cabeceras de seguridad, incluidas las respuestas directas de las capas del router.
pub fn con_cabeceras_de_seguridad(router: Router) -> Router {
    router
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
}

/// Estado del servidor y de la base de datos.
#[derive(Debug, Serialize, ToSchema)]
pub struct RespuestaSalud {
    /// `ok` si todo responde; `degradado` si falla la BD.
    pub estado: String,
    pub version: String,
    /// `ok`, `no_disponible` o `sin_comprobar` (si se pidió `bd=no`).
    pub bd: String,
}

/// Opciones de `GET /salud`.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ParametrosSalud {
    /// `no` para responder sin consultar la base de datos. Lo usan las aplicaciones para encontrar
    /// el servidor en la red local deprisa: la BD está fuera (RNF-18) y su latencia no debe
    /// decidir si el servidor «está» o no.
    pub bd: Option<String>,
}

/// Comprueba que el servidor y la base de datos responden.
#[utoipa::path(
    get,
    path = "/api/v1/salud",
    tag = "nucleo",
    params(ParametrosSalud),
    responses(
        (status = 200, description = "Servidor y BD disponibles (o BD sin comprobar)", body = RespuestaSalud),
        (status = 422, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 503, description = "La BD no responde", body = RespuestaSalud)
    )
)]
pub async fn salud(
    State(estado): State<EstadoApp>,
    Consulta(parametros): Consulta<ParametrosSalud>,
) -> impl IntoResponse {
    if parametros.bd.as_deref() == Some("no") {
        let cuerpo = RespuestaSalud {
            estado: "ok".into(),
            version: VERSION.into(),
            bd: "sin_comprobar".into(),
        };
        return (StatusCode::OK, Json(cuerpo));
    }
    let bd_ok = nucleo::bd::comprobar(&estado.pool).await.is_ok();
    let cuerpo = RespuestaSalud {
        estado: if bd_ok { "ok" } else { "degradado" }.into(),
        version: VERSION.into(),
        bd: if bd_ok { "ok" } else { "no_disponible" }.into(),
    };
    let codigo = if bd_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (codigo, Json(cuerpo))
}

/// Lista los módulos activos con su versión.
///
/// Provisional: en la fase 1 esta ruta exigirá sesión iniciada.
#[utoipa::path(
    get,
    path = "/api/v1/modulos",
    tag = "nucleo",
    responses((status = 200, description = "Módulos activos", body = [InfoModulo]))
)]
pub async fn modulos(State(estado): State<EstadoApp>) -> Json<Vec<InfoModulo>> {
    Json(estado.modulos.as_ref().clone())
}

/// Respuesta para rutas que no existen.
async fn no_encontrado() -> ErrorApi {
    ErrorApi(ErrorNucleo::NoEncontrado("ruta".into()))
}

/// Respuesta para un método que no admite la ruta. Axum añade la cabecera Allow.
async fn metodo_no_permitido() -> Response {
    problema(
        StatusCode::METHOD_NOT_ALLOWED,
        "metodo_no_permitido",
        "El método HTTP no está permitido en esta ruta",
        None,
    )
}
