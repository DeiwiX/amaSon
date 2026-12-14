//! QA · Protecciones generales de la API, contra una MariaDB real.
//!
//! Límite de tamaño del cuerpo, ausencia de CORS para orígenes ajenos y atributos de la cookie de
//! sesión web. Lo que hoy falla (límite de peticiones y cabeceras de seguridad) está en
//! `qa_defectos_real.rs`.
//! Requisitos: RNF-05 y ADR-0009.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use qa_comun::{CLAVE_NUEVA, enviar, preparar};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn la_api_se_protege_de_cuerpos_enormes_y_origenes_ajenos() {
    let Some(e) = preparar("seguridad").await else {
        return;
    };
    let raiz = e.raiz().await;
    let ana = e.interno("ana");
    e.alta(&raiz, &ana, "interno", "VENTAS", Some("VENT")).await;
    e.entrar(&ana).await;

    // --- 1. Un cuerpo de más de 10 MiB se rechaza con 413, sin llegar al servicio.
    let enorme = format!("{{\"nombre\":\"{}\"}}", "x".repeat(10 * 1024 * 1024 + 1));
    for (ruta, token) in [
        ("/api/v1/correo/entrada", None),
        ("/api/v1/terceros/clientes", Some(raiz.as_str())),
        ("/api/v1/ident/sesion", None),
    ] {
        let mut peticion = Request::builder()
            .method(Method::POST)
            .uri(ruta)
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(t) = token {
            peticion = peticion.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let r = enviar(
            &e.app,
            peticion.body(Body::from(enorme.clone())).expect("petición"),
        )
        .await;
        assert_eq!(
            r.status,
            StatusCode::PAYLOAD_TOO_LARGE,
            "POST {ruta} con 10 MiB + 1: {}",
            r.status
        );
    }

    // --- 2. Sin CORS: un origen ajeno no recibe permiso ni en la petición ni en la previa.
    for metodo in [Method::GET, Method::OPTIONS] {
        let peticion = Request::builder()
            .method(metodo.clone())
            .uri("/api/v1/ident/sesion")
            .header(header::ORIGIN, "https://malicioso.example")
            .header(header::ACCESS_CONTROL_REQUEST_METHOD, "POST")
            .header(header::AUTHORIZATION, format!("Bearer {raiz}"))
            .body(Body::empty())
            .expect("petición");
        let r = enviar(&e.app, peticion).await;
        assert!(
            r.cabeceras
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .is_none(),
            "{metodo} con Origin ajeno recibe Access-Control-Allow-Origin"
        );
        assert!(
            r.cabeceras
                .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
                .is_none()
        );
    }

    // --- 3. La cookie de sesión web es HttpOnly, Secure y SameSite=Strict, y el cuerpo no
    //        devuelve el token (ADR-0009).
    let r = e.iniciar(&ana, CLAVE_NUEVA, "web").await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let cookie = r
        .cabeceras
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .expect("Set-Cookie")
        .to_ascii_lowercase();
    for atributo in ["httponly", "secure", "samesite=strict", "path=/"] {
        assert!(
            cookie.contains(atributo),
            "a la cookie le falta «{atributo}»: {cookie}"
        );
    }
    assert!(
        r.cuerpo.get("token").is_none_or(|t| t.is_null()),
        "la sesión web también devuelve el token en el cuerpo: {}",
        r.cuerpo
    );

    // --- 4. Cerrar la sesión web borra la cookie.
    let valor = cookie.split(';').next().expect("cookie").to_string();
    let peticion = Request::builder()
        .method(Method::DELETE)
        .uri("/api/v1/ident/sesion")
        .header(header::COOKIE, &valor)
        .body(Body::empty())
        .expect("petición");
    let r = enviar(&e.app, peticion).await;
    assert!(r.status.is_success());
    let borrada = r
        .cabeceras
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_ascii_lowercase();
    assert!(
        borrada.contains("max-age=0") || borrada.contains("expires=thu, 01 jan 1970"),
        "cerrar sesión no borra la cookie: «{borrada}»"
    );
    let peticion = Request::builder()
        .uri("/api/v1/ident/sesion")
        .header(header::COOKIE, &valor)
        .body(Body::empty())
        .expect("petición");
    assert_eq!(
        enviar(&e.app, peticion).await.status,
        StatusCode::UNAUTHORIZED
    );

    e.limpiar().await;
}
