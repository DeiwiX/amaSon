//! Rutas de `catalogo` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, los
//! proveedores, los artículos y los tipos de impuesto de prueba se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API catálogo";
const IMPUESTO: &str = "PRUEBACAT";

async fn limpiar(e: &Entorno) {
    let nombre = format!("{NOMBRE}%");
    let externo = format!("{}%@externo.example", e.prefijo);
    for (sql, patron) in [
        (
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            nombre.as_str(),
        ),
        (
            "DELETE FROM catalogo_tipo_impuesto WHERE codigo LIKE ?",
            "PRUEBACAT%",
        ),
        (
            "DELETE FROM terceros_proveedor WHERE email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE d FROM terceros_direccion d LEFT JOIN terceros_proveedor p \
             ON p.direccion_id = d.id WHERE p.id IS NULL AND d.linea1 LIKE ?",
            "Polígono de la Prueba Catálogo%",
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

fn articulo(nombre: &str, extra: Value) -> Value {
    let mut cuerpo = json!({
        "nombre": format!("{NOMBRE} {nombre}"),
        "precio_venta": { "centimos": 1250, "moneda": "EUR" },
        "impuesto": "IVA21",
        "peso_g": 350,
    });
    if let (Some(c), Some(x)) = (cuerpo.as_object_mut(), extra.as_object()) {
        for (k, v) in x {
            c.insert(k.clone(), v.clone());
        }
    }
    cuerpo
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn articulos_proveedores_e_impuestos_por_http() {
    let Some(e) = preparar("catalogo").await else {
        return;
    };
    limpiar(&e).await;
    let articulos = "/api/v1/catalogo/articulos";
    let impuestos = "/api/v1/catalogo/impuestos";

    // --- Sin sesión, 401 con formato de problema.
    let r = e.pedir(Method::GET, articulos, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.tipo(), "application/problem+json");

    // --- Compras, ventas y contabilidad.
    let raiz = e.raiz().await;
    for (nombre, rol, departamento) in [
        ("compras", "COMPRAS", "COMP"),
        ("ventas", "VENTAS", "VENT"),
        ("contabilidad", "CONTABILIDAD", "CONT"),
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
    let ventas = e.entrar(&e.interno("ventas")).await;
    let contabilidad = e.entrar(&e.interno("contabilidad")).await;

    // --- Un proveedor de terceros para vincularlo.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/proveedores",
            Some(&compras),
            Some(json!({
                "razon_social": "Cerámicas de Prueba, S. L.",
                "documento_fiscal": "A58818501",
                "email": e.externo("ceramicas"),
                "telefono": "910 000 101",
                "direccion": {
                    "linea1": "Polígono de la Prueba Catálogo, nave 3",
                    "codigo_postal": "45001",
                    "localidad": "Toledo",
                    "provincia": "Toledo",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let proveedor = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/proveedores",
            Some(&compras),
            Some(json!({
                "razon_social": "Loza Ficticia, S. A.",
                "documento_fiscal": "B00000000",
                "email": e.externo("loza"),
                "telefono": "910 000 102",
                "direccion": {
                    "linea1": "Polígono de la Prueba Catálogo, nave 4",
                    "codigo_postal": "45001",
                    "localidad": "Toledo",
                    "provincia": "Toledo",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let otro_proveedor = r.cuerpo["id"].as_str().expect("id").to_string();

    // --- Alta: código del sistema o SKU propio; ventas no puede; datos no válidos, 422.
    let r = e
        .pedir(
            Method::POST,
            articulos,
            Some(&compras),
            Some(articulo(
                "taza",
                json!({ "ean": "4006381333931", "fabricante": "Cerámicas de Prueba" }),
            )),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let taza = r.cuerpo["id"].as_str().expect("id").to_string();
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .is_some_and(|c| c.starts_with("ART-"))
    );
    let r = e
        .pedir(
            Method::POST,
            articulos,
            Some(&compras),
            Some(articulo(
                "plato",
                json!({ "codigo": "prueba-cat-plato", "impuesto": "IVA10",
                        "precio_venta": { "centimos": 800, "moneda": "eur" } }),
            )),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["codigo"], "PRUEBA-CAT-PLATO");
    let plato = r.cuerpo["id"].as_str().expect("id").to_string();
    for (extra, status, campo) in [
        (
            json!({ "codigo": "PRUEBA-CAT-PLATO" }),
            StatusCode::CONFLICT,
            None,
        ),
        (
            json!({ "ean": "4006381333931" }),
            StatusCode::CONFLICT,
            None,
        ),
        (
            json!({ "codigo": "ART-000001" }),
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("codigo"),
        ),
        (
            json!({ "ean": "4006381333932" }),
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("ean"),
        ),
        (
            json!({ "impuesto": "NOEXISTE" }),
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("impuesto"),
        ),
        (
            json!({ "precio_venta": { "centimos": -1, "moneda": "EUR" } }),
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("precio_venta"),
        ),
        (
            json!({ "precio_venta": { "centimos": 100, "moneda": "EURO" } }),
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("moneda"),
        ),
        (
            json!({ "peso_g": 0 }),
            StatusCode::UNPROCESSABLE_ENTITY,
            Some("peso_g"),
        ),
    ] {
        let r = e
            .pedir(
                Method::POST,
                articulos,
                Some(&compras),
                Some(articulo("mala", extra.clone())),
            )
            .await;
        assert_eq!(r.status, status, "{extra}: {}", r.cuerpo);
        if let Some(campo) = campo {
            assert_eq!(r.cuerpo["campo"], campo, "{extra}");
        }
    }
    let r = e
        .pedir(
            Method::POST,
            articulos,
            Some(&ventas),
            Some(articulo("de ventas", json!({}))),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // --- Ficha y listado con filtros combinables (RF-114). Ventas consulta todos.
    let ficha_taza = format!("{articulos}/{taza}");
    let r = e.pedir(Method::GET, &ficha_taza, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["precio_venta"]["centimos"], 1250);
    assert_eq!(r.cuerpo["precio_venta"]["moneda"], "EUR");
    assert_eq!(r.cuerpo["impuesto"], "IVA21");
    assert_eq!(r.cuerpo["porcentaje_impuesto"], 21.0);
    assert_eq!(r.cuerpo["gestiona_stock"], true);
    assert_eq!(r.cuerpo["estado"], "alta");
    assert_eq!(r.cuerpo["proveedores"], json!([]));
    for ruta in [format!("{articulos}/abc"), format!("{articulos}/999999999")] {
        let r = e.pedir(Method::GET, &ruta, Some(&ventas), None).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{ruta}");
    }
    let buscar = format!("{articulos}?buscar={}", "Prueba%20API%20cat");
    let r = e.pedir(Method::GET, &buscar, Some(&compras), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 2);
    let r = e
        .pedir(
            Method::GET,
            &format!("{buscar}&impuesto=iva10&precio_desde=500&precio_hasta=900&estado=alta"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["id"], plato);
    let r = e
        .pedir(
            Method::GET,
            &format!("{buscar}&precio_desde=900&precio_hasta=500"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = e
        .pedir(
            Method::GET,
            &format!("{articulos}?proveedor_id=x"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/catalogo/articulos?tam=0",
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);

    // --- Modificar: el precio cambia y la auditoría guarda el anterior (RF-05); `null` borra.
    let r = e
        .pedir(
            Method::PATCH,
            &ficha_taza,
            Some(&compras),
            Some(json!({ "precio_venta": { "centimos": 1399, "moneda": "EUR" }, "fabricante": null })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(Method::GET, &ficha_taza, Some(&compras), None)
        .await;
    assert_eq!(r.cuerpo["precio_venta"]["centimos"], 1399);
    assert!(r.cuerpo.get("fabricante").is_none());
    assert_eq!(r.cuerpo["ean"], "4006381333931");
    let (antes, despues): (String, String) = sqlx::query_as(
        "SELECT valores_antes, valores_despues FROM nucleo_auditoria \
         WHERE modulo = 'catalogo' AND entidad = 'catalogo_articulo' AND entidad_id = ? \
           AND accion = 'modificacion' AND resultado = 'ok' ORDER BY id DESC LIMIT 1",
    )
    .bind(&taza)
    .fetch_one(&e.pool)
    .await
    .expect("apunte");
    let antes: Value = serde_json::from_str(&antes).expect("JSON");
    let despues: Value = serde_json::from_str(&despues).expect("JSON");
    assert_eq!(antes["precio_venta_cent"], 1250);
    assert_eq!(despues["precio_venta_cent"], 1399);
    for (cuerpo, status) in [
        (json!({}), StatusCode::UNPROCESSABLE_ENTITY),
        (json!({ "nombre": "" }), StatusCode::UNPROCESSABLE_ENTITY),
        (json!({ "ean": "4006381333931" }), StatusCode::NO_CONTENT),
    ] {
        let r = e
            .pedir(
                Method::PATCH,
                &ficha_taza,
                Some(&compras),
                Some(cuerpo.clone()),
            )
            .await;
        assert_eq!(r.status, status, "{cuerpo}: {}", r.cuerpo);
    }
    let r = e
        .pedir(
            Method::PATCH,
            &format!("{articulos}/{plato}"),
            Some(&compras),
            Some(json!({ "ean": "4006381333931" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(
            Method::PATCH,
            &ficha_taza,
            Some(&ventas),
            Some(json!({ "nombre": "Cambiado por ventas" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // --- Proveedores del artículo: el primero es el preferente; marcar otro se lo quita.
    let proveedores_taza = format!("{ficha_taza}/proveedores");
    let vincular = |id: &str, preferente: Option<bool>| {
        json!({
            "proveedor_id": id,
            "referencia_proveedor": "REF-PRUEBA",
            "precio_compra": { "centimos": 700, "moneda": "EUR" },
            "plazo_entrega_dias": 5,
            "preferente": preferente,
        })
    };
    let r = e
        .pedir(
            Method::POST,
            &proveedores_taza,
            Some(&compras),
            Some(vincular(&proveedor, None)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &proveedores_taza,
            Some(&compras),
            Some(vincular(&proveedor, None)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    for id in ["999999999", "abc"] {
        let r = e
            .pedir(
                Method::POST,
                &proveedores_taza,
                Some(&compras),
                Some(vincular(id, None)),
            )
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{id}");
        assert_eq!(r.cuerpo["campo"], "proveedor_id");
    }
    let r = e
        .pedir(
            Method::POST,
            &proveedores_taza,
            Some(&compras),
            Some(vincular(&otro_proveedor, Some(true))),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let r = e
        .pedir(Method::GET, &ficha_taza, Some(&compras), None)
        .await;
    let lista = r.cuerpo["proveedores"].as_array().expect("proveedores");
    assert_eq!(lista.len(), 2);
    assert_eq!(lista[0]["proveedor_id"], otro_proveedor);
    assert_eq!(lista[0]["preferente"], true);
    assert_eq!(
        lista[0]["codigo"].as_str().map(|c| c.starts_with("PRV-")),
        Some(true)
    );
    assert_eq!(lista[1]["preferente"], false);
    let r = e
        .pedir(
            Method::PATCH,
            &format!("{proveedores_taza}/{proveedor}"),
            Some(&compras),
            Some(
                json!({ "preferente": true, "precio_compra": { "centimos": 650, "moneda": "EUR" },
                         "referencia_proveedor": null }),
            ),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(Method::GET, &ficha_taza, Some(&compras), None)
        .await;
    let lista = r.cuerpo["proveedores"].as_array().expect("proveedores");
    assert_eq!(lista[0]["proveedor_id"], proveedor);
    assert_eq!(lista[0]["precio_compra"]["centimos"], 650);
    assert!(lista[0].get("referencia_proveedor").is_none());
    assert_eq!(lista[1]["preferente"], false);
    let r = e
        .pedir(
            Method::GET,
            &format!("{articulos}?proveedor_id={otro_proveedor}"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["id"], taza);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{proveedores_taza}/{otro_proveedor}"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{proveedores_taza}/{otro_proveedor}"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e
        .pedir(
            Method::POST,
            &proveedores_taza,
            Some(&ventas),
            Some(vincular(&otro_proveedor, None)),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // --- Tipos de impuesto: los ve quien ve artículos; los gestiona contabilidad.
    let r = e
        .pedir(
            Method::GET,
            &format!("{impuestos}?vigentes=true"),
            Some(&ventas),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let codigos: Vec<&str> = r
        .cuerpo
        .as_array()
        .expect("lista")
        .iter()
        .filter_map(|t| t["codigo"].as_str())
        .collect();
    for c in ["IVA21", "IVA10", "IVA4", "EXENTO"] {
        assert!(codigos.contains(&c), "{c}");
    }
    let nuevo = json!({
        "codigo": IMPUESTO,
        "nombre": "IVA de prueba",
        "porcentaje": 7.5,
        "vigente_desde": "2026-01-01",
    });
    let r = e
        .pedir(Method::POST, impuestos, Some(&compras), Some(nuevo.clone()))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(
            Method::POST,
            impuestos,
            Some(&contabilidad),
            Some(nuevo.clone()),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let impuesto = format!("{impuestos}/{}", r.cuerpo["id"].as_str().expect("id"));
    let r = e
        .pedir(Method::POST, impuestos, Some(&contabilidad), Some(nuevo))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(
            Method::POST,
            impuestos,
            Some(&contabilidad),
            Some(
                json!({ "codigo": "PRUEBACAT2", "nombre": "Malo", "porcentaje": 7.555,
                         "vigente_desde": "2026-01-01" }),
            ),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "porcentaje");
    let r = e
        .pedir(
            Method::PATCH,
            &impuesto,
            Some(&contabilidad),
            Some(json!({ "vigente_hasta": "2025-12-31" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = e
        .pedir(
            Method::PATCH,
            &impuesto,
            Some(&contabilidad),
            Some(json!({ "vigente_hasta": "2026-01-02", "nombre": "IVA de prueba cerrado" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    // Un tipo que ya no está vigente no se pone en artículos.
    let r = e
        .pedir(
            Method::PATCH,
            &ficha_taza,
            Some(&compras),
            Some(json!({ "impuesto": IMPUESTO })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "impuesto");

    // --- Baja, reactivación y eliminación definitiva (PI-98, P-08).
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{ficha_taza}?motivo=Descatalogado"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(Method::DELETE, &ficha_taza, Some(&compras), None)
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(Method::GET, &ficha_taza, Some(&compras), None)
        .await;
    assert_eq!(r.cuerpo["estado"], "baja");
    assert_eq!(r.cuerpo["motivo_baja"], "Descatalogado");
    let eliminar = format!("{ficha_taza}/eliminar");
    let r = e.pedir(Method::POST, &eliminar, Some(&compras), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "compras no elimina");
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha_taza}/reactivar"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = e.pedir(Method::POST, &eliminar, Some(&raiz), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "solo de baja");
    let r = e
        .pedir(Method::DELETE, &ficha_taza, Some(&compras), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = e.pedir(Method::POST, &eliminar, Some(&raiz), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(Method::GET, &ficha_taza, Some(&compras), None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let (relaciones,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM catalogo_articulo_proveedor WHERE articulo_id = ?")
            .bind(&taza)
            .fetch_one(&e.pool)
            .await
            .expect("relaciones");
    assert_eq!(relaciones, 0);

    // --- Los intentos denegados que modifican quedan en la auditoría (RF-106).
    let (denegados,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'catalogo' AND resultado = 'denegado' \
         AND usuario_id = (SELECT id FROM ident_usuario WHERE login = ?)",
    )
    .bind(e.interno("ventas"))
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert!(denegados >= 3, "denegados de ventas: {denegados}");

    limpiar(&e).await;
}
