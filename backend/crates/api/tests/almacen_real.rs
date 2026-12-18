//! Rutas de `almacen` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, los
//! artículos, los almacenes y sus movimientos de prueba se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba API almacén";
const CALLE: &str = "Calle de la Prueba Almacén";
const CODIGO: &str = "PRUEBA-ALM";

async fn limpiar(e: &Entorno) {
    let codigo = format!("{CODIGO}%");
    let calle = format!("{CALLE}%");
    let nombre = format!("{NOMBRE}%");
    for (sql, patron) in [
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
async fn almacenes_existencias_movimientos_y_alertas_por_http() {
    let Some(e) = preparar("almacen").await else {
        return;
    };
    limpiar(&e).await;
    let almacenes = "/api/v1/almacen/almacenes";
    let movimientos = "/api/v1/almacen/movimientos";
    let existencias = "/api/v1/almacen/existencias";
    let alertas = "/api/v1/almacen/alertas";

    // --- Sin sesión, 401.
    let r = e.pedir(Method::GET, existencias, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // --- Almacén, jefe de almacén, compras y ventas.
    let raiz = e.raiz().await;
    for (nombre, rol, departamento) in [
        ("mozo", "ALMACEN", "ALM"),
        ("jefe", "JEFE_DEPTO", "ALM"),
        ("compras", "COMPRAS", "COMP"),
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
    let mozo = e.entrar(&e.interno("mozo")).await;
    let jefe = e.entrar(&e.interno("jefe")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;

    // --- Dos artículos: uno que se guarda (umbral 10) y otro que sirve el proveedor (PI-16).
    let mut articulos = Vec::new();
    for (nombre, extra) in [
        ("tornillo", json!({ "stock_minimo": 10 })),
        ("dropshipping", json!({ "gestiona_stock": false })),
    ] {
        let mut cuerpo = json!({
            "nombre": format!("{NOMBRE} {nombre}"),
            "precio_venta": { "centimos": 25, "moneda": "EUR" },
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
    let (tornillo, dropshipping) = (articulos[0].clone(), articulos[1].clone());

    // --- Almacenes: el mozo no los crea; el jefe sí; código repetido o no válido.
    let almacen = |codigo: &str| {
        json!({
            "codigo": codigo,
            "nombre": "Centro logístico de prueba",
            "direccion": {
                "linea1": format!("{CALLE} 1"),
                "codigo_postal": "28001",
                "localidad": "Madrid",
                "provincia": "Madrid",
            },
        })
    };
    let r = e
        .pedir(
            Method::POST,
            almacenes,
            Some(&mozo),
            Some(almacen("prueba-alm-1")),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            almacenes,
            Some(&jefe),
            Some(almacen("prueba-alm-1")),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let alm = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            almacenes,
            Some(&jefe),
            Some(almacen("PRUEBA-ALM-1")),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(
            Method::POST,
            almacenes,
            Some(&jefe),
            Some(almacen("prueba alm")),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "codigo");

    // --- Ubicaciones.
    let ubicaciones = format!("{almacenes}/{alm}/ubicaciones");
    let r = e
        .pedir(
            Method::POST,
            &ubicaciones,
            Some(&jefe),
            Some(json!({ "codigo": "a-01-01", "tipo": "articulos", "capacidad": 500 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let hueco = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &ubicaciones,
            Some(&jefe),
            Some(json!({ "codigo": "A-01-01", "tipo": "muelle" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(
            Method::PATCH,
            &format!("{ubicaciones}/{hueco}"),
            Some(&jefe),
            Some(json!({ "capacidad": null })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);

    // --- Ficha: ventas también la ve (existencias_ver).
    let ficha = format!("{almacenes}/{alm}");
    let r = e.pedir(Method::GET, &ficha, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["codigo"], "PRUEBA-ALM-1");
    assert_eq!(r.cuerpo["unidades"], 0);
    assert_eq!(r.cuerpo["ubicaciones"][0]["codigo"], "A-01-01");
    assert!(r.cuerpo["ubicaciones"][0].get("capacidad").is_none());
    assert_eq!(r.cuerpo["direccion"]["localidad"], "Madrid");

    // --- Movimientos (PI-19): entrada, salida que salta la alerta, sin existencias negativas.
    let movimiento = |tipo: &str, cantidad: i64, articulo: &str| {
        json!({
            "articulo_id": articulo,
            "almacen_id": alm,
            "ubicacion_id": hueco,
            "tipo": tipo,
            "cantidad": cantidad,
            "observaciones": "Prueba",
        })
    };
    let r = e
        .pedir(
            Method::POST,
            movimientos,
            Some(&ventas),
            Some(movimiento("entrada", 30, &tornillo)),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(
            Method::POST,
            movimientos,
            Some(&mozo),
            Some(movimiento("entrada", 30, &tornillo)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["existencias"], 30);
    assert!(r.cuerpo.get("alerta_id").is_none());
    let r = e
        .pedir(
            Method::POST,
            movimientos,
            Some(&mozo),
            Some(movimiento("salida", 25, &tornillo)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["variacion"], -25);
    assert_eq!(r.cuerpo["existencias"], 5);
    let alerta = r.cuerpo["alerta_id"].as_str().expect("alerta").to_string();
    let r = e
        .pedir(
            Method::POST,
            movimientos,
            Some(&mozo),
            Some(movimiento("salida", 6, &tornillo)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    for (cuerpo, campo) in [
        (movimiento("entrada", 3, &dropshipping), "articulo_id"),
        (movimiento("ajuste", 0, &tornillo), "cantidad"),
        (movimiento("entrada", -3, &tornillo), "cantidad"),
        (movimiento("entrada", 3, "999999999"), "articulo_id"),
    ] {
        let r = e
            .pedir(Method::POST, movimientos, Some(&mozo), Some(cuerpo))
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["campo"], campo, "{}", r.cuerpo);
    }

    // --- Recuento (PI-22): si coincide no mueve nada; si no, ajusta la diferencia.
    let r = e
        .pedir(
            Method::POST,
            movimientos,
            Some(&mozo),
            Some(movimiento("inventario", 5, &tornillo)),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(r.cuerpo.get("id").is_none());
    let r = e
        .pedir(
            Method::POST,
            movimientos,
            Some(&mozo),
            Some(movimiento("inventario", 8, &tornillo)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["variacion"], 3);
    assert!(
        r.cuerpo.get("alerta_id").is_none(),
        "una sola alerta abierta"
    );

    // --- Existencias (RF-114, RF-117) y movimientos.
    let r = e
        .pedir(
            Method::GET,
            &format!("{existencias}?articulo_id={tornillo}"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let fila = &r.cuerpo["datos"][0];
    assert_eq!(fila["cantidad"], 8);
    assert_eq!(fila["disponible"], 8);
    assert_eq!(fila["umbral"], 10);
    assert_eq!(fila["bajo_minimo"], true);
    assert_eq!(fila["alerta_id"], alerta.as_str());
    assert_eq!(fila["almacen_codigo"], "PRUEBA-ALM-1");
    let r = e
        .pedir(
            Method::GET,
            &format!("{existencias}?con_alerta=true&buscar=Prueba%20API%20almac%C3%A9n"),
            Some(&mozo),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let r = e
        .pedir(
            Method::GET,
            &format!("{movimientos}?articulo_id={tornillo}"),
            Some(&mozo),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 3);
    assert_eq!(r.cuerpo["datos"][0]["tipo"], "inventario");
    assert_eq!(r.cuerpo["datos"][0]["origen_tipo"], "inventario");
    assert_eq!(r.cuerpo["datos"][2]["origen_tipo"], "manual");
    assert_eq!(r.cuerpo["datos"][2]["cantidad"], 30);

    // --- Alertas: ventas las ve pero no las atiende; el mozo sí, una vez.
    let r = e
        .pedir(
            Method::GET,
            &format!("{alertas}?estado=abierta&articulo_id={tornillo}"),
            Some(&ventas),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["cantidad"], 5);
    let atender = format!("{alertas}/{alerta}/atender");
    let r = e.pedir(Method::POST, &atender, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e.pedir(Method::POST, &atender, Some(&mozo), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::POST, &atender, Some(&mozo), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);

    // --- Umbral (PI-100): bajarlo no abre nada; subirlo por encima de 8 abre otra alerta.
    let umbral = format!("/api/v1/almacen/umbrales/{tornillo}");
    let r = e
        .pedir(
            Method::PUT,
            &umbral,
            Some(&jefe),
            Some(json!({ "stock_minimo": 5 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["alertas_abiertas"], json!([]));
    let r = e
        .pedir(
            Method::PUT,
            &umbral,
            Some(&jefe),
            Some(json!({ "stock_minimo": 20 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(
        r.cuerpo["alertas_abiertas"].as_array().map(Vec::len),
        Some(1)
    );
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/catalogo/articulos/{tornillo}"),
            Some(&compras),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["stock_minimo"], 20, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PUT,
            "/api/v1/almacen/umbrales/999999999",
            Some(&jefe),
            Some(json!({ "stock_minimo": 5 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Baja del almacén: no con existencias; la ubicación usada no se borra.
    let r = e.pedir(Method::DELETE, &ficha, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(
            Method::POST,
            movimientos,
            Some(&mozo),
            Some(movimiento("merma", 8, &tornillo)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["existencias"], 0);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{ubicaciones}/{hueco}"),
            Some(&jefe),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = e
        .pedir(
            Method::POST,
            &ubicaciones,
            Some(&jefe),
            Some(json!({ "codigo": "B-02-01", "tipo": "devoluciones" })),
        )
        .await;
    let vacia = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{ubicaciones}/{vacia}"),
            Some(&jefe),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{ficha}?motivo=Cierre%20de%20prueba"),
            Some(&jefe),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            movimientos,
            Some(&mozo),
            Some(movimiento("entrada", 1, &tornillo)),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "almacen_id");
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/reactivar"),
            Some(&jefe),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &ficha,
            Some(&jefe),
            Some(json!({ "nombre": "Centro logístico renombrado" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!("{almacenes}?estado=alta"),
            Some(&mozo),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(r.cuerpo["datos"].as_array().is_some_and(|d| {
        d.iter()
            .any(|a| a["nombre"] == "Centro logístico renombrado")
    }));
    let r = e
        .pedir(Method::GET, &format!("{almacenes}/abc"), Some(&mozo), None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Todo queda en la auditoría (RF-106), también los intentos denegados.
    let (total, denegados): (i64, i64) = sqlx::query_as(
        "SELECT COUNT(*), CAST(COALESCE(SUM(resultado = 'denegado'), 0) AS SIGNED) \
         FROM nucleo_auditoria WHERE modulo = 'almacen' AND usuario_id IN \
         (SELECT id FROM ident_usuario WHERE login LIKE ?)",
    )
    .bind(format!("{}%", e.prefijo))
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert!(total >= 18, "{total}");
    assert_eq!(denegados, 3);

    limpiar(&e).await;
}
