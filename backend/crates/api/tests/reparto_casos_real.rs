//! Casos del plan de pruebas de `reparto` contra una MariaDB real (bloque de Kenneth, T-REP-B01 y
//! T-REP-E06): zonas sin códigos postales repetidos (RNF-08, [PROPUESTA · PI-28]) y permisos del
//! simulador (§8.1 P-07, PI-34, ADR-0023).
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
/// Código postal propio de la prueba: se siembra con su centro y se borra al terminar.
const CP: &str = "29999";

async fn limpiar(e: &Entorno) {
    sqlx::query("DELETE FROM reparto_codigo_postal WHERE codigo_postal = ?")
        .bind(CP)
        .execute(&e.pool)
        .await
        .expect("código postal de la prueba");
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
    let mut codigos = Vec::new();
    for z in lista.as_array().expect("lista de zonas") {
        let de_alta = z["de_alta"].as_bool().expect("de_alta");
        let cps = z["codigos_postales"].as_array().expect("codigos_postales");
        if de_alta && cps.iter().any(|v| v == cp) {
            codigos.push(z["codigo"].as_str().expect("codigo").to_string());
        }
    }
    codigos
}

/// Zona a la que apunta el código postal en la tabla que usa el reparto para situar direcciones.
async fn zona_del_cp(e: &Entorno) -> Option<String> {
    sqlx::query_scalar(
        "SELECT z.codigo FROM reparto_codigo_postal c JOIN reparto_zona z ON z.id = c.zona_id \
         WHERE c.codigo_postal = ?",
    )
    .bind(CP)
    .fetch_optional(&e.pool)
    .await
    .expect("zona del código postal")
}

// T-REP-B01 · RNF-08 · [PROPUESTA · PI-28]: un código postal pertenece a una sola zona de alta;
// la segunda que lo pide recibe 409 y no se lo quita a la primera.
#[tokio::test]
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
    sqlx::query(
        "INSERT INTO reparto_codigo_postal (codigo_postal, latitud, longitud) \
         VALUES (?, 36.700000, -4.450000)",
    )
    .bind(CP)
    .execute(&e.pool)
    .await
    .expect("sembrar código postal");

    let r = e
        .pedir(
            Method::POST,
            ZONAS,
            Some(&admin),
            Some(json!({ "codigo": ZONA_A, "nombre": "Zona A", "codigos_postales": [CP] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let zona_a = r.cuerpo["id"].as_str().expect("id").to_string();
    let tras_a = zona_del_cp(&e).await;
    let segunda = e
        .pedir(
            Method::POST,
            ZONAS,
            Some(&admin),
            Some(json!({ "codigo": ZONA_B, "nombre": "Zona B", "codigos_postales": [CP] })),
        )
        .await;
    let lista = e.pedir(Method::GET, ZONAS, Some(&admin), None).await;
    let tras_b = zona_del_cp(&e).await;
    // Lo mismo al modificar otra zona y al reactivar una que lo tenía.
    let b = e
        .pedir(
            Method::POST,
            ZONAS,
            Some(&admin),
            Some(json!({ "codigo": ZONA_B, "nombre": "Zona B", "codigos_postales": ["29997"] })),
        )
        .await;
    let zona_b = b.cuerpo["id"].as_str().unwrap_or_default().to_string();
    let con_cp = json!({ "nombre": "Zona B", "codigos_postales": ["29997", CP] });
    let ruta_b = format!("{ZONAS}/{zona_b}");
    let modificar_b = |cuerpo: Value| e.pedir(Method::PATCH, &ruta_b, Some(&admin), Some(cuerpo));
    let b_con_cp = modificar_b(con_cp.clone()).await;
    let baja_a = e
        .pedir(
            Method::DELETE,
            &format!("{ZONAS}/{zona_a}?motivo=Prueba"),
            Some(&admin),
            None,
        )
        .await;
    let b_con_cp_libre = modificar_b(con_cp).await;
    let reactivar_a = e
        .pedir(
            Method::POST,
            &format!("{ZONAS}/{zona_a}/reactivar"),
            Some(&admin),
            None,
        )
        .await;
    limpiar(&e).await;
    assert_eq!(b.status, StatusCode::CREATED, "{}", b.cuerpo);
    assert_eq!(b_con_cp.status, StatusCode::CONFLICT, "{}", b_con_cp.cuerpo);
    assert_eq!(baja_a.status, StatusCode::OK, "{}", baja_a.cuerpo);
    assert_eq!(
        b_con_cp_libre.status,
        StatusCode::OK,
        "{}",
        b_con_cp_libre.cuerpo
    );
    assert_eq!(
        reactivar_a.status,
        StatusCode::CONFLICT,
        "{}",
        reactivar_a.cuerpo
    );
    assert_eq!(tras_a.as_deref(), Some(ZONA_A), "el alta de A enlaza el CP");
    assert_eq!(lista.status, StatusCode::OK, "{}", lista.cuerpo);
    assert_eq!(
        zonas_con(&lista.cuerpo, CP).len(),
        1,
        "zonas de alta con {CP}: {:?}",
        zonas_con(&lista.cuerpo, CP)
    );
    assert_eq!(tras_b.as_deref(), Some(ZONA_A), "el CP sigue en A");
    assert_eq!(segunda.status, StatusCode::CONFLICT, "{}", segunda.cuerpo);
}

// T-REP-E06 · §8.1 P-07, PI-34, ADR-0023: el simulador lo consulta quien ve rutas y lo cambia
// solo el superadministrador (`ident.parametros_gestionar`). El estado inicial no se comprueba:
// `limpiar` no reinicia los parámetros `simulador.*`.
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
        ("jefe", "JEFE_DEPTO", "LOG"),
        ("logistica", "LOGISTICA", "LOG"),
        ("ventas", "VENTAS", "VENT"),
    ] {
        e.alta(&raiz, &e.interno(nombre), "interno", rol, Some(dpto))
            .await;
    }
    let admin = e.entrar(&e.interno("admin")).await;
    let jefe = e.entrar(&e.interno("jefe")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let ruta = "/api/v1/reparto/simulador";

    let sin_sesion = e.pedir(Method::GET, ruta, None, None).await;
    let de_ventas = e.pedir(Method::GET, ruta, Some(&ventas), None).await;
    let lecturas = [
        e.pedir(Method::GET, ruta, Some(&admin), None).await,
        e.pedir(Method::GET, ruta, Some(&jefe), None).await,
        e.pedir(Method::GET, ruta, Some(&logistica), None).await,
    ];
    let antes = lecturas[2].cuerpo["velocidad"].as_u64().unwrap_or(1);
    let otra = if antes == 10 { 20 } else { 10 };
    let cambio = json!({ "velocidad": otra });
    let por_logistica = e
        .pedir(Method::PUT, ruta, Some(&logistica), Some(cambio.clone()))
        .await;
    let por_admin = e
        .pedir(Method::PUT, ruta, Some(&admin), Some(cambio.clone()))
        .await;
    let tras_denegados = e.pedir(Method::GET, ruta, Some(&logistica), None).await;
    let fuera_de_rango = e
        .pedir(
            Method::PUT,
            ruta,
            Some(&raiz),
            Some(json!({ "velocidad": 0 })),
        )
        .await;
    let por_raiz = e.pedir(Method::PUT, ruta, Some(&raiz), Some(cambio)).await;
    let tras_cambio = e.pedir(Method::GET, ruta, Some(&logistica), None).await;
    // Se deja como estaba antes de comprobar nada.
    let restaurado = e
        .pedir(
            Method::PUT,
            ruta,
            Some(&raiz),
            Some(json!({ "velocidad": antes })),
        )
        .await;
    limpiar(&e).await;

    assert_eq!(restaurado.status, StatusCode::OK, "{}", restaurado.cuerpo);
    assert_eq!(sin_sesion.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        de_ventas.status,
        StatusCode::FORBIDDEN,
        "{}",
        de_ventas.cuerpo
    );
    for r in &lecturas {
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    }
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
        tras_denegados.cuerpo["velocidad"], antes,
        "los PUT denegados no cambian nada"
    );
    assert_eq!(
        fuera_de_rango.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{}",
        fuera_de_rango.cuerpo
    );
    assert_eq!(por_raiz.status, StatusCode::OK, "{}", por_raiz.cuerpo);
    assert_eq!(tras_cambio.cuerpo["velocidad"], otra);
}
