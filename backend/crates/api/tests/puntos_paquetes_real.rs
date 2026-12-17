//! Entrega en un punto de recogida de principio a fin, contra una MariaDB real (RF-63, RF-64,
//! PI-45, PI-48, P-14).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): el punto, su
//! comercio, la clienta, el pedido y las órdenes se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use chrono::Utc;
use envios::interfaz::{
    self, DatosRecogida, DireccionDestino, Estado, NuevaOrden, Origen, OrigenCambio,
};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};
use terceros::servicio::ServicioTerceros;
use terceros::solicitudes::CorreoDeNoRegistrado;

const NOMBRE: &str = "Prueba API punto paquetes";
const CALLE_PUNTO: &str = "Calle del Punto de Paquetes";
const CORREO_COMERCIO: &str = "prueba-api-ppaq@comercio.example";
const FIRMA: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

async fn limpiar(e: &Entorno) {
    let externo = format!("{}%@externo.example", e.prefijo);
    let calle = format!("{CALLE_PUNTO}%");
    let articulo = format!("{NOMBRE}%");
    // Primero las órdenes y pedidos de la clienta (y el punto sin su cuenta), después los
    // usuarios de la prueba y, al final, el punto.
    for (sql, patron) in [
        (
            "UPDATE puntos_punto SET usuario_id = NULL WHERE email = ?",
            CORREO_COMERCIO,
        ),
        (
            "DELETE x FROM envios_entrega_punto x JOIN envios_orden o ON o.id = x.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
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
             JOIN envios_envio v ON v.id = q.envio_id JOIN envios_orden o ON o.id = v.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE q FROM envios_paquete q JOIN envios_envio v ON v.id = q.envio_id \
             JOIN envios_orden o ON o.id = v.orden_id \
             JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE v FROM envios_envio v JOIN envios_orden o ON o.id = v.orden_id \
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
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    // El punto y su solicitud (sus mensajes se borran con ella) antes que los usuarios.
    for (sql, patron) in [
        (
            "DELETE h FROM puntos_horario h JOIN puntos_punto p ON p.id = h.punto_id \
             WHERE p.email = ?",
            CORREO_COMERCIO,
        ),
        ("DELETE FROM puntos_punto WHERE email = ?", CORREO_COMERCIO),
        (
            "DELETE FROM terceros_solicitud WHERE email = ?",
            CORREO_COMERCIO,
        ),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    e.limpiar().await;
    for (sql, patron) in [
        (
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            calle.as_str(),
        ),
        (
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            articulo.as_str(),
        ),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
}

fn id(r: &Value) -> String {
    r["id"].as_str().expect("id").to_string()
}

fn numero(texto: &str) -> u64 {
    texto.parse().expect("número")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn paquetes_en_un_punto_de_recogida_por_http() {
    let Some(e) = preparar("ppaq").await else {
        return;
    };
    limpiar(&e).await;

    // --- Usuarios: compras, ventas, logística, la clienta y la cuenta del comercio.
    let raiz = e.raiz().await;
    for (nombre, rol, departamento) in [
        ("compras", "COMPRAS", Some("COMP")),
        ("ventas", "VENTAS", Some("VENT")),
        ("logistica", "LOGISTICA", Some("LOG")),
    ] {
        e.alta(&raiz, &e.interno(nombre), "interno", rol, departamento)
            .await;
    }
    let usuario_ana = e
        .alta(&raiz, &e.interno("ana"), "cliente", "CLIENTE", None)
        .await;
    let usuario_tienda = e
        .alta(&raiz, &e.interno("tienda"), "comercio", "COMERCIO", None)
        .await;
    let compras = e.entrar(&e.interno("compras")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let tienda = e.entrar(&e.interno("tienda")).await;

    // --- El punto: solicitud del comercio, alta y cuenta vinculada (RN-13).
    let solicitud = ServicioTerceros::new(e.pool.clone())
        .recibir_correo_de_no_registrado(&CorreoDeNoRegistrado {
            nombre: "Kiosco Ficticio",
            email: CORREO_COMERCIO,
            telefono: Some("952 000 111"),
            destinatario_usuario_id: None,
            destinatario_email: "info@amason.example",
            asunto: "Queremos ser punto de recogida",
            texto: "Tenemos un kiosco.",
        })
        .await
        .expect("solicitud")
        .to_string();
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/puntos/puntos",
            Some(&raiz),
            Some(json!({
                "solicitud_id": solicitud,
                "nombre_comercio": "Kiosco Ficticio",
                "documento_fiscal": "B87654323",
                "direccion": {
                    "linea1": format!("{CALLE_PUNTO} 7"),
                    "codigo_postal": "29017",
                    "localidad": "Málaga",
                    "provincia": "Málaga",
                },
                "capacidad_maxima": 2,
                "comision": { "centimos": 40 },
                "horarios": [],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let punto_id = id(&r.cuerpo);
    let punto = r.cuerpo["codigo"].as_str().expect("código").to_string();
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/puntos/puntos/{punto_id}/cuenta"),
            Some(&raiz),
            Some(json!({ "usuario_id": usuario_tienda })),
        )
        .await;
    assert!(r.status.is_success(), "{}", r.cuerpo);

    // --- Mi punto: el comercio no tiene paquetes; logística no tiene permiso (403).
    let mis = "/api/v1/envios/mi-punto/paquetes";
    let r = e.pedir(Method::GET, mis, Some(&tienda), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["punto_codigo"], punto.as_str());
    assert_eq!(r.cuerpo["dias_custodia"], 3);
    assert_eq!(r.cuerpo["paquetes"], json!([]));
    let r = e.pedir(Method::GET, mis, Some(&logistica), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);

    // --- Artículo, clienta y pedido.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/catalogo/articulos",
            Some(&compras),
            Some(json!({
                "nombre": format!("{NOMBRE} taza"),
                "precio_venta": { "centimos": 900, "moneda": "EUR" },
                "impuesto": "IVA21",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let articulo = id(&r.cuerpo);
    let cliente = e.cliente(&ventas, "Ana", 31).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/pedidos/pedidos",
            Some(&ventas),
            Some(json!({
                "cliente_id": cliente,
                "canal": "portal",
                "lineas": [{ "articulo_id": articulo, "cantidad": 1 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido_id = numero(&id(&r.cuerpo));
    let pedido_codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();

    // --- La orden al punto, como hará el Marketplace (RF-64).
    let recogidas = [DatosRecogida {
        proveedor_id: None,
        direccion: DireccionDestino {
            destinatario: "Vendedor Ficticio SL",
            linea1: "Polígono de Prueba 4",
            linea2: None,
            codigo_postal: "29590",
            localidad: "Campanillas",
            provincia: "Málaga",
            pais: "ES",
        },
        telefono: None,
        unidades: 1,
    }];
    let nueva = NuevaOrden {
        pedido_id,
        pedido_codigo: &pedido_codigo,
        cliente_usuario_id: Some(numero(&usuario_ana)),
        origen: Origen::Vendedor,
        almacen_id: None,
        unidades: 1,
        destino: DireccionDestino {
            destinatario: "Ana De Prueba",
            linea1: "Calle QA 31",
            linea2: None,
            codigo_postal: "28001",
            localidad: "Madrid",
            provincia: "Madrid",
            pais: "ES",
        },
        direccion_destino_id: None,
        punto_recogida: Some(punto.as_str()),
        plazo_entrega: Utc::now().date_naive() + chrono::Days::new(3),
        peso_g: Some(400),
        recogidas: &recogidas,
    };
    let usuario = numero(&usuario_ana);
    let mut tx = e.pool.begin().await.expect("transacción");
    // Un punto que no existe no vale (422).
    assert!(matches!(
        interfaz::crear_orden(
            &mut tx,
            &NuevaOrden {
                punto_recogida: Some("PUN-999999"),
                ..nueva.clone()
            },
            usuario
        )
        .await,
        Err(nucleo::ErrorNucleo::Validacion { .. })
    ));
    let orden = interfaz::crear_orden(&mut tx, &nueva, usuario)
        .await
        .expect("orden al punto");
    let otra = interfaz::crear_orden(&mut tx, &nueva, usuario)
        .await
        .expect("otra orden al punto");
    // Capacidad 2: la tercera no cabe (409).
    assert!(matches!(
        interfaz::crear_orden(&mut tx, &nueva, usuario).await,
        Err(nucleo::ErrorNucleo::Conflicto(_))
    ));
    tx.commit().await.expect("confirma");

    // El destino copiado es el del punto, con el nombre de la clienta.
    let destino = {
        let mut c = e.pool.acquire().await.expect("conexión");
        interfaz::destino_de_orden(&mut c, orden.id)
            .await
            .expect("destino")
            .expect("existe")
    };
    assert_eq!(destino.punto_destino_id, Some(numero(&punto_id)));
    assert_eq!(destino.destino.linea1, format!("{CALLE_PUNTO} 7"));
    assert_eq!(destino.destino.codigo_postal, "29017");
    assert_eq!(destino.destino.destinatario, "Ana De Prueba");
    assert_eq!(destino.direccion_destino_id, None);

    // --- Logística la lleva hasta el reparto; antes, el comercio no puede darla por llegada.
    let llegada = |codigo: &str| format!("{mis}/{codigo}/llegada");
    let r = e
        .pedir(Method::POST, &llegada(&orden.codigo), Some(&tienda), None)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    for o in [orden.id, otra.id] {
        let mut tx = e.pool.begin().await.expect("transacción");
        for estado in [
            Estado::RecogidaPendiente,
            Estado::Recogida,
            Estado::EnTransito,
            Estado::EnReparto,
        ] {
            interfaz::avanzar(&mut tx, o, estado, OrigenCambio::Sistema, None, None)
                .await
                .expect("avanza");
        }
        tx.commit().await.expect("confirma");
    }
    let r = e.pedir(Method::GET, mis, Some(&tienda), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let paquetes = r.cuerpo["paquetes"].as_array().expect("paquetes");
    assert_eq!(paquetes.len(), 2, "{}", r.cuerpo);
    assert_eq!(paquetes[0]["estado"], "en_reparto");
    assert_eq!(paquetes[0]["destinatario"], "Ana De Prueba");
    // P-14: ni teléfono, ni dirección, ni contenido.
    for campo in ["telefono", "linea1", "direccion", "lineas"] {
        assert!(paquetes[0].get(campo).is_none(), "{campo}");
    }

    // --- El repartidor da por entregada la otra: queda en el punto (RF-64).
    let mut tx = e.pool.begin().await.expect("transacción");
    let cambio = interfaz::avanzar(
        &mut tx,
        otra.id,
        Estado::Entregada,
        OrigenCambio::AppRepartidor,
        None,
        None,
    )
    .await
    .expect("entrega en el punto");
    tx.commit().await.expect("confirma");
    assert_eq!(cambio.estado, Estado::EnPunto);

    // --- El comercio registra la llegada de la primera: ya cuenta la custodia (PI-45).
    let r = e
        .pedir(Method::POST, &llegada(&orden.codigo), Some(&ventas), None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &llegada("ENV-1999-999999"),
            Some(&tienda),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = e
        .pedir(Method::POST, &llegada(&orden.codigo), Some(&tienda), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "en_punto");
    assert_eq!(r.cuerpo["plazo_vencido"], false);
    assert!(r.cuerpo["vence_en"].is_string(), "{}", r.cuerpo);
    let r = e
        .pedir(Method::POST, &llegada(&orden.codigo), Some(&tienda), None)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let (punto_del_paquete, llegada_en): (Option<u64>, Option<chrono::NaiveDateTime>) =
        sqlx::query_as(
            "SELECT p.punto_id, p.llegada_punto_en FROM envios_paquete p \
             JOIN envios_envio v ON v.id = p.envio_id WHERE v.orden_id = ?",
        )
        .bind(orden.id)
        .fetch_one(&e.pool)
        .await
        .expect("paquete");
    assert_eq!(punto_del_paquete, Some(numero(&punto_id)));
    assert!(llegada_en.is_some());

    // --- El seguimiento público dice en qué punto está y hasta cuándo recogerlo.
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/seguimiento/{pedido_codigo}"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["punto_recogida"]["codigo"], punto.as_str());
    assert!(
        r.cuerpo["pasos"]
            .as_array()
            .expect("pasos")
            .contains(&json!("en_punto"))
    );

    // --- Entrega a la clienta: DNI mal (422); bien, con nombre, DNI y firma (PI-48).
    let entrega = format!("{mis}/{}/entrega", orden.codigo);
    let r = e
        .pedir(
            Method::POST,
            &entrega,
            Some(&tienda),
            Some(json!({ "nombre": "Ana De Prueba", "documento": "12345678A", "firma": FIRMA })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "documento");
    let r = e
        .pedir(
            Method::POST,
            &entrega,
            Some(&tienda),
            Some(json!({ "nombre": "Ana De Prueba", "documento": "12345678-z", "firma": FIRMA })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "entregada");
    assert!(r.cuerpo["recogido_en"].is_string(), "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &entrega,
            Some(&tienda),
            Some(json!({ "nombre": "Ana De Prueba", "documento": "12345678Z", "firma": FIRMA })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let (documento, punto_tras): (String, Option<u64>) = sqlx::query_as(
        "SELECT x.documento, p.punto_id FROM envios_entrega_punto x \
         JOIN envios_envio v ON v.orden_id = x.orden_id \
         JOIN envios_paquete p ON p.envio_id = v.id WHERE x.orden_id = ?",
    )
    .bind(orden.id)
    .fetch_one(&e.pool)
    .await
    .expect("entrega");
    assert_eq!(documento, "12345678Z");
    assert_eq!(punto_tras, None);
    // El DNI no sale en la auditoría (PI-112).
    let (en_auditoria,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'envios' \
         AND valores_despues LIKE '%12345678Z%'",
    )
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert_eq!(en_auditoria, 0);

    // --- La lista: primero la que espera, después la recogida.
    let r = e.pedir(Method::GET, mis, Some(&tienda), None).await;
    let estados: Vec<&str> = r.cuerpo["paquetes"]
        .as_array()
        .expect("paquetes")
        .iter()
        .map(|p| p["estado"].as_str().expect("estado"))
        .collect();
    assert_eq!(estados, ["en_punto", "entregada"], "{}", r.cuerpo);

    limpiar(&e).await;
}
