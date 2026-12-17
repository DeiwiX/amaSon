//! Rutas de `compras` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, los
//! proveedores, los artículos, el almacén y los pedidos de compra de prueba se borran al empezar y
//! al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API compras";
const CALLE: &str = "Polígono de la Prueba Compras";
const ALMACEN: &str = "PRUEBA-COM";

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
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            nombre.as_str(),
        ),
        (
            "DELETE FROM terceros_proveedor WHERE email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE FROM almacen_almacen WHERE codigo LIKE ?",
            almacen.as_str(),
        ),
        (
            "DELETE d FROM terceros_direccion d LEFT JOIN terceros_proveedor p \
             ON p.direccion_id = d.id WHERE p.id IS NULL AND d.linea1 LIKE ?",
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

fn id(r: &Value) -> String {
    r["id"].as_str().expect("id").to_string()
}

fn direccion(n: u32) -> Value {
    json!({
        "linea1": format!("{CALLE}, nave {n}"),
        "codigo_postal": "29001",
        "localidad": "Málaga",
        "provincia": "Málaga",
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pedidos_de_compra_a_mano_por_http() {
    let Some(e) = preparar("compras").await else {
        return;
    };
    limpiar(&e).await;
    let pedidos = "/api/v1/compras/pedidos";

    // --- Sin sesión, 401.
    let r = e.pedir(Method::GET, pedidos, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // --- Compras, su jefe, almacén, contabilidad y ventas.
    let raiz = e.raiz().await;
    for (nombre, rol, departamento) in [
        ("compras", "COMPRAS", "COMP"),
        ("jefe", "JEFE_DEPTO", "COMP"),
        ("mozo", "ALMACEN", "ALM"),
        ("contable", "CONTABILIDAD", "CONT"),
        ("ventas", "VENTAS", "VENT"),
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
    let compras = e.entrar(&e.interno("compras")).await;
    let jefe = e.entrar(&e.interno("jefe")).await;
    let mozo = e.entrar(&e.interno("mozo")).await;
    let contable = e.entrar(&e.interno("contable")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;

    // --- Dos proveedores, un almacén y cuatro artículos (datos ficticios).
    let mut proveedores = Vec::new();
    for (n, (razon, cif)) in [
        ("Suministros de Prueba, S. L.", "B12345674"),
        ("Mayorista Ficticio, S. L.", "B76543214"),
    ]
    .into_iter()
    .enumerate()
    {
        let r = e
            .pedir(
                Method::POST,
                "/api/v1/terceros/proveedores",
                Some(&compras),
                Some(json!({
                    "razon_social": razon,
                    "documento_fiscal": cif,
                    "email": e.externo(&format!("proveedor{n}")),
                    "telefono": "952 000 100",
                    "direccion": direccion(u32::try_from(n).unwrap_or(0) + 1),
                })),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        proveedores.push(id(&r.cuerpo));
    }
    let (suministros, mayorista) = (proveedores[0].clone(), proveedores[1].clone());

    let r = e
        .pedir(
            Method::POST,
            "/api/v1/almacen/almacenes",
            Some(&raiz),
            Some(json!({
                "codigo": format!("{ALMACEN}-01"),
                "nombre": "Centro logístico de prueba",
                "direccion": direccion(9),
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let almacen = id(&r.cuerpo);

    let mut articulos = Vec::new();
    for (nombre, impuesto, extra) in [
        ("taza", "IVA21", json!({})),
        ("plato", "IVA10", json!({})),
        ("vendedor", "IVA21", json!({ "origen_stock": "vendedor" })),
        ("dropshipping", "IVA21", json!({ "gestiona_stock": false })),
    ] {
        let mut cuerpo = json!({
            "nombre": format!("{NOMBRE} {nombre}"),
            "precio_venta": { "centimos": 1250, "moneda": "EUR" },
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
    let (taza, plato, de_vendedor, dropshipping) = (
        articulos[0].clone(),
        articulos[1].clone(),
        articulos[2].clone(),
        articulos[3].clone(),
    );
    // Qué proveedor sirve cada artículo y a qué precio (PI-99). El mayorista solo sirve tazas.
    for (articulo, proveedor, centimos) in [
        (&taza, &suministros, 499),
        (&plato, &suministros, 1000),
        (&de_vendedor, &suministros, 300),
        (&dropshipping, &suministros, 300),
        (&taza, &mayorista, 450),
    ] {
        let r = e
            .pedir(
                Method::POST,
                &format!("/api/v1/catalogo/articulos/{articulo}/proveedores"),
                Some(&compras),
                Some(json!({
                    "proveedor_id": proveedor,
                    "precio_compra": { "centimos": centimos, "moneda": "EUR" },
                })),
            )
            .await;
        assert!(r.status.is_success(), "{}", r.cuerpo);
    }

    // --- Alta: solo quien tiene `compras.pedidos_crear` (Compras, su jefe).
    let pedido = |proveedor: &str, lineas: Value| {
        json!({
            "proveedor_id": proveedor,
            "almacen_destino_id": almacen,
            "lineas": lineas,
        })
    };
    let lineas = json!([
        { "articulo_id": taza, "cantidad": 3 },
        { "articulo_id": plato, "cantidad": 2,
          "precio_unitario": { "centimos": 900, "moneda": "EUR" } },
    ]);
    for token in [&ventas, &mozo, &contable] {
        let r = e
            .pedir(
                Method::POST,
                pedidos,
                Some(token),
                Some(pedido(&suministros, lineas.clone())),
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    }
    let r = e
        .pedir(
            Method::POST,
            pedidos,
            Some(&compras),
            Some(pedido(&suministros, lineas.clone())),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let compra = id(&r.cuerpo);
    let codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();
    assert!(codigo.starts_with("COM-20"), "{codigo}");
    let ficha = format!("{pedidos}/{compra}");

    // --- Datos no válidos: 422 con el campo.
    for (cuerpo, campo) in [
        (pedido("abc", lineas.clone()), "proveedor_id"),
        (pedido("999999999", lineas.clone()), "proveedor_id"),
        (
            json!({ "proveedor_id": suministros, "almacen_destino_id": "999999999",
                    "lineas": lineas }),
            "almacen_destino_id",
        ),
        (
            json!({ "proveedor_id": suministros, "almacen_destino_id": almacen,
                    "pedido_venta_id": "999999999", "lineas": lineas }),
            "pedido_venta_id",
        ),
        (pedido(&suministros, json!([])), "lineas"),
        // El mayorista no sirve platos.
        (
            pedido(&mayorista, json!([{ "articulo_id": plato, "cantidad": 1 }])),
            "lineas",
        ),
        // [PROVISIONAL · PI-120] La mercancía del vendedor no se compra.
        (
            pedido(
                &suministros,
                json!([{ "articulo_id": de_vendedor, "cantidad": 1 }]),
            ),
            "lineas",
        ),
        // Sin existencias propias no se compra (PI-16).
        (
            pedido(
                &suministros,
                json!([{ "articulo_id": dropshipping, "cantidad": 1 }]),
            ),
            "lineas",
        ),
        // [PROVISIONAL · PI-113] Solo euros.
        (
            pedido(
                &suministros,
                json!([{ "articulo_id": taza, "cantidad": 1,
                         "precio_unitario": { "centimos": 500, "moneda": "USD" } }]),
            ),
            "lineas",
        ),
        (
            pedido(
                &suministros,
                json!([{ "articulo_id": taza, "cantidad": 0 }]),
            ),
            "lineas",
        ),
        (
            pedido(
                &suministros,
                json!([{ "articulo_id": taza, "cantidad": 1 },
                       { "articulo_id": taza, "cantidad": 2 }]),
            ),
            "lineas",
        ),
    ] {
        let r = e
            .pedir(Method::POST, pedidos, Some(&compras), Some(cuerpo))
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["campo"], campo, "{}", r.cuerpo);
    }

    // --- Ficha: la ven Compras, Almacén y Contabilidad; Ventas no.
    for token in [&compras, &mozo, &contable] {
        let r = e.pedir(Method::GET, &ficha, Some(token), None).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    }
    let r = e.pedir(Method::GET, &ficha, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &ficha, Some(&compras), None).await;
    let f = &r.cuerpo;
    assert_eq!(f["codigo"], codigo.as_str());
    assert_eq!(f["estado"], "borrador");
    assert_eq!(f["proveedor_id"], suministros.as_str());
    assert_eq!(f["proveedor_nombre"], "Suministros de Prueba, S. L.");
    assert_eq!(f["almacen_codigo"], format!("{ALMACEN}-01"));
    assert!(f.get("pedido_venta_id").is_none());
    assert_eq!(f["numero_lineas"], 2);
    assert_eq!(f["unidades"], 5);
    assert_eq!(f["unidades_recibidas"], 0);
    // Taza: 3 × 4,99 € = 14,97 € + 21 % (3,14 €). Plato a precio acordado: 2 × 9 € = 18 € + 10 %.
    let l = &f["lineas"];
    assert_eq!(l[0]["articulo_id"], taza.as_str());
    assert_eq!(l[0]["precio_unitario"]["centimos"], 499);
    assert_eq!(l[0]["porcentaje_impuesto"], 21.0);
    assert_eq!(l[0]["importes"]["impuesto"]["centimos"], 314);
    assert_eq!(l[1]["precio_unitario"]["centimos"], 900);
    assert_eq!(l[1]["importes"]["total"]["centimos"], 1980);
    assert_eq!(f["importes"]["base"]["centimos"], 1497 + 1800);
    assert_eq!(f["importes"]["impuesto"]["centimos"], 314 + 180);
    assert_eq!(f["importes"]["total"]["moneda"], "EUR");
    for ruta in [format!("{pedidos}/abc"), format!("{pedidos}/999999999")] {
        let r = e.pedir(Method::GET, &ruta, Some(&compras), None).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{ruta}: {}", r.cuerpo);
    }

    // --- Listado con filtros combinables (RF-114).
    let r = e.pedir(Method::GET, pedidos, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    for (filtro, total) in [
        (format!("proveedor_id={suministros}&estado=borrador"), 1),
        (format!("almacen_id={almacen}&articulo=taza"), 1),
        (format!("buscar={codigo}"), 1),
        (format!("proveedor_id={mayorista}"), 0),
        (format!("proveedor_id={suministros}&estado=enviado"), 0),
        (
            format!("almacen_id={almacen}&articulo=no-existe-ese-articulo"),
            0,
        ),
    ] {
        let r = e
            .pedir(
                Method::GET,
                &format!("{pedidos}?{filtro}"),
                Some(&mozo),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{filtro}: {}", r.cuerpo);
        assert_eq!(r.cuerpo["total"], total, "{filtro}: {}", r.cuerpo);
    }
    let r = e
        .pedir(
            Method::GET,
            &format!("{pedidos}?desde=2026-12-31&hasta=2026-01-01"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);

    // --- Modificar un borrador: otro proveedor que no sirve el plato, 422; con líneas, vale.
    let r = e
        .pedir(
            Method::PATCH,
            &ficha,
            Some(&mozo),
            Some(json!({ "proveedor_id": mayorista })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &ficha,
            Some(&compras),
            Some(json!({ "proveedor_id": mayorista })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(Method::PATCH, &ficha, Some(&compras), Some(json!({})))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &ficha,
            Some(&compras),
            Some(json!({
                "proveedor_id": mayorista,
                "lineas": [{ "articulo_id": taza, "cantidad": 10 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &ficha, Some(&compras), None).await;
    assert_eq!(r.cuerpo["proveedor_id"], mayorista.as_str());
    assert_eq!(r.cuerpo["numero_lineas"], 1);
    assert_eq!(r.cuerpo["lineas"][0]["precio_unitario"]["centimos"], 450);
    assert_eq!(r.cuerpo["importes"]["base"]["centimos"], 4500);

    // --- Enviar y confirmar a mano; ya no se modifica.
    let r = e
        .pedir(Method::POST, &format!("{ficha}/enviar"), Some(&mozo), None)
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/confirmar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/enviar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/enviar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &ficha,
            Some(&compras),
            Some(json!({ "lineas": [{ "articulo_id": taza, "cantidad": 1 }] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/confirmar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);

    // --- Cancelar (baja, PI-98) y reactivar.
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/cancelar"),
            Some(&mozo),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/cancelar?motivo=El%20proveedor%20no%20tiene%20existencias"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/cancelar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/reactivar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/reactivar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &ficha, Some(&compras), None).await;
    assert_eq!(r.cuerpo["estado"], "borrador");

    // --- Con mercancía recibida no se cancela ni se elimina (RNF-08). La recepción llega en la
    // siguiente entrega: aquí se simula en la BD.
    let r = e
        .pedir(
            Method::POST,
            pedidos,
            Some(&compras),
            Some(pedido(
                &suministros,
                json!([{ "articulo_id": taza, "cantidad": 4 }]),
            )),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let recibida = id(&r.cuerpo);
    let recibida_id: u64 = recibida.parse().expect("número");
    sqlx::query("UPDATE compras_linea SET cantidad_recibida = 1 WHERE pedido_id = ?")
        .bind(recibida_id)
        .execute(&e.pool)
        .await
        .expect("simula una recepción");
    sqlx::query("UPDATE compras_pedido SET estado = 'recibido_parcial' WHERE id = ?")
        .bind(recibida_id)
        .execute(&e.pool)
        .await
        .expect("simula una recepción");
    let r = e
        .pedir(
            Method::POST,
            &format!("{pedidos}/{recibida}/cancelar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{pedidos}/{recibida}/eliminar"),
            Some(&jefe),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Eliminar definitivamente: solo el jefe (P-08).
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/eliminar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/eliminar"),
            Some(&jefe),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &ficha, Some(&compras), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);

    // --- Auditoría: altas, cambios, bajas, eliminación y los intentos denegados (RF-106).
    let apuntes: Vec<(String, String)> = sqlx::query_as(
        "SELECT CAST(accion AS CHAR), CAST(resultado AS CHAR) FROM nucleo_auditoria \
         WHERE modulo = 'compras' AND entidad = 'compras_pedido' AND entidad_id = ?",
    )
    .bind(compra.parse::<u64>().expect("número"))
    .fetch_all(&e.pool)
    .await
    .expect("auditoría");
    for esperado in [
        ("alta", "ok"),
        ("modificacion", "ok"),
        ("modificacion", "denegado"),
        ("baja", "ok"),
        ("baja", "denegado"),
        ("eliminacion", "ok"),
        ("eliminacion", "denegado"),
    ] {
        assert!(
            apuntes
                .iter()
                .any(|(a, r)| a == esperado.0 && r == esperado.1),
            "falta {esperado:?} en {apuntes:?}"
        );
    }

    limpiar(&e).await;
}
