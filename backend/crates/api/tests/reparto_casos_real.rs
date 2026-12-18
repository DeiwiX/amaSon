//! Casos del plan de pruebas de `reparto` contra una MariaDB real (bloque de Kenneth, T-REP-B y
//! T-REP-F): zonas sin códigos postales repetidos (PI-28, PI-97) y permisos del simulador
//! (ADR-0023, P-07).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); todo se borra al
//! empezar y al terminar.

mod qa_comun;

use tokio::sync::Mutex;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

/// Las pruebas comparten superadministrador y zonas: van de una en una.
static TURNO: Mutex<()> = Mutex::const_new(());

const ZONAS: &str = "/api/v1/reparto/zonas";
const ZONA_A: &str = "PRB-QA-A";
const ZONA_B: &str = "PRB-QA-B";
/// Código postal de Málaga que no está en ninguna zona MLG- de prueba.
const CP: &str = "29590";

async fn limpiar(e: &Entorno) {
    for codigo in [ZONA_A, ZONA_B] {
        sqlx::query(
            "UPDATE reparto_codigo_postal SET zona_id = NULL WHERE zona_id IN \
             (SELECT id FROM reparto_zona WHERE codigo = ?)",
        )
        .bind(codigo)
        .execute(&e.pool)
        .await
        .expect("códigos postales");
        sqlx::query("DELETE FROM reparto_zona WHERE codigo = ?")
            .bind(codigo)
            .execute(&e.pool)
            .await
            .expect("zona");
    }
    e.limpiar().await;
}

fn zonas_con(lista: &Value, cp: &str) -> Vec<String> {
    lista
        .as_array()
        .expect("lista")
        .iter()
        .filter(|z| z["de_alta"] == true)
        .filter(|z| {
            z["codigos_postales"]
                .as_array()
                .is_some_and(|c| c.iter().any(|v| v == cp))
        })
        .map(|z| z["codigo"].as_str().unwrap_or_default().to_string())
        .collect()
}

// T-REP-B03 · PI-28, PI-97: un código postal pertenece a una sola zona de alta.
#[tokio::test]
#[ignore = "QA-39: dos zonas de alta pueden declarar el mismo código postal"]
async fn pi28_un_codigo_postal_no_esta_en_dos_zonas() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("reparto-casos").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    e.alta(&raiz, &e.interno("admin"), "interno", "ADMIN", Some("ADM"))
        .await;
    let admin = e.entrar(&e.interno("admin")).await;

    let r = e
        .pedir(
            Method::POST,
            ZONAS,
            Some(&admin),
            Some(json!({ "codigo": ZONA_A, "nombre": "Zona A", "codigos_postales": [CP] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let segunda = e
        .pedir(
            Method::POST,
            ZONAS,
            Some(&admin),
            Some(json!({ "codigo": ZONA_B, "nombre": "Zona B", "codigos_postales": [CP] })),
        )
        .await;
    let lista = e.pedir(Method::GET, ZONAS, Some(&admin), None).await;
    limpiar(&e).await;
    assert_eq!(lista.status, StatusCode::OK, "{}", lista.cuerpo);
    assert_eq!(
        zonas_con(&lista.cuerpo, CP).len(),
        1,
        "zonas de alta con {CP}: {:?}",
        zonas_con(&lista.cuerpo, CP)
    );
    assert_eq!(segunda.status, StatusCode::CONFLICT, "{}", segunda.cuerpo);
}

// T-REP-F01 · ADR-0023, P-07: el simulador lo ve quien ve rutas; lo cambia solo el superadministrador.
#[tokio::test]
async fn adr0023_el_simulador_solo_lo_cambia_el_superadministrador() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("reparto-casos").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    for (nombre, rol, dpto) in [
        ("admin", "ADMIN", "ADM"),
        ("logistica", "LOGISTICA", "LOG"),
        ("ventas", "VENTAS", "VENT"),
    ] {
        e.alta(&raiz, &e.interno(nombre), "interno", rol, Some(dpto))
            .await;
    }
    let admin = e.entrar(&e.interno("admin")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let root = e.token(&e.interno("root"), qa_comun::CLAVE_NUEVA).await;
    let ruta = "/api/v1/reparto/simulador";

    let sin_sesion = e.pedir(Method::GET, ruta, None, None).await;
    let de_ventas = e.pedir(Method::GET, ruta, Some(&ventas), None).await;
    let de_logistica = e.pedir(Method::GET, ruta, Some(&logistica), None).await;
    let cambio = json!({ "velocidad": 10 });
    let por_logistica = e
        .pedir(Method::PUT, ruta, Some(&logistica), Some(cambio.clone()))
        .await;
    let por_admin = e.pedir(Method::PUT, ruta, Some(&admin), Some(cambio)).await;
    let fuera_de_rango = e
        .pedir(
            Method::PUT,
            ruta,
            Some(&root),
            Some(json!({ "velocidad": 0 })),
        )
        .await;
    let antes = de_logistica.cuerpo["velocidad"].clone();
    let por_root = e
        .pedir(
            Method::PUT,
            ruta,
            Some(&root),
            Some(json!({ "velocidad": antes })),
        )
        .await;
    limpiar(&e).await;

    assert_eq!(sin_sesion.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        de_ventas.status,
        StatusCode::FORBIDDEN,
        "{}",
        de_ventas.cuerpo
    );
    assert_eq!(
        de_logistica.status,
        StatusCode::OK,
        "{}",
        de_logistica.cuerpo
    );
    assert_eq!(de_logistica.cuerpo["activo"], false, "arranca apagado");
    assert_eq!(
        por_logistica.status,
        StatusCode::FORBIDDEN,
        "{}",
        por_logistica.cuerpo
    );
    assert_eq!(
        por_admin.status,
        StatusCode::FORBIDDEN,
        "{}",
        por_admin.cuerpo
    );
    assert_eq!(
        fuera_de_rango.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        fuera_de_rango.cuerpo
    );
    assert_eq!(por_root.status, StatusCode::OK, "{}", por_root.cuerpo);
    assert_eq!(por_root.cuerpo["velocidad"], antes);
}
