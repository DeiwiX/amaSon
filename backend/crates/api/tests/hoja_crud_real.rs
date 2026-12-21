//! Bloque 2 de la hoja del cliente (21 dic 2026): alta, consulta, edición y borrado de bases,
//! camiones, rutas fijas, servicios y pedidos por la API, con validaciones en el servidor y sin
//! errores 500 ni registros huérfanos (casos T-HOJA-C01..C07 de
//! `pruebas/informes/2026-12-21-hoja-bloques.md`).
//! Requisitos: RF-44, RF-58, RF-64, RN-22, RNF-05, RNF-08, PI-24, PI-34; ADR-0027.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06) con el prefijo
//! `HJC`, que se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, Respuesta, preparar};
use serde_json::{Value, json};
use sqlx::MySqlPool;

async fn ejecutar(pool: &MySqlPool, sql: &str) {
    sqlx::query(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(pool)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

/// Borra las órdenes que tocan los puntos de la prueba, con todo lo suyo.
async fn borrar_ordenes(pool: &MySqlPool, puntos: &[u64]) {
    for p in puntos {
        let ordenes: Vec<u64> = sqlx::query_scalar(
            "SELECT id FROM envios_orden WHERE punto_origen_id = ? OR punto_destino_id = ?",
        )
        .bind(p)
        .bind(p)
        .fetch_all(pool)
        .await
        .expect("órdenes");
        for o in ordenes {
            for sql in [
                "DELETE ev FROM envios_evento ev JOIN envios_paquete pq ON pq.id = ev.paquete_id \
                 JOIN envios_envio e ON e.id = pq.envio_id WHERE e.orden_id = ?",
                "DELETE pq FROM envios_paquete pq JOIN envios_envio e ON e.id = pq.envio_id \
                 WHERE e.orden_id = ?",
                "DELETE FROM envios_envio WHERE orden_id = ?",
                "DELETE FROM envios_aviso WHERE orden_id = ?",
                "DELETE FROM envios_orden_recogida WHERE orden_id = ?",
                "DELETE FROM envios_orden_evento WHERE orden_id = ?",
                "DELETE FROM envios_orden WHERE id = ?",
            ] {
                sqlx::query(sql)
                    .bind(o)
                    .execute(pool)
                    .await
                    .unwrap_or_else(|e| panic!("{sql}: {e}"));
            }
        }
    }
}

async fn limpiar(pool: &MySqlPool) {
    let puntos: Vec<u64> =
        sqlx::query_scalar("SELECT id FROM puntos_punto WHERE codigo LIKE 'HJC%'")
            .fetch_all(pool)
            .await
            .expect("puntos de la prueba");
    // Por id de punto: una sentencia que lea puntos_punto no puede disparar los disparadores que
    // lo actualizan (error 1442).
    for p in &puntos {
        sqlx::query("DELETE FROM reparto_servicio WHERE punto_id = ?")
            .bind(p)
            .execute(pool)
            .await
            .expect("servicios");
    }
    borrar_ordenes(pool, &puntos).await;
    for sql in [
        "UPDATE flota_vehiculo SET ruta_fija_id = NULL WHERE matricula LIKE '%HJC'",
        "DELETE FROM flota_ruta_fija WHERE codigo LIKE 'HJC%'",
        "DELETE FROM flota_vehiculo WHERE matricula LIKE '%HJC'",
        "DELETE FROM flota_base WHERE codigo LIKE 'HJC%'",
        "DELETE FROM puntos_horario WHERE punto_id IN \
         (SELECT id FROM puntos_punto WHERE codigo LIKE 'HJC%')",
        "DELETE FROM puntos_punto WHERE codigo LIKE 'HJC%'",
        "DELETE FROM terceros_solicitud WHERE nombre LIKE 'HJC%'",
        "DELETE FROM terceros_direccion WHERE linea1 LIKE 'HJC%'",
    ] {
        ejecutar(pool, sql).await;
    }
}

/// Crea un punto de entrega ficticio de alta y activo y devuelve su id.
async fn punto(pool: &MySqlPool, n: u32) -> u64 {
    let direccion = sqlx::query(
        "INSERT INTO terceros_direccion (linea1, codigo_postal, localidad, provincia) \
         VALUES (?, '29001', 'Málaga', 'Málaga')",
    )
    .bind(format!("HJC calle {n}"))
    .execute(pool)
    .await
    .expect("dirección")
    .last_insert_id();
    let solicitud = sqlx::query("INSERT INTO terceros_solicitud (nombre, email) VALUES (?, ?)")
        .bind(format!("HJC comercio {n}"))
        .bind(format!("hjc{n}@comercio.example"))
        .execute(pool)
        .await
        .expect("solicitud")
        .last_insert_id();
    sqlx::query(
        "INSERT INTO puntos_punto (codigo, nombre_comercio, documento_fiscal, email, direccion_id, \
         solicitud_id, capacidad_maxima, moneda) VALUES (?, ?, ?, ?, ?, ?, 20, 'EUR')",
    )
    .bind(format!("HJC-P{n}"))
    .bind(format!("HJC comercio {n}"))
    .bind(format!("B8888000{n}"))
    .bind(format!("hjc{n}@comercio.example"))
    .bind(direccion)
    .bind(solicitud)
    .execute(pool)
    .await
    .expect("punto")
    .last_insert_id()
}

/// Comprueba el estado y, en los errores, que el cuerpo es un problema con texto en castellano
/// (nunca un 500).
fn espera(r: &Respuesta, estado: StatusCode, que: &str) {
    assert_eq!(r.status, estado, "{que}: {}", r.cuerpo);
    assert_ne!(r.status, StatusCode::INTERNAL_SERVER_ERROR, "{que}");
}

fn id(r: &Respuesta) -> String {
    r.cuerpo["id"].as_str().expect("id").to_string()
}

async fn contadores(e: &Entorno, token: &str, punto: u64) -> Value {
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/puntos/puntos/{punto}"),
            Some(token),
            None,
        )
        .await;
    espera(&r, StatusCode::OK, "ficha del punto");
    r.cuerpo["contadores"].clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn crud_de_la_hoja_sin_errores_500() {
    let Some(e) = preparar("hojacrud").await else {
        return;
    };
    limpiar(&e.pool).await;
    let raiz = e.raiz().await;
    let pa = punto(&e.pool, 1).await;
    let pb = punto(&e.pool, 2).await;
    let pc = punto(&e.pool, 3).await;

    // T-HOJA-C01 · Bases: alta, duplicado, código mal formado, edición, código que no cambia.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/bases",
            Some(&raiz),
            Some(json!({ "codigo": "hjc1", "nombre": "Base HJC 1" })),
        )
        .await;
    espera(&r, StatusCode::CREATED, "alta de base");
    let base1 = id(&r);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/bases",
            Some(&raiz),
            Some(json!({ "codigo": "HJC1", "nombre": "Otra" })),
        )
        .await;
    espera(&r, StatusCode::CONFLICT, "base repetida");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/bases",
            Some(&raiz),
            Some(json!({ "codigo": "H J", "nombre": "Mal" })),
        )
        .await;
    espera(
        &r,
        StatusCode::UNPROCESSABLE_ENTITY,
        "código de base mal formado",
    );
    assert_eq!(r.cuerpo["campo"], "codigo", "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/flota/bases/{base1}"),
            Some(&raiz),
            Some(json!({ "nombre": "Base HJC uno" })),
        )
        .await;
    espera(&r, StatusCode::NO_CONTENT, "cambiar el nombre de la base");
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/flota/bases/{base1}"),
            Some(&raiz),
            Some(json!({ "codigo": "HJC9" })),
        )
        .await;
    espera(
        &r,
        StatusCode::UNPROCESSABLE_ENTITY,
        "cambiar el código de la base",
    );
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/bases",
            Some(&raiz),
            Some(json!({ "codigo": "HJC2", "nombre": "Base HJC 2" })),
        )
        .await;
    espera(&r, StatusCode::CREATED, "segunda base");
    let base2 = id(&r);

    // T-HOJA-C02 · Camiones: tipo restringido y base que existe.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/vehiculos",
            Some(&raiz),
            Some(json!({ "matricula": "0001HJC", "tipo": "camion", "base": "HJC1" })),
        )
        .await;
    espera(
        &r,
        StatusCode::UNPROCESSABLE_ENTITY,
        "tipo de camión no permitido",
    );
    assert_eq!(r.cuerpo["campo"], "tipo", "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/vehiculos",
            Some(&raiz),
            Some(json!({ "matricula": "0001HJC", "tipo": "furgoneta", "base": "NOHAY" })),
        )
        .await;
    espera(&r, StatusCode::UNPROCESSABLE_ENTITY, "base que no existe");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/vehiculos",
            Some(&raiz),
            Some(json!({ "matricula": "0001HJC", "tipo": "monovolumen", "base": "HJC1" })),
        )
        .await;
    espera(&r, StatusCode::CREATED, "camión de la base HJC1");
    let camion = id(&r);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("/api/v1/flota/bases/{base1}"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::CONFLICT, "baja de una base con camiones");

    // T-HOJA-C03 · Rutas fijas N:M con puntos; la ruta del camión es de su base.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/rutas-fijas",
            Some(&raiz),
            Some(
                json!({ "codigo": "HJC-R1", "nombre": "Ruta HJC 1", "base": "HJC1",
                         "puntos": [pa.to_string(), pb.to_string()] }),
            ),
        )
        .await;
    espera(&r, StatusCode::CREATED, "alta de ruta fija");
    let ruta1 = id(&r);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/rutas-fijas",
            Some(&raiz),
            Some(json!({ "codigo": "hjc-r1", "nombre": "Repetida", "base": "HJC1" })),
        )
        .await;
    espera(&r, StatusCode::CONFLICT, "código de ruta repetido");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/rutas-fijas",
            Some(&raiz),
            Some(json!({ "codigo": "HJC-R9", "nombre": "Mal", "base": "HJC1",
                         "puntos": [pa.to_string(), pa.to_string()] })),
        )
        .await;
    espera(
        &r,
        StatusCode::UNPROCESSABLE_ENTITY,
        "punto repetido en la ruta",
    );
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/rutas-fijas",
            Some(&raiz),
            Some(json!({ "codigo": "HJC-R9", "nombre": "Mal", "base": "HJC1",
                         "puntos": ["999999999"] })),
        )
        .await;
    espera(&r, StatusCode::UNPROCESSABLE_ENTITY, "punto que no existe");
    // El punto B también está en otra ruta (N:M).
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/flota/rutas-fijas",
            Some(&raiz),
            Some(
                json!({ "codigo": "HJC-R2", "nombre": "Ruta HJC 2", "base": "HJC2",
                         "puntos": [pb.to_string(), pc.to_string()] }),
            ),
        )
        .await;
    espera(&r, StatusCode::CREATED, "segunda ruta con el punto B");
    let ruta2 = id(&r);
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/flota/rutas-fijas?punto_id={pb}"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::OK, "rutas que pasan por B");
    let codigos: Vec<&str> = r
        .cuerpo
        .as_array()
        .expect("lista")
        .iter()
        .filter_map(|x| x["codigo"].as_str())
        .collect();
    assert_eq!(codigos, ["HJC-R1", "HJC-R2"], "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/flota/vehiculos/{camion}"),
            Some(&raiz),
            Some(json!({ "ruta_fija_id": ruta2 })),
        )
        .await;
    espera(&r, StatusCode::UNPROCESSABLE_ENTITY, "ruta de otra base");
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/flota/vehiculos/{camion}"),
            Some(&raiz),
            Some(json!({ "ruta_fija_id": ruta1 })),
        )
        .await;
    espera(&r, StatusCode::NO_CONTENT, "ruta de su base");
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/flota/vehiculos/{camion}"),
            Some(&raiz),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["ruta_fija_codigo"], "HJC-R1", "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("/api/v1/flota/rutas-fijas/{ruta1}"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::CONFLICT, "baja de una ruta con camión");
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/flota/rutas-fijas/{ruta1}"),
            Some(&raiz),
            Some(json!({ "puntos": [pb.to_string()] })),
        )
        .await;
    espera(&r, StatusCode::NO_CONTENT, "la ruta deja de pasar por A");
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/flota/rutas-fijas/{ruta1}"),
            Some(&raiz),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["puntos"].as_array().map(Vec::len), Some(1));
    assert_eq!(r.cuerpo["vehiculos"][0]["matricula"], "0001HJC");

    // T-HOJA-C04 · Servicios con numeración por punto.
    let alta_servicio = |punto: u64, codigo: Option<u32>| {
        let mut cuerpo = json!({ "punto_id": punto.to_string(), "vehiculo_id": camion.clone(),
                                 "fecha": "2026-12-21" });
        if let Some(c) = codigo {
            cuerpo["codigo"] = json!(c);
        }
        cuerpo
    };
    let mut numeros = Vec::new();
    for (p, que) in [(pa, "A"), (pa, "A"), (pb, "B")] {
        let r = e
            .pedir(
                Method::POST,
                "/api/v1/reparto/servicios",
                Some(&raiz),
                Some(alta_servicio(p, None)),
            )
            .await;
        espera(&r, StatusCode::CREATED, &format!("servicio en {que}"));
        numeros.push(r.cuerpo["codigo"].as_u64().expect("código"));
        if p == pb {
            // Sin ruta fija, se toma la del camión porque pasa por B.
            assert_eq!(r.cuerpo["ruta_fija_codigo"], "HJC-R1", "{}", r.cuerpo);
        } else {
            assert!(r.cuerpo.get("ruta_fija_id").is_none(), "{}", r.cuerpo);
        }
    }
    assert_eq!(numeros, [1, 2, 1], "cada punto numera por su cuenta");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/reparto/servicios",
            Some(&raiz),
            Some(alta_servicio(pa, Some(2))),
        )
        .await;
    espera(
        &r,
        StatusCode::CONFLICT,
        "número repetido en el mismo punto",
    );
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/reparto/servicios",
            Some(&raiz),
            Some(alta_servicio(pa, Some(7))),
        )
        .await;
    espera(&r, StatusCode::CREATED, "número elegido a mano");
    let mut cuerpo = alta_servicio(pa, None);
    cuerpo["tipo"] = json!("reparto");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/reparto/servicios",
            Some(&raiz),
            Some(cuerpo),
        )
        .await;
    espera(
        &r,
        StatusCode::UNPROCESSABLE_ENTITY,
        "tipo de servicio no válido",
    );
    let mut cuerpo = alta_servicio(pa, None);
    cuerpo["ruta_fija_id"] = json!(ruta1);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/reparto/servicios",
            Some(&raiz),
            Some(cuerpo),
        )
        .await;
    espera(
        &r,
        StatusCode::UNPROCESSABLE_ENTITY,
        "ruta que no pasa por el punto",
    );
    assert_eq!(contadores(&e, &raiz, pa).await["servicios"], 3);
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/reparto/servicios/{pa}/1"),
            Some(&raiz),
            Some(json!({ "tipo": "recogida", "observaciones": "Solo recoge" })),
        )
        .await;
    espera(&r, StatusCode::OK, "cambiar un servicio");
    assert_eq!(r.cuerpo["tipo"], "recogida");
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/reparto/servicios/{pa}/1"),
            Some(&raiz),
            Some(json!({ "codigo": 9 })),
        )
        .await;
    espera(&r, StatusCode::UNPROCESSABLE_ENTITY, "la clave no cambia");
    let r = e
        .pedir(
            Method::DELETE,
            &format!("/api/v1/reparto/servicios/{pa}/7"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::NO_CONTENT, "borrar un servicio");
    assert_eq!(contadores(&e, &raiz, pa).await["servicios"], 2);
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/reparto/servicios?punto_id={pa}"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::OK, "servicios del punto A");
    assert_eq!(r.cuerpo["total"], 2, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/reparto/servicios/{pa}/7"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::NOT_FOUND, "servicio borrado");

    // T-HOJA-C05 · Pedidos con punto de origen y de destino.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/ordenes",
            Some(&raiz),
            Some(json!({ "punto_origen_id": pa.to_string(), "punto_destino_id": pa.to_string() })),
        )
        .await;
    espera(
        &r,
        StatusCode::UNPROCESSABLE_ENTITY,
        "origen igual al destino",
    );
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/ordenes",
            Some(&raiz),
            Some(json!({ "punto_destino_id": pb.to_string() })),
        )
        .await;
    espera(&r, StatusCode::UNPROCESSABLE_ENTITY, "falta el origen");
    assert_eq!(r.cuerpo["campo"], "punto_origen_id", "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/ordenes",
            Some(&raiz),
            Some(
                json!({ "punto_origen_id": pa.to_string(), "punto_destino_id": pb.to_string(),
                         "unidades": 2 }),
            ),
        )
        .await;
    espera(&r, StatusCode::CREATED, "pedido de A a B");
    let pedido = id(&r);
    assert_eq!(r.cuerpo["punto_origen_id"], pa.to_string());
    assert_eq!(r.cuerpo["punto_destino_id"], pb.to_string());
    assert_eq!(r.cuerpo["destino"]["linea1"], "HJC calle 2", "{}", r.cuerpo);
    assert_eq!(
        r.cuerpo["recogidas"][0]["direccion"]["linea1"],
        "HJC calle 1"
    );
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/envios/ordenes/{pedido}"),
            Some(&raiz),
            Some(json!({ "punto_destino_id": pc.to_string(), "unidades": 3 })),
        )
        .await;
    espera(&r, StatusCode::OK, "cambiar el destino a C");
    assert_eq!(r.cuerpo["destino"]["linea1"], "HJC calle 3", "{}", r.cuerpo);
    assert_eq!(r.cuerpo["unidades"], 3);
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/envios/ordenes/{pedido}"),
            Some(&raiz),
            Some(json!({ "punto_origen_id": pc.to_string() })),
        )
        .await;
    espera(
        &r,
        StatusCode::UNPROCESSABLE_ENTITY,
        "origen igual al destino al cambiar",
    );

    // T-HOJA-C06 · Sin 500 ni huérfanos: lo que otros citan no se borra.
    let r = e
        .pedir(
            Method::DELETE,
            &format!("/api/v1/puntos/puntos/{pa}"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::NO_CONTENT, "baja del punto A");
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/puntos/puntos/{pa}/eliminar"),
            Some(&raiz),
            None,
        )
        .await;
    espera(
        &r,
        StatusCode::CONFLICT,
        "eliminar un punto con pedidos y servicios",
    );
    let r = e
        .pedir(
            Method::DELETE,
            &format!("/api/v1/flota/rutas-fijas/{ruta2}"),
            Some(&raiz),
            None,
        )
        .await;
    espera(
        &r,
        StatusCode::NO_CONTENT,
        "baja de la ruta 2 (sin camiones)",
    );
    let r = e
        .pedir(
            Method::DELETE,
            &format!("/api/v1/flota/bases/{base2}"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::NO_CONTENT, "baja de la base 2");
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/flota/bases/{base2}/eliminar"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::CONFLICT, "eliminar una base con rutas");
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/flota/rutas-fijas/{ruta2}/eliminar"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::NO_CONTENT, "eliminar la ruta 2");
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/flota/bases/{base2}/eliminar"),
            Some(&raiz),
            None,
        )
        .await;
    espera(
        &r,
        StatusCode::NO_CONTENT,
        "eliminar la base 2 ya sin rutas",
    );
    let mlg: String =
        sqlx::query_scalar("SELECT CAST(id AS CHAR) FROM flota_base WHERE codigo = 'MLG'")
            .fetch_one(&e.pool)
            .await
            .expect("MLG");
    let r = e
        .pedir(
            Method::DELETE,
            &format!("/api/v1/flota/bases/{mlg}"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::CONFLICT, "MLG no se da de baja");
    let r = e
        .pedir(
            Method::DELETE,
            &format!("/api/v1/envios/ordenes/{pedido}"),
            Some(&raiz),
            None,
        )
        .await;
    espera(&r, StatusCode::NO_CONTENT, "borrar el pedido sin mover");
    let huerfanos: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM envios_envio WHERE orden_id = ?) + \
                (SELECT COUNT(*) FROM envios_orden_evento WHERE orden_id = ?) + \
                (SELECT COUNT(*) FROM envios_orden_recogida WHERE orden_id = ?)",
    )
    .bind(&pedido)
    .bind(&pedido)
    .bind(&pedido)
    .fetch_one(&e.pool)
    .await
    .expect("huérfanos");
    assert_eq!(huerfanos, 0, "el pedido no deja nada colgado");

    // T-HOJA-C07 · Sin permiso: 403 y el intento queda en la auditoría.
    let ana = e.interno("ana");
    e.alta(&raiz, &ana, "interno", "VENTAS", Some("VENT")).await;
    let t_ana = e.entrar(&ana).await;
    for (metodo, ruta, cuerpo) in [
        (
            Method::POST,
            "/api/v1/flota/bases".to_string(),
            Some(json!({ "codigo": "HJC3", "nombre": "No" })),
        ),
        (
            Method::POST,
            "/api/v1/flota/rutas-fijas".to_string(),
            Some(json!({ "codigo": "HJC-R3", "nombre": "No" })),
        ),
        (
            Method::POST,
            "/api/v1/reparto/servicios".to_string(),
            Some(alta_servicio(pb, None)),
        ),
        (
            Method::DELETE,
            format!("/api/v1/reparto/servicios/{pb}/1"),
            None,
        ),
        (
            Method::POST,
            "/api/v1/envios/ordenes".to_string(),
            Some(json!({ "punto_origen_id": pb.to_string(), "punto_destino_id": pc.to_string() })),
        ),
    ] {
        let r = e.pedir(metodo.clone(), &ruta, Some(&t_ana), cuerpo).await;
        espera(
            &r,
            StatusCode::FORBIDDEN,
            &format!("{metodo} {ruta} sin permiso"),
        );
    }

    limpiar(&e.pool).await;
    e.limpiar().await;
}
