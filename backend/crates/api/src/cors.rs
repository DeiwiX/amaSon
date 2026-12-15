//! CORS para las aplicaciones que llaman a la API desde otra dirección (ADR-0014).
//!
//! Las aplicaciones Tauri (escritorio, Android e iOS) y el ejecutable web no comparten origen con
//! el servidor, así que el navegador que llevan dentro solo deja leer las respuestas si el
//! servidor lo permite. Se permite **solo** a la lista de orígenes de la configuración
//! (`AMASON_CORS_ORIGENES`) y **sin credenciales**: esas aplicaciones se identifican con
//! `Authorization: Bearer` (ADR-0009), nunca con la cookie, así que la protección de la sesión
//! web (cookie `SameSite=Strict`) no cambia.

use std::time::Duration;

use axum::http::{HeaderName, HeaderValue, Method, header};
use tower_http::cors::{AllowOrigin, CorsLayer};

/// Capa CORS para los orígenes indicados, o `None` si la lista está vacía (CORS apagado).
pub fn capa(origenes: &[String]) -> Option<CorsLayer> {
    let permitidos: Vec<HeaderValue> = origenes
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();
    if permitidos.is_empty() {
        return None;
    }
    Some(
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(permitidos))
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::PATCH,
                Method::DELETE,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                header::ACCEPT,
                HeaderName::from_static("x-request-id"),
            ])
            .expose_headers([
                header::CONTENT_DISPOSITION,
                header::RETRY_AFTER,
                header::LOCATION,
                HeaderName::from_static("x-request-id"),
            ])
            .max_age(Duration::from_secs(600)),
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::routing::get;
    use tower::ServiceExt;

    fn app() -> Router {
        Router::new()
            .route("/api/v1/salud", get(|| async { "ok" }))
            .layer(capa(&["tauri://localhost".to_string()]).expect("capa"))
    }

    async fn preflight(origen: &str) -> axum::http::Response<Body> {
        app()
            .oneshot(
                Request::builder()
                    .method(Method::OPTIONS)
                    .uri("/api/v1/salud")
                    .header(header::ORIGIN, origen)
                    .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                    .header(header::ACCESS_CONTROL_REQUEST_HEADERS, "authorization")
                    .body(Body::empty())
                    .expect("petición"),
            )
            .await
            .expect("respuesta")
    }

    #[test]
    fn sin_origenes_no_hay_capa() {
        assert!(capa(&[]).is_none());
    }

    #[tokio::test]
    async fn permite_la_aplicacion_sin_credenciales() {
        let r = preflight("tauri://localhost").await;
        assert_eq!(r.status(), StatusCode::OK);
        let h = r.headers();
        assert_eq!(
            h.get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .map(|v| v.as_bytes()),
            Some(&b"tauri://localhost"[..])
        );
        assert!(h.get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS).is_none());
    }

    #[tokio::test]
    async fn no_permite_otros_origenes() {
        let r = preflight("https://otro.example").await;
        assert!(
            r.headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none()
        );
    }
}
