//! Envíos de particulares de principio a fin, contra una MariaDB real (HU-87, HU-39; RF-19,
//! RF-24, RF-25, RF-28, RN-11; RL2 §3) [PROPUESTA · RL2].
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): la clienta, sus
//! direcciones y sus envíos se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::json;

const CALLE: &str = "Calle Prueba Particular";

async fn limpiar(e: &Entorno) {
    let externo = format!("{}%@externo.example", e.prefijo);
    let calle = format!("{CALLE}%");
    for (sql, patron) in [
        // Tramos de tarifa de prueba (en la aplicación no se borran: se cierran).
        (
            "DELETE t FROM envios_tarifa t JOIN envios_tipo_paquete p ON p.id = t.tipo_paquete_id \
             WHERE p.codigo = ? AND t.modalidad = 'punto_recogida'",
            "PAQ_GRA",
        ),
        (
            "DELETE v FROM envios_evento v JOIN envios_paquete p ON p.id = v.paquete_id \
             JOIN envios_envio s ON s.id = p.envio_id \
             JOIN terceros_cliente c ON c.id = s.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE p FROM envios_paquete p JOIN envios_envio s ON s.id = p.envio_id \
             JOIN terceros_cliente c ON c.id = s.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE s FROM envios_envio s JOIN terceros_cliente c ON c.id = s.cliente_id \
             WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE cd FROM terceros_cliente_direccion cd \
             JOIN terceros_cliente c ON c.id = cd.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE FROM terceros_cliente WHERE email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            calle.as_str(),
        ),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    e.limpiar().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn un_particular_cotiza_contrata_paga_y_logistica_lo_entrega() {
    let Some(e) = preparar("envios").await else {
        return;
    };
    limpiar(&e).await;

    // --- Público: tipos de paquete y cotización, sin sesión.
    let r = e
        .pedir(Method::GET, "/api/v1/envios/tipos-paquete", None, None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let tipos = r.cuerpo.as_array().expect("lista");
    assert!(tipos.iter().any(|t| t["codigo"] == "CARTA"), "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/cotizacion",
            None,
            Some(json!({
                "tipo_paquete": "paq_peq",
                "peso_g": 1500,
                "codigo_postal_origen": "29001",
                "codigo_postal_destino": "29600",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["precio"]["centimos"], 595);
    assert_eq!(r.cuerpo["dias_laborables"], 1);
    // Demasiado peso para una carta: 422.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/cotizacion",
            None,
            Some(json!({
                "tipo_paquete": "CARTA",
                "peso_g": 900,
                "codigo_postal_origen": "29001",
                "codigo_postal_destino": "28001",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);

    // --- Una clienta del portal con su ficha, y Logística.
    let raiz = e.raiz().await;
    e.alta(
        &raiz,
        &e.interno("logistica"),
        "interno",
        "LOGISTICA",
        Some("LOG"),
    )
    .await;
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    let usuario = e
        .alta(&raiz, &e.interno("eva"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let eva = e.entrar(&e.interno("eva")).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(&ventas),
            Some(json!({
                "tipo": "particular",
                "nombre": "Eva",
                "apellidos": "Prueba Particular",
                "documento_fiscal": qa_comun::dni(52_345_678),
                "email": e.externo("eva"),
                "telefono": "600 000 401",
                "direccion": {
                    "linea1": format!("{CALLE} 1"),
                    "codigo_postal": "29001",
                    "localidad": "Málaga",
                    "provincia": "Málaga",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let cliente = r.cuerpo["id"].as_str().expect("id").to_string();
    // [PROVISIONAL] El registro propio del cliente (PI-68) aún no vincula la cuenta.
    sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
        .bind(usuario.parse::<u64>().expect("id"))
        .bind(cliente.parse::<u64>().expect("id"))
        .execute(&e.pool)
        .await
        .expect("vincula");

    // --- Contratar: sin sesión 401; Logística no es cliente (403); Eva sí.
    let peticion = json!({
        "tipo_paquete": "PAQ_PEQ",
        "peso_g": 1500,
        "destinatario": { "nombre": "Luis Destino", "telefono": "600 111 222", "email": "luis@ejemplo.es" },
        "destino": {
            "linea1": format!("{CALLE} 99"),
            "codigo_postal": "28001",
            "localidad": "Madrid",
            "provincia": "Madrid",
        },
    });
    let ruta = "/api/v1/envios/mis-envios";
    let r = e
        .pedir(Method::POST, ruta, None, Some(peticion.clone()))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e
        .pedir(Method::POST, ruta, Some(&logistica), Some(peticion.clone()))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(Method::POST, ruta, Some(&eva), Some(peticion))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let envio = r.cuerpo["id"].as_str().expect("id").to_string();
    let codigo = r.cuerpo["codigo_seguimiento"]
        .as_str()
        .expect("código")
        .to_string();
    assert!(codigo.starts_with("AMS-"), "{codigo}");
    assert_eq!(r.cuerpo["etiqueta"], "particular");
    assert_eq!(r.cuerpo["estado"], "solicitado");
    assert_eq!(r.cuerpo["pagado"], false);
    assert_eq!(r.cuerpo["precio"]["centimos"], 595);
    assert_eq!(r.cuerpo["recogida"]["codigo_postal"], "29001");
    assert!(
        r.cuerpo["codigo_qr"]
            .as_str()
            .is_some_and(|q| q.starts_with("PAQ-"))
    );
    assert_eq!(r.cuerpo["pasos"].as_array().expect("pasos").len(), 1);

    // --- Mis envíos y pago simulado (una sola vez).
    let r = e.pedir(Method::GET, ruta, Some(&eva), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let pago = format!("{ruta}/{envio}/pago");
    let r = e.pedir(Method::POST, &pago, Some(&eva), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["pagado"], true);
    let r = e.pedir(Method::POST, &pago, Some(&eva), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Logística lo ve en su bandeja y lo hace avanzar; los saltos no valen (409).
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/envios/envios?etiqueta=particular",
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo["datos"]
            .as_array()
            .expect("datos")
            .iter()
            .any(|d| d["id"] == envio.as_str())
    );
    let estado = format!("/api/v1/envios/envios/{envio}/estado");
    let r = e
        .pedir(
            Method::POST,
            &estado,
            Some(&logistica),
            Some(json!({ "estado": "entregado" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &estado,
            Some(&logistica),
            Some(json!({ "estado": "incidencia" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    for paso in ["recogido", "en_almacen", "en_reparto", "entregado"] {
        let r = e
            .pedir(
                Method::POST,
                &estado,
                Some(&logistica),
                Some(json!({ "estado": paso })),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{paso}: {}", r.cuerpo);
    }

    // --- Eva tiene un aviso por cada cambio.
    let (avisos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_notificacion WHERE usuario_id = ? AND evento = 'envios.envio_cambiado'",
    )
    .bind(usuario.parse::<u64>().expect("id"))
    .fetch_one(&e.pool)
    .await
    .expect("avisos");
    assert_eq!(avisos, 4);

    // --- Seguimiento público por código, sin datos personales.
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/seguimiento-envio/{codigo}"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "entregado");
    assert_eq!(r.cuerpo["localidad"], "Madrid");
    assert!(r.cuerpo.get("destinatario_nombre").is_none());
    assert_eq!(r.cuerpo["pasos"].as_array().expect("pasos").len(), 5);

    // --- Tarifas (RF-24): el jefe de Logística las mantiene; Logística sin el permiso, no.
    e.alta(
        &raiz,
        &e.interno("jefe-log"),
        "interno",
        "JEFE_DEPTO",
        Some("LOG"),
    )
    .await;
    let jefe = e.entrar(&e.interno("jefe-log")).await;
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
            "tipo_paquete": "PAQ_GRA",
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
            Some(tramo(0, Some(40000), 1)),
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
    assert!(r.cuerpo["vigente_hasta"].is_string());

    limpiar(&e).await;
}
