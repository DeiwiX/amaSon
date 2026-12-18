//! Tipos de paquete y tarifas por tramos de principio a fin, contra una MariaDB real (RF-23,
//! RF-24, PI-15).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): el tipo de paquete
//! de prueba y sus tramos se borran al empezar y al terminar (en la aplicación no se borran).

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::json;

const TIPO: &str = "PRUEBA_QA_TAR";

async fn limpiar(e: &Entorno) {
    sqlx::query(
        "DELETE t FROM envios_tarifa t JOIN envios_tipo_paquete p ON p.id = t.tipo_paquete_id \
         WHERE p.codigo = ?",
    )
    .bind(TIPO)
    .execute(&e.pool)
    .await
    .expect("limpiar tramos");
    sqlx::query("DELETE FROM envios_tipo_paquete WHERE codigo = ?")
        .bind(TIPO)
        .execute(&e.pool)
        .await
        .expect("limpiar tipo");
    e.limpiar().await;
}

#[tokio::test]
async fn logistica_mantiene_tipos_de_paquete_y_tramos_de_tarifa() {
    let Some(e) = preparar("envios-tarifas").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    e.alta(
        &raiz,
        &e.interno("jefe-log"),
        "interno",
        "JEFE_DEPTO",
        Some("LOG"),
    )
    .await;
    e.alta(
        &raiz,
        &e.interno("logistica"),
        "interno",
        "LOGISTICA",
        Some("LOG"),
    )
    .await;
    let jefe = e.entrar(&e.interno("jefe-log")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;

    // --- Tipos de paquete: la lista es pública (se usa al cotizar sin sesión).
    let tipos = "/api/v1/envios/tipos-paquete";
    let r = e.pedir(Method::GET, tipos, None, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo
            .as_array()
            .expect("lista")
            .iter()
            .any(|t| t["codigo"] == "PAQ_PEQ"),
        "{}",
        r.cuerpo
    );
    let nuevo = json!({
        "codigo": TIPO.to_lowercase(),
        "nombre": "Paquete de prueba",
        "peso_max_g": 40000,
    });
    let r = e
        .pedir(Method::POST, tipos, Some(&logistica), Some(nuevo.clone()))
        .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "sin el permiso: {}",
        r.cuerpo
    );
    let r = e
        .pedir(Method::POST, tipos, Some(&jefe), Some(nuevo.clone()))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(
        r.cuerpo["codigo"], TIPO,
        "el código se guarda en mayúsculas"
    );
    assert_eq!(r.cuerpo["estado"], "alta");
    let r = e.pedir(Method::POST, tipos, Some(&jefe), Some(nuevo)).await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "código repetido: {}",
        r.cuerpo
    );

    // --- Tramos: el jefe de Logística los mantiene; Logística sin el permiso, no.
    let tarifas = "/api/v1/envios/tarifas";
    let r = e.pedir(Method::GET, tarifas, Some(&logistica), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e.pedir(Method::GET, tarifas, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo.as_array().expect("lista").len() >= 6,
        "{}",
        r.cuerpo
    );
    let tramo = |desde: u32, hasta: Option<u32>, precio: i64| {
        json!({
            "tipo_paquete": TIPO,
            "modalidad": "punto_recogida",
            "peso_desde_g": desde,
            "peso_hasta_g": hasta,
            "precio_cent": precio,
        })
    };
    let r = e
        .pedir(
            Method::POST,
            tarifas,
            Some(&jefe),
            Some(tramo(0, Some(50000), 1)),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "peso_hasta_g");
    let r = e
        .pedir(
            Method::POST,
            tarifas,
            Some(&jefe),
            Some(tramo(0, Some(15000), 1295)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["precio"]["centimos"], 1295);
    let tramo_id = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e
        .pedir(
            Method::POST,
            tarifas,
            Some(&jefe),
            Some(tramo(10000, Some(20000), 1495)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "se solapa: {}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            tarifas,
            Some(&jefe),
            Some(tramo(15000, None, 1795)),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::CREATED,
        "tramo contiguo: {}",
        r.cuerpo
    );

    // --- Cierre: no hacia atrás; después ya no se puede cerrar otra vez.
    let cierre = format!("{tarifas}/{tramo_id}/cierre");
    let r = e
        .pedir(
            Method::POST,
            &cierre,
            Some(&jefe),
            Some(json!({ "vigente_hasta": "2020-01-01" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(Method::POST, &cierre, Some(&jefe), Some(json!({})))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(r.cuerpo["vigente_hasta"].is_string(), "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{tarifas}/999999999/cierre"),
            Some(&jefe),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Baja y reactivación del tipo (PI-98): de baja no se ofrece ni admite tramos.
    let baja = format!("{tipos}/{TIPO}/baja");
    let r = e
        .pedir(
            Method::POST,
            &baja,
            Some(&jefe),
            Some(json!({ "motivo": " " })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &baja,
            Some(&jefe),
            Some(json!({ "motivo": "Ya no se ofrece" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "baja");
    let r = e.pedir(Method::GET, tipos, None, None).await;
    assert!(
        !r.cuerpo
            .as_array()
            .expect("lista")
            .iter()
            .any(|t| t["codigo"] == TIPO),
        "de baja no se ofrece: {}",
        r.cuerpo
    );
    let r = e
        .pedir(
            Method::POST,
            tarifas,
            Some(&jefe),
            Some(tramo(0, Some(1000), 100)),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{tipos}/{TIPO}/reactivacion"),
            Some(&jefe),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "alta");

    limpiar(&e).await;
}
