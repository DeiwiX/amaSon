//! Vendedores externos del Marketplace de principio a fin, contra una MariaDB real (RL2 §3, §5,
//! §6.1, §6.5; PI-119, PI-123) [PROPUESTA · RL2].
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): todo lo que crea la
//! prueba se borra al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API vendedores";
const CALLE: &str = "Calle de la Prueba Vendedores";
/// CIF ficticios de los vendedores de prueba.
const CIF_A: &str = "B99000001";
const CIF_B: &str = "B99000002";

async fn limpiar(e: &Entorno) {
    let externo = format!("{}%@externo.example", e.prefijo);
    let calle = format!("{CALLE}%");
    let nombre = format!("{NOMBRE}%");
    let cifs = "B99000%";
    for (sql, patron) in [
        (
            "DELETE va FROM marketplace_valoracion va JOIN marketplace_venta v ON v.id = va.venta_id \
             JOIN pedidos_pedido p ON p.id = v.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE v FROM marketplace_venta v JOIN pedidos_pedido p ON p.id = v.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE o FROM marketplace_oferta o JOIN marketplace_vendedor v ON v.id = o.vendedor_id \
             WHERE v.documento_fiscal LIKE ?",
            cifs,
        ),
        (
            "DELETE FROM marketplace_vendedor WHERE documento_fiscal LIKE ?",
            cifs,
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn vendedores_ofertas_compra_dividida_y_valoracion_por_http() {
    let Some(e) = preparar("vendedores").await else {
        return;
    };
    limpiar(&e).await;
    let base = "/api/v1/marketplace";

    // --- Personal, dos comercios (vendedores) y una clienta con ficha.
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
    let usuario_a = e
        .alta(&raiz, &e.interno("tienda-a"), "comercio", "COMERCIO", None)
        .await;
    let usuario_b = e
        .alta(&raiz, &e.interno("tienda-b"), "comercio", "COMERCIO", None)
        .await;
    let usuario_ana = e
        .alta(&raiz, &e.interno("ana"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let tienda_a = e.entrar(&e.interno("tienda-a")).await;
    let tienda_b = e.entrar(&e.interno("tienda-b")).await;
    let ana = e.entrar(&e.interno("ana")).await;

    let r = e
        .pedir(
            Method::POST,
            "/api/v1/catalogo/articulos",
            Some(&compras),
            Some(json!({
                "nombre": format!("{NOMBRE} taza"),
                "precio_venta": { "centimos": 1000, "moneda": "EUR" },
                "impuesto": "IVA21",
                "gestiona_stock": false,
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let taza = id(&r.cuerpo);

    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(&ventas),
            Some(json!({
                "tipo": "particular",
                "nombre": "Ana",
                "apellidos": "Prueba Vendedores",
                "documento_fiscal": "65432109F",
                "email": e.externo("ana"),
                "telefono": "600 000 401",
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
    sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
        .bind(usuario_ana.parse::<u64>().expect("número"))
        .bind(id(&r.cuerpo).parse::<u64>().expect("número"))
        .execute(&e.pool)
        .await
        .expect("vincula");

    // --- Solicitudes públicas de alta: 422 sin CIF válido, 201 y 409 si se repite.
    let solicitud = |cif: &str, nombre: &str| {
        json!({
            "razon_social": format!("{NOMBRE} {nombre}"),
            "documento_fiscal": cif,
            "email": e.externo(nombre),
        })
    };
    let ruta = format!("{base}/solicitudes-vendedor");
    let r = e
        .pedir(Method::POST, &ruta, None, Some(solicitud("??", "x")))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "documento_fiscal");
    let mut vendedores = Vec::new();
    for (cif, nombre) in [(CIF_A, "tienda-a"), (CIF_B, "tienda-b")] {
        let r = e
            .pedir(Method::POST, &ruta, None, Some(solicitud(cif, nombre)))
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["estado"], "pendiente");
        assert_eq!(r.cuerpo["comision_pct"], 10.0);
        vendedores.push(id(&r.cuerpo));
    }
    let r = e
        .pedir(Method::POST, &ruta, None, Some(solicitud(CIF_A, "otra")))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Ventas los ve; los demás no.
    let r = e
        .pedir(
            Method::GET,
            &format!("{base}/vendedores?estado=pendiente"),
            Some(&ventas),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(r.cuerpo["total"].as_u64().expect("total") >= 2);
    for token in [&tienda_a, &ana] {
        let r = e
            .pedir(
                Method::GET,
                &format!("{base}/vendedores"),
                Some(token),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN);
    }

    // --- Antes de aprobarlo, el vendedor no puede publicar.
    let oferta = |precio: i64, existencias: u32| json!({ "articulo_id": taza, "precio_venta_cent": precio, "existencias": existencias });
    let mis_ofertas = format!("{base}/mis-ofertas");
    let r = e
        .pedir(
            Method::POST,
            &mis_ofertas,
            Some(&tienda_a),
            Some(oferta(900, 3)),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);

    // --- Aprobar: 422 sin cuenta (no es punto de recogida), 422 si no es un comercio, 200.
    let resolver = |v: &str| format!("{base}/vendedores/{v}/resolucion");
    let r = e
        .pedir(
            Method::POST,
            &resolver(&vendedores[0]),
            Some(&ventas),
            Some(json!({ "accion": "aprobar" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "usuario_id");
    let r = e
        .pedir(
            Method::POST,
            &resolver(&vendedores[0]),
            Some(&ventas),
            Some(json!({ "accion": "aprobar", "usuario_id": usuario_ana })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    for (v, usuario, comision) in [
        (&vendedores[0], &usuario_a, 12.5),
        (&vendedores[1], &usuario_b, 10.0),
    ] {
        let r = e
            .pedir(
                Method::POST,
                &resolver(v),
                Some(&ventas),
                Some(
                    json!({ "accion": "aprobar", "usuario_id": usuario, "comision_pct": comision }),
                ),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["vendedor"]["estado"], "activo");
        assert_eq!(r.cuerpo["vendedor"]["comision_pct"], comision);
        assert_eq!(r.cuerpo["punto_recogida"], Value::Null);
    }
    // Rechazar a uno activo no se puede; suspender sin motivo, tampoco.
    let r = e
        .pedir(
            Method::POST,
            &resolver(&vendedores[1]),
            Some(&ventas),
            Some(json!({ "accion": "rechazar", "motivo": "x" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &resolver(&vendedores[1]),
            Some(&ventas),
            Some(json!({ "accion": "suspender" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);

    // --- Ofertas: A vende a 9,00 € (3 uds.) y B a 9,50 € (5 uds.); la clienta no publica.
    let r = e
        .pedir(Method::POST, &mis_ofertas, Some(&ana), Some(oferta(1, 1)))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(
            Method::POST,
            &mis_ofertas,
            Some(&tienda_a),
            Some(oferta(-1, 1)),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let mut ofertas = Vec::new();
    for (token, precio, existencias) in [(&tienda_a, 900, 3), (&tienda_b, 950, 5)] {
        let r = e
            .pedir(
                Method::POST,
                &mis_ofertas,
                Some(token),
                Some(oferta(precio, existencias)),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        ofertas.push(id(&r.cuerpo));
    }
    let r = e
        .pedir(
            Method::GET,
            &format!("{base}/escaparate/{taza}/ofertas"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let lista = r.cuerpo.as_array().expect("lista");
    assert_eq!(lista.len(), 2);
    assert_eq!(lista[0]["id"], ofertas[0].as_str(), "la más barata primero");

    // --- Compra dividida: 4 uds. de A es más de lo que tiene (422); 2 de A y 1 de B, 201.
    let compra = format!("{base}/compras-ofertas");
    let r = e
        .pedir(
            Method::POST,
            &compra,
            Some(&ana),
            Some(json!({ "lineas": [{ "oferta_id": ofertas[0], "cantidad": 4 }] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &compra,
            Some(&ana),
            Some(json!({ "lineas": [
                { "oferta_id": ofertas[0], "cantidad": 2 },
                { "oferta_id": ofertas[1], "cantidad": 1 },
            ] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedidos = r.cuerpo["pedidos"].as_array().expect("pedidos").clone();
    assert_eq!(pedidos.len(), 2, "un pedido por vendedor");
    // A: 2 × 9,00 € + 21 % = 21,78 €; comisión 12,5 % = 2,72 €.
    assert_eq!(pedidos[0]["total"]["centimos"], 2178);
    assert_eq!(pedidos[0]["comision_cent"], 272);
    // B: 9,50 € + 21 % = 11,50 €; comisión 10 % = 1,15 €.
    assert_eq!(pedidos[1]["total"]["centimos"], 1150);
    assert_eq!(pedidos[1]["comision_cent"], 115);
    let (origen,): (String,) =
        sqlx::query_as("SELECT CAST(origen AS CHAR) FROM envios_orden WHERE codigo = ?")
            .bind(pedidos[0]["orden_codigo"].as_str().expect("orden"))
            .fetch_one(&e.pool)
            .await
            .expect("orden");
    assert_eq!(origen, "vendedor");

    // Las existencias de A bajan a 1; sus ventas cuentan lo pendiente de liquidar.
    let r = e
        .pedir(Method::GET, &mis_ofertas, Some(&tienda_a), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo[0]["existencias"], 1);
    let r = e
        .pedir(
            Method::GET,
            &format!("{base}/mis-ventas"),
            Some(&tienda_a),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["ventas"], 1);
    assert_eq!(r.cuerpo["pendiente_liquidar_cent"], 2178 - 272);

    // --- Valorar: antes de la entrega 409; entregada 204; dos veces 409; ajena 404.
    let pedido_a = pedidos[0]["pedido_id"]
        .as_str()
        .expect("pedido")
        .to_string();
    let valorar = format!("{base}/mis-compras/{pedido_a}/valoracion");
    let r = e
        .pedir(
            Method::POST,
            &valorar,
            Some(&ana),
            Some(json!({ "puntuacion": 5 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    // Logística la entrega (aquí, directamente en la tabla: el reparto no es de esta prueba).
    sqlx::query("UPDATE envios_orden SET estado = 'entregada' WHERE codigo = ?")
        .bind(pedidos[0]["orden_codigo"].as_str().expect("orden"))
        .execute(&e.pool)
        .await
        .expect("entrega");
    let r = e
        .pedir(
            Method::POST,
            &valorar,
            Some(&ana),
            Some(json!({ "puntuacion": 9 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &valorar,
            Some(&ana),
            Some(json!({ "puntuacion": 4, "comentario": "Llegó bien" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &valorar,
            Some(&ana),
            Some(json!({ "puntuacion": 4 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!("{base}/escaparate/{taza}/ofertas"),
            None,
            None,
        )
        .await;
    assert_eq!(r.cuerpo[0]["valoracion_media"], 4.0, "{}", r.cuerpo);

    // --- Suspender a A retira sus ofertas del escaparate; retirar una ajena, 404.
    let r = e
        .pedir(
            Method::POST,
            &resolver(&vendedores[0]),
            Some(&ventas),
            Some(json!({ "accion": "suspender", "motivo": "Revisión de calidad" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["ventas"]["valoracion_media"], 4.0);
    let r = e
        .pedir(
            Method::GET,
            &format!("{base}/escaparate/{taza}/ofertas"),
            None,
            None,
        )
        .await;
    assert_eq!(r.cuerpo.as_array().expect("lista").len(), 1);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{mis_ofertas}/{}", ofertas[0]),
            Some(&tienda_b),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{mis_ofertas}/{}", ofertas[1]),
            Some(&tienda_b),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    limpiar(&e).await;
}
