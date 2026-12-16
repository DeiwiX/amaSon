//! Rutas de `envios` de principio a fin, contra una MariaDB real (HU-17, HU-20, RF-26, PI-71).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, el
//! cliente, el artículo, el pedido y la orden de prueba se borran al empezar y al terminar.
//!
//! La orden se crea con `envios::interfaz::crear_orden`, como hará `marketplace` al confirmar
//! una compra.

mod qa_comun;

use std::time::Duration;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Method, Request, StatusCode, header};
use chrono::Utc;
use envios::interfaz::{self, DatosRecogida, DireccionDestino, NuevaOrden, Origen};
use nucleo::config::ConfigLimites;
use qa_comun::{Entorno, enviar, preparar, preparar_con_limites};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API envios";
const CALLE: &str = "Calle de la Prueba Envios";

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
async fn ordenes_de_envio_bandeja_de_logistica_y_seguimiento_por_http() {
    let Some(e) = preparar("envios").await else {
        return;
    };
    limpiar(&e).await;
    let ordenes = "/api/v1/envios/ordenes";

    // --- Sin sesión, 401; el seguimiento público no pide sesión y da 404 si no existe.
    let r = e.pedir(Method::GET, ordenes, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/envios/seguimiento/PED-1999-999999",
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/envios/seguimiento/%27%20OR%201",
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);

    // --- Logística, ventas, compras y una clienta del portal.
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
    let logistica = e.entrar(&e.interno("logistica")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let ana = e.entrar(&e.interno("ana")).await;

    // --- Un artículo, una clienta y un pedido (lo que hará el Marketplace).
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
                "apellidos": "Prueba Envíos",
                "documento_fiscal": qa_comun::dni(51_234_567),
                "email": e.externo("ana"),
                "telefono": "600 000 301",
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
                "lineas": [{ "articulo_id": articulo, "cantidad": 3 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido_id = id(&r.cuerpo);
    let pedido_codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();

    // --- La orden de envío, por la interfaz y en una transacción, como el Marketplace.
    let mut tx = e.pool.begin().await.expect("transacción");
    let plazo = Utc::now().date_naive() + chrono::Days::new(3);
    let destino = DireccionDestino {
        destinatario: "Ana Prueba Envíos",
        linea1: "Calle de la Prueba Envios 1",
        linea2: Some("2º B"),
        codigo_postal: "29001",
        localidad: "Málaga",
        provincia: "Málaga",
        pais: "ES",
    };
    // La mercancía la custodia el vendedor: Logística la recoge en su local (PI-120).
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
        telefono: Some("600000000"),
        unidades: 3,
    }];
    let nueva = NuevaOrden {
        pedido_id: numero(&pedido_id),
        pedido_codigo: &pedido_codigo,
        cliente_usuario_id: Some(numero(&usuario_ana)),
        origen: Origen::Vendedor,
        almacen_id: None,
        unidades: 3,
        destino,
        direccion_destino_id: None,
        plazo_entrega: plazo,
        recogidas: &recogidas,
    };
    // Sin dónde recoger, la orden del vendedor no vale (422).
    let sin_recogida = NuevaOrden {
        recogidas: &[],
        ..nueva.clone()
    };
    assert!(matches!(
        interfaz::crear_orden(&mut tx, &sin_recogida, numero(&usuario_ana)).await,
        Err(nucleo::ErrorNucleo::Validacion { .. })
    ));
    // Un almacén con origen «vendedor» no vale (422).
    let mal = NuevaOrden {
        almacen_id: Some(1),
        ..nueva.clone()
    };
    assert!(matches!(
        interfaz::crear_orden(&mut tx, &mal, numero(&usuario_ana)).await,
        Err(nucleo::ErrorNucleo::Validacion { .. })
    ));
    let creada = interfaz::crear_orden(&mut tx, &nueva, numero(&usuario_ana))
        .await
        .expect("orden creada");
    tx.commit().await.expect("confirma");
    assert!(creada.codigo.starts_with("ENV-"), "{}", creada.codigo);
    let orden = creada.id.to_string();
    let mut conexion = e.pool.acquire().await.expect("conexión");
    let estado = interfaz::estado_por_pedido(&mut conexion, numero(&pedido_id))
        .await
        .expect("estado")
        .expect("tiene orden");
    assert_eq!(estado.estado, interfaz::Estado::Recibida);
    assert_eq!(estado.codigo, creada.codigo);
    let varios = interfaz::estados_por_pedidos(&mut conexion, &[numero(&pedido_id), 0])
        .await
        .expect("estados");
    assert_eq!(varios.len(), 1);
    drop(conexion);

    // --- Bandeja de Logística: listado con búsqueda y filtro; ventas no la ve (403).
    let r = e
        .pedir(
            Method::GET,
            &format!("{ordenes}?q={pedido_codigo}&estado=recibida"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
    let fila = &r.cuerpo["datos"][0];
    assert_eq!(fila["codigo"], creada.codigo.as_str());
    assert_eq!(fila["pedido_codigo"], pedido_codigo.as_str());
    assert_eq!(fila["origen"], "vendedor");
    assert_eq!(fila["almacen_id"], Value::Null);
    assert_eq!(fila["unidades"], 3);
    assert_eq!(fila["destino"]["localidad"], "Málaga");
    assert_eq!(fila["plazo_entrega"], plazo.to_string());
    let r = e
        .pedir(
            Method::GET,
            &format!("{ordenes}?q={pedido_codigo}&estado=entregada"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["total"], 0, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, ordenes, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!("{ordenes}?tam=500"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);

    // --- Ficha: 404 si no existe o el id no es un número.
    for ruta in [format!("{ordenes}/abc"), format!("{ordenes}/999999999")] {
        let r = e.pedir(Method::GET, &ruta, Some(&logistica), None).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{ruta}: {}", r.cuerpo);
    }
    let r = e
        .pedir(
            Method::GET,
            &format!("{ordenes}/{orden}"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "recibida");
    assert_eq!(r.cuerpo["eventos"].as_array().expect("eventos").len(), 1);
    // Recorrido del vendedor: primero se recoge en su local (PI-120).
    assert_eq!(r.cuerpo["recorrido"], "desde_vendedor");
    assert_eq!(r.cuerpo["pasos"][1], "recogida_pendiente", "{}", r.cuerpo);
    assert_eq!(
        r.cuerpo["recogidas"][0]["direccion"]["localidad"],
        "Campanillas"
    );
    assert_eq!(r.cuerpo["recogidas"][0]["unidades"], 3);
    assert_eq!(
        r.cuerpo["siguientes"],
        json!(["recogida_pendiente", "incidencia", "cancelada"])
    );

    // --- Cambio de estado: 403 sin permiso, 422 estado inexistente o incidencia sin nota,
    // 409 transición no permitida.
    let cambiar = format!("{ordenes}/{orden}/estado");
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&ventas),
            Some(json!({ "estado": "en_preparacion" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&logistica),
            Some(json!({ "estado": "vendida" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&logistica),
            Some(json!({ "estado": "incidencia" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&logistica),
            Some(json!({ "estado": "entregada" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    // La preparación en almacén no es del recorrido del vendedor (409).
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&logistica),
            Some(json!({ "estado": "en_preparacion" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ordenes}/999999999/estado"),
            Some(&logistica),
            Some(json!({ "estado": "recogida_pendiente" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);

    // --- Se recoge en el vendedor y luego pasa a tránsito con una nota interna.
    for paso in ["recogida_pendiente", "recogida"] {
        let r = e
            .pedir(
                Method::POST,
                &cambiar,
                Some(&logistica),
                Some(json!({ "estado": paso })),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["estado"], paso);
    }
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&logistica),
            Some(json!({ "estado": "en_transito", "nota": "Nota interna de prueba" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let eventos = r.cuerpo["eventos"].as_array().expect("eventos");
    assert_eq!(eventos.len(), 4, "{}", r.cuerpo);
    assert_eq!(eventos[3]["estado"], "en_transito");
    assert_eq!(eventos[3]["nota"], "Nota interna de prueba");
    assert!(eventos[3]["usuario_nombre"].is_string(), "{}", r.cuerpo);

    // --- Logística no avisa a la clienta: deja un aviso para el Marketplace por el alta y por
    // cada cambio (PI-122); el Marketplace la avisa cuando le llegan (marketplace_real.rs).
    let (avisos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_notificacion \
         WHERE usuario_id = ? AND evento = 'envios.estado_cambiado'",
    )
    .bind(numero(&usuario_ana))
    .fetch_one(&e.pool)
    .await
    .expect("avisos");
    assert_eq!(avisos, 0);
    let salida: Vec<(String, String)> = sqlx::query_as(
        "SELECT tipo, JSON_UNQUOTE(JSON_EXTRACT(contenido, '$.estado')) FROM envios_aviso \
         WHERE orden_id = ? ORDER BY id",
    )
    .bind(&orden)
    .fetch_all(&e.pool)
    .await
    .expect("avisos de salida");
    let salida: Vec<(&str, &str)> = salida
        .iter()
        .map(|(t, e)| (t.as_str(), e.as_str()))
        .collect();
    assert_eq!(
        salida,
        [
            ("orden.admitida", "recibida"),
            ("orden.estado_cambiado", "recogida_pendiente"),
            ("orden.estado_cambiado", "recogida"),
            ("orden.estado_cambiado", "en_transito"),
        ]
    );
    let texto: (String,) =
        sqlx::query_as("SELECT GROUP_CONCAT(contenido) FROM envios_aviso WHERE orden_id = ?")
            .bind(&orden)
            .fetch_one(&e.pool)
            .await
            .expect("contenido");
    assert!(!texto.0.contains("Nota interna"), "{}", texto.0);
    // Y ella no ve la bandeja de Logística.
    let r = e.pedir(Method::GET, ordenes, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);

    // --- Seguimiento público: estado y localidad, sin destinatario, calle ni notas.
    let r = e
        .pedir(
            Method::GET,
            &format!(
                "/api/v1/envios/seguimiento/{}",
                pedido_codigo.to_lowercase()
            ),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["numero_pedido"], pedido_codigo.as_str());
    assert_eq!(r.cuerpo["orden_codigo"], creada.codigo.as_str());
    assert_eq!(r.cuerpo["estado"], "en_transito");
    assert_eq!(r.cuerpo["destino"]["localidad"], "Málaga");
    assert_eq!(r.cuerpo["eventos"].as_array().expect("eventos").len(), 4);
    assert_eq!(r.cuerpo["pasos"][2], "recogida", "{}", r.cuerpo);
    let texto = r.cuerpo.to_string();
    assert!(!texto.contains("Campanillas"), "{texto}");
    assert!(!texto.contains("Nota interna"), "{texto}");
    assert!(!texto.contains("Calle de la Prueba"), "{texto}");
    assert!(!texto.contains("Ana Prueba"), "{texto}");

    // --- El cambio y el intento denegado quedan en la auditoría (RF-106).
    let (apuntes,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'envios' \
         AND entidad = 'envios_orden' AND entidad_id = ?",
    )
    .bind(&orden)
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    // Alta, intento denegado y tres cambios.
    assert_eq!(apuntes, 5);

    limpiar(&e).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn el_seguimiento_publico_limita_las_peticiones() {
    let Some(e) = preparar_con_limites(
        "envios-limite",
        api::LimitesPeticiones::new(&ConfigLimites {
            seguimiento_por_minuto: 2,
            ..ConfigLimites::SIN_LIMITE
        }),
    )
    .await
    else {
        return;
    };
    let pedir = |ip: &str| {
        let mut peticion = Request::builder()
            .method(Method::GET)
            .uri("/api/v1/envios/seguimiento/PED-1999-999998")
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::empty())
            .expect("petición");
        let ip: std::net::SocketAddr = ip.parse().expect("IP");
        peticion.extensions_mut().insert(ConnectInfo(ip));
        enviar(&e.app, peticion)
    };
    for _ in 0..2 {
        assert_eq!(pedir("10.9.0.1:1").await.status, StatusCode::NOT_FOUND);
    }
    let r = pedir("10.9.0.1:1").await;
    assert_eq!(r.status, StatusCode::TOO_MANY_REQUESTS, "{}", r.cuerpo);
    let espera: u64 = r
        .cabeceras
        .get(header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .expect("Retry-After");
    assert!(espera >= 1 && Duration::from_secs(espera) <= Duration::from_secs(60));
    // Otra IP tiene su propio cupo.
    assert_eq!(pedir("10.9.0.2:1").await.status, StatusCode::NOT_FOUND);
    e.limpiar().await;
}
