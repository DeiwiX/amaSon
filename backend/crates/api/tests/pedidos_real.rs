//! Rutas de `pedidos` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, los
//! clientes, los artículos y los pedidos de prueba se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API pedidos";
const CALLE: &str = "Calle de la Prueba Pedidos";

async fn limpiar(e: &Entorno) {
    e.limpiar_facturacion().await;
    let externo = format!("{}%@externo.example", e.prefijo);
    let nombre = format!("{NOMBRE}%");
    let calle = format!("{CALLE}%");
    for (sql, patron) in [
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pedidos_de_la_gestion_y_del_panel_del_cliente_por_http() {
    let Some(e) = preparar("pedidos").await else {
        return;
    };
    limpiar(&e).await;
    let pedidos = "/api/v1/pedidos/pedidos";
    let mis_pedidos = "/api/v1/pedidos/mis-pedidos";

    // --- Sin sesión, 401.
    let r = e.pedir(Method::GET, pedidos, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // --- Ventas, compras y dos clientes del portal.
    let raiz = e.raiz().await;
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
    let usuario_luis = e
        .alta(&raiz, &e.interno("luis"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let ana = e.entrar(&e.interno("ana")).await;
    let luis = e.entrar(&e.interno("luis")).await;

    // --- Dos artículos (compras) y dos clientes (ventas).
    let mut articulos = Vec::new();
    for (nombre, centimos, impuesto) in [("taza", 1250, "IVA21"), ("plato", 800, "IVA10")] {
        let r = e
            .pedir(
                Method::POST,
                "/api/v1/catalogo/articulos",
                Some(&compras),
                Some(json!({
                    "nombre": format!("{NOMBRE} {nombre}"),
                    "precio_venta": { "centimos": centimos, "moneda": "EUR" },
                    "impuesto": impuesto,
                })),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        articulos.push(id(&r.cuerpo));
    }
    let (taza, plato) = (articulos[0].clone(), articulos[1].clone());
    let mut clientes = Vec::new();
    for (nombre, documento, usuario) in [
        ("ana", "87654321X", &usuario_ana),
        ("luis", "76543210S", &usuario_luis),
    ] {
        let r = e
            .pedir(
                Method::POST,
                "/api/v1/terceros/clientes",
                Some(&ventas),
                Some(json!({
                    "tipo": "particular",
                    "nombre": nombre,
                    "apellidos": "Prueba Pedidos",
                    "documento_fiscal": documento,
                    "email": e.externo(nombre),
                    "telefono": "600 000 201",
                    "direccion": {
                        "linea1": format!("{CALLE} {nombre}"),
                        "codigo_postal": "28001",
                        "localidad": "Madrid",
                        "provincia": "Madrid",
                    },
                })),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let cliente = id(&r.cuerpo);
        // [PROVISIONAL] El registro propio del cliente (PI-68) aún no vincula la cuenta: se
        // vincula a mano para probar el panel.
        sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
            .bind(usuario.parse::<u64>().expect("número"))
            .bind(cliente.parse::<u64>().expect("número"))
            .execute(&e.pool)
            .await
            .expect("vincula");
        clientes.push(cliente);
    }
    let (cliente_ana, cliente_luis) = (clientes[0].clone(), clientes[1].clone());
    let direccion_de = |cliente: String| {
        let pool = e.pool.clone();
        async move {
            let (d,): (u64,) = sqlx::query_as(
                "SELECT direccion_id FROM terceros_cliente_direccion WHERE cliente_id = ?",
            )
            .bind(cliente.parse::<u64>().expect("número"))
            .fetch_one(&pool)
            .await
            .expect("dirección");
            d.to_string()
        }
    };
    let direccion_ana = direccion_de(cliente_ana.clone()).await;
    let direccion_luis = direccion_de(cliente_luis.clone()).await;

    // --- Alta por teléfono (PI-10): 201 con código; compras no puede crear.
    let pedido = |cliente: &str, direccion: &str, lineas: Value| {
        json!({
            "cliente_id": cliente,
            "canal": "telefono",
            "direccion_entrega_id": direccion,
            "observaciones": "Entregar por la tarde",
            "lineas": lineas,
        })
    };
    let lineas = json!([
        { "articulo_id": taza, "cantidad": 2, "descuento_pct": 10 },
        { "articulo_id": plato, "cantidad": 1 },
    ]);
    let r = e
        .pedir(
            Method::POST,
            pedidos,
            Some(&compras),
            Some(pedido(&cliente_ana, &direccion_ana, lineas.clone())),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            pedidos,
            Some(&ventas),
            Some(pedido(&cliente_ana, &direccion_ana, lineas.clone())),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id_pedido = id(&r.cuerpo);
    let codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();
    assert!(codigo.starts_with("PED-") && codigo.len() == 15, "{codigo}");

    // --- Datos no válidos: 422 con el campo.
    for (cuerpo, campo) in [
        (pedido(&cliente_ana, &direccion_ana, json!([])), "lineas"),
        (
            pedido(
                &cliente_ana,
                &direccion_ana,
                json!([
                    { "articulo_id": taza, "cantidad": 1 },
                    { "articulo_id": taza, "cantidad": 2 },
                ]),
            ),
            "lineas",
        ),
        (
            pedido(
                &cliente_ana,
                &direccion_ana,
                json!([{ "articulo_id": taza, "cantidad": 0 }]),
            ),
            "lineas",
        ),
        (
            pedido(
                &cliente_ana,
                &direccion_ana,
                json!([{ "articulo_id": "999999999", "cantidad": 1 }]),
            ),
            "lineas",
        ),
        (
            pedido(&cliente_ana, &direccion_luis, lineas.clone()),
            "direccion_entrega_id",
        ),
        (
            pedido("999999999", &direccion_ana, lineas.clone()),
            "cliente_id",
        ),
    ] {
        let r = e
            .pedir(Method::POST, pedidos, Some(&ventas), Some(cuerpo))
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["campo"], campo, "{}", r.cuerpo);
    }

    // --- Ficha: precio e impuesto copiados, importes redondeados.
    // Taza: 2 × 12,50 − 10 % = 22,50 + 21 % (4,725 → 4,73) = 27,23. Plato: 8,00 + 10 % = 8,80.
    let ruta = format!("{pedidos}/{id_pedido}");
    let r = e.pedir(Method::GET, &ruta, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["codigo"], codigo.as_str());
    assert_eq!(r.cuerpo["estado"], "en_preparacion");
    assert_eq!(r.cuerpo["canal"], "telefono");
    assert_eq!(r.cuerpo["servicio"], "pendiente");
    assert_eq!(r.cuerpo["numero_lineas"], 2);
    assert_eq!(r.cuerpo["importes"]["base"]["centimos"], 3050);
    assert_eq!(r.cuerpo["importes"]["impuesto"]["centimos"], 553);
    assert_eq!(r.cuerpo["importes"]["total"]["centimos"], 3603);
    assert_eq!(r.cuerpo["importes"]["total"]["moneda"], "EUR");
    assert_eq!(r.cuerpo["lineas"][0]["linea"], 1);
    assert_eq!(r.cuerpo["lineas"][0]["precio_unitario"]["centimos"], 1250);
    assert_eq!(r.cuerpo["lineas"][0]["porcentaje_impuesto"], 21.0);
    assert_eq!(r.cuerpo["lineas"][0]["importes"]["total"]["centimos"], 2723);
    assert_eq!(r.cuerpo["direccion_entrega_id"], direccion_ana.as_str());
    assert!(r.cuerpo["direccion_entrega"]["linea1"].is_string());
    assert_eq!(r.cuerpo["observaciones"], "Entregar por la tarde");

    // --- Un cambio de precio en el catálogo no altera el pedido ya hecho (RN-22).
    let r = e
        .pedir(
            Method::PATCH,
            &format!("/api/v1/catalogo/articulos/{taza}"),
            Some(&compras),
            Some(json!({ "precio_venta": { "centimos": 9999, "moneda": "EUR" } })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &ruta, Some(&ventas), None).await;
    assert_eq!(r.cuerpo["importes"]["total"]["centimos"], 3603);

    // --- Listado con filtros; un identificador que no es un número, 404.
    let r = e
        .pedir(
            Method::GET,
            &format!("{pedidos}?cliente_id={cliente_ana}&canal=telefono&estado=en_preparacion"),
            Some(&ventas),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["id"], id_pedido.as_str());
    let r = e
        .pedir(
            Method::GET,
            &format!("{pedidos}?cliente_id={cliente_luis}"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 0);
    let r = e
        .pedir(Method::GET, &format!("{pedidos}/abc"), Some(&ventas), None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Panel del cliente (RF-26, RF-70): cada uno ve solo lo suyo.
    let r = e.pedir(Method::GET, pedidos, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e.pedir(Method::GET, mis_pedidos, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["codigo"], codigo.as_str());
    let mio = format!("{mis_pedidos}/{id_pedido}");
    let r = e.pedir(Method::GET, &mio, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["importes"]["total"]["centimos"], 3603);
    let r = e.pedir(Method::GET, mis_pedidos, Some(&luis), None).await;
    assert_eq!(r.cuerpo["total"], 0);
    let r = e.pedir(Method::GET, &mio, Some(&luis), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e.pedir(Method::GET, mis_pedidos, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // --- Modificar en preparación: las líneas se sustituyen y se recalculan.
    let r = e
        .pedir(
            Method::PATCH,
            &ruta,
            Some(&ventas),
            Some(json!({
                "observaciones": null,
                "lineas": [{ "articulo_id": plato, "cantidad": 3 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &ruta, Some(&ventas), None).await;
    assert_eq!(r.cuerpo["numero_lineas"], 1);
    assert_eq!(r.cuerpo["importes"]["total"]["centimos"], 2640);
    assert!(r.cuerpo.get("observaciones").is_none());
    let r = e
        .pedir(Method::PATCH, &ruta, Some(&ventas), Some(json!({})))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);

    // --- Estados (PI-12): preparado ya no se modifica; no se salta a recibido.
    let estado = format!("{ruta}/estado");
    let r = e
        .pedir(
            Method::POST,
            &estado,
            Some(&ventas),
            Some(json!({ "estado": "preparado" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &ruta,
            Some(&ventas),
            Some(json!({ "observaciones": "Tarde" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(
            Method::POST,
            &estado,
            Some(&ventas),
            Some(json!({ "estado": "recibido" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(
            Method::POST,
            &estado,
            Some(&ventas),
            Some(json!({ "estado": "cancelado" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);

    // --- Cancelar (RF-74), reactivar y eliminar (solo cancelado; ventas no elimina).
    let r = e
        .pedir(Method::POST, &format!("{ruta}/eliminar"), Some(&raiz), None)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let cancelar = format!("{ruta}/cancelar?motivo=El%20cliente%20ya%20no%20lo%20quiere");
    let r = e.pedir(Method::POST, &cancelar, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::POST, &cancelar, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ruta}/reactivar"),
            Some(&ventas),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &mio, Some(&ana), None).await;
    assert_eq!(r.cuerpo["estado"], "en_preparacion");
    let r = e.pedir(Method::POST, &cancelar, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ruta}/eliminar"),
            Some(&ventas),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(Method::POST, &format!("{ruta}/eliminar"), Some(&raiz), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &ruta, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Un pedido por teléfono que llega a «Recibido» avisa a su cliente con cuenta, también por
    // correo (21 dic 2026, RN-20, PI-65). Sin factura emitida, el correo va sin adjunto.
    let r = e
        .pedir(
            Method::POST,
            pedidos,
            Some(&ventas),
            Some(pedido(
                &cliente_luis,
                &direccion_luis,
                json!([{ "articulo_id": plato, "cantidad": 1 }]),
            )),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido_luis = id(&r.cuerpo);
    let codigo_luis = r.cuerpo["codigo"].as_str().expect("código").to_string();
    let estado_luis = format!("{pedidos}/{pedido_luis}/estado");
    for siguiente in ["preparado", "enviado", "en_reparto", "recibido"] {
        let r = e
            .pedir(
                Method::POST,
                &estado_luis,
                Some(&ventas),
                Some(json!({ "estado": siguiente })),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::NO_CONTENT,
            "{siguiente}: {}",
            r.cuerpo
        );
    }
    let avisos: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT n.titulo, c.destino, c.adjunto_nombre FROM notif_notificacion n \
         LEFT JOIN notif_correo c ON c.notificacion_id = n.id \
         WHERE n.usuario_id = ? AND n.evento = 'pedidos.recibido'",
    )
    .bind(usuario_luis.parse::<u64>().expect("número"))
    .fetch_all(&e.pool)
    .await
    .expect("avisos de Luis");
    assert_eq!(avisos.len(), 1, "{avisos:?}");
    assert!(avisos[0].0.contains(&codigo_luis), "{avisos:?}");
    assert_eq!(
        avisos[0].1.as_deref(),
        Some(e.interno("luis").as_str()),
        "{avisos:?}"
    );
    assert_eq!(avisos[0].2, None, "{avisos:?}");
    // Ana no tiene ningún pedido recibido: no recibe nada.
    let (de_ana,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_notificacion WHERE usuario_id = ? AND evento = 'pedidos.recibido'",
    )
    .bind(usuario_ana.parse::<u64>().expect("número"))
    .fetch_one(&e.pool)
    .await
    .expect("avisos de Ana");
    assert_eq!(de_ana, 0);

    // --- Todo queda en la auditoría (RF-106), también el intento denegado.
    let acciones: Vec<(String, String)> = sqlx::query_as(
        "SELECT CAST(accion AS CHAR), CAST(resultado AS CHAR) FROM nucleo_auditoria \
         WHERE modulo = 'pedidos' AND entidad = 'pedidos_pedido' AND entidad_id = ? ORDER BY id",
    )
    .bind(id_pedido.parse::<u64>().expect("número"))
    .fetch_all(&e.pool)
    .await
    .expect("auditoría");
    assert_eq!(acciones.len(), 8, "{acciones:?}");
    assert!(
        acciones.iter().any(|(_, r)| r == "denegado"),
        "{acciones:?}"
    );
    assert_eq!(
        acciones.last().map(|a| a.0.as_str()),
        Some("eliminacion"),
        "{acciones:?}"
    );

    limpiar(&e).await;
}
