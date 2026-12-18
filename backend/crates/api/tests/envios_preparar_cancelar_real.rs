//! Almacén deja preparada una orden y el cliente cancela su envío, contra una MariaDB real
//! (RF-51, RF-74, §7.3, ADR-0023; hallazgos LOG-01 y REP-05 de las pruebas de extremo a extremo).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, el
//! cliente, el artículo, el pedido y la orden de prueba se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use chrono::Utc;
use envios::interfaz::{self, DireccionDestino, NuevaOrden, Origen};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API preparar y cancelar";
const CALLE: &str = "Calle de la Prueba Preparar";
const ALMACEN: &str = "PRUEBA-PREP-1";

async fn limpiar(e: &Entorno) {
    e.limpiar_facturacion().await;
    let externo = format!("{}%@externo.example", e.prefijo);
    let nombre = format!("{NOMBRE}%");
    let calle = format!("{CALLE}%");
    for (sql, patron) in [
        (
            "DELETE a FROM marketplace_aviso_logistica a JOIN envios_orden o \
             ON o.codigo = a.orden_codigo JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE a FROM envios_aviso a JOIN envios_orden o ON o.id = a.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE r FROM envios_orden_recogida r JOIN envios_orden o ON o.id = r.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM envios_evento x JOIN envios_paquete q ON q.id = x.paquete_id \
             JOIN envios_envio e ON e.id = q.envio_id \
             JOIN envios_orden o ON o.id = e.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM envios_cancelacion x JOIN envios_envio e ON e.id = x.envio_id \
             JOIN envios_orden o ON o.id = e.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM envios_paquete x JOIN envios_envio e ON e.id = x.envio_id \
             JOIN envios_orden o ON o.id = e.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE e FROM envios_envio e \
             JOIN envios_orden o ON o.id = e.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE ev FROM envios_orden_evento ev JOIN envios_orden o ON o.id = ev.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE o FROM envios_orden o JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE p FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id \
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
        ("DELETE FROM almacen_almacen WHERE codigo = ?", ALMACEN),
        (
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            calle.as_str(),
        ),
        (
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            nombre.as_str(),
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

fn id(r: &Value) -> String {
    r["id"].as_str().expect("id").to_string()
}

fn numero(texto: &str) -> u64 {
    texto.parse().expect("número")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn almacen_prepara_y_el_cliente_cancela_su_envio() {
    let Some(e) = preparar("envprep").await else {
        return;
    };
    limpiar(&e).await;

    // --- Almacén, ventas, compras y dos clientas del portal.
    let raiz = e.raiz().await;
    e.alta(&raiz, &e.interno("mozo"), "interno", "ALMACEN", Some("ALM"))
        .await;
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    e.alta(
        &raiz,
        &e.interno("compras"),
        "interno",
        "COMPRAS",
        Some("COMP"),
    )
    .await;
    let usuario_ana = e
        .alta(&raiz, &e.interno("ana"), "cliente", "CLIENTE", None)
        .await;
    e.alta(&raiz, &e.interno("beto"), "cliente", "CLIENTE", None)
        .await;
    let mozo = e.entrar(&e.interno("mozo")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let ana = e.entrar(&e.interno("ana")).await;
    let beto = e.entrar(&e.interno("beto")).await;

    // --- Un artículo, una clienta, un pedido y un almacén propio.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/catalogo/articulos",
            Some(&compras),
            Some(json!({
                "nombre": format!("{NOMBRE} lámpara"),
                "precio_venta": { "centimos": 2500, "moneda": "EUR" },
                "impuesto": "IVA21",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let articulo = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(&ventas),
            Some(json!({
                "tipo": "particular",
                "nombre": "Ana",
                "apellidos": "Prueba Preparar",
                "documento_fiscal": qa_comun::dni(51_234_598),
                "email": e.externo("ana"),
                "telefono": "600 000 398",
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
    let cliente = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/pedidos/pedidos",
            Some(&ventas),
            Some(json!({
                "cliente_id": cliente,
                "canal": "portal",
                "lineas": [{ "articulo_id": articulo, "cantidad": 2 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido_id = id(&r.cuerpo);
    let pedido_codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();
    let (direccion_id,): (u64,) =
        sqlx::query_as("SELECT id FROM terceros_direccion WHERE linea1 = ?")
            .bind(format!("{CALLE} 1"))
            .fetch_one(&e.pool)
            .await
            .expect("dirección");
    let almacen_id = sqlx::query(
        "INSERT INTO almacen_almacen (codigo, nombre, direccion_id) \
         VALUES (?, 'Centro de prueba de preparación', ?)",
    )
    .bind(ALMACEN)
    .bind(direccion_id)
    .execute(&e.pool)
    .await
    .expect("almacén")
    .last_insert_id();

    // --- La orden de entrega sale del almacén propio, como la crea el Marketplace.
    let mut tx = e.pool.begin().await.expect("transacción");
    let creada = interfaz::crear_orden(
        &mut tx,
        &NuevaOrden {
            pedido_id: numero(&pedido_id),
            pedido_codigo: &pedido_codigo,
            cliente_usuario_id: Some(numero(&usuario_ana)),
            origen: Origen::AlmacenPropio,
            almacen_id: Some(almacen_id),
            unidades: 2,
            destino: DireccionDestino {
                destinatario: "Ana Prueba Preparar",
                linea1: "Calle de la Prueba Preparar 1",
                linea2: None,
                codigo_postal: "29001",
                localidad: "Málaga",
                provincia: "Málaga",
                pais: "ES",
            },
            direccion_destino_id: None,
            punto_recogida: None,
            plazo_entrega: Utc::now().date_naive() + chrono::Days::new(3),
            peso_g: None,
            recogidas: &[],
        },
        numero(&usuario_ana),
    )
    .await
    .expect("orden creada");
    tx.commit().await.expect("confirma");
    let preparada = format!("/api/v1/envios/ordenes/{}/preparada", creada.id);

    // --- Preparar (LOG-01). Sin sesión, 401; la clienta no tiene el permiso, 403.
    let r = e.pedir(Method::POST, &preparada, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e.pedir(Method::POST, &preparada, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["title"], "Sin permiso");
    // Recibida: aún no está en preparación (409, con el título en castellano).
    let r = e.pedir(Method::POST, &preparada, Some(&mozo), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["title"], "Conflicto");
    // Almacén la pasa a preparación y prepara sus paquetes.
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/envios/ordenes/{}/estado", creada.id),
            Some(&mozo),
            Some(json!({ "estado": "en_preparacion" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(r.cuerpo["preparada_en"].is_null(), "{}", r.cuerpo);
    let r = e.pedir(Method::POST, &preparada, Some(&mozo), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(r.cuerpo["preparada_en"].is_string(), "{}", r.cuerpo);
    // La orden sigue en preparación hasta que el reparto la mete en una ruta (ADR-0023).
    assert_eq!(r.cuerpo["estado"], "en_preparacion");
    let mut c = e.pool.acquire().await.expect("conexión");
    let listos = interfaz::paquetes_listos(&mut c, almacen_id)
        .await
        .expect("listos");
    drop(c);
    assert_eq!(listos.len(), 1);
    assert_eq!(listos[0].orden_id, creada.id);
    // Dos veces no (409); una orden que no existe, 404.
    let r = e.pedir(Method::POST, &preparada, Some(&mozo), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/ordenes/999999999/preparada",
            Some(&mozo),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["title"], "No encontrado");
    // Queda en la auditoría.
    let (apuntes,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'envios' \
         AND entidad = 'envios_orden' AND entidad_id = ? AND resultado = 'ok' \
         AND valores_despues LIKE '%\"preparada\":true%'",
    )
    .bind(creada.id)
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert_eq!(apuntes, 1);

    // --- El cliente cancela su envío (REP-05, RF-74).
    let cancelar = format!("/api/v1/envios/mis-envios/{pedido_id}/cancelacion");
    let r = e
        .pedir(Method::POST, &cancelar, None, Some(json!({})))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    // Almacén no tiene el permiso del cliente (403); otro cliente no ve el pedido (404).
    let r = e
        .pedir(Method::POST, &cancelar, Some(&mozo), Some(json!({})))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(Method::POST, &cancelar, Some(&beto), Some(json!({})))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/mis-envios/abc/cancelacion",
            Some(&ana),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    // Motivo demasiado largo (422, en el campo «motivo»).
    let r = e
        .pedir(
            Method::POST,
            &cancelar,
            Some(&ana),
            Some(json!({ "motivo": "x".repeat(300) })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "motivo");
    assert_eq!(r.cuerpo["title"], "Datos no válidos");
    let r = e
        .pedir(
            Method::POST,
            &cancelar,
            Some(&ana),
            Some(json!({ "motivo": "Ya no lo necesito" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["anterior"], "en_preparacion");
    assert_eq!(r.cuerpo["durante_reparto"], false);
    assert_eq!(r.cuerpo["orden_codigo"], creada.codigo.as_str());
    // En el historial, con origen «cliente» y el motivo; y apuntada la cancelación (RN-10).
    let (origen, nota): (String, Option<String>) = sqlx::query_as(
        "SELECT CAST(origen AS CHAR), nota FROM envios_orden_evento \
         WHERE orden_id = ? AND estado = 'cancelada'",
    )
    .bind(creada.id)
    .fetch_one(&e.pool)
    .await
    .expect("evento de cancelación");
    assert_eq!(origen, "cliente");
    assert_eq!(nota.as_deref(), Some("Ya no lo necesito"));
    let (cancelaciones,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM envios_cancelacion x JOIN envios_envio e ON e.id = x.envio_id \
         WHERE e.orden_id = ?",
    )
    .bind(creada.id)
    .fetch_one(&e.pool)
    .await
    .expect("cancelación");
    assert_eq!(cancelaciones, 1);
    // Ya cancelado: no se cancela otra vez (409, con el estado en el detalle).
    let r = e
        .pedir(Method::POST, &cancelar, Some(&ana), Some(json!({})))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    assert!(
        r.cuerpo["detail"]
            .as_str()
            .is_some_and(|d| d.contains("Cancelada")),
        "{}",
        r.cuerpo
    );

    limpiar(&e).await;
}
