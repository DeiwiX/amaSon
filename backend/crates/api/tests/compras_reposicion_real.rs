//! Pedido de compra automático para los pedidos de venta sin existencias (PI-99), contra una
//! MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, el
//! cliente, el proveedor, los artículos, el almacén y los pedidos de prueba se borran al empezar y
//! al terminar; el parámetro del almacén destino vuelve a su valor.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API reposición";
const CALLE: &str = "Calle de la Prueba Reposición";
const ALMACEN: &str = "PRUEBA-REP";

async fn limpiar(e: &Entorno) {
    let externo = format!("{}%@externo.example", e.prefijo);
    let nombre = format!("{NOMBRE}%");
    let calle = format!("{CALLE}%");
    let almacen = format!("{ALMACEN}%");
    for (sql, patron) in [
        (
            "DELETE c FROM compras_pedido c JOIN terceros_proveedor p ON p.id = c.proveedor_id \
             WHERE p.email LIKE ?",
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
            almacen.as_str(),
        ),
        (
            "DELETE x FROM almacen_reserva x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            almacen.as_str(),
        ),
        (
            "DELETE x FROM almacen_movimiento x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            almacen.as_str(),
        ),
        (
            "DELETE x FROM almacen_existencia x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            almacen.as_str(),
        ),
        (
            "DELETE FROM almacen_almacen WHERE codigo LIKE ?",
            almacen.as_str(),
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
    sqlx::query(
        "UPDATE nucleo_parametro SET valor = '' WHERE clave = 'compras.almacen_destino_defecto'",
    )
    .execute(&e.pool)
    .await
    .expect("parámetro");
    e.limpiar().await;
}

fn id(r: &Value) -> String {
    r["id"].as_str().expect("id").to_string()
}

fn direccion(n: &str) -> Value {
    json!({
        "linea1": format!("{CALLE} {n}"),
        "codigo_postal": "29001",
        "localidad": "Málaga",
        "provincia": "Málaga",
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn borradores_de_compra_para_pedidos_sin_existencias() {
    let Some(e) = preparar("comprasrep").await else {
        return;
    };
    limpiar(&e).await;

    let raiz = e.raiz().await;
    for (nombre, rol, departamento) in
        [("compras", "COMPRAS", "COMP"), ("ventas", "VENTAS", "VENT")]
    {
        e.alta(
            &raiz,
            &e.interno(nombre),
            "interno",
            rol,
            Some(departamento),
        )
        .await;
    }
    let compras = e.entrar(&e.interno("compras")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;

    // --- Proveedor, almacén destino y artículos (datos ficticios).
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/proveedores",
            Some(&compras),
            Some(json!({
                "razon_social": "Reposición de Prueba, S. L.",
                "documento_fiscal": "B12345674",
                "email": e.externo("proveedor"),
                "telefono": "952 000 300",
                "direccion": direccion("proveedor"),
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let proveedor = id(&r.cuerpo);
    let codigo_almacen = format!("{ALMACEN}-01");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/almacen/almacenes",
            Some(&raiz),
            Some(json!({
                "codigo": codigo_almacen,
                "nombre": "Centro de reposición de prueba",
                "direccion": direccion("almacén"),
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let almacen = id(&r.cuerpo);
    sqlx::query(
        "UPDATE nucleo_parametro SET valor = ? WHERE clave = 'compras.almacen_destino_defecto'",
    )
    .bind(&codigo_almacen)
    .execute(&e.pool)
    .await
    .expect("parámetro");
    let mut articulos = Vec::new();
    for (nombre, extra) in [
        ("taza", json!({})),
        ("jarra", json!({})),
        ("vendedor", json!({ "origen_stock": "vendedor" })),
    ] {
        let mut cuerpo = json!({
            "nombre": format!("{NOMBRE} {nombre}"),
            "precio_venta": { "centimos": 1250, "moneda": "EUR" },
            "impuesto": "IVA21",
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
    let (taza, jarra, de_vendedor) = (
        articulos[0].clone(),
        articulos[1].clone(),
        articulos[2].clone(),
    );
    // Solo la taza y el artículo del vendedor tienen proveedor; la jarra, ninguno.
    for articulo in [&taza, &de_vendedor] {
        let r = e
            .pedir(
                Method::POST,
                &format!("/api/v1/catalogo/articulos/{articulo}/proveedores"),
                Some(&compras),
                Some(json!({
                    "proveedor_id": proveedor,
                    "precio_compra": { "centimos": 499, "moneda": "EUR" },
                })),
            )
            .await;
        assert!(r.status.is_success(), "{}", r.cuerpo);
    }

    // --- Dos tazas en el almacén: una compra de existencias recibida (PI-16).
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/compras/pedidos",
            Some(&compras),
            Some(json!({
                "proveedor_id": proveedor,
                "almacen_destino_id": almacen,
                "lineas": [{ "articulo_id": taza, "cantidad": 2 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let existencias = format!("/api/v1/compras/pedidos/{}", id(&r.cuerpo));
    let r = e
        .pedir(
            Method::POST,
            &format!("{existencias}/enviar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{existencias}/recepciones"),
            Some(&compras),
            Some(json!({
                "albaran_proveedor": "ALB-REP-1",
                "lineas": [{ "linea": 1, "cantidad": 2 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);

    // --- Un pedido de venta en preparación: 5 tazas, 2 jarras y 1 artículo del vendedor.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(&ventas),
            Some(json!({
                "tipo": "particular",
                "nombre": "Eva",
                "apellidos": "Prueba Reposición",
                "documento_fiscal": "87654321X",
                "email": e.externo("cliente"),
                "telefono": "600 000 301",
                "direccion": direccion("cliente"),
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let cliente = id(&r.cuerpo);
    let (direccion_cliente,): (u64,) =
        sqlx::query_as("SELECT direccion_id FROM terceros_cliente_direccion WHERE cliente_id = ?")
            .bind(cliente.parse::<u64>().expect("número"))
            .fetch_one(&e.pool)
            .await
            .expect("dirección");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/pedidos/pedidos",
            Some(&ventas),
            Some(json!({
                "cliente_id": cliente,
                "canal": "telefono",
                "direccion_entrega_id": direccion_cliente.to_string(),
                "lineas": [
                    { "articulo_id": taza, "cantidad": 5 },
                    { "articulo_id": jarra, "cantidad": 2 },
                    { "articulo_id": de_vendedor, "cantidad": 1 },
                ],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let venta = id(&r.cuerpo);

    // --- «Revisar ahora»: solo con `compras.pedidos_crear`.
    let reposicion = "/api/v1/compras/reposicion";
    let r = e.pedir(Method::POST, reposicion, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(Method::POST, reposicion, Some(&compras), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["almacen_destino_id"], almacen.as_str());
    let creados: Vec<Value> = r.cuerpo["creados"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c["pedido_venta_id"] == venta.as_str())
        .collect();
    assert_eq!(creados.len(), 1, "{}", r.cuerpo);
    assert_eq!(creados[0]["proveedor_id"], proveedor.as_str());
    assert_eq!(creados[0]["lineas"], 1);
    assert!(
        r.cuerpo["sin_proveedor"]
            .as_array()
            .is_some_and(|s| s.iter().any(|a| a == jarra.as_str())),
        "{}",
        r.cuerpo
    );
    // El borrador pide lo que falta (5 − 2 en el almacén); el artículo del vendedor no se compra
    // (PI-120).
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/compras/pedidos/{}", id(&creados[0])),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "borrador", "{}", r.cuerpo);
    assert_eq!(r.cuerpo["pedido_venta_id"], venta.as_str());
    assert_eq!(r.cuerpo["almacen_destino_id"], almacen.as_str());
    assert_eq!(r.cuerpo["lineas"].as_array().map(Vec::len), Some(1));
    assert_eq!(r.cuerpo["lineas"][0]["articulo_id"], taza.as_str());
    assert_eq!(r.cuerpo["lineas"][0]["cantidad"], 3);
    assert_eq!(r.cuerpo["lineas"][0]["precio_unitario"]["centimos"], 499);

    // --- Revisar otra vez no duplica ni vuelve a avisar de la jarra.
    let r = e
        .pedir(Method::POST, reposicion, Some(&compras), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        !r.cuerpo["creados"]
            .as_array()
            .is_some_and(|c| c.iter().any(|x| x["pedido_venta_id"] == venta.as_str())),
        "{}",
        r.cuerpo
    );
    let (compras_de_la_venta,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM compras_pedido WHERE pedido_venta_id = ?")
            .bind(venta.parse::<u64>().expect("número"))
            .fetch_one(&e.pool)
            .await
            .expect("cuenta");
    assert_eq!(compras_de_la_venta, 1);
    let (avisos_jarra,): (i64,) = sqlx::query_as(
        "SELECT COUNT(DISTINCT n.usuario_id) - COUNT(*) FROM notif_notificacion n \
         WHERE n.evento = 'compras.sin_proveedor' AND n.entidad = 'catalogo_articulo' \
         AND n.entidad_id = ?",
    )
    .bind(jarra.parse::<u64>().expect("número"))
    .fetch_one(&e.pool)
    .await
    .expect("avisos");
    assert_eq!(avisos_jarra, 0, "cada usuario recibe el aviso una sola vez");
    // Compras recibe el aviso del borrador.
    let r = e
        .pedir(Method::GET, "/api/v1/notif/avisos", Some(&compras), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo.to_string().contains("compras.borrador_automatico"),
        "{}",
        r.cuerpo
    );

    // --- La auditoría distingue el borrador automático.
    let (automaticos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'compras' \
         AND entidad = 'compras_pedido' AND accion = 'alta' AND entidad_id = ? \
         AND JSON_VALUE(valores_despues, '$.origen') = 'automatico'",
    )
    .bind(
        creados[0]["id"]
            .as_str()
            .expect("id")
            .parse::<u64>()
            .expect("número"),
    )
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert_eq!(automaticos, 1);

    // --- Margen venta − compra (PI-99): pide ver pedidos de compra y facturas.
    let r = e
        .pedir(Method::GET, "/api/v1/compras/margen", Some(&ventas), None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/compras/margen?desde=2026-12-31&hasta=2026-01-01",
            Some(&raiz),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(Method::GET, "/api/v1/compras/margen", Some(&raiz), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let fila = r.cuerpo["pedidos"]
        .as_array()
        .and_then(|p| {
            p.iter()
                .find(|x| x["pedido_venta_id"] == venta.as_str())
                .cloned()
        })
        .unwrap_or_default();
    assert_eq!(fila["compras"], 1, "{}", r.cuerpo);
    assert_eq!(fila["compra"]["centimos"], 3 * 499, "{}", r.cuerpo);
    let venta_base = fila["venta"]["centimos"].as_i64().unwrap_or(0);
    assert!(venta_base > 0, "{}", r.cuerpo);
    assert_eq!(fila["margen"]["centimos"], venta_base - 3 * 499);

    limpiar(&e).await;
}
