//! Rutas de `marketplace` de principio a fin, contra una MariaDB real (RF-142, RF-143, RF-144;
//! HU-18) [PROPUESTA · RL2].
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, los
//! clientes, los artículos, el almacén, los pedidos y las órdenes de envío de prueba se borran al
//! empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API marketplace";
const CALLE: &str = "Calle de la Prueba Marketplace";
const CODIGO: &str = "PRUEBA-MKT";
/// Domicilio del vendedor de prueba (va aparte: lo borra la limpieza después del proveedor).
const VENDEDOR_CALLE: &str = "Polígono de la Prueba Marketplace, nave 7";

async fn limpiar(e: &Entorno) {
    e.limpiar_facturacion().await;
    redsys(e, false).await;
    sqlx::query(
        "DELETE p FROM marketplace_pago p JOIN ident_usuario u ON u.id = p.usuario_id \
         WHERE u.login LIKE ?",
    )
    .bind(format!("{}%", e.prefijo))
    .execute(&e.pool)
    .await
    .expect("pagos");
    let externo = format!("{}%@externo.example", e.prefijo);
    let codigo = format!("{CODIGO}%");
    let calle = format!("{CALLE}%");
    let nombre = format!("{NOMBRE}%");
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
        // Primero las devoluciones: apuntan a su orden de entrega.
        (
            "DELETE o FROM envios_orden o JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id \
             WHERE o.tipo = 'devolucion' AND c.email LIKE ?",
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
            "DELETE x FROM almacen_alerta_stock x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            codigo.as_str(),
        ),
        (
            "DELETE x FROM almacen_reserva x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            codigo.as_str(),
        ),
        (
            "DELETE x FROM almacen_movimiento x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            codigo.as_str(),
        ),
        (
            "DELETE x FROM almacen_existencia x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            codigo.as_str(),
        ),
        (
            "DELETE FROM almacen_almacen WHERE codigo LIKE ?",
            codigo.as_str(),
        ),
        (
            "DELETE FROM terceros_direccion WHERE linea1 LIKE ?",
            calle.as_str(),
        ),
        (
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            nombre.as_str(),
        ),
        (
            "DELETE FROM terceros_proveedor WHERE email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE d FROM terceros_direccion d LEFT JOIN terceros_proveedor p \
             ON p.direccion_id = d.id WHERE p.id IS NULL AND d.linea1 = ?",
            VENDEDOR_CALLE,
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

/// Enciende o apaga el pago con las pruebas de Redsys (PI-59).
async fn redsys(e: &Entorno, activo: bool) {
    sqlx::query("UPDATE nucleo_parametro SET valor = ? WHERE clave = 'marketplace.redsys_pruebas'")
        .bind(activo.to_string())
        .execute(&e.pool)
        .await
        .expect("parámetro");
}

/// Dirección de vuelta como la que manda Redsys, firmada con la clave pública de pruebas.
fn vuelta(referencia: &str, centimos: i64, respuesta: &str) -> String {
    use base64::Engine;
    let parametros = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
        json!({
            "Ds_Order": referencia, "Ds_Amount": centimos.to_string(), "Ds_Currency": "978",
            "Ds_MerchantCode": "999008881", "Ds_TransactionType": "0",
            "Ds_Response": respuesta, "Ds_AuthorisationCode": "123456",
        })
        .to_string(),
    );
    let firma = marketplace::redsys::firmar(referencia, &parametros).expect("firma");
    format!(
        "/api/v1/marketplace/pagos/vuelta?Ds_SignatureVersion=HMAC_SHA512_V2\
         &Ds_MerchantParameters={parametros}&Ds_Signature={firma}"
    )
}

/// Codifica un texto para la consulta de una URL (solo espacios y tildes de los nombres de prueba).
fn urlencoding(texto: &str) -> String {
    texto
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn id(r: &Value) -> String {
    r["id"].as_str().expect("id").to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn escaparate_compra_y_mis_compras_por_http() {
    let Some(e) = preparar("marketplace").await else {
        return;
    };
    limpiar(&e).await;
    let escaparate = "/api/v1/marketplace/escaparate";
    let compras_ruta = "/api/v1/marketplace/compras";
    let mis_compras = "/api/v1/marketplace/mis-compras";

    // --- Personal de amaSón y dos clientes del portal: Ana con ficha, Luis sin ella.
    let raiz = e.raiz().await;
    for (nombre, rol, departamento) in [
        ("mozo", "ALMACEN", "ALM"),
        ("jefe", "JEFE_DEPTO", "ALM"),
        ("compras", "COMPRAS", "COMP"),
        ("ventas", "VENTAS", "VENT"),
        ("logistica", "LOGISTICA", "LOG"),
    ] {
        e.alta(
            &raiz,
            &e.interno(nombre),
            "interno",
            rol,
            Some(departamento),
        )
        .await;
    }
    let usuario_ana = e
        .alta(&raiz, &e.interno("ana"), "cliente", "CLIENTE", None)
        .await;
    e.alta(&raiz, &e.interno("luis"), "cliente", "CLIENTE", None)
        .await;
    let mozo = e.entrar(&e.interno("mozo")).await;
    let jefe = e.entrar(&e.interno("jefe")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let ana = e.entrar(&e.interno("ana")).await;
    let luis = e.entrar(&e.interno("luis")).await;

    // --- Tres artículos: taza (se guarda en almacén), lámpara (la sirve el proveedor, PI-16) y
    // jarra (se guarda, pero no quedan).
    let mut articulos = Vec::new();
    for (nombre, centimos, impuesto, extra) in [
        ("taza", 1250, "IVA21", json!({})),
        ("lámpara", 800, "IVA10", json!({ "gestiona_stock": false })),
        ("jarra", 990, "IVA21", json!({})),
    ] {
        let mut cuerpo = json!({
            "nombre": format!("{NOMBRE} {nombre}"),
            "descripcion": format!("Una {nombre} de prueba"),
            "precio_venta": { "centimos": centimos, "moneda": "EUR" },
            "impuesto": impuesto,
        });
        if let (Some(c), Some(x)) = (cuerpo.as_object_mut(), extra.as_object()) {
            c.extend(x.clone());
        }
        let r = e
            .pedir(
                Method::POST,
                "/api/v1/catalogo/articulos",
                Some(&compras),
                Some(cuerpo),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        articulos.push(id(&r.cuerpo));
    }
    let (taza, lampara, jarra) = (
        articulos[0].clone(),
        articulos[1].clone(),
        articulos[2].clone(),
    );

    // --- Un almacén con 5 tazas.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/almacen/almacenes",
            Some(&jefe),
            Some(json!({
                "codigo": format!("{CODIGO}-1"),
                "nombre": "Centro logístico de prueba",
                "direccion": {
                    "linea1": format!("{CALLE} almacén"),
                    "codigo_postal": "29001",
                    "localidad": "Málaga",
                    "provincia": "Málaga",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let almacen = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/almacen/movimientos",
            Some(&mozo),
            Some(json!({
                "articulo_id": taza,
                "almacen_id": almacen,
                "tipo": "entrada",
                "cantidad": 5,
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);

    // --- Ficha de cliente de Ana, vinculada a su cuenta.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(&ventas),
            Some(json!({
                "tipo": "particular",
                "nombre": "Ana",
                "apellidos": "Prueba Marketplace",
                "documento_fiscal": "65432109F",
                "email": e.externo("ana"),
                "telefono": "600 000 301",
                "direccion": {
                    "linea1": format!("{CALLE} Ana"),
                    "codigo_postal": "28001",
                    "localidad": "Madrid",
                    "provincia": "Madrid",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let cliente_ana = id(&r.cuerpo);
    // [PROVISIONAL] El registro propio del cliente (PI-68) aún no vincula la cuenta.
    sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
        .bind(usuario_ana.parse::<u64>().expect("número"))
        .bind(cliente_ana.parse::<u64>().expect("número"))
        .execute(&e.pool)
        .await
        .expect("vincula");

    // --- Escaparate público, sin sesión: precio, impuesto y disponibilidad.
    let r = e
        .pedir(
            Method::GET,
            &format!("{escaparate}?q=Prueba%20API%20marketplace&tam=10"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 3, "{}", r.cuerpo);
    let buscar = |articulo: &str| {
        r.cuerpo["datos"]
            .as_array()
            .expect("datos")
            .iter()
            .find(|a| a["id"] == articulo)
            .cloned()
            .expect("en el escaparate")
    };
    let a = buscar(&taza);
    assert_eq!(
        a["precio_venta"],
        json!({ "centimos": 1250, "moneda": "EUR" })
    );
    assert_eq!(a["porcentaje_impuesto"], 21.0);
    assert_eq!(a["existencias"], 5);
    assert_eq!(a["disponible"], true);
    assert_eq!(a["origen_stock"], "almacen_propio");
    let a = buscar(&lampara);
    assert_eq!(a["existencias"], Value::Null);
    assert_eq!(a["disponible"], true);
    let a = buscar(&jarra);
    assert_eq!(a["existencias"], 0);
    assert_eq!(a["disponible"], false);

    let r = e
        .pedir(Method::GET, &format!("{escaparate}/{taza}"), None, None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["descripcion"], "Una taza de prueba");
    for ruta in [
        format!("{escaparate}/abc"),
        format!("{escaparate}/999999999"),
    ] {
        let r = e.pedir(Method::GET, &ruta, None, None).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{ruta}");
    }
    let r = e
        .pedir(Method::GET, &format!("{escaparate}?tam=0"), None, None)
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "tam");

    // --- Comprar: sin sesión 401, personal sin el permiso 403, cliente sin ficha 409.
    let carrito = json!({
        "lineas": [
            { "articulo_id": taza, "cantidad": 1 },
            { "articulo_id": lampara, "cantidad": 1 },
            { "articulo_id": taza, "cantidad": 1 },
        ],
        "direccion_entrega_id": null,
    });
    let r = e
        .pedir(Method::POST, compras_ruta, None, Some(carrito.clone()))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e
        .pedir(
            Method::POST,
            compras_ruta,
            Some(&ventas),
            Some(carrito.clone()),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            compras_ruta,
            Some(&luis),
            Some(carrito.clone()),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Datos no válidos: 422 con el campo; nada queda a medias.
    for (cuerpo, campo) in [
        (json!({ "lineas": [] }), "lineas"),
        (
            json!({ "lineas": [{ "articulo_id": taza, "cantidad": 6 }] }),
            "lineas",
        ),
        (
            json!({ "lineas": [{ "articulo_id": jarra, "cantidad": 1 }] }),
            "lineas",
        ),
        (
            json!({ "lineas": [{ "articulo_id": "999999999", "cantidad": 1 }] }),
            "lineas",
        ),
        (
            json!({ "lineas": [{ "articulo_id": "abc", "cantidad": 1 }] }),
            "lineas",
        ),
        (
            json!({ "lineas": [{ "articulo_id": taza, "cantidad": 0 }] }),
            "lineas",
        ),
        (
            json!({
                "lineas": [{ "articulo_id": taza, "cantidad": 1 }],
                "direccion_entrega_id": "999999999",
            }),
            "direccion_entrega_id",
        ),
    ] {
        let r = e
            .pedir(Method::POST, compras_ruta, Some(&ana), Some(cuerpo))
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["campo"], campo, "{}", r.cuerpo);
    }

    // --- Compra confirmada: pedido (canal marketplace) y orden de envío en la misma operación.
    // Taza: 2 × 12,50 = 25,00 + 21 % = 30,25. Lámpara: 8,00 + 10 % = 8,80. Total: 39,05.
    let r = e
        .pedir(
            Method::POST,
            compras_ruta,
            Some(&ana),
            Some(carrito.clone()),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido_codigo = r.cuerpo["pedido_codigo"]
        .as_str()
        .expect("pedido")
        .to_string();
    let orden_codigo = r.cuerpo["orden_codigo"]
        .as_str()
        .expect("orden")
        .to_string();
    assert!(pedido_codigo.starts_with("PED-"), "{pedido_codigo}");
    assert!(orden_codigo.starts_with("ENV-"), "{orden_codigo}");
    assert_eq!(
        r.cuerpo["total"],
        json!({ "centimos": 3905, "moneda": "EUR" })
    );
    assert!(
        r.cuerpo["plazo_entrega"]
            .as_str()
            .is_some_and(|p| p.len() == 10)
    );

    let (canal, lineas): (String, i64) = sqlx::query_as(
        "SELECT CAST(p.canal AS CHAR), (SELECT COUNT(*) FROM pedidos_linea l \
         WHERE l.pedido_id = p.id) FROM pedidos_pedido p WHERE p.codigo = ?",
    )
    .bind(&pedido_codigo)
    .fetch_one(&e.pool)
    .await
    .expect("pedido");
    assert_eq!((canal.as_str(), lineas), ("marketplace", 2));
    let (origen, almacen_orden, unidades, estado): (String, Option<u64>, u32, String) =
        sqlx::query_as(
            "SELECT CAST(origen AS CHAR), almacen_id, unidades, CAST(estado AS CHAR) \
             FROM envios_orden WHERE codigo = ?",
        )
        .bind(&orden_codigo)
        .fetch_one(&e.pool)
        .await
        .expect("orden");
    assert_eq!(origen, "almacen_propio");
    assert_eq!(almacen_orden.map(|a| a.to_string()), Some(almacen.clone()));
    assert_eq!(unidades, 3);
    assert_eq!(estado, "recibida");

    // --- Confirmación a Ana en la campana y en la cola de correo con la factura en PDF (PI-65;
    // ampliación de PI-86 y RN-20 del 17 dic 2026).
    let (titulo, adjunto, tipo, pdf, estado_correo): (String, String, String, Vec<u8>, String) =
        sqlx::query_as(
            "SELECT n.titulo, c.adjunto_nombre, c.adjunto_tipo, c.adjunto, \
             CAST(c.estado AS CHAR) FROM notif_notificacion n \
             JOIN notif_correo c ON c.notificacion_id = n.id \
             WHERE n.usuario_id = ? AND n.evento = 'marketplace.compra_confirmada'",
        )
        .bind(&usuario_ana)
        .fetch_one(&e.pool)
        .await
        .expect("confirmación por correo");
    assert!(titulo.contains(&pedido_codigo), "{titulo}");
    assert!(
        adjunto.starts_with("factura-") && adjunto.ends_with(".pdf"),
        "{adjunto}"
    );
    assert_eq!(tipo, "application/pdf");
    assert!(pdf.starts_with(b"%PDF"));
    assert_eq!(estado_correo, "pendiente");

    // --- La gestión no puede registrar pedidos con canal marketplace.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/pedidos/pedidos",
            Some(&ventas),
            Some(json!({
                "cliente_id": cliente_ana,
                "canal": "marketplace",
                "lineas": [{ "articulo_id": taza, "cantidad": 1 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "canal");

    // --- Mis compras: la de Ana con el estado de su orden; Luis no tiene; personal 403.
    let r = e.pedir(Method::GET, mis_compras, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e.pedir(Method::GET, mis_compras, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e.pedir(Method::GET, mis_compras, Some(&luis), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 0);
    let r = e.pedir(Method::GET, mis_compras, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
    let compra = &r.cuerpo["datos"][0];
    assert_eq!(compra["pedido_codigo"], pedido_codigo.as_str());
    assert_eq!(compra["orden_codigo"], orden_codigo.as_str());
    assert_eq!(compra["estado_envio"], "recibida");
    assert_eq!(compra["numero_lineas"], 2);
    assert_eq!(compra["total"]["centimos"], 3905);
    let r = e
        .pedir(
            Method::GET,
            &format!("{mis_compras}?tam=500"),
            Some(&ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);

    // --- Las 2 tazas compradas quedan reservadas [PROVISIONAL · PI-120]: el escaparate ofrece 3,
    // aunque en el almacén sigue habiendo 5 hasta que la orden salga.
    let r = e
        .pedir(Method::GET, &format!("{escaparate}/{taza}"), None, None)
        .await;
    assert_eq!(r.cuerpo["existencias"], 3);
    let (cantidad, reservada): (u32, u32) = sqlx::query_as(
        "SELECT cantidad, cantidad_reservada FROM almacen_existencia WHERE articulo_id = ?",
    )
    .bind(taza.parse::<u64>().expect("id"))
    .fetch_one(&e.pool)
    .await
    .expect("existencias");
    assert_eq!((cantidad, reservada), (5, 2));
    // Ya no se pueden comprar 4: solo quedan 3 libres.
    let r = e
        .pedir(
            Method::POST,
            compras_ruta,
            Some(&ana),
            Some(json!({ "lineas": [{ "articulo_id": taza, "cantidad": 4 }] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "lineas");

    // --- Artículos del vendedor (HU-21, RL2 §6.2) [PROVISIONAL · PI-119, PI-120]: compras marca
    // la lámpara como del vendedor; sin proveedor no se sabe dónde recogerla (409).
    let ficha_lampara = format!("/api/v1/catalogo/articulos/{lampara}");
    let r = e
        .pedir(
            Method::PATCH,
            &ficha_lampara,
            Some(&compras),
            Some(json!({ "origen_stock": "tienda" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "origen_stock");
    let r = e
        .pedir(
            Method::PATCH,
            &ficha_lampara,
            Some(&compras),
            Some(json!({ "origen_stock": "vendedor" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!(
                "/api/v1/catalogo/articulos?origen_stock=vendedor&buscar={}",
                urlencoding(NOMBRE)
            ),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["datos"][0]["origen_stock"], "vendedor");
    let solo_lampara = json!({ "lineas": [{ "articulo_id": lampara, "cantidad": 2 }] });
    let r = e
        .pedir(
            Method::POST,
            compras_ruta,
            Some(&ana),
            Some(solo_lampara.clone()),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // Con su proveedor preferente, la orden sale «desde el vendedor» y lleva dónde recoger.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/proveedores",
            Some(&compras),
            Some(json!({
                "razon_social": "Lámparas Ficticias, S. L.",
                "documento_fiscal": "B29000015",
                "email": e.externo("lamparas"),
                "telefono": "952 000 111",
                "direccion": {
                    "linea1": VENDEDOR_CALLE,
                    "codigo_postal": "29590",
                    "localidad": "Campanillas",
                    "provincia": "Málaga",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let vendedor = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha_lampara}/proveedores"),
            Some(&compras),
            Some(json!({
                "proveedor_id": vendedor,
                "precio_compra": { "centimos": 500, "moneda": "EUR" },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = e
        .pedir(Method::POST, compras_ruta, Some(&ana), Some(solo_lampara))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let orden_vendedor = r.cuerpo["orden_codigo"]
        .as_str()
        .expect("orden")
        .to_string();
    let (orden_id, origen, almacen_orden): (u64, String, Option<u64>) = sqlx::query_as(
        "SELECT id, CAST(origen AS CHAR), almacen_id FROM envios_orden WHERE codigo = ?",
    )
    .bind(&orden_vendedor)
    .fetch_one(&e.pool)
    .await
    .expect("orden del vendedor");
    assert_eq!((origen.as_str(), almacen_orden), ("vendedor", None));
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/ordenes/{orden_id}"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["recorrido"], "desde_vendedor");
    let recogida = &r.cuerpo["recogidas"][0];
    assert_eq!(recogida["proveedor_id"], vendedor.as_str());
    assert_eq!(
        recogida["direccion"]["destinatario"],
        "Lámparas Ficticias, S. L."
    );
    assert_eq!(recogida["direccion"]["localidad"], "Campanillas");
    assert_eq!(recogida["telefono"], "952000111");
    assert_eq!(recogida["unidades"], 2);
    assert_eq!(r.cuerpo["siguientes"][0], "recogida_pendiente");

    // --- Avisos de vuelta (RF-144, ADR-0018) [PROVISIONAL · PI-122]: Logística mueve la orden y
    // el servidor manda sus avisos por HTTP firmado al Marketplace, que avisa a Ana.
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/envios/ordenes/{orden_id}/estado"),
            Some(&logistica),
            Some(json!({ "estado": "recogida_pendiente" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let avisos_de_ana = || async {
        let (n,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM notif_notificacion \
             WHERE usuario_id = ? AND evento = 'envios.estado_cambiado'",
        )
        .bind(&usuario_ana)
        .fetch_one(&e.pool)
        .await
        .expect("avisos");
        n
    };
    assert_eq!(avisos_de_ana().await, 0);
    let secreto = api::avisos_logistica::fijar_secreto(b"clave-de-prueba-de-los-avisos");
    let oyente = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let puerto = oyente.local_addr().expect("dirección").port();
    let app = e.app.clone();
    tokio::spawn(async move {
        axum::serve(
            oyente,
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .expect("servidor de prueba");
    });
    let destino = api::avisos_logistica::Destino::desde_url(&format!(
        "http://127.0.0.1:{puerto}{}",
        api::avisos_logistica::RUTA_RECEPTOR
    ))
    .expect("destino");
    let mut entregados = 0;
    // Pueden quedar avisos de otras pruebas: se reparten todos hasta vaciar la cola.
    for _ in 0..20 {
        let n = api::avisos_logistica::repartir_una_vez(&e.pool, &destino, secreto)
            .await
            .expect("reparto");
        if n == 0 {
            break;
        }
        entregados += n;
    }
    assert!(entregados >= 3, "{entregados}");
    let (sin_entregar,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM envios_aviso WHERE orden_id = ? AND entregado_en IS NULL",
    )
    .bind(orden_id)
    .fetch_one(&e.pool)
    .await
    .expect("pendientes");
    assert_eq!(sin_entregar, 0);
    // Dos órdenes admitidas y un cambio: solo el cambio avisa a Ana.
    assert_eq!(avisos_de_ana().await, 1);
    let (titulo,): (String,) = sqlx::query_as(
        "SELECT titulo FROM notif_notificacion WHERE usuario_id = ? \
         AND evento = 'envios.estado_cambiado'",
    )
    .bind(&usuario_ana)
    .fetch_one(&e.pool)
    .await
    .expect("aviso");
    assert!(titulo.contains("pendiente de recogida"), "{titulo}");
    // «Pendiente de recogida» no es un momento clave: no va por correo.
    let (por_correo,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_notificacion n JOIN notif_correo c ON c.notificacion_id = n.id \
         WHERE n.usuario_id = ? AND n.evento = 'envios.estado_cambiado'",
    )
    .bind(&usuario_ana)
    .fetch_one(&e.pool)
    .await
    .expect("correos");
    assert_eq!(por_correo, 0);

    // El receptor rechaza firmas malas (401) y no repite un aviso ya atendido.
    let (aviso_id, contenido, creado): (u64, String, String) = sqlx::query_as(
        "SELECT id, contenido, DATE_FORMAT(creado_en, '%Y-%m-%dT%H:%i:%s.000Z') FROM envios_aviso \
         WHERE orden_id = ? AND tipo = 'orden.estado_cambiado'",
    )
    .bind(orden_id)
    .fetch_one(&e.pool)
    .await
    .expect("aviso");
    let cuerpo = format!(
        r#"{{"id":"{aviso_id}","tipo":"orden.estado_cambiado","version":1,"momento":"{creado}","datos":{contenido}}}"#
    );
    let mandar = |firma: String, cuerpo: String| {
        let peticion = axum::http::Request::builder()
            .method(Method::POST)
            .uri(api::avisos_logistica::RUTA_RECEPTOR)
            .header("content-type", "application/json")
            .header(api::avisos_logistica::CABECERA_FIRMA, firma)
            .body(axum::body::Body::from(cuerpo))
            .expect("petición");
        qa_comun::enviar(&e.app, peticion)
    };
    let r = mandar("sha256=00".into(), cuerpo.clone()).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.cuerpo);
    let firma = api::avisos_logistica::firmar(b"otra-clave-cualquiera-xx", cuerpo.as_bytes());
    let r = mandar(firma, cuerpo.clone()).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.cuerpo);
    let firma = api::avisos_logistica::firmar(secreto, cuerpo.as_bytes());
    let r = mandar(firma, cuerpo.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["nuevo"], false);
    assert_eq!(avisos_de_ana().await, 1);
    let malo = r#"{"id":"1","tipo":"x","version":9,"datos":{}}"#.to_string();
    let firma = api::avisos_logistica::firmar(secreto, malo.as_bytes());
    let r = mandar(firma, malo).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);

    // --- Devoluciones (RF-73, RF-75, RF-78, RN-07, RN-08) [PROVISIONAL · PI-112]: 14 días desde
    // la entrega, vuelta por el centro logístico y envío de vuelta marcado como pagado.
    let pedido_ana: String = compra["pedido_id"].as_str().expect("pedido").to_string();
    let devolver = |pedido: &str| format!("/api/v1/marketplace/compras/{pedido}/devolucion");
    let r = e
        .pedir(
            Method::POST,
            &devolver(&pedido_ana),
            Some(&ana),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &devolver(&pedido_ana),
            Some(&luis),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &devolver(&pedido_ana),
            Some(&ventas),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let (entrega_id,): (u64,) = sqlx::query_as("SELECT id FROM envios_orden WHERE codigo = ?")
        .bind(&orden_codigo)
        .fetch_one(&e.pool)
        .await
        .expect("orden");
    let mover = |id: u64, estado: &'static str| {
        let ruta = format!("/api/v1/envios/ordenes/{id}/estado");
        let logistica = logistica.clone();
        let e = &e;
        async move {
            e.pedir(
                Method::POST,
                &ruta,
                Some(&logistica),
                Some(json!({ "estado": estado })),
            )
            .await
        }
    };
    // El pedido comercial sigue a su envío cuando llegan los avisos de Logística (PI-12,
    // ADR-0023): en tránsito es «preparado» y entregada, «recibido».
    let estado_del_pedido = || async {
        let (estado,): (String,) =
            sqlx::query_as("SELECT CAST(estado AS CHAR) FROM pedidos_pedido WHERE codigo = ?")
                .bind(&pedido_codigo)
                .fetch_one(&e.pool)
                .await
                .expect("pedido");
        estado
    };
    let repartir_avisos = || async {
        for _ in 0..20 {
            let n = api::avisos_logistica::repartir_una_vez(&e.pool, &destino, secreto)
                .await
                .expect("reparto");
            if n == 0 {
                break;
            }
        }
    };
    assert_eq!(estado_del_pedido().await, "en_preparacion");
    for (estado, del_pedido) in [
        ("en_preparacion", "en_preparacion"),
        ("en_transito", "preparado"),
        ("en_reparto", "en_reparto"),
        ("entregada", "recibido"),
    ] {
        let r = mover(entrega_id, estado).await;
        assert_eq!(r.status, StatusCode::OK, "{estado}: {}", r.cuerpo);
        repartir_avisos().await;
        assert_eq!(estado_del_pedido().await, del_pedido, "{estado}");
    }
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/pedidos/mis-pedidos?tam=200",
            Some(&ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let mio = r.cuerpo["datos"]
        .as_array()
        .and_then(|d| d.iter().find(|p| p["codigo"] == pedido_codigo.as_str()))
        .cloned()
        .expect("pedido en «Mis pedidos»");
    assert_eq!(mio["estado"], "recibido", "{mio}");
    // Al entregarse, la factura va en PDF en el correo a Ana y queda archivada en
    // «Facturación/Facturas», que solo ven los roles con facturacion.facturas_ver (21 dic 2026).
    let (adjunto_entrega, pdf_entrega): (String, Vec<u8>) = sqlx::query_as(
        "SELECT c.adjunto_nombre, c.adjunto FROM notif_notificacion n \
         JOIN notif_correo c ON c.notificacion_id = n.id \
         WHERE n.usuario_id = ? AND n.evento = 'envios.estado_cambiado' \
         AND n.titulo LIKE '%entregad%' AND c.adjunto_nombre IS NOT NULL",
    )
    .bind(&usuario_ana)
    .fetch_one(&e.pool)
    .await
    .expect("correo de la entrega con la factura");
    assert!(adjunto_entrega.ends_with(".pdf"), "{adjunto_entrega}");
    assert!(pdf_entrega.starts_with(b"%PDF"));
    let (archivadas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM docs_documento d JOIN docs_carpeta c ON c.id = d.carpeta_id \
         JOIN docs_carpeta r ON r.id = c.carpeta_padre_id \
         WHERE r.nombre = 'Facturación' AND c.nombre = 'Facturas' AND d.nombre = ?",
    )
    .bind(&adjunto_entrega)
    .fetch_one(&e.pool)
    .await
    .expect("factura archivada");
    assert_eq!(archivadas, 1);
    let (lectores,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM docs_privilegio p JOIN docs_carpeta r ON r.id = p.carpeta_id \
         JOIN ident_rol o ON o.id = p.rol_id \
         WHERE r.nombre = 'Facturación' AND r.carpeta_padre_id IS NULL AND p.nivel = 'leer' \
         AND o.codigo = 'CONTABILIDAD'",
    )
    .fetch_one(&e.pool)
    .await
    .expect("privilegio de Contabilidad");
    assert_eq!(lectores, 1);
    // Al arrancar, el servidor pone al día los pedidos que se quedaron atrás (los anteriores a
    // este cambio o con avisos perdidos).
    sqlx::query("UPDATE pedidos_pedido SET estado = 'en_preparacion' WHERE codigo = ?")
        .bind(&pedido_codigo)
        .execute(&e.pool)
        .await
        .expect("atrasar");
    let cambiados = marketplace::servicio::ServicioMarketplace::new(e.pool.clone())
        .poner_al_dia_estados_de_pedidos()
        .await
        .expect("poner al día");
    assert!(cambiados >= 1, "{cambiados}");
    assert_eq!(estado_del_pedido().await, "recibido");
    // Al salir del almacén, la reserva de las 2 tazas se descuenta con una salida que cita el
    // pedido [PROVISIONAL · PI-120]: quedan 3 en el almacén y ninguna reservada.
    let (cantidad, reservada): (u32, u32) = sqlx::query_as(
        "SELECT cantidad, cantidad_reservada FROM almacen_existencia WHERE articulo_id = ?",
    )
    .bind(taza.parse::<u64>().expect("id"))
    .fetch_one(&e.pool)
    .await
    .expect("existencias");
    assert_eq!((cantidad, reservada), (3, 0));
    let (salidas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM almacen_movimiento WHERE origen_tipo = 'pedido' AND tipo = 'salida' \
         AND cantidad = -2 AND origen_id = (SELECT id FROM pedidos_pedido WHERE codigo = ?)",
    )
    .bind(&pedido_codigo)
    .fetch_one(&e.pool)
    .await
    .expect("salidas");
    assert_eq!(salidas, 1);
    let compra_de = |cuerpo: &Value, codigo: &str| {
        cuerpo["datos"]
            .as_array()
            .and_then(|d| d.iter().find(|c| c["pedido_codigo"] == codigo).cloned())
            .expect("compra")
    };
    let r = e.pedir(Method::GET, mis_compras, Some(&ana), None).await;
    let c = compra_de(&r.cuerpo, &pedido_codigo);
    assert_eq!(c["estado_envio"], "entregada");
    assert_eq!(c["puede_devolver"], true, "{c}");
    let hasta = (chrono::Utc::now().date_naive() + chrono::Days::new(14)).to_string();
    assert_eq!(c["devolver_hasta"], hasta.as_str());
    assert!(c["devolucion_codigo"].is_null());

    let r = e
        .pedir(
            Method::POST,
            &devolver(&pedido_ana),
            Some(&ana),
            Some(json!({ "motivo": "La taza llegó desportillada" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let devolucion = r.cuerpo["devolucion_codigo"]
        .as_str()
        .expect("devolución")
        .to_string();
    assert!(devolucion.starts_with("DEV-"), "{devolucion}");
    assert_eq!(r.cuerpo["pago_vuelta"], "simulado");
    let r = e
        .pedir(
            Method::POST,
            &devolver(&pedido_ana),
            Some(&ana),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, mis_compras, Some(&ana), None).await;
    let c = compra_de(&r.cuerpo, &pedido_codigo);
    assert_eq!(c["devolucion_codigo"], devolucion.as_str());
    assert_eq!(c["estado_devolucion"], "recibida");
    assert_eq!(c["puede_devolver"], false);

    // Logística la ve aparte, con su recorrido y dónde recogerla.
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/envios/ordenes?tipo=devolucion",
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let fila = r.cuerpo["datos"]
        .as_array()
        .and_then(|d| {
            d.iter()
                .find(|o| o["codigo"] == devolucion.as_str())
                .cloned()
        })
        .expect("devolución en la bandeja");
    assert_eq!(fila["tipo"], "devolucion");
    assert_eq!(fila["origen"], "cliente");
    assert_eq!(fila["recorrido"], "devolucion");
    assert_eq!(fila["motivo"], "La taza llegó desportillada");
    assert_eq!(fila["pago_vuelta"], "simulado");
    assert_eq!(fila["orden_origen_id"], entrega_id.to_string().as_str());
    // Vuelve al primer almacén de alta, que puede ser de otra prueba [PROVISIONAL · PI-120].
    assert!(fila["almacen_id"].is_string(), "{fila}");
    let devolucion_id: u64 = fila["id"].as_str().expect("id").parse().expect("número");
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/ordenes/{devolucion_id}"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo["recogidas"][0]["direccion"]["linea1"]
            .as_str()
            .is_some_and(|l| l.starts_with(CALLE)),
        "{}",
        r.cuerpo
    );
    assert_eq!(r.cuerpo["siguientes"][0], "recogida_pendiente");
    let r = mover(devolucion_id, "en_reparto").await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    for estado in [
        "recogida_pendiente",
        "recogida",
        "en_transito",
        "en_centro",
        "devuelta",
    ] {
        let r = mover(devolucion_id, estado).await;
        assert_eq!(r.status, StatusCode::OK, "{estado}: {}", r.cuerpo);
    }
    let r = e.pedir(Method::GET, mis_compras, Some(&ana), None).await;
    let c = compra_de(&r.cuerpo, &pedido_codigo);
    assert_eq!(c["estado_devolucion"], "devuelta");
    assert_eq!(c["puede_devolver"], false);
    // El seguimiento público sigue enseñando la entrega, no la vuelta.
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/seguimiento/{pedido_codigo}"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "entregada");

    // Los avisos de la devolución llegan a Ana con su propio texto.
    for _ in 0..20 {
        let n = api::avisos_logistica::repartir_una_vez(&e.pool, &destino, secreto)
            .await
            .expect("reparto");
        if n == 0 {
            break;
        }
    }
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_notificacion WHERE usuario_id = ? \
         AND evento = 'envios.estado_cambiado' AND titulo LIKE 'Devolución del pedido%'",
    )
    .bind(&usuario_ana)
    .fetch_one(&e.pool)
    .await
    .expect("avisos");
    assert_eq!(n, 5);

    // Fuera de plazo (PI-55: desde la entrega, sin excepciones): la del vendedor se entregó
    // hace 20 días.
    for estado in ["recogida", "en_transito", "en_reparto", "entregada"] {
        let r = mover(orden_id, estado).await;
        assert_eq!(r.status, StatusCode::OK, "{estado}: {}", r.cuerpo);
    }
    sqlx::query(
        "UPDATE envios_orden SET actualizado_en = UTC_TIMESTAMP() - INTERVAL 20 DAY WHERE id = ?",
    )
    .bind(orden_id)
    .execute(&e.pool)
    .await
    .expect("antigüedad");
    let (pedido_vendedor,): (u64,) =
        sqlx::query_as("SELECT pedido_id FROM envios_orden WHERE id = ?")
            .bind(orden_id)
            .fetch_one(&e.pool)
            .await
            .expect("pedido");
    let r = e
        .pedir(
            Method::POST,
            &devolver(&pedido_vendedor.to_string()),
            Some(&ana),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    assert!(r.cuerpo.to_string().contains("plazo"), "{}", r.cuerpo);

    // --- Direcciones del comprador (RF-142): la de su ficha; una nueva se guarda al comprar.
    let mis_direcciones = "/api/v1/marketplace/mis-direcciones";
    let r = e
        .pedir(Method::GET, &format!("{escaparate}/{taza}"), None, None)
        .await;
    let libres = r.cuerpo["existencias"].as_u64().expect("existencias");
    assert!(libres >= 1, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, mis_direcciones, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e
        .pedir(Method::GET, mis_direcciones, Some(&ventas), None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(Method::GET, mis_direcciones, Some(&luis), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo, json!([]));
    let r = e
        .pedir(Method::GET, mis_direcciones, Some(&ana), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let antes = r.cuerpo.as_array().expect("lista").len();
    assert!(antes >= 1, "{}", r.cuerpo);
    assert_eq!(r.cuerpo[0]["predeterminada"], true, "{}", r.cuerpo);
    // Las dos a la vez o una nueva mal escrita: 422 y no se guarda nada.
    for cuerpo in [
        json!({
            "lineas": [{ "articulo_id": taza, "cantidad": 1 }],
            "direccion_entrega_id": r.cuerpo[0]["id"],
            "direccion_nueva": { "linea1": "Calle Nueva 1", "codigo_postal": "41001", "localidad": "Sevilla", "provincia": "Sevilla" },
        }),
        json!({
            "lineas": [{ "articulo_id": taza, "cantidad": 1 }],
            "direccion_nueva": { "linea1": "Calle Nueva 1", "codigo_postal": "410", "localidad": "Sevilla", "provincia": "Sevilla" },
        }),
    ] {
        let r = e
            .pedir(Method::POST, compras_ruta, Some(&ana), Some(cuerpo))
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    }
    let r = e
        .pedir(Method::GET, mis_direcciones, Some(&ana), None)
        .await;
    assert_eq!(r.cuerpo.as_array().expect("lista").len(), antes);
    let r = e
        .pedir(
            Method::POST,
            compras_ruta,
            Some(&ana),
            Some(json!({
                "lineas": [{ "articulo_id": taza, "cantidad": 1 }],
                "direccion_nueva": {
                    "linea1": "Calle Nueva 1", "linea2": "2º A", "codigo_postal": "41001",
                    "localidad": "Sevilla", "provincia": "Sevilla", "predeterminada": true,
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido_nueva = r.cuerpo["pedido_id"].as_str().expect("pedido").to_string();
    let r = e
        .pedir(Method::GET, mis_direcciones, Some(&ana), None)
        .await;
    let lista = r.cuerpo.as_array().expect("lista");
    assert_eq!(lista.len(), antes + 1, "{}", r.cuerpo);
    assert_eq!(
        lista[0]["direccion"]["linea1"], "Calle Nueva 1",
        "{}",
        r.cuerpo
    );
    assert_eq!(lista[0]["predeterminada"], true);
    assert_eq!(
        lista.iter().filter(|d| d["predeterminada"] == true).count(),
        1
    );
    let (destino,): (String,) =
        sqlx::query_as("SELECT linea1 FROM envios_orden WHERE pedido_id = ? AND tipo = 'entrega'")
            .bind(pedido_nueva.parse::<u64>().expect("id"))
            .fetch_one(&e.pool)
            .await
            .expect("orden");
    assert_eq!(destino, "Calle Nueva 1");
    // Cancelar esa orden antes de salir libera su taza: vuelven a quedar las de antes.
    let r = e
        .pedir(Method::GET, &format!("{escaparate}/{taza}"), None, None)
        .await;
    assert_eq!(r.cuerpo["existencias"], libres - 1);
    let (orden_nueva,): (u64,) =
        sqlx::query_as("SELECT id FROM envios_orden WHERE pedido_id = ? AND tipo = 'entrega'")
            .bind(pedido_nueva.parse::<u64>().expect("id"))
            .fetch_one(&e.pool)
            .await
            .expect("orden");
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/envios/ordenes/{orden_nueva}/estado"),
            Some(&logistica),
            Some(json!({ "estado": "cancelada", "nota": "Prueba de cancelación" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let r = e
        .pedir(Method::GET, &format!("{escaparate}/{taza}"), None, None)
        .await;
    assert_eq!(r.cuerpo["existencias"], libres);

    // --- Pago con las pruebas de Redsys (RF-124, PI-59) [PROVISIONAL · PI-112].
    let pagos = "/api/v1/marketplace/pagos";
    let una_taza = json!({ "lineas": [{ "articulo_id": taza, "cantidad": 1 }] });
    // Apagado por defecto.
    let r = e
        .pedir(Method::POST, pagos, Some(&ana), Some(una_taza.clone()))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    redsys(&e, true).await;
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/marketplace/pasarela",
            Some(&ana),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["redsys"], true, "{}", r.cuerpo);
    for (token, esperado) in [
        (None, StatusCode::UNAUTHORIZED),
        (Some(&ventas), StatusCode::FORBIDDEN),
    ] {
        let r = e
            .pedir(
                Method::POST,
                pagos,
                token.map(String::as_str),
                Some(una_taza.clone()),
            )
            .await;
        assert_eq!(r.status, esperado, "{}", r.cuerpo);
    }
    let iniciar = async || {
        let r = e
            .pedir(Method::POST, pagos, Some(&ana), Some(una_taza.clone()))
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        r.cuerpo["referencia"]
            .as_str()
            .expect("referencia")
            .to_string()
    };
    let pedidos_de_ana = async || {
        let r = e.pedir(Method::GET, mis_compras, Some(&ana), None).await;
        r.cuerpo["total"].as_u64().expect("total")
    };
    let abrir = async |ruta: String| e.pedir(Method::GET, &ruta, None, None).await;
    let consultar = async |referencia: &str| {
        let r = e
            .pedir(
                Method::GET,
                &format!("{pagos}/{referencia}"),
                Some(&ana),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        r.cuerpo
    };
    let compras_antes = pedidos_de_ana().await;

    // Preparar el pago no crea el pedido ni reserva nada.
    let referencia = iniciar().await;
    assert_eq!(pedidos_de_ana().await, compras_antes);
    let r = abrir(format!("{escaparate}/{taza}")).await;
    assert_eq!(r.cuerpo["existencias"], libres);
    assert_eq!(consultar(&referencia).await["estado"], "pendiente");
    let r = e
        .pedir(
            Method::GET,
            &format!("{pagos}/{referencia}"),
            Some(&luis),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = abrir(format!("{pagos}/{referencia}/pasarela")).await;
    assert_eq!(r.status, StatusCode::OK);
    let html = r.cuerpo.as_str().expect("html");
    assert!(html.contains("https://sis-t.redsys.es:25443/sis/realizarPago"));

    // Cancelar sin datos, una firma falsa u otro importe no crean nada (taza: 12,50 € + 21 %).
    let r = abrir(format!("{pagos}/vuelta")).await;
    assert_eq!(r.status, StatusCode::OK);
    let r = abrir(format!("{}x", vuelta(&referencia, 1513, "0000"))).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = abrir(vuelta(&referencia, 1, "0000")).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(pedidos_de_ana().await, compras_antes);

    // Aceptado: un solo pedido aunque se recargue la página, con la referencia en su cobro.
    for _ in 0..2 {
        let r = abrir(vuelta(&referencia, 1513, "0000")).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    }
    assert_eq!(pedidos_de_ana().await, compras_antes + 1);
    let pago = consultar(&referencia).await;
    assert_eq!(pago["estado"], "pagado", "{pago}");
    assert_eq!(pago["compra"]["total"]["centimos"], 1513);
    assert!(pago["compra"]["factura_codigo"].is_string(), "{pago}");
    let (cobros,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM facturacion_pago WHERE referencia_redsys = ?")
            .bind(format!("REDSYS {referencia} 123456"))
            .fetch_one(&e.pool)
            .await
            .expect("cobro");
    assert_eq!(cobros, 1);

    // Denegado: sin pedido.
    let referencia = iniciar().await;
    let r = abrir(vuelta(&referencia, 1513, "0190")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(consultar(&referencia).await["estado"], "denegado");
    assert_eq!(pedidos_de_ana().await, compras_antes + 1);

    // Aceptado, pero el artículo se ha retirado mientras pagaba: queda anotado, sin pedido.
    let referencia = iniciar().await;
    let retirar = |estado: &'static str| {
        sqlx::query("UPDATE catalogo_articulo SET estado = ?, fecha_baja = NOW() WHERE id = ?")
            .bind(estado)
            .bind(taza.parse::<u64>().expect("id"))
            .execute(&e.pool)
    };
    retirar("baja").await.expect("baja");
    let r = abrir(vuelta(&referencia, 1513, "0000")).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    retirar("alta").await.expect("alta");
    let pago = consultar(&referencia).await;
    assert_eq!(pago["estado"], "sin_pedido", "{pago}");
    assert!(pago["motivo"].is_string(), "{pago}");
    assert_eq!(pedidos_de_ana().await, compras_antes + 1);

    limpiar(&e).await;
}
