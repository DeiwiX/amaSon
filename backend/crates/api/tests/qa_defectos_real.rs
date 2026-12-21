//! QA · Pruebas de regresión de los defectos del informe.
//!
//! Cada prueba describe el comportamiento esperado según el informe (`docs/qa/informe-qa.md`).
//! Las de defectos abiertos llevan `#[ignore]`, que se quita al corregirlos.
//!
//! Para ejecutarlas: `cargo test -p api --test qa_defectos_real`
//! (con `AMASON_BD_URL_PRUEBAS` definida).

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{preparar, preparar_con_limites};
use serde_json::json;

/// Cada prueba crea su superadministrador y solo puede haber uno: van de una en una.
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// QA-01 · El inicio de sesión no tiene límite de peticiones (ADR-0009, RNF-05).
///
/// ADR-0009 pide «límite de peticiones en inicio de sesión». Hoy solo hay bloqueo por cuenta, que
/// no frena probar muchas cuentas seguidas y deja bloquear la cuenta de cualquiera.
/// Corregido con el límite de peticiones por IP de `api::limite`.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn qa01_limita_los_intentos_de_inicio_de_sesion() {
    let _turno = TURNO.lock().await;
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
    let _turno = TURNO.lock().await;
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
async fn qa03_la_entrada_no_revela_si_un_correo_es_de_un_trabajador() {
    let _turno = TURNO.lock().await;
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

/// QA-04 · Las respuestas llevan nosniff y protección contra el enmarcado (RNF-05).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn qa04_las_respuestas_llevan_cabeceras_de_seguridad() {
    let _turno = TURNO.lock().await;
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
        if valor("x-frame-options") != "deny" {
            faltan.push(format!("{ruta}: X-Frame-Options"));
        }
    }
    e.limpiar().await;
    assert!(
        faltan.is_empty(),
        "faltan cabeceras:\n{}",
        faltan.join("\n")
    );
}

/// QA-06 · Un parámetro de consulta mal formado da 422 con campo y detalle en castellano
/// (ADR-0010, RNF-01).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn qa06_parametros_mal_formados_dan_422_con_campo() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("qa06").await else {
        return;
    };
    let raiz = e.raiz().await;
    let mut fallos = Vec::new();
    for (consulta, campo) in [
        ("tam=abc", "tam"),
        ("tam=-1", "tam"),
        ("pagina=-1", "pagina"),
    ] {
        let ruta = format!("/api/v1/terceros/clientes?{consulta}");
        let r = e.pedir(Method::GET, &ruta, Some(&raiz), None).await;
        let detalle = format!("El parámetro «{campo}» no tiene un valor válido");
        if r.status != StatusCode::UNPROCESSABLE_ENTITY
            || r.tipo() != "application/problem+json"
            || r.cuerpo["codigo"] != "consulta_no_valida"
            || r.cuerpo["campo"] != campo
            || r.cuerpo["detail"] != detalle
        {
            fallos.push(format!("{ruta}: {} {}", r.status, r.cuerpo));
        }
    }
    e.limpiar().await;
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

/// QA-07 · Un método no permitido responde 405 como problema RFC 9457 (ADR-0010).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn qa07_el_405_es_un_problema_rfc9457() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("qa07").await else {
        return;
    };
    let raiz = e.raiz().await;
    let r = e
        .pedir(Method::PUT, "/api/v1/ident/usuarios", Some(&raiz), None)
        .await;
    e.limpiar().await;
    assert_eq!(r.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(r.tipo(), "application/problem+json", "cuerpo: {}", r.cuerpo);
    assert_eq!(r.cuerpo["codigo"], "metodo_no_permitido");
    assert_eq!(
        r.cuerpo["detail"],
        "El método HTTP no está permitido en esta ruta"
    );
    let permitir = r.cabeceras["allow"].to_str().expect("cabecera Allow");
    assert!(permitir.split(',').any(|metodo| metodo.trim() == "GET"));
}

/// QA-08 · Todas las referencias del contrato OpenAPI generado resuelven (ADR-0003).
#[test]
fn qa08_el_contrato_no_tiene_referencias_colgantes() {
    let texto = api::openapi::json();
    let contrato: serde_json::Value = serde_json::from_str(&texto).expect("contrato OpenAPI");
    let esquemas = contrato["components"]["schemas"]
        .as_object()
        .expect("schemas");
    let mut colgantes: Vec<&str> = texto
        .split("#/components/schemas/")
        .skip(1)
        .filter_map(|resto| resto.split('"').next())
        .filter(|nombre| !esquemas.contains_key(*nombre))
        .collect();
    colgantes.sort_unstable();
    colgantes.dedup();
    assert!(colgantes.is_empty(), "esquemas que faltan: {colgantes:?}");
}
