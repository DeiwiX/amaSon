//! Rutas de `facturacion` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, los
//! clientes, los artículos, los pedidos y las facturas de prueba se borran al empezar y al
//! terminar. Comprueba lo decidido en PI-66: la factura sale sola al cobrar el pedido, ya emitida,
//! ligada al pedido y con su albarán apuntando a ella, en una serie por tipo y año sin huecos.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API facturación";
const CALLE: &str = "Calle de la Prueba Facturación";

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
async fn factura_al_cobrar_el_pedido_y_portal_del_cliente_por_http() {
    let Some(e) = preparar("facturacion").await else {
        return;
    };
    limpiar(&e).await;
    let facturas = "/api/v1/facturacion/facturas";

    // --- Sin sesión, 401.
    let r = e.pedir(Method::GET, facturas, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // --- Ventas, compras, contabilidad y una clienta del portal.
    let raiz = e.raiz().await;
    for (nombre, rol, dpto) in [
        ("ventas", "VENTAS", "VENT"),
        ("compras", "COMPRAS", "COMP"),
        ("conta", "CONTABILIDAD", "CONT"),
    ] {
        e.alta(&raiz, &e.interno(nombre), "interno", rol, Some(dpto))
            .await;
    }
    let usuario_ana = e
        .alta(&raiz, &e.interno("ana"), "cliente", "CLIENTE", None)
        .await;
    let usuario_luis = e
        .alta(&raiz, &e.interno("luis"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let conta = e.entrar(&e.interno("conta")).await;
    let ana = e.entrar(&e.interno("ana")).await;
    let luis = e.entrar(&e.interno("luis")).await;

    // --- Un artículo y dos clientes vinculados a sus cuentas del portal.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/catalogo/articulos",
            Some(&compras),
            Some(json!({
                "nombre": format!("{NOMBRE} taza"),
                "precio_venta": { "centimos": 1250, "moneda": "EUR" },
                "impuesto": "IVA21",
                // Sin existencias propias: el albarán no mueve almacén (QA-25).
                "gestiona_stock": false,
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let taza = id(&r.cuerpo);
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
                    "apellidos": "Prueba Facturación",
                    "documento_fiscal": documento,
                    "email": e.externo(nombre),
                    "telefono": "600 000 301",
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
        // [PROVISIONAL] El registro propio del cliente (PI-68) aún no vincula la cuenta.
        sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
            .bind(usuario.parse::<u64>().expect("número"))
            .bind(cliente.parse::<u64>().expect("número"))
            .execute(&e.pool)
            .await
            .expect("vincula");
        clientes.push(cliente);
    }
    let cliente_ana = clientes[0].clone();
    let (direccion_ana,): (u64,) =
        sqlx::query_as("SELECT direccion_id FROM terceros_cliente_direccion WHERE cliente_id = ?")
            .bind(cliente_ana.parse::<u64>().expect("número"))
            .fetch_one(&e.pool)
            .await
            .expect("dirección");

    // --- Pedido por teléfono: 2 × 12,50 = 25,00 + 21 % = 30,25.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/pedidos/pedidos",
            Some(&ventas),
            Some(json!({
                "cliente_id": cliente_ana,
                "canal": "telefono",
                "direccion_entrega_id": direccion_ana.to_string(),
                "lineas": [{ "articulo_id": taza, "cantidad": 2 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido = id(&r.cuerpo);
    let cobro = format!("/api/v1/facturacion/pedidos/{pedido}/cobro");

    // --- Cobrar: compras no puede (403); modalidad inválida (422); pedido inexistente (404).
    let cuerpo = json!({ "modalidad": "tarjeta" });
    let r = e
        .pedir(Method::POST, &cobro, Some(&compras), Some(cuerpo.clone()))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &cobro,
            Some(&conta),
            Some(json!({ "modalidad": "trueque" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/facturacion/pedidos/999999999/cobro",
            Some(&conta),
            Some(cuerpo.clone()),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);

    // --- Cobro con tarjeta: la factura sale sola, ya emitida (PI-66).
    let r = e
        .pedir(Method::POST, &cobro, Some(&conta), Some(cuerpo.clone()))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let factura = r.cuerpo["factura"]["id"].as_str().expect("id").to_string();
    let codigo = r.cuerpo["factura"]["codigo"]
        .as_str()
        .expect("código")
        .to_string();
    assert!(codigo.starts_with('A') && codigo.contains('-'), "{codigo}");
    assert_eq!(r.cuerpo["factura"]["total"]["centimos"], 3025);

    // --- Cobrar otra vez el mismo pedido: 409.
    let r = e
        .pedir(Method::POST, &cobro, Some(&conta), Some(cuerpo))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Ficha: ligada al pedido, cobrada, con su albarán y su cobro.
    let ficha = format!("{facturas}/{factura}");
    let r = e.pedir(Method::GET, &ficha, Some(&conta), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["factura"]["pedido_id"], pedido.as_str());
    assert_eq!(r.cuerpo["factura"]["estado_pago"], "pagada", "{}", r.cuerpo);
    assert_eq!(r.cuerpo["factura"]["pendiente"]["centimos"], 0);
    assert_eq!(r.cuerpo["lineas"].as_array().expect("líneas").len(), 1);
    assert_eq!(r.cuerpo["cobros"].as_array().expect("cobros").len(), 1);

    // --- Reembolso parcial del cobro con tarjeta: lleva la referencia del cobro (antes daba 500
    // por la restricción de la tabla); no se reembolsa más de lo cobrado.
    let cobro_id = r.cuerpo["cobros"][0]["pago_id"]
        .as_str()
        .expect("id del cobro")
        .to_string();
    let reembolsos = format!("/api/v1/facturacion/pagos/{cobro_id}/reembolsos");
    let r = e
        .pedir(
            Method::POST,
            &reembolsos,
            Some(&conta),
            Some(json!({ "importe_cent": 500, "motivo": "Compensación por retraso" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    // Reembolso parcial (decisión del 18 dic 2026, PI-104): se emite una rectificativa por los
    // 5 € que referencia la factura, y la factura sigue pagada.
    assert_eq!(r.cuerpo["factura"]["id"], factura.as_str(), "{}", r.cuerpo);
    assert_eq!(r.cuerpo["factura_reembolsada"], false, "{}", r.cuerpo);
    let rectificativa = r.cuerpo["rectificativa"]["id"]
        .as_str()
        .expect("rectificativa")
        .to_string();
    assert!(
        r.cuerpo["rectificativa"]["codigo"]
            .as_str()
            .expect("código")
            .starts_with('R'),
        "{}",
        r.cuerpo
    );
    assert_eq!(r.cuerpo["rectificativa"]["total"]["centimos"], -500);
    let r = e
        .pedir(
            Method::GET,
            &format!("{facturas}/{rectificativa}"),
            Some(&conta),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(
        r.cuerpo["rectifica"]["id"],
        factura.as_str(),
        "{}",
        r.cuerpo
    );
    let suma: i64 = r.cuerpo["lineas"]
        .as_array()
        .expect("líneas")
        .iter()
        .map(|l| {
            l["base"]["centimos"].as_i64().expect("base")
                + l["cuota"]["centimos"].as_i64().expect("cuota")
        })
        .sum();
    assert_eq!(suma, -500, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &ficha, Some(&conta), None).await;
    assert_eq!(r.cuerpo["factura"]["estado_pago"], "pagada", "{}", r.cuerpo);
    assert_eq!(r.cuerpo["factura"]["reembolsado"]["centimos"], 500);
    assert_eq!(
        r.cuerpo["rectificativas_parciales"][0]["id"],
        rectificativa.as_str(),
        "{}",
        r.cuerpo
    );
    assert!(r.cuerpo["rectificada_por"].is_null(), "{}", r.cuerpo);
    assert_eq!(r.cuerpo["cobros"].as_array().expect("cobros").len(), 2);
    // Con una rectificativa parcial ya no se anula entera (se rectificaría dos veces).
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/rectificar"),
            Some(&conta),
            Some(json!({ "motivo": "Doble" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &reembolsos,
            Some(&conta),
            Some(json!({ "importe_cent": 2600, "motivo": "De más" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    // Lo que queda: la factura queda devuelta entera y pasa a reembolsada, sin otra
    // rectificativa.
    let r = e
        .pedir(
            Method::POST,
            &reembolsos,
            Some(&conta),
            Some(json!({ "motivo": "Devolución del pedido" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["factura_reembolsada"], true, "{}", r.cuerpo);
    assert!(r.cuerpo["rectificativa"].is_null(), "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &ficha, Some(&conta), None).await;
    assert_eq!(
        r.cuerpo["factura"]["estado_pago"], "reembolsada",
        "{}",
        r.cuerpo
    );
    assert_eq!(r.cuerpo["factura"]["reembolsado"]["centimos"], 3025);
    assert_eq!(
        r.cuerpo["rectificativas_parciales"]
            .as_array()
            .expect("rectificativas")
            .len(),
        1
    );
    let r = e
        .pedir(
            Method::GET,
            &format!("{facturas}?estado_pago=reembolsada"),
            Some(&conta),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo["datos"]
            .as_array()
            .expect("datos")
            .iter()
            .any(|f| f["id"] == factura.as_str()),
        "{}",
        r.cuerpo
    );

    // --- Albarán de la salida: ventas no puede (403); de más (409); línea ajena (422).
    let albaranes = "/api/v1/facturacion/albaranes";
    let salida = |lineas: Value| json!({ "pedido_id": pedido, "lineas": lineas });
    let r = e
        .pedir(
            Method::POST,
            albaranes,
            Some(&ventas),
            Some(salida(json!([]))),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            albaranes,
            Some(&conta),
            Some(salida(json!([{ "linea": 1, "cantidad": 3 }]))),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            albaranes,
            Some(&conta),
            Some(salida(json!([{ "linea": 9, "cantidad": 1 }]))),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            albaranes,
            Some(&conta),
            Some(salida(json!([{ "linea": 1, "cantidad": 2 }]))),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .expect("código")
            .starts_with("ALB-"),
        "{}",
        r.cuerpo
    );
    // Ya está servido entero.
    let r = e
        .pedir(
            Method::POST,
            albaranes,
            Some(&conta),
            Some(salida(json!([]))),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- El pedido ya estaba pagado: el albarán apunta a su factura (PI-66, PI-102).
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/facturacion/albaranes?pedido_id={pedido}"),
            Some(&conta),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["datos"][0]["factura_id"], factura.as_str());

    // --- Listado filtrado por cliente y PDF.
    let r = e
        .pedir(
            Method::GET,
            &format!("{facturas}?cliente_id={cliente_ana}"),
            Some(&conta),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    // La factura y la rectificativa del reembolso parcial.
    assert_eq!(r.cuerpo["total"], 2);
    let r = e
        .pedir(Method::GET, &format!("{ficha}/pdf"), Some(&conta), None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.tipo().starts_with("application/pdf"), "{}", r.tipo());

    // --- Ficha inexistente: 404. Paginación fuera de rango: 422.
    let r = e
        .pedir(
            Method::GET,
            &format!("{facturas}/999999999"),
            Some(&conta),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!("{facturas}?tam=100000"),
            Some(&conta),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);

    // --- Portal: Ana ve su factura; Luis no la ve (404) ni tiene ninguna.
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/facturacion/mis-facturas",
            Some(&ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    // También ve la rectificativa de su reembolso parcial.
    assert_eq!(r.cuerpo["total"], 2, "{}", r.cuerpo);
    let mia = format!("/api/v1/facturacion/mis-facturas/{factura}");
    let r = e.pedir(Method::GET, &mia, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &mia, Some(&luis), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/facturacion/mis-facturas",
            Some(&luis),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 0);
    // La clienta no entra en la gestión.
    let r = e.pedir(Method::GET, facturas, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);

    // --- Rectificativa total, sobre otro pedido cobrado sin reembolsos: serie R, total
    // negativo; sin motivo, 422.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/pedidos/pedidos",
            Some(&ventas),
            Some(json!({
                "cliente_id": cliente_ana,
                "canal": "telefono",
                "direccion_entrega_id": direccion_ana.to_string(),
                "lineas": [{ "articulo_id": taza, "cantidad": 2 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let otro = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/facturacion/pedidos/{otro}/cobro"),
            Some(&conta),
            Some(json!({ "modalidad": "tarjeta" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let otra_factura = r.cuerpo["factura"]["id"].as_str().expect("id").to_string();
    let rectificar = format!("{facturas}/{otra_factura}/rectificar");
    let r = e
        .pedir(
            Method::POST,
            &rectificar,
            Some(&conta),
            Some(json!({ "motivo": "" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &rectificar,
            Some(&conta),
            Some(json!({ "motivo": "Artículo devuelto (dato ficticio)" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .expect("código")
            .starts_with('R'),
        "{}",
        r.cuerpo
    );
    assert_eq!(r.cuerpo["total"]["centimos"], -3025);
    // Una factura ya rectificada no se vuelve a rectificar.
    let r = e
        .pedir(
            Method::POST,
            &rectificar,
            Some(&conta),
            Some(json!({ "motivo": "Otra vez" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Resumen de IVA del año: accesible para contabilidad, no para ventas.
    let anio = chrono::Utc::now().format("%Y").to_string();
    let iva = format!("/api/v1/facturacion/iva?anio={anio}");
    let r = e.pedir(Method::GET, &iva, Some(&conta), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &iva, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);

    limpiar(&e).await;
}
