//! QA-17 (ADR-0010, RF-114, RNF-01). La prueba HTTP requiere `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, contrato, preparar};
use serde_json::{Value, json};

const CLIENTES: &str = "/api/v1/terceros/clientes";
const ARTICULOS: &str = "/api/v1/catalogo/articulos";
const PREFIJO: &str = "QA17Orden";

fn parametro(operacion: &Value, nombre: &str) -> bool {
    operacion["parameters"].as_array().is_some_and(|params| {
        params
            .iter()
            .any(|p| p["name"] == nombre && p["in"] == "query")
    })
}

#[test]
fn el_contrato_publica_el_orden_de_los_listados() {
    // El JSON versionado fija las rutas esperadas. Las anotaciones del código generan
    // el contrato que se comprueba, incluso antes de regenerar el fichero versionado.
    let versionado = contrato();
    let generado: Value = serde_json::from_str(&api::openapi::json()).expect("OpenAPI generado");
    let concesiones = "/api/v1/ident/roles/{codigo}/permisos";
    let incluido = |ruta: &str| !ruta.contains('{') || ruta == concesiones;
    for (ruta, metodos) in versionado["paths"].as_object().expect("rutas versionadas") {
        if incluido(ruta) && parametro(&metodos["get"], "tam") {
            let operacion = &generado["paths"][ruta.as_str()]["get"];
            assert!(
                parametro(operacion, "tam"),
                "{ruta} ha perdido la paginación"
            );
            assert!(parametro(operacion, "orden"), "{ruta} no declara orden");
        }
    }
    for (ruta, metodos) in generado["paths"].as_object().expect("rutas generadas") {
        let operacion = &metodos["get"];
        if incluido(ruta) && parametro(operacion, "tam") {
            assert!(parametro(operacion, "orden"), "{ruta} no declara orden");
        }
    }
    let historial = "/api/v1/contenidos/{tipo}/{clave}/versiones";
    assert!(!parametro(&generado["paths"][historial]["get"], "orden"));
}

async fn datos(e: &Entorno, token: &str, ruta: &str) -> Vec<Value> {
    let r = e.pedir(Method::GET, ruta, Some(token), None).await;
    assert_eq!(r.status, StatusCode::OK, "{ruta}: {}", r.cuerpo);
    r.cuerpo["datos"].as_array().expect("datos").clone()
}

async fn limpiar_articulos(e: &Entorno) {
    sqlx::query("DELETE FROM catalogo_articulo WHERE nombre LIKE ?")
        .bind(format!("{PREFIJO}%"))
        .execute(&e.pool)
        .await
        .expect("limpieza de artículos de QA-17");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn orden_valido_antes_de_paginar_y_422_para_orden_invalido() {
    let Some(e) = preparar("orden").await else {
        return;
    };
    limpiar_articulos(&e).await;
    let raiz = e.raiz().await;

    let mut ids = Vec::new();
    for (n, nombre) in [(1701, "Zulu"), (1702, "Alfa"), (1703, "Medio")] {
        ids.push(e.cliente(&raiz, &format!("{PREFIJO} {nombre}"), n).await);
    }
    let clientes = format!("{CLIENTES}?buscar={PREFIJO}");
    let asc = datos(&e, &raiz, &format!("{clientes}&orden=nombre")).await;
    let desc = datos(&e, &raiz, &format!("{clientes}&orden=-nombre")).await;
    assert_eq!(asc.len(), 3);
    for (fila, i) in asc.iter().zip([1, 2, 0]) {
        assert_eq!(fila["id"].as_str(), Some(ids[i].as_str()));
    }
    assert_eq!(desc, asc.into_iter().rev().collect::<Vec<_>>());
    for (i, fila) in desc.iter().enumerate() {
        let ruta = format!("{clientes}&orden=-nombre&tam=1&pagina={}", i + 1);
        assert_eq!(
            datos(&e, &raiz, &ruta).await.as_slice(),
            std::slice::from_ref(fila)
        );
    }

    for (i, centimos) in [95, 1_500, 300].into_iter().enumerate() {
        let r = e
            .pedir(
                Method::POST,
                ARTICULOS,
                Some(&raiz),
                Some(json!({
                    "nombre": format!("{PREFIJO} artículo {i}"),
                    "precio_venta": {"centimos": centimos, "moneda": "EUR"},
                    "impuesto": "IVA21",
                })),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    }
    let articulos = format!("{ARTICULOS}?buscar={PREFIJO}&orden=-precio_venta");
    let precios: Vec<_> = datos(&e, &raiz, &articulos)
        .await
        .iter()
        .map(|fila| fila["precio_venta"]["centimos"].as_i64().expect("céntimos"))
        .collect();
    assert_eq!(precios, [1_500, 300, 95]);

    let roles = datos(&e, &raiz, "/api/v1/ident/roles?orden=-codigo&tam=5").await;
    assert!(roles.len() >= 2);
    assert!(roles.windows(2).all(|par| {
        par[0]["codigo"].as_str().expect("código") > par[1]["codigo"].as_str().expect("código")
    }));

    for orden in [
        "no_existe",
        "nombre,-nombre",
        "-",
        "a,,b",
        "nombre%3BDROP%20TABLE%20x",
        "%28SELECT%201%29",
    ] {
        let ruta = format!("{CLIENTES}?orden={orden}");
        let r = e.pedir(Method::GET, &ruta, Some(&raiz), None).await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{ruta}: {}",
            r.cuerpo
        );
        assert_eq!(r.cuerpo["codigo"], "validacion");
        assert_eq!(r.cuerpo["campo"], "orden");
        assert!(
            r.cuerpo["detail"]
                .as_str()
                .expect("detalle")
                .contains("Campos admitidos: codigo, nombre, apellidos, email, estado, tipo"),
            "{}",
            r.cuerpo
        );
    }

    limpiar_articulos(&e).await;
    e.limpiar().await;
}
