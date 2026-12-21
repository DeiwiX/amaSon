//! Catálogo de casos del Marketplace por HTTP (`pruebas/modulos/marketplace.md`)
//! **[PROPUESTA · RL2]**: se prueba lo que hay en `main`; si el alcance cambia al cerrarse PI-09 o
//! PI-124, se rehacen los casos.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06) con su propio prefijo,
//! que se borran al empezar y al terminar cada caso.

mod qa_comun;

use std::net::SocketAddr;
use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Method, Request, StatusCode, header};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta, enviar};
use serde_json::{Value, json};
use tokio::sync::Mutex;

const TEMA: &str = "mkcasos";
const NOMBRE: &str = "Prueba casos marketplace";
const CALLE: &str = "Calle de los Casos Marketplace";
const CODIGO: &str = "PRUEBA-MKC";
const ESCAPARATE: &str = "/api/v1/marketplace/escaparate";
const COMPRAS: &str = "/api/v1/marketplace/compras";
const MIS_COMPRAS: &str = "/api/v1/marketplace/mis-compras";
const PLAZO_DEVOLUCION: &str = "marketplace.plazo_devolucion_dias";
const SECRETO_AVISOS: &[u8] = b"clave-de-prueba-de-los-casos-del-marketplace";

// raiz() da de alta al primer superadministrador de la BD: los casos van de uno en uno.
static TURNO: Mutex<()> = Mutex::const_new(());

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    // Antes de preparar: preparar ya limpia los datos con el prefijo, también los de otro caso.
    let _turno = TURNO.lock().await;
    let Some(e) = qa_comun::preparar(TEMA).await else {
        return;
    };
    limpiar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    limpiar(&e).await;
    if let Err(error) = resultado {
        resume_unwind(error);
    }
}

/// Final de las consultas que llegan a las órdenes de los clientes de la prueba.
macro_rules! de_clientes {
    () => {
        " JOIN pedidos_pedido p ON p.id = o.pedido_id \
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?"
    };
}

async fn limpiar(e: &Entorno) {
    e.limpiar_facturacion().await;
    let externo = format!("{}%@externo.example", e.prefijo);
    let codigo = format!("{CODIGO}%");
    let calle = format!("{CALLE}%");
    let nombre = format!("{NOMBRE}%");
    let sentencias: [&str; 10] = [
        concat!(
            "DELETE a FROM marketplace_aviso_logistica a JOIN envios_orden o \
             ON o.codigo = a.orden_codigo ",
            de_clientes!()
        ),
        concat!(
            "DELETE a FROM envios_aviso a JOIN envios_orden o ON o.id = a.orden_id ",
            de_clientes!()
        ),
        concat!(
            "DELETE r FROM envios_orden_recogida r JOIN envios_orden o ON o.id = r.orden_id \
             ",
            de_clientes!()
        ),
        concat!(
            "DELETE x FROM envios_evento x JOIN envios_paquete q ON q.id = x.paquete_id \
             JOIN envios_envio s ON s.id = q.envio_id JOIN envios_orden o ON o.id = s.orden_id \
             ",
            de_clientes!()
        ),
        concat!(
            "DELETE x FROM envios_cancelacion x JOIN envios_envio s ON s.id = x.envio_id \
             JOIN envios_orden o ON o.id = s.orden_id ",
            de_clientes!()
        ),
        concat!(
            "DELETE x FROM envios_paquete x JOIN envios_envio s ON s.id = x.envio_id \
             JOIN envios_orden o ON o.id = s.orden_id ",
            de_clientes!()
        ),
        concat!(
            "DELETE s FROM envios_envio s JOIN envios_orden o ON o.id = s.orden_id ",
            de_clientes!()
        ),
        concat!(
            "DELETE ev FROM envios_orden_evento ev JOIN envios_orden o ON o.id = ev.orden_id \
             ",
            de_clientes!()
        ),
        // Primero las devoluciones: apuntan a su orden de entrega.
        "DELETE o FROM envios_orden o JOIN pedidos_pedido p ON p.id = o.pedido_id \
         JOIN terceros_cliente c ON c.id = p.cliente_id \
         WHERE o.tipo = 'devolucion' AND c.email LIKE ?",
        concat!("DELETE o FROM envios_orden o ", de_clientes!()),
    ];
    for sql in sentencias {
        sqlx::query(sql)
            .bind(&externo)
            .execute(&e.pool)
            .await
            .expect("limpieza de envíos");
    }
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
            "DELETE x FROM almacen_reserva x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            codigo.as_str(),
        ),
        (
            "DELETE x FROM almacen_alerta_stock x JOIN almacen_almacen a ON a.id = x.almacen_id \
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

/// Personal, clientes, artículos y almacén de cada caso.
struct Escena {
    compras: String,
    ventas: String,
    logistica: String,
    ana: String,
    luis: String,
    usuario_ana: String,
    /// Se guarda en almacén y hay 5.
    taza: String,
    /// La sirve el proveedor: no lleva existencias.
    lampara: String,
    /// Se guarda en almacén y no queda ninguna.
    jarra: String,
}

fn id(r: &Value) -> String {
    r["id"].as_str().expect("id").to_string()
}

fn numero(texto: &str) -> u64 {
    texto.parse().expect("número")
}

fn estado(r: &Respuesta, esperado: StatusCode) {
    assert_eq!(r.status, esperado, "{}", r.cuerpo);
}

async fn montar(e: &Entorno) -> Escena {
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
    let usuario_luis = e
        .alta(&raiz, &e.interno("luis"), "cliente", "CLIENTE", None)
        .await;
    let mozo = e.entrar(&e.interno("mozo")).await;
    let jefe = e.entrar(&e.interno("jefe")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let ana = e.entrar(&e.interno("ana")).await;
    let luis = e.entrar(&e.interno("luis")).await;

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
        estado(&r, StatusCode::CREATED);
        articulos.push(id(&r.cuerpo));
    }

    let r = e
        .pedir(
            Method::POST,
            "/api/v1/almacen/almacenes",
            Some(&jefe),
            Some(json!({
                "codigo": format!("{CODIGO}-1"),
                "nombre": "Centro logístico de los casos",
                "direccion": {
                    "linea1": format!("{CALLE} almacén"),
                    "codigo_postal": "29001",
                    "localidad": "Málaga",
                    "provincia": "Málaga",
                },
            })),
        )
        .await;
    estado(&r, StatusCode::CREATED);
    let almacen = id(&r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/almacen/movimientos",
            Some(&mozo),
            Some(json!({
                "articulo_id": articulos[0],
                "almacen_id": almacen,
                "tipo": "entrada",
                "cantidad": 5,
            })),
        )
        .await;
    estado(&r, StatusCode::CREATED);

    // Ficha de cliente de Ana y de Luis, vinculadas a sus cuentas.
    for (nombre, usuario, documento, telefono) in [
        (
            "ana",
            &usuario_ana,
            qa_comun::dni(41_230_501),
            "600 000 501",
        ),
        (
            "luis",
            &usuario_luis,
            qa_comun::dni(41_230_502),
            "600 000 502",
        ),
    ] {
        let r = e
            .pedir(
                Method::POST,
                "/api/v1/terceros/clientes",
                Some(&ventas),
                Some(json!({
                    "tipo": "particular",
                    "nombre": nombre,
                    "apellidos": "Casos Marketplace",
                    "documento_fiscal": documento,
                    "email": e.externo(nombre),
                    "telefono": telefono,
                    "direccion": {
                        "linea1": format!("{CALLE} {nombre}"),
                        "codigo_postal": "28001",
                        "localidad": "Madrid",
                        "provincia": "Madrid",
                    },
                })),
            )
            .await;
        estado(&r, StatusCode::CREATED);
        // [PROVISIONAL · PI-68] El registro propio del cliente aún no vincula la cuenta.
        sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
            .bind(numero(usuario))
            .bind(numero(&id(&r.cuerpo)))
            .execute(&e.pool)
            .await
            .expect("vincula la cuenta");
    }

    Escena {
        compras,
        ventas,
        logistica,
        ana,
        luis,
        usuario_ana,
        taza: articulos[0].clone(),
        lampara: articulos[1].clone(),
        jarra: articulos[2].clone(),
    }
}

async fn comprar(e: &Entorno, token: &str, lineas: Value) -> Respuesta {
    e.pedir(
        Method::POST,
        COMPRAS,
        Some(token),
        Some(json!({ "lineas": lineas })),
    )
    .await
}

/// Compra una taza y devuelve el id del pedido y el de su orden de envío.
async fn comprar_taza(e: &Entorno, s: &Escena) -> (u64, u64) {
    let r = comprar(e, &s.ana, json!([{ "articulo_id": s.taza, "cantidad": 1 }])).await;
    estado(&r, StatusCode::CREATED);
    let codigo = r.cuerpo["orden_codigo"].as_str().expect("orden");
    sqlx::query_as("SELECT pedido_id, id FROM envios_orden WHERE codigo = ?")
        .bind(codigo)
        .fetch_one(&e.pool)
        .await
        .expect("orden de la compra")
}

async fn mover(e: &Entorno, s: &Escena, orden: u64, estados: &[&str]) {
    for destino in estados {
        let r = e
            .pedir(
                Method::POST,
                &format!("/api/v1/envios/ordenes/{orden}/estado"),
                Some(&s.logistica),
                Some(json!({ "estado": destino })),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{destino}: {}", r.cuerpo);
    }
}

async fn entregar(e: &Entorno, s: &Escena, orden: u64, hace_dias: u32) {
    mover(
        e,
        s,
        orden,
        &["en_preparacion", "en_transito", "en_reparto", "entregada"],
    )
    .await;
    // La entrega cuenta desde el último cambio de la orden (`entregada` es final, PI-55).
    sqlx::query(
        "UPDATE envios_orden SET actualizado_en = UTC_TIMESTAMP(3) - INTERVAL ? DAY WHERE id = ?",
    )
    .bind(hace_dias)
    .bind(orden)
    .execute(&e.pool)
    .await
    .expect("fecha de entrega");
}

fn devolucion(pedido: u64) -> String {
    format!("{COMPRAS}/{pedido}/devolucion")
}

async fn contar(e: &Entorno, sql: &'static str, valor: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(valor)
        .fetch_one(&e.pool)
        .await
        .expect("recuento")
}

/// Manda al receptor un aviso guardado en `envios_aviso`, firmado con `secreto`.
async fn mandar_aviso(e: &Entorno, aviso_id: u64, secreto: &[u8]) -> Respuesta {
    let (tipo, contenido, creado): (String, String, String) = sqlx::query_as(
        "SELECT tipo, contenido, DATE_FORMAT(creado_en, '%Y-%m-%dT%H:%i:%s.000Z') \
         FROM envios_aviso WHERE id = ?",
    )
    .bind(aviso_id)
    .fetch_one(&e.pool)
    .await
    .expect("aviso");
    let cuerpo = format!(
        r#"{{"id":"{aviso_id}","tipo":"{tipo}","version":1,"momento":"{creado}","datos":{contenido}}}"#
    );
    let firma = api::avisos_logistica::firmar(secreto, cuerpo.as_bytes());
    let peticion = Request::builder()
        .method(Method::POST)
        .uri(api::avisos_logistica::RUTA_RECEPTOR)
        .header(header::CONTENT_TYPE, "application/json")
        .header(api::avisos_logistica::CABECERA_FIRMA, firma)
        .body(Body::from(cuerpo))
        .expect("petición");
    enviar(&e.app, peticion).await
}

async fn avisos_de_cambio(e: &Entorno, orden: u64) -> Vec<u64> {
    sqlx::query_scalar(
        "SELECT id FROM envios_aviso WHERE orden_id = ? AND tipo = 'orden.estado_cambiado' \
         ORDER BY id",
    )
    .bind(orden)
    .fetch_all(&e.pool)
    .await
    .expect("avisos de la orden")
}

async fn notificaciones(e: &Entorno, usuario: &str) -> i64 {
    contar(
        e,
        "SELECT COUNT(*) FROM notif_notificacion \
         WHERE usuario_id = ? AND evento = 'envios.estado_cambiado'",
        usuario,
    )
    .await
}

fn del_escaparate(cuerpo: &Value, articulo: &str) -> Option<Value> {
    cuerpo["datos"]
        .as_array()
        .expect("datos")
        .iter()
        .find(|a| a["id"] == articulo)
        .cloned()
}

// ---------------------------------------------------------------------------------------------
// D. API
// ---------------------------------------------------------------------------------------------

// T-MKT-D01 (y T-MKT-A01 de punta a punta).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf142_el_escaparate_publico_muestra_precio_impuesto_y_disponibilidad() {
    probar(async |e| {
        let s = montar(e).await;
        let r = e
            .pedir(
                Method::GET,
                &format!("{ESCAPARATE}?q=Prueba%20casos%20marketplace&tam=10"),
                None,
                None,
            )
            .await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["total"], 3, "{}", r.cuerpo);
        let taza = del_escaparate(&r.cuerpo, &s.taza).expect("taza");
        assert_eq!(
            taza["precio_venta"],
            json!({ "centimos": 1250, "moneda": "EUR" })
        );
        assert_eq!(taza["porcentaje_impuesto"], 21.0);
        assert_eq!(taza["existencias"], 5);
        assert_eq!(taza["disponible"], true);
        let lampara = del_escaparate(&r.cuerpo, &s.lampara).expect("lámpara");
        assert_eq!(lampara["porcentaje_impuesto"], 10.0);
        assert_eq!(lampara["existencias"], Value::Null);
        assert_eq!(lampara["disponible"], true);
        let jarra = del_escaparate(&r.cuerpo, &s.jarra).expect("jarra");
        assert_eq!(jarra["existencias"], 0);
        assert_eq!(jarra["disponible"], false);
    })
    .await;
}

// T-MKT-D02.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf142_un_articulo_de_baja_no_se_ve_en_el_escaparate() {
    probar(async |e| {
        let s = montar(e).await;
        let ficha = format!("{ESCAPARATE}/{}", s.jarra);
        estado(
            &e.pedir(Method::GET, &ficha, None, None).await,
            StatusCode::OK,
        );
        let r = e
            .pedir(
                Method::DELETE,
                &format!("/api/v1/catalogo/articulos/{}?motivo=Prueba", s.jarra),
                Some(&s.compras),
                None,
            )
            .await;
        estado(&r, StatusCode::NO_CONTENT);
        estado(
            &e.pedir(Method::GET, &ficha, None, None).await,
            StatusCode::NOT_FOUND,
        );
        let r = e
            .pedir(
                Method::GET,
                &format!("{ESCAPARATE}?q=Prueba%20casos%20marketplace&tam=10"),
                None,
                None,
            )
            .await;
        estado(&r, StatusCode::OK);
        assert!(
            del_escaparate(&r.cuerpo, &s.jarra).is_none(),
            "{}",
            r.cuerpo
        );
        assert_eq!(r.cuerpo["total"], 2, "{}", r.cuerpo);
    })
    .await;
}

// T-MKT-D03.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf143_comprar_exige_sesion_y_un_carrito_valido() {
    probar(async |e| {
        let s = montar(e).await;
        let carrito = json!({ "lineas": [{ "articulo_id": s.taza, "cantidad": 1 }] });
        estado(
            &e.pedir(Method::POST, COMPRAS, None, Some(carrito)).await,
            StatusCode::UNAUTHORIZED,
        );
        for lineas in [json!([]), json!([{ "articulo_id": s.taza, "cantidad": 0 }])] {
            let r = comprar(e, &s.ana, lineas).await;
            estado(&r, StatusCode::UNPROCESSABLE_ENTITY);
            assert_eq!(r.cuerpo["campo"], "lineas", "{}", r.cuerpo);
        }
    })
    .await;
}

// T-MKT-D04.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf144_mis_compras_muestra_el_estado_de_la_orden_de_envio() {
    probar(async |e| {
        let s = montar(e).await;
        let (pedido, orden) = comprar_taza(e, &s).await;
        let estado_en_mis_compras = async || {
            let r = e.pedir(Method::GET, MIS_COMPRAS, Some(&s.ana), None).await;
            estado(&r, StatusCode::OK);
            assert_eq!(r.cuerpo["total"], 1, "{}", r.cuerpo);
            let compra = &r.cuerpo["datos"][0];
            assert_eq!(compra["pedido_id"], pedido.to_string().as_str());
            compra["estado_envio"].clone()
        };
        assert_eq!(estado_en_mis_compras().await, "recibida");
        mover(e, &s, orden, &["en_preparacion"]).await;
        assert_eq!(estado_en_mis_compras().await, "en_preparacion");
    })
    .await;
}

// T-MKT-D05 y T-MKT-A03: el plazo se lee del parámetro, sin fijar 3 ni 14 días.
// [PROVISIONAL · PI-55] RN-09 dice 3 días y se siembran 14 hasta que se valide (PI-112).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf73_la_devolucion_respeta_el_plazo_del_parametro_y_no_se_repite() {
    probar(async |e| {
        let s = montar(e).await;
        let valor: Option<String> =
            sqlx::query_scalar("SELECT valor FROM nucleo_parametro WHERE clave = ?")
                .bind(PLAZO_DEVOLUCION)
                .fetch_optional(&e.pool)
                .await
                .expect("parámetro");
        let dias = marketplace::dominio::dias_de_devolucion(valor.as_deref());

        // Sin entregar: 409.
        let (sin_entregar, _) = comprar_taza(e, &s).await;
        let r = e
            .pedir(
                Method::POST,
                &devolucion(sin_entregar),
                Some(&s.ana),
                Some(json!({})),
            )
            .await;
        estado(&r, StatusCode::CONFLICT);

        // Entregado hace N días: último día del plazo, se admite.
        let (en_plazo, orden) = comprar_taza(e, &s).await;
        entregar(e, &s, orden, dias).await;
        let r = e
            .pedir(
                Method::POST,
                &devolucion(en_plazo),
                Some(&s.ana),
                Some(json!({ "motivo": "No era lo que esperaba" })),
            )
            .await;
        estado(&r, StatusCode::CREATED);
        assert!(
            r.cuerpo["devolucion_codigo"]
                .as_str()
                .is_some_and(|c| c.starts_with("DEV-")),
            "{}",
            r.cuerpo
        );
        // Una segunda devolución del mismo pedido: 409.
        let r = e
            .pedir(
                Method::POST,
                &devolucion(en_plazo),
                Some(&s.ana),
                Some(json!({})),
            )
            .await;
        estado(&r, StatusCode::CONFLICT);

        // Entregado hace N + 1 días: fuera de plazo.
        let (fuera, orden) = comprar_taza(e, &s).await;
        entregar(e, &s, orden, dias + 1).await;
        let r = e
            .pedir(
                Method::POST,
                &devolucion(fuera),
                Some(&s.ana),
                Some(json!({})),
            )
            .await;
        estado(&r, StatusCode::CONFLICT);
        assert!(r.cuerpo.to_string().contains("plazo"), "{}", r.cuerpo);
    })
    .await;
}

// T-MKT-D06.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf18_el_escaparate_publico_solo_responde_en_la_red_local() {
    probar(async |e| {
        let s = montar(e).await;
        let ficha = format!("{ESCAPARATE}/{}", s.taza);
        for ruta in [ESCAPARATE, ficha.as_str()] {
            for (direccion, esperado) in [
                ("10.9.7.1:1", StatusCode::OK),
                ("192.168.1.20:1", StatusCode::OK),
                ("8.8.8.8:1", StatusCode::FORBIDDEN),
                ("[2001:db8::1]:1", StatusCode::FORBIDDEN),
            ] {
                let ip: SocketAddr = direccion.parse().expect("dirección del cliente");
                let peticion = Request::builder()
                    .method(Method::GET)
                    .uri(ruta)
                    .header("x-forwarded-for", "10.9.7.1")
                    .extension(ConnectInfo(ip))
                    .body(Body::empty())
                    .expect("petición");
                let r = enviar(&e.app, peticion).await;
                assert_eq!(r.status, esperado, "{ruta} desde {ip}: {}", r.cuerpo);
                if esperado == StatusCode::FORBIDDEN {
                    assert_eq!(r.tipo(), "application/problem+json");
                    assert_eq!(r.cuerpo["codigo"], "fuera_de_red_local");
                }
            }
        }
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// C. Interfaz entre módulos (se observa por HTTP y en las tablas)
// ---------------------------------------------------------------------------------------------

// T-MKT-C01. La factura sale al cobrar el pedido (PI-66, decidido el 16 dic 2026).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf143_confirmar_compra_crea_pedido_orden_y_factura_vinculados() {
    probar(async |e| {
        let s = montar(e).await;
        let r = comprar(
            e,
            &s.ana,
            json!([
                { "articulo_id": s.taza, "cantidad": 2 },
                { "articulo_id": s.lampara, "cantidad": 1 },
            ]),
        )
        .await;
        estado(&r, StatusCode::CREATED);
        // Taza: 2 × 12,50 + 21 % = 30,25. Lámpara: 8,00 + 10 % = 8,80. Total: 39,05.
        assert_eq!(
            r.cuerpo["total"],
            json!({ "centimos": 3905, "moneda": "EUR" })
        );
        let codigo = r.cuerpo["pedido_codigo"].as_str().expect("pedido");
        let (pedido, canal): (u64, String) =
            sqlx::query_as("SELECT id, CAST(canal AS CHAR) FROM pedidos_pedido WHERE codigo = ?")
                .bind(codigo)
                .fetch_one(&e.pool)
                .await
                .expect("pedido");
        assert_eq!(canal, "marketplace");
        let (tipo, estado_orden): (String, String) = sqlx::query_as(
            "SELECT CAST(tipo AS CHAR), CAST(estado AS CHAR) FROM envios_orden WHERE pedido_id = ?",
        )
        .bind(pedido)
        .fetch_one(&e.pool)
        .await
        .expect("orden de envío");
        assert_eq!(
            (tipo.as_str(), estado_orden.as_str()),
            ("entrega", "recibida")
        );
        let factura_total: i64 =
            sqlx::query_scalar("SELECT total_cent FROM facturacion_factura WHERE pedido_id = ?")
                .bind(pedido)
                .fetch_one(&e.pool)
                .await
                .expect("factura del pedido");
        assert_eq!(factura_total, 3905);
    })
    .await;
}

// T-MKT-C02.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf08_una_compra_fallida_no_deja_pedido_orden_ni_factura() {
    probar(async |e| {
        let s = montar(e).await;
        // Una línea buena y otra agotada: se rechaza todo.
        let r = comprar(
            e,
            &s.ana,
            json!([
                { "articulo_id": s.taza, "cantidad": 1 },
                { "articulo_id": s.jarra, "cantidad": 1 },
            ]),
        )
        .await;
        estado(&r, StatusCode::UNPROCESSABLE_ENTITY);
        let externo = format!("{}%@externo.example", e.prefijo);
        for sql in [
            "SELECT COUNT(*) FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id \
             WHERE c.email LIKE ?",
            "SELECT COUNT(*) FROM envios_orden o JOIN pedidos_pedido p ON p.id = o.pedido_id \
             JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
            "SELECT COUNT(*) FROM facturacion_factura f \
             JOIN terceros_cliente c ON c.id = f.cliente_id WHERE c.email LIKE ?",
        ] {
            assert_eq!(contar(e, sql, &externo).await, 0, "{sql}");
        }
    })
    .await;
}

// T-MKT-C05. La factura de la compra queda en «Mis documentos» del cliente, en su carpeta
// «Facturas», que se crea con la primera compra; la descarga, pero no la cambia ni la borra
// (RF-150; petición del Product Owner del 21 dic 2026).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf150_la_factura_de_la_compra_queda_en_mis_documentos() {
    probar(async |e| {
        const MI_ZONA: &str = "/api/v1/docs/mi-zona";
        let s = montar(e).await;
        // Antes de comprar no tiene carpeta de facturas.
        let r = e.pedir(Method::GET, MI_ZONA, Some(&s.ana), None).await;
        estado(&r, StatusCode::OK);
        assert!(r.cuerpo.get("facturas_id").is_none(), "{}", r.cuerpo);
        assert_eq!(r.cuerpo["facturas"], json!([]));

        let r = comprar(e, &s.ana, json!([{ "articulo_id": s.taza, "cantidad": 1 }])).await;
        estado(&r, StatusCode::CREATED);
        let factura = r.cuerpo["factura_codigo"]
            .as_str()
            .expect("factura")
            .to_string();
        let r = comprar(
            e,
            &s.ana,
            json!([{ "articulo_id": s.lampara, "cantidad": 1 }]),
        )
        .await;
        estado(&r, StatusCode::CREATED);

        let r = e.pedir(Method::GET, MI_ZONA, Some(&s.ana), None).await;
        estado(&r, StatusCode::OK);
        assert!(r.cuerpo["facturas_id"].is_string(), "{}", r.cuerpo);
        let facturas = r.cuerpo["facturas"].as_array().expect("facturas");
        assert_eq!(
            facturas.len(),
            2,
            "una por compra, sin duplicados: {}",
            r.cuerpo
        );
        // No son archivos suyos: no salen con lo que ha subido él.
        assert_eq!(r.cuerpo["archivos"], json!([]));
        let nombre = format!("factura-{factura}.pdf");
        let id = facturas
            .iter()
            .find(|f| f["nombre"] == nombre.as_str())
            .and_then(|f| f["id"].as_str())
            .expect("la factura de la primera compra")
            .to_string();

        // Una sola carpeta «Facturas» aunque compre dos veces y vuelva a entrar.
        let carpetas: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM docs_carpeta c JOIN terceros_cliente t ON t.id = c.cliente_id \
             WHERE c.zona = 'facturas' AND t.usuario_id = ?",
        )
        .bind(s.usuario_ana)
        .fetch_one(&e.pool)
        .await
        .expect("carpetas");
        assert_eq!(carpetas, 1);

        let ruta = format!("{MI_ZONA}/archivos/{id}/contenido");
        let r = e.pedir(Method::GET, &ruta, Some(&s.ana), None).await;
        estado(&r, StatusCode::OK);
        assert!(
            r.cuerpo.as_str().is_some_and(|t| t.starts_with("%PDF")),
            "debe ser un PDF"
        );
        let r = e
            .pedir(
                Method::DELETE,
                &format!("{MI_ZONA}/archivos/{id}"),
                Some(&s.ana),
                None,
            )
            .await;
        estado(&r, StatusCode::CONFLICT);
        let r = e
            .pedir(
                Method::PATCH,
                &format!("{MI_ZONA}/archivos/{id}"),
                Some(&s.ana),
                Some(json!({ "nombre": "otra.pdf" })),
            )
            .await;
        estado(&r, StatusCode::CONFLICT);

        // Una factura que falte (emitida fuera de la compra, como la de periodo vencido) se
        // recoge al abrir «Mis documentos». Aquí se simula quitando la que ya estaba.
        sqlx::query(
            "UPDATE docs_documento SET estado = 'papelera', en_papelera_desde = NOW() WHERE id = ?",
        )
        .bind(&id)
        .execute(&e.pool)
        .await
        .expect("quitar la factura");
        let r = e.pedir(Method::GET, MI_ZONA, Some(&s.ana), None).await;
        estado(&r, StatusCode::OK);
        let facturas = r.cuerpo["facturas"].as_array().expect("facturas");
        assert_eq!(facturas.len(), 2, "{}", r.cuerpo);
        assert!(
            facturas
                .iter()
                .any(|f| f["nombre"] == nombre.as_str() && f["id"] != id.as_str())
        );
    })
    .await;
}

// T-MKT-C04 (ADR-0018) [PROVISIONAL · PI-122].
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adr0018_el_aviso_de_logistica_exige_firma_y_no_se_repite() {
    probar(async |e| {
        let secreto = api::avisos_logistica::fijar_secreto(SECRETO_AVISOS);
        let s = montar(e).await;
        let (_, orden) = comprar_taza(e, &s).await;
        mover(e, &s, orden, &["en_preparacion"]).await;
        let aviso = *avisos_de_cambio(e, orden).await.first().expect("aviso");

        let r = mandar_aviso(e, aviso, b"otra-clave-cualquiera-de-prueba").await;
        estado(&r, StatusCode::UNAUTHORIZED);
        assert_eq!(notificaciones(e, &s.usuario_ana).await, 0);

        let r = mandar_aviso(e, aviso, secreto).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["nuevo"], true, "{}", r.cuerpo);
        let r = mandar_aviso(e, aviso, secreto).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["nuevo"], false, "{}", r.cuerpo);
        assert_eq!(notificaciones(e, &s.usuario_ana).await, 1);
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// E. Permisos
// ---------------------------------------------------------------------------------------------

// T-MKT-E01.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf144_un_cliente_no_ve_ni_devuelve_las_compras_de_otro() {
    probar(async |e| {
        let s = montar(e).await;
        let (pedido, orden) = comprar_taza(e, &s).await;
        entregar(e, &s, orden, 0).await;
        let r = e.pedir(Method::GET, MIS_COMPRAS, Some(&s.luis), None).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["total"], 0, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::POST,
                &devolucion(pedido),
                Some(&s.luis),
                Some(json!({})),
            )
            .await;
        estado(&r, StatusCode::NOT_FOUND);
    })
    .await;
}

// T-MKT-E02: `marketplace.comprar` es del rol CLIENTE (matriz de permisos).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf05_las_rutas_con_sesion_exigen_sesion_y_el_permiso_de_comprar() {
    probar(async |e| {
        let s = montar(e).await;
        let (pedido, _) = comprar_taza(e, &s).await;
        let carrito = json!({ "lineas": [{ "articulo_id": s.taza, "cantidad": 1 }] });
        let rutas = [
            (Method::POST, COMPRAS.to_string(), Some(carrito)),
            (Method::GET, MIS_COMPRAS.to_string(), None),
            (Method::POST, devolucion(pedido), Some(json!({}))),
        ];
        for (metodo, ruta, cuerpo) in rutas {
            let r = e.pedir(metodo.clone(), &ruta, None, cuerpo.clone()).await;
            assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{metodo} {ruta}");
            for empleado in [&s.ventas, &s.compras, &s.logistica] {
                let r = e
                    .pedir(metodo.clone(), &ruta, Some(empleado), cuerpo.clone())
                    .await;
                assert_eq!(
                    r.status,
                    StatusCode::FORBIDDEN,
                    "{metodo} {ruta}: {}",
                    r.cuerpo
                );
            }
        }
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// G. Avisos
// ---------------------------------------------------------------------------------------------

// T-MKT-G01 [PROVISIONAL · PI-122].
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf88_cada_cambio_de_estado_de_la_orden_avisa_al_comprador() {
    probar(async |e| {
        let secreto = api::avisos_logistica::fijar_secreto(SECRETO_AVISOS);
        let s = montar(e).await;
        let (_, orden) = comprar_taza(e, &s).await;
        let estados = ["en_preparacion", "en_transito", "en_reparto", "entregada"];
        mover(e, &s, orden, &estados).await;
        let avisos = avisos_de_cambio(e, orden).await;
        assert_eq!(avisos.len(), estados.len());
        for aviso in avisos {
            estado(&mandar_aviso(e, aviso, secreto).await, StatusCode::OK);
        }
        assert_eq!(
            notificaciones(e, &s.usuario_ana).await,
            i64::try_from(estados.len()).expect("cabe")
        );
    })
    .await;
}
