//! QA · Defectos abiertos, demostrados con pruebas que hoy fallan.
//!
//! Cada prueba describe el comportamiento esperado según los requisitos y está marcada con
//! `#[ignore]` y el identificador del defecto del informe (`docs/qa/informe-qa.md`), para que CI
//! siga en verde mientras el defecto está abierto. Al corregirlo, quita el `#[ignore]`.
//!
//! Para ejecutarlas: `cargo test -p api --test qa_defectos_real -- --ignored`
//! (con `AMASON_BD_URL_PRUEBAS` definida).

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{preparar, preparar_con_limites};
use serde_json::json;

/// QA-01 · El inicio de sesión no tiene límite de peticiones (ADR-0009, RNF-05).
///
/// ADR-0009 pide «límite de peticiones en inicio de sesión». Hoy solo hay bloqueo por cuenta, que
/// no frena probar muchas cuentas seguidas y deja bloquear la cuenta de cualquiera.
/// Corregido con el límite de peticiones por IP de `api::limite`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn qa01_limita_los_intentos_de_inicio_de_sesion() {
    // Con los límites por defecto, los del servidor.
    let Some(e) = preparar_con_limites("qa01", api::LimitesPeticiones::default()).await else {
        return;
    };
    let mut limitado = false;
    for i in 0..50 {
        let r = e
            .iniciar(
                &e.interno(&format!("n{i}")),
                "clave-equivocada",
                "aplicacion",
            )
            .await;
        if r.status == StatusCode::TOO_MANY_REQUESTS {
            assert!(
                r.cabeceras.contains_key("retry-after"),
                "429 sin Retry-After"
            );
            limitado = true;
            break;
        }
    }
    e.limpiar().await;
    assert!(limitado, "50 intentos seguidos sin ningún 429");
}

/// QA-02 · La ruta pública de correo de fuera no tiene límite (RF-98, RF-99).
///
/// Cualquiera puede llenar la cola de solicitudes. El README del backend ya lo apunta como
/// pendiente («el límite de peticiones de la ruta pública»).
/// Corregido con el límite de peticiones por IP de `api::limite`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn qa02_limita_la_entrada_publica_de_correo() {
    // Con los límites por defecto, los del servidor.
    let Some(e) = preparar_con_limites("qa02", api::LimitesPeticiones::default()).await else {
        return;
    };
    let raiz = e.raiz().await;
    let para = e.interno("destino");
    e.alta(&raiz, &para, "interno", "VENTAS", Some("VENT"))
        .await;
    let mut limitado = false;
    for i in 0..50 {
        let r = e
            .pedir(
                Method::POST,
                "/api/v1/correo/entrada",
                None,
                Some(json!({
                    "nombre": "Bot",
                    "email": e.externo(&format!("bot{i}")),
                    "para": para,
                    "cuerpo": "Hola",
                })),
            )
            .await;
        if r.status == StatusCode::TOO_MANY_REQUESTS {
            assert!(
                r.cabeceras.contains_key("retry-after"),
                "429 sin Retry-After"
            );
            limitado = true;
            break;
        }
    }
    e.limpiar().await;
    assert!(
        limitado,
        "50 correos de remitentes distintos sin ningún 429"
    );
}

/// QA-03 · La ruta pública revela qué direcciones son de trabajadores (RNF-05).
///
/// Si el remitente es un correo de un trabajador, responde 422 «esa dirección es de un
/// trabajador de amaSón»; con cualquier otra, 202. Basta con probar direcciones para saber
/// cuáles existen. ADR-0009 pide no revelar si un correo existe. Lo esperado: la misma respuesta
/// en los dos casos (y descartar o marcar el intento por dentro).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "QA-03: la entrada pública revela si un correo es de un trabajador"]
async fn qa03_la_entrada_no_revela_si_un_correo_es_de_un_trabajador() {
    let Some(e) = preparar("qa03").await else {
        return;
    };
    let raiz = e.raiz().await;
    let trabajador = e.interno("trabajador");
    e.alta(&raiz, &trabajador, "interno", "VENTAS", Some("VENT"))
        .await;
    let escribir = |email: &str| json!({ "nombre": "Alguien", "email": email, "para": trabajador, "cuerpo": "Hola" });
    let r_trabajador = e
        .pedir(
            Method::POST,
            "/api/v1/correo/entrada",
            None,
            Some(escribir(&trabajador)),
        )
        .await;
    let r_desconocido = e
        .pedir(
            Method::POST,
            "/api/v1/correo/entrada",
            None,
            Some(escribir(&e.externo("x"))),
        )
        .await;
    e.limpiar().await;
    assert_eq!(
        r_trabajador.status, r_desconocido.status,
        "trabajador: {} {} · desconocido: {}",
        r_trabajador.status, r_trabajador.cuerpo, r_desconocido.status
    );
}

/// QA-04 · Faltan cabeceras de seguridad en las respuestas (RNF-05).
///
/// Ninguna respuesta lleva `X-Content-Type-Options: nosniff` ni `X-Frame-Options`/CSP
/// `frame-ancestors`. Lo esperado: al menos `nosniff` y protección contra el enmarcado.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "QA-04: faltan cabeceras de seguridad"]
async fn qa04_las_respuestas_llevan_cabeceras_de_seguridad() {
    let Some(e) = preparar("qa04").await else {
        return;
    };
    let mut faltan = Vec::new();
    for ruta in ["/api/v1/salud", "/api/v1/ident/sesion", "/api/v1/no-existe"] {
        let r = e.pedir(Method::GET, ruta, None, None).await;
        let valor = |n: &str| {
            r.cabeceras
                .get(n)
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_ascii_lowercase()
        };
        if valor("x-content-type-options") != "nosniff" {
            faltan.push(format!("{ruta}: X-Content-Type-Options"));
        }
        if valor("x-frame-options").is_empty()
            && !valor("content-security-policy").contains("frame-ancestors")
        {
            faltan.push(format!("{ruta}: X-Frame-Options o frame-ancestors"));
        }
    }
    e.limpiar().await;
    assert!(
        faltan.is_empty(),
        "faltan cabeceras:\n{}",
        faltan.join("\n")
    );
}
