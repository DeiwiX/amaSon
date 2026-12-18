//! Productos que proponen los clientes y que publica administración, de principio a fin contra
//! una MariaDB real (RF-146) [PROPUESTA].
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, los
//! clientes, los productos y los artículos de prueba se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, dni, preparar};
use serde_json::{Value, json};

const NOMBRE: &str = "Prueba productos de cliente";

async fn limpiar(e: &Entorno) {
    let externo = format!("{}%@externo.example", e.prefijo);
    let nombre = format!("{NOMBRE}%");
    for (sql, patron) in [
        (
            "DELETE p FROM marketplace_producto p JOIN terceros_cliente c ON c.id = p.cliente_id \
             WHERE c.email LIKE ?",
            externo.as_str(),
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

fn ficha(nombre: &str, centimos: i64) -> Value {
    json!({
        "nombre": format!("{NOMBRE} {nombre}"),
        "descripcion": format!("{nombre} hecho a mano, de prueba"),
        "fabricante": "Taller de prueba",
        "precio_venta": { "centimos": centimos, "moneda": "EUR" },
        "peso_g": 800,
    })
}

fn texto(v: &Value, campo: &str) -> String {
    v[campo].as_str().expect(campo).to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn el_cliente_propone_y_administracion_publica() {
    let Some(e) = preparar("productos").await else {
        return;
    };
    limpiar(&e).await;
    let mis = "/api/v1/marketplace/mis-productos";
    let revision = "/api/v1/marketplace/productos";

    // --- Administración, Ventas, y dos clientes del portal con ficha (Ana y Luis) y uno sin ella.
    let raiz = e.raiz().await;
    e.alta(&raiz, &e.interno("admin"), "interno", "ADMIN", None)
        .await;
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    let mut usuarios = Vec::new();
    for nombre in ["ana", "luis", "sinficha"] {
        usuarios.push(
            e.alta(&raiz, &e.interno(nombre), "cliente", "CLIENTE", None)
                .await,
        );
    }
    let admin = e.entrar(&e.interno("admin")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    for (i, nombre) in ["Ana", "Luis"].iter().enumerate() {
        let cliente = e.cliente(&ventas, nombre, 900 + i as u32).await;
        sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
            .bind(usuarios[i].parse::<u64>().expect("número"))
            .bind(cliente.parse::<u64>().expect("número"))
            .execute(&e.pool)
            .await
            .expect("vincula");
    }
    let ana = e.entrar(&e.interno("ana")).await;
    let luis = e.entrar(&e.interno("luis")).await;
    let sin_ficha = e.entrar(&e.interno("sinficha")).await;

    // --- Ana propone un cuenco: queda pendiente y administración recibe un aviso.
    let r = e
        .pedir(Method::POST, mis, Some(&ana), Some(ficha("cuenco", 1500)))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "pendiente");
    assert!(texto(&r.cuerpo, "codigo").starts_with("PRP-"));
    assert!(r.cuerpo["articulo_id"].is_null());
    let cuenco = texto(&r.cuerpo, "id");
    let r = e
        .pedir(Method::GET, "/api/v1/notif/avisos", Some(&admin), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo.to_string().contains("Producto para revisar"),
        "aviso a administración: {}",
        r.cuerpo
    );

    // Ficha no válida (sin descripción) y cuenta sin ficha de cliente.
    let mut mala = ficha("jarrón", 100);
    mala["descripcion"] = json!(" ");
    let r = e.pedir(Method::POST, mis, Some(&ana), Some(mala)).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            mis,
            Some(&sin_ficha),
            Some(ficha("taza", 100)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // Ventas no publica (es cosa de administración) ni ve la cola; un cliente tampoco.
    for token in [&ventas, &ana] {
        let r = e.pedir(Method::GET, revision, Some(token), None).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::POST,
                &format!("{revision}/{cuenco}/publicar"),
                Some(token),
                Some(json!({ "impuesto": "IVA21" })),
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    }
    // El personal no propone productos.
    let r = e
        .pedir(Method::POST, mis, Some(&ventas), Some(ficha("taza", 100)))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);

    // Luis no ve ni toca el producto de Ana.
    let r = e.pedir(Method::GET, mis, Some(&luis), None).await;
    assert_eq!(r.cuerpo["total"], 0, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!("{revision}/{cuenco}"),
            Some(&luis),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PUT,
            &format!("{mis}/{cuenco}"),
            Some(&luis),
            Some(ficha("cuenco", 1)),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);

    // --- Administración ve la cola de pendientes.
    let r = e
        .pedir(
            Method::GET,
            &format!("{revision}?estado=pendiente&tam=200"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let fila = r.cuerpo["datos"]
        .as_array()
        .expect("datos")
        .iter()
        .find(|p| p["id"] == cuenco.as_str())
        .cloned()
        .expect("en la cola");
    assert_eq!(fila["cliente_nombre"], "Ana De Prueba");

    // --- Rechazo sin motivo no vale; con motivo, Ana lo corrige y vuelve a pendiente.
    let ruta = format!("{revision}/{cuenco}/rechazar");
    let r = e
        .pedir(Method::POST, &ruta, Some(&admin), Some(json!({})))
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &ruta,
            Some(&admin),
            Some(json!({ "motivo": "Indica las medidas del cuenco" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "rechazado");
    let r = e
        .pedir(Method::GET, "/api/v1/notif/avisos", Some(&ana), None)
        .await;
    assert!(
        r.cuerpo.to_string().contains("Indica las medidas"),
        "aviso a Ana: {}",
        r.cuerpo
    );
    let mut corregida = ficha("cuenco", 1600);
    corregida["largo_mm"] = json!(150);
    corregida["ancho_mm"] = json!(150);
    corregida["alto_mm"] = json!(80);
    let r = e
        .pedir(
            Method::PUT,
            &format!("{mis}/{cuenco}"),
            Some(&ana),
            Some(corregida),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "pendiente");
    assert!(r.cuerpo["motivo"].is_null());

    // --- Publicar sin impuesto no vale; con impuesto y precio de venta, sale al escaparate.
    let ruta = format!("{revision}/{cuenco}/publicar");
    let r = e
        .pedir(
            Method::POST,
            &ruta,
            Some(&admin),
            Some(json!({ "impuesto": "" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &ruta,
            Some(&admin),
            Some(json!({ "impuesto": "IVA21", "precio_venta_centimos": 1900 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "publicado");
    assert_eq!(r.cuerpo["precio_publicado"]["centimos"], 1900);
    assert_eq!(r.cuerpo["precio_venta"]["centimos"], 1600);
    let articulo = texto(&r.cuerpo, "articulo_id");
    assert!(texto(&r.cuerpo, "articulo_codigo").starts_with("ART-"));
    // Publicarlo otra vez no vale.
    let r = e
        .pedir(
            Method::POST,
            &ruta,
            Some(&admin),
            Some(json!({ "impuesto": "IVA21" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // En el escaparate, sin sesión: mercancía del vendedor, precio de administración.
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/marketplace/escaparate/{articulo}"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["origen_stock"], "vendedor");
    assert_eq!(r.cuerpo["precio_venta"]["centimos"], 1900);
    assert_eq!(r.cuerpo["porcentaje_impuesto"], 21.0);
    assert_eq!(r.cuerpo["disponible"], true);

    // Ana es ahora proveedora preferente del artículo (de su domicilio recoge Logística), con
    // su precio como precio de compra [PROVISIONAL · PI-119].
    let (documento, precio_compra, preferente): (String, i64, bool) = sqlx::query_as(
        "SELECT p.documento_fiscal, ap.precio_compra_cent, ap.preferente \
         FROM catalogo_articulo_proveedor ap JOIN terceros_proveedor p ON p.id = ap.proveedor_id \
         WHERE ap.articulo_id = ?",
    )
    .bind(articulo.parse::<u64>().expect("número"))
    .fetch_one(&e.pool)
    .await
    .expect("proveedor del artículo");
    assert_eq!(documento, dni(70_000_900));
    assert_eq!(precio_compra, 1600);
    assert!(preferente);

    // Ana ve su producto publicado y el aviso.
    let r = e.pedir(Method::GET, mis, Some(&ana), None).await;
    assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["datos"][0]["estado"], "publicado");
    let r = e
        .pedir(Method::GET, "/api/v1/notif/avisos", Some(&ana), None)
        .await;
    assert!(
        r.cuerpo.to_string().contains("ya está a la venta"),
        "{}",
        r.cuerpo
    );
    // Ya publicado no se corrige.
    let r = e
        .pedir(
            Method::PUT,
            &format!("{mis}/{cuenco}"),
            Some(&ana),
            Some(ficha("cuenco", 1)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Un segundo producto de Ana reutiliza su ficha de proveedor.
    let r = e
        .pedir(Method::POST, mis, Some(&ana), Some(ficha("plato", 900)))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let plato = texto(&r.cuerpo, "id");
    let r = e
        .pedir(
            Method::POST,
            &format!("{revision}/{plato}/publicar"),
            Some(&admin),
            Some(json!({ "impuesto": "IVA10" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["precio_publicado"]["centimos"], 900);
    let (proveedores,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM terceros_proveedor WHERE documento_fiscal = ?")
            .bind(dni(70_000_900))
            .fetch_one(&e.pool)
            .await
            .expect("cuenta");
    assert_eq!(proveedores, 1);

    // --- Ana retira el cuenco: deja de estar en el escaparate.
    let r = e
        .pedir(
            Method::POST,
            &format!("{mis}/{cuenco}/retirar"),
            Some(&ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "retirado");
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/marketplace/escaparate/{articulo}"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);

    // --- Administración retira el plato con motivo.
    let r = e
        .pedir(
            Method::POST,
            &format!("{revision}/{plato}/retirar"),
            Some(&admin),
            Some(json!({ "motivo": "Reclamaciones de calidad" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "retirado");
    assert_eq!(r.cuerpo["motivo"], "Reclamaciones de calidad");

    // --- Todo queda en la auditoría, también los intentos denegados.
    let (apuntes,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'marketplace' \
         AND entidad = 'marketplace_producto' AND entidad_id IN (?, ?)",
    )
    .bind(&cuenco)
    .bind(&plato)
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert!(apuntes >= 7, "apuntes: {apuntes}");

    limpiar(&e).await;
}
