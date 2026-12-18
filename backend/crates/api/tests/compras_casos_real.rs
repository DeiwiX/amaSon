//! Casos de compras del plan de pruebas (`pruebas/modulos/compras.md`), contra la BD de
//! `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): todo lo que crea cada caso lleva el prefijo
//! `prueba-compras-casos-` y se borra al empezar y al terminar.
//!
//! Los casos de repositorio e interfaz (B, C) también van aquí, por HTTP: preparar un proveedor,
//! sus artículos en el catálogo y un almacén solo es práctico con todos los módulos montados.
//!
//! Trazabilidad de lo que ya cubren otras pruebas:
//! - T-COMP-A01…A05: unitarias de `modulos/compras/src/dominio.rs`.
//! - T-COMP-C03, C04 y G01 (borrador automático, artículo sin preferente y aviso a Compras):
//!   `compras_reposicion_real.rs`.
//! - T-COMP-D09 (cerrar un pedido con faltas) no tiene prueba: no hay operación para cerrarlo y
//!   está sin decidir **[PROVISIONAL · D-05]**.

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::http::{Method, StatusCode};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta, dni};
use serde_json::{Value, json};
use tokio::sync::Mutex;

const PEDIDOS: &str = "/api/v1/compras/pedidos";
const FACTURAS: &str = "/api/v1/compras/facturas";
const ALMACEN: &str = "PRUEBA-COMP-CASOS";
const OTRO_ALMACEN: &str = "PRUEBA-COMP-CASOS2";
static TURNO: Mutex<()> = Mutex::const_new(());

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(mut e) = qa_comun::preparar("compras-casos").await else {
        return;
    };
    e.prefijo = "prueba-compras-casos-".into();
    limpiar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    limpiar(&e).await;
    if let Err(error) = resultado {
        resume_unwind(error);
    }
}

async fn limpiar(e: &Entorno) {
    let interno = format!("{}%@amason.example", e.prefijo);
    let externo = format!("{}%@externo.example", e.prefijo);
    let patron = format!("{}%", e.prefijo);
    let almacenes = format!("{ALMACEN}%");
    sqlx::query(
        "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login LIKE ?",
    )
    .bind(&interno)
    .execute(&e.pool)
    .await
    .expect("limpieza de auditoría");
    for (sql, valor) in [
        (
            "DELETE x FROM compras_pago x JOIN compras_factura f ON f.id = x.factura_id \
             JOIN terceros_proveedor p ON p.id = f.proveedor_id WHERE p.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE f FROM compras_factura f JOIN terceros_proveedor p ON p.id = f.proveedor_id \
             WHERE p.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE c FROM compras_pedido c JOIN terceros_proveedor p ON p.id = c.proveedor_id \
             WHERE p.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE x FROM almacen_reserva x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            almacenes.as_str(),
        ),
        (
            "DELETE x FROM almacen_alerta_stock x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            almacenes.as_str(),
        ),
        (
            "DELETE x FROM almacen_movimiento x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            almacenes.as_str(),
        ),
        (
            "DELETE x FROM almacen_existencia x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            almacenes.as_str(),
        ),
        (
            "DELETE x FROM almacen_ubicacion x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            almacenes.as_str(),
        ),
        (
            "DELETE FROM almacen_almacen WHERE codigo LIKE ?",
            almacenes.as_str(),
        ),
        (
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            patron.as_str(),
        ),
        (
            "DELETE FROM terceros_proveedor WHERE email LIKE ?",
            externo.as_str(),
        ),
    ] {
        sqlx::query(sql)
            .bind(valor)
            .execute(&e.pool)
            .await
            .unwrap_or_else(|error| panic!("limpieza: {sql}: {error}"));
    }
    e.limpiar().await;
    sqlx::query("DELETE FROM terceros_direccion WHERE linea1 LIKE ?")
        .bind(patron)
        .execute(&e.pool)
        .await
        .expect("limpieza de direcciones");
}

fn estado(r: &Respuesta, esperado: StatusCode) {
    assert_eq!(r.status, esperado, "{}", r.cuerpo);
}

fn problema(r: &Respuesta, esperado: StatusCode, codigo: &str, campo: Option<&str>) {
    estado(r, esperado);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["codigo"], codigo, "{}", r.cuerpo);
    if let Some(campo) = campo {
        assert_eq!(r.cuerpo["campo"], campo, "{}", r.cuerpo);
    }
}

async fn pedir(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: &str,
    cuerpo: Option<Value>,
    esperado: StatusCode,
) -> Value {
    let r = e.pedir(metodo.clone(), ruta, Some(token), cuerpo).await;
    assert_eq!(r.status, esperado, "{metodo} {ruta}: {}", r.cuerpo);
    r.cuerpo
}

fn id(cuerpo: &Value) -> String {
    cuerpo["id"].as_str().expect("identificador").to_owned()
}

fn numero(texto: &str) -> u64 {
    texto.parse().expect("identificador numérico")
}

fn importe(centimos: i64) -> Value {
    json!({ "centimos": centimos, "moneda": "EUR" })
}

fn direccion(e: &Entorno, n: u32) -> Value {
    json!({
        "linea1": format!("{}calle {n}", e.prefijo),
        "codigo_postal": "29001",
        "localidad": "Málaga",
        "provincia": "Málaga",
    })
}

/// Lo que necesitan casi todos los casos: usuarios de cada rol, dos proveedores, un almacén y
/// tres artículos con su precio de compra.
struct Montaje {
    raiz: String,
    compras: String,
    jefe: String,
    mozo: String,
    contable: String,
    ventas: String,
    proveedor: String,
    otro_proveedor: String,
    almacen: String,
    taza: String,
    plato: String,
    del_vendedor: String,
}

async fn montar(e: &Entorno) -> Montaje {
    let raiz = e.raiz().await;
    let mut tokens = Vec::new();
    for (nombre, rol, departamento) in [
        ("compras", "COMPRAS", "COMP"),
        ("jefe", "JEFE_DEPTO", "COMP"),
        ("mozo", "ALMACEN", "ALM"),
        ("contable", "CONTABILIDAD", "CONT"),
        ("ventas", "VENTAS", "VENT"),
    ] {
        let correo = e.interno(nombre);
        e.alta(&raiz, &correo, "interno", rol, Some(departamento))
            .await;
        tokens.push(e.entrar(&correo).await);
    }
    let [compras, jefe, mozo, contable, ventas]: [String; 5] =
        tokens.try_into().expect("cinco sesiones");
    let mut proveedores = Vec::new();
    for (n, razon) in [(1, "Suministros Ficticios"), (2, "Mayorista Ficticio")] {
        let alta = pedir(
            e,
            Method::POST,
            "/api/v1/terceros/proveedores",
            &compras,
            Some(json!({
                "razon_social": format!("{}{razon}", e.prefijo),
                "documento_fiscal": dni(73_400_000 + n),
                "email": e.externo(&format!("proveedor{n}")),
                "telefono": "952000100",
                "direccion": direccion(e, n),
            })),
            StatusCode::CREATED,
        )
        .await;
        proveedores.push(id(&alta));
    }
    let almacen = crear_almacen(e, &raiz, ALMACEN, 9).await;
    let mut articulos = Vec::new();
    for (nombre, impuesto, origen) in [
        ("taza", "IVA21", "almacen_propio"),
        ("plato", "IVA10", "almacen_propio"),
        ("vendedor", "IVA21", "vendedor"),
    ] {
        let alta = pedir(
            e,
            Method::POST,
            "/api/v1/catalogo/articulos",
            &compras,
            Some(json!({
                "nombre": format!("{}{nombre}", e.prefijo),
                "precio_venta": importe(1250),
                "impuesto": impuesto,
                "gestiona_stock": true,
                "origen_stock": origen,
            })),
            StatusCode::CREATED,
        )
        .await;
        articulos.push(id(&alta));
    }
    for (articulo, centimos) in [
        (&articulos[0], 499),
        (&articulos[1], 1000),
        (&articulos[2], 300),
    ] {
        let r = e
            .pedir(
                Method::POST,
                &format!("/api/v1/catalogo/articulos/{articulo}/proveedores"),
                Some(&compras),
                Some(json!({ "proveedor_id": proveedores[0], "precio_compra": importe(centimos) })),
            )
            .await;
        assert!(r.status.is_success(), "{}", r.cuerpo);
    }
    let [taza, plato, del_vendedor]: [String; 3] = articulos.try_into().expect("tres artículos");
    let [proveedor, otro_proveedor]: [String; 2] = proveedores.try_into().expect("dos proveedores");
    Montaje {
        raiz,
        compras,
        jefe,
        mozo,
        contable,
        ventas,
        proveedor,
        otro_proveedor,
        almacen,
        taza,
        plato,
        del_vendedor,
    }
}

async fn crear_almacen(e: &Entorno, raiz: &str, codigo: &str, n: u32) -> String {
    let alta = pedir(
        e,
        Method::POST,
        "/api/v1/almacen/almacenes",
        raiz,
        Some(json!({
            "codigo": codigo,
            "nombre": format!("Centro ficticio {n}"),
            "direccion": direccion(e, n),
        })),
        StatusCode::CREATED,
    )
    .await;
    id(&alta)
}

fn nuevo_pedido(m: &Montaje, lineas: Value) -> Value {
    json!({
        "proveedor_id": m.proveedor,
        "almacen_destino_id": m.almacen,
        "lineas": lineas,
    })
}

/// Crea un pedido de compra (taza × 3 y plato × 2) y devuelve su ruta.
async fn pedido(e: &Entorno, m: &Montaje) -> String {
    let alta = pedir(
        e,
        Method::POST,
        PEDIDOS,
        &m.compras,
        Some(nuevo_pedido(
            m,
            json!([
                { "articulo_id": m.taza, "cantidad": 3 },
                { "articulo_id": m.plato, "cantidad": 2 },
            ]),
        )),
        StatusCode::CREATED,
    )
    .await;
    format!("{PEDIDOS}/{}", id(&alta))
}

async fn enviar(e: &Entorno, m: &Montaje, ficha: &str) {
    pedir(
        e,
        Method::POST,
        &format!("{ficha}/enviar"),
        &m.compras,
        None,
        StatusCode::NO_CONTENT,
    )
    .await;
}

fn entrega(albaran: &str, lineas: Value) -> Value {
    json!({ "albaran_proveedor": albaran, "lineas": lineas })
}

async fn existencias(e: &Entorno, m: &Montaje, articulo: &str) -> i64 {
    let r = pedir(
        e,
        Method::GET,
        &format!(
            "/api/v1/almacen/existencias?almacen_id={}&articulo_id={articulo}",
            m.almacen
        ),
        &m.raiz,
        None,
        StatusCode::OK,
    )
    .await;
    r["datos"]
        .as_array()
        .and_then(|d| d.first())
        .map_or(0, |fila| fila["cantidad"].as_i64().unwrap_or(0))
}

fn factura(m: &Montaje, numero: &str, total: i64, impuestos: Value) -> Value {
    json!({
        "proveedor_id": m.proveedor,
        "numero_proveedor": numero,
        "fecha": "2026-12-15",
        "vencimiento": "2027-01-15",
        "total": importe(total),
        "impuestos": impuestos,
    })
}

fn al_21(base: i64, cuota: i64) -> Value {
    json!([{ "porcentaje": 21, "base_cent": base, "cuota_cent": cuota }])
}

fn pago(centimos: i64) -> Value {
    json!({
        "fecha": "2026-12-16",
        "importe": importe(centimos),
        "metodo": "transferencia",
        "referencia": "TRF-FICTICIA",
    })
}

// ---------------------------------------------------------------------------------------------
// B. Repositorio
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn rf113_un_pedido_es_de_un_proveedor_y_un_almacen_con_varias_lineas() {
    // T-COMP-B01
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        let f = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        assert_eq!(f["estado"], "borrador");
        assert_eq!(f["proveedor_id"], m.proveedor.as_str());
        assert_eq!(f["almacen_destino_id"], m.almacen.as_str());
        assert_eq!(f["numero_lineas"], 2);
        assert_eq!(f["unidades"], 5);
        let lineas = f["lineas"].as_array().expect("líneas");
        assert_eq!(lineas[0]["articulo_id"], m.taza.as_str());
        assert_eq!(lineas[1]["articulo_id"], m.plato.as_str());
    })
    .await;
}

#[tokio::test]
async fn rn22_la_linea_copia_el_precio_de_compra_y_el_iva_del_catalogo() {
    // T-COMP-B02
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        let antes = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        assert_eq!(antes["lineas"][0]["precio_unitario"]["centimos"], 499);
        assert_eq!(antes["lineas"][0]["porcentaje_impuesto"], 21.0);
        // Cambian el precio de compra y el impuesto del artículo en el catálogo.
        pedir(
            e,
            Method::PATCH,
            &format!(
                "/api/v1/catalogo/articulos/{}/proveedores/{}",
                m.taza, m.proveedor
            ),
            &m.compras,
            Some(json!({ "precio_compra": importe(650) })),
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::PATCH,
            &format!("/api/v1/catalogo/articulos/{}", m.taza),
            &m.compras,
            Some(json!({ "impuesto": "IVA10" })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let despues = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        assert_eq!(despues["lineas"], antes["lineas"]);
        assert_eq!(despues["importes"], antes["importes"]);
    })
    .await;
}

#[tokio::test]
async fn rn22_el_numero_de_factura_es_unico_por_proveedor() {
    // T-COMP-B03
    probar(async |e| {
        let m = montar(e).await;
        let datos = factura(&m, "F-UNICA", 12_100, al_21(10_000, 2_100));
        pedir(
            e,
            Method::POST,
            FACTURAS,
            &m.contable,
            Some(datos.clone()),
            StatusCode::CREATED,
        )
        .await;
        let r = e
            .pedir(
                Method::POST,
                FACTURAS,
                Some(&m.contable),
                Some(datos.clone()),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        // El mismo número de otro proveedor sí vale.
        let mut otra = datos;
        otra["proveedor_id"] = json!(m.otro_proveedor);
        pedir(
            e,
            Method::POST,
            FACTURAS,
            &m.contable,
            Some(otra),
            StatusCode::CREATED,
        )
        .await;
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// C. Interfaz entre módulos
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn rf31_recibir_en_dos_veces_hace_dos_entradas_en_almacen() {
    // T-COMP-C01
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        enviar(e, &m, &ficha).await;
        let recepciones = format!("{ficha}/recepciones");
        let primera = pedir(
            e,
            Method::POST,
            &recepciones,
            &m.compras,
            Some(entrega("ALB-C01-1", json!([{ "linea": 1, "cantidad": 1 }]))),
            StatusCode::CREATED,
        )
        .await;
        assert_eq!(primera["estado"], "recibido_parcial");
        assert_eq!(existencias(e, &m, &m.taza).await, 1);
        let segunda = pedir(
            e,
            Method::POST,
            &recepciones,
            &m.compras,
            Some(entrega(
                "ALB-C01-2",
                json!([{ "linea": 1, "cantidad": 2 }, { "linea": 2, "cantidad": 2 }]),
            )),
            StatusCode::CREATED,
        )
        .await;
        assert_eq!(segunda["estado"], "recibido");
        assert_eq!(existencias(e, &m, &m.taza).await, 3);
        assert_eq!(existencias(e, &m, &m.plato).await, 2);
        // Cada entrada cita la línea de compra de la que viene.
        let movimientos = pedir(
            e,
            Method::GET,
            &format!(
                "/api/v1/almacen/movimientos?almacen_id={}&articulo_id={}",
                m.almacen, m.taza
            ),
            &m.raiz,
            None,
            StatusCode::OK,
        )
        .await;
        let filas = movimientos["datos"].as_array().expect("movimientos");
        assert_eq!(filas.len(), 2, "{movimientos}");
        for fila in filas {
            assert_eq!(fila["tipo"], "entrada");
            assert_eq!(fila["origen_tipo"], "compra");
            assert!(fila["origen_id"].is_string(), "{fila}");
        }
    })
    .await;
}

#[tokio::test]
async fn rnf08_si_falla_el_almacen_la_recepcion_no_queda_a_medias() {
    // T-COMP-C02
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        enviar(e, &m, &ficha).await;
        // Una ubicación de otro almacén: la segunda línea no puede entrar.
        let otro = crear_almacen(e, &m.raiz, OTRO_ALMACEN, 8).await;
        let hueco = pedir(
            e,
            Method::POST,
            &format!("/api/v1/almacen/almacenes/{otro}/ubicaciones"),
            &m.raiz,
            Some(json!({ "codigo": "Z-01-01", "tipo": "articulos" })),
            StatusCode::CREATED,
        )
        .await;
        let r = e
            .pedir(
                Method::POST,
                &format!("{ficha}/recepciones"),
                Some(&m.compras),
                Some(entrega(
                    "ALB-C02",
                    json!([
                        { "linea": 1, "cantidad": 3 },
                        { "linea": 2, "cantidad": 2, "ubicacion_id": id(&hueco) },
                    ]),
                )),
            )
            .await;
        assert!(r.status.is_client_error(), "{}: {}", r.status, r.cuerpo);
        assert_eq!(existencias(e, &m, &m.taza).await, 0);
        assert_eq!(existencias(e, &m, &m.plato).await, 0);
        let f = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        assert_eq!(f["estado"], "enviado");
        assert_eq!(f["unidades_recibidas"], 0);
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// D. API
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn rf112_un_proveedor_o_un_articulo_de_baja_dan_422_con_el_campo() {
    // T-COMP-D01
    probar(async |e| {
        let m = montar(e).await;
        pedir(
            e,
            Method::DELETE,
            &format!("/api/v1/catalogo/articulos/{}", m.plato),
            &m.compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e
            .pedir(
                Method::POST,
                PEDIDOS,
                Some(&m.compras),
                Some(nuevo_pedido(
                    &m,
                    json!([{ "articulo_id": m.plato, "cantidad": 1 }]),
                )),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("lineas"),
        );
        pedir(
            e,
            Method::DELETE,
            &format!("/api/v1/terceros/proveedores/{}", m.proveedor),
            &m.compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e
            .pedir(
                Method::POST,
                PEDIDOS,
                Some(&m.compras),
                Some(nuevo_pedido(
                    &m,
                    json!([{ "articulo_id": m.taza, "cantidad": 1 }]),
                )),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("proveedor_id"),
        );
    })
    .await;
}

#[tokio::test]
async fn pi120_un_articulo_del_vendedor_no_se_compra() {
    // T-COMP-D02 [PROVISIONAL · PI-120]
    probar(async |e| {
        let m = montar(e).await;
        let r = e
            .pedir(
                Method::POST,
                PEDIDOS,
                Some(&m.compras),
                Some(nuevo_pedido(
                    &m,
                    json!([{ "articulo_id": m.del_vendedor, "cantidad": 1 }]),
                )),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("lineas"),
        );
    })
    .await;
}

#[tokio::test]
async fn rf113_fuera_de_borrador_el_pedido_no_se_edita() {
    // T-COMP-D03
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        enviar(e, &m, &ficha).await;
        let r = e
            .pedir(
                Method::PATCH,
                &ficha,
                Some(&m.compras),
                Some(json!({ "lineas": [{ "articulo_id": m.taza, "cantidad": 1 }] })),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let f = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        assert_eq!(f["unidades"], 5);
    })
    .await;
}

#[tokio::test]
async fn rnf08_recibir_de_mas_da_409_y_no_cambia_nada() {
    // T-COMP-D04
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        enviar(e, &m, &ficha).await;
        let recepciones = format!("{ficha}/recepciones");
        pedir(
            e,
            Method::POST,
            &recepciones,
            &m.compras,
            Some(entrega("ALB-D04-1", json!([{ "linea": 1, "cantidad": 2 }]))),
            StatusCode::CREATED,
        )
        .await;
        let antes = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        // Llegan bien los platos pero sobra una taza: no entra nada.
        let r = e
            .pedir(
                Method::POST,
                &recepciones,
                Some(&m.compras),
                Some(entrega(
                    "ALB-D04-2",
                    json!([{ "linea": 2, "cantidad": 2 }, { "linea": 1, "cantidad": 2 }]),
                )),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let despues = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        assert_eq!(despues, antes);
        assert_eq!(existencias(e, &m, &m.taza).await, 2);
        assert_eq!(existencias(e, &m, &m.plato).await, 0);
    })
    .await;
}

#[tokio::test]
async fn pi98_con_algo_recibido_el_pedido_no_se_cancela() {
    // T-COMP-D05
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        enviar(e, &m, &ficha).await;
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/recepciones"),
            &m.compras,
            Some(entrega("ALB-D05", json!([{ "linea": 1, "cantidad": 1 }]))),
            StatusCode::CREATED,
        )
        .await;
        let r = e
            .pedir(
                Method::POST,
                &format!("{ficha}/cancelar"),
                Some(&m.compras),
                None,
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let f = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        assert_eq!(f["estado"], "recibido_parcial");
    })
    .await;
}

#[tokio::test]
async fn pi101_los_pagos_no_superan_el_total_de_la_factura() {
    // T-COMP-D06
    probar(async |e| {
        let m = montar(e).await;
        let alta = pedir(
            e,
            Method::POST,
            FACTURAS,
            &m.contable,
            Some(factura(&m, "F-D06", 12_100, al_21(10_000, 2_100))),
            StatusCode::CREATED,
        )
        .await;
        let ficha = format!("{FACTURAS}/{}", id(&alta));
        let pagos = format!("{ficha}/pagos");
        pedir(
            e,
            Method::POST,
            &pagos,
            &m.contable,
            Some(pago(10_000)),
            StatusCode::CREATED,
        )
        .await;
        let r = e
            .pedir(Method::POST, &pagos, Some(&m.contable), Some(pago(2_101)))
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let f = pedir(e, Method::GET, &ficha, &m.contable, None, StatusCode::OK).await;
        assert_eq!(f["pagado"]["centimos"], 10_000);
        assert_eq!(f["estado_pago"], "parcial");
        // Lo que falta, exacto, sí se paga.
        pedir(
            e,
            Method::POST,
            &pagos,
            &m.contable,
            Some(pago(2_100)),
            StatusCode::CREATED,
        )
        .await;
        let f = pedir(e, Method::GET, &ficha, &m.contable, None, StatusCode::OK).await;
        assert_eq!(f["estado_pago"], "pagada");
    })
    .await;
}

#[tokio::test]
async fn pi101_el_iva_del_trimestre_cuadra_con_las_facturas() {
    // T-COMP-D07. Un trimestre pasado que no usa ninguna otra prueba (2011, segundo).
    probar(async |e| {
        let m = montar(e).await;
        let ruta = "/api/v1/compras/iva?anio=2011&trimestre=2";
        let tipo = |iva: &Value, porcentaje: f64, campo: &str| {
            iva["tipos"]
                .as_array()
                .and_then(|t| t.iter().find(|x| x["porcentaje"] == porcentaje))
                .map_or(0, |x| x[campo]["centimos"].as_i64().unwrap_or(0))
        };
        let antes = pedir(e, Method::GET, ruta, &m.contable, None, StatusCode::OK).await;
        for (numero, total, impuestos) in [
            ("F-IVA-1", 12_100, al_21(10_000, 2_100)),
            (
                "F-IVA-2",
                17_050,
                json!([
                    { "porcentaje": 21, "base_cent": 5_000, "cuota_cent": 1_050 },
                    { "porcentaje": 10, "base_cent": 10_000, "cuota_cent": 1_000 },
                    { "porcentaje": 4, "base_cent": 0, "cuota_cent": 0 },
                ]),
            ),
        ] {
            let mut datos = factura(&m, numero, total, impuestos);
            datos["fecha"] = json!("2011-05-10");
            datos["vencimiento"] = json!("2011-06-10");
            pedir(
                e,
                Method::POST,
                FACTURAS,
                &m.contable,
                Some(datos),
                StatusCode::CREATED,
            )
            .await;
        }
        // La de otro trimestre no cuenta.
        let mut fuera = factura(&m, "F-IVA-3", 12_100, al_21(10_000, 2_100));
        fuera["fecha"] = json!("2011-07-01");
        fuera["vencimiento"] = json!("2011-08-01");
        pedir(
            e,
            Method::POST,
            FACTURAS,
            &m.contable,
            Some(fuera),
            StatusCode::CREATED,
        )
        .await;
        let despues = pedir(e, Method::GET, ruta, &m.contable, None, StatusCode::OK).await;
        assert_eq!(
            tipo(&despues, 21.0, "base") - tipo(&antes, 21.0, "base"),
            15_000
        );
        assert_eq!(
            tipo(&despues, 21.0, "cuota") - tipo(&antes, 21.0, "cuota"),
            3_150
        );
        assert_eq!(
            tipo(&despues, 10.0, "base") - tipo(&antes, 10.0, "base"),
            10_000
        );
        assert_eq!(
            tipo(&despues, 10.0, "cuota") - tipo(&antes, 10.0, "cuota"),
            1_000
        );
        let total = |iva: &Value, campo: &str| iva[campo].as_i64().unwrap_or(0);
        assert_eq!(
            total(&despues, "base_cent") - total(&antes, "base_cent"),
            25_000
        );
        assert_eq!(
            total(&despues, "cuota_cent") - total(&antes, "cuota_cent"),
            4_150
        );
    })
    .await;
}

#[tokio::test]
async fn pi98_solo_se_elimina_un_borrador_o_un_cancelado_sin_recepciones_ni_facturas() {
    // T-COMP-D08
    probar(async |e| {
        let m = montar(e).await;
        let eliminar = |ficha: &str| format!("{ficha}/eliminar");
        // Enviado: no.
        let enviado = pedido(e, &m).await;
        enviar(e, &m, &enviado).await;
        let r = e
            .pedir(Method::POST, &eliminar(&enviado), Some(&m.jefe), None)
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        // Facturado y luego cancelado: la factura lo cita, así que no se elimina.
        let mut datos = factura(&m, "F-D08", 12_100, al_21(10_000, 2_100));
        datos["pedido_id"] = json!(enviado.rsplit('/').next().expect("id"));
        pedir(
            e,
            Method::POST,
            FACTURAS,
            &m.contable,
            Some(datos),
            StatusCode::CREATED,
        )
        .await;
        let r = e
            .pedir(
                Method::POST,
                &format!("{enviado}/cancelar"),
                Some(&m.compras),
                None,
            )
            .await;
        estado(&r, StatusCode::NO_CONTENT);
        let r = e
            .pedir(Method::POST, &eliminar(&enviado), Some(&m.jefe), None)
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        pedir(e, Method::GET, &enviado, &m.compras, None, StatusCode::OK).await;
        // Borrador: Compras no tiene `compras.pedidos_eliminar`; su jefe sí, y desaparece.
        let borrador = pedido(e, &m).await;
        let r = e
            .pedir(Method::POST, &eliminar(&borrador), Some(&m.compras), None)
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        pedir(
            e,
            Method::POST,
            &eliminar(&borrador),
            &m.jefe,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = e
            .pedir(Method::GET, &borrador, Some(&m.compras), None)
            .await;
        estado(&r, StatusCode::NOT_FOUND);
        // Cancelado sin nada: sí.
        let cancelado = pedido(e, &m).await;
        pedir(
            e,
            Method::POST,
            &format!("{cancelado}/cancelar"),
            &m.compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::POST,
            &eliminar(&cancelado),
            &m.jefe,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// E. Permisos
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn rnf05_cada_ruta_de_compras_pide_sesion_y_ventas_no_entra() {
    // T-COMP-E01 (primera parte): 401 sin sesión y 403 a Ventas en todas las operaciones.
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        let alta = pedir(
            e,
            Method::POST,
            FACTURAS,
            &m.contable,
            Some(factura(&m, "F-E01", 12_100, al_21(10_000, 2_100))),
            StatusCode::CREATED,
        )
        .await;
        let ficha_factura = format!("{FACTURAS}/{}", id(&alta));
        let cuerpo_pedido = nuevo_pedido(&m, json!([{ "articulo_id": m.taza, "cantidad": 1 }]));
        let operaciones = [
            (Method::GET, PEDIDOS.to_owned(), None),
            (Method::POST, PEDIDOS.to_owned(), Some(cuerpo_pedido)),
            (Method::GET, ficha.clone(), None),
            (Method::PATCH, ficha.clone(), Some(json!({ "lineas": [] }))),
            (Method::POST, format!("{ficha}/enviar"), None),
            (Method::POST, format!("{ficha}/confirmar"), None),
            (Method::POST, format!("{ficha}/cancelar"), None),
            (Method::POST, format!("{ficha}/reactivar"), None),
            (Method::POST, format!("{ficha}/eliminar"), None),
            (
                Method::POST,
                format!("{ficha}/recepciones"),
                Some(entrega("ALB", json!([{ "linea": 1, "cantidad": 1 }]))),
            ),
            (Method::GET, FACTURAS.to_owned(), None),
            (
                Method::POST,
                FACTURAS.to_owned(),
                Some(factura(&m, "F-E01-B", 12_100, al_21(10_000, 2_100))),
            ),
            (Method::GET, ficha_factura.clone(), None),
            (
                Method::PUT,
                ficha_factura.clone(),
                Some(factura(&m, "F-E01-C", 12_100, al_21(10_000, 2_100))),
            ),
            (Method::GET, format!("{ficha_factura}/pagos"), None),
            (
                Method::POST,
                format!("{ficha_factura}/pagos"),
                Some(pago(100)),
            ),
            (
                Method::GET,
                "/api/v1/compras/iva?anio=2026&trimestre=4".to_owned(),
                None,
            ),
            (Method::POST, "/api/v1/compras/reposicion".to_owned(), None),
            (Method::GET, "/api/v1/compras/margen".to_owned(), None),
            (
                Method::GET,
                "/api/v1/compras/exportar/facturas".to_owned(),
                None,
            ),
        ];
        for (metodo, ruta, cuerpo) in operaciones {
            let r = e.pedir(metodo.clone(), &ruta, None, cuerpo.clone()).await;
            assert_eq!(
                r.status,
                StatusCode::UNAUTHORIZED,
                "{metodo} {ruta}: {}",
                r.cuerpo
            );
            let r = e
                .pedir(metodo.clone(), &ruta, Some(&m.ventas), cuerpo)
                .await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{metodo} {ruta}: {}",
                r.cuerpo
            );
        }
        // Nada ha cambiado.
        let f = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        assert_eq!(f["estado"], "borrador");
    })
    .await;
}

#[tokio::test]
async fn rnf05_almacen_ve_pero_no_crea_y_contabilidad_registra_pagos() {
    // T-COMP-E01 (segunda parte)
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        pedir(e, Method::GET, PEDIDOS, &m.mozo, None, StatusCode::OK).await;
        pedir(e, Method::GET, &ficha, &m.mozo, None, StatusCode::OK).await;
        let r = e
            .pedir(
                Method::POST,
                PEDIDOS,
                Some(&m.mozo),
                Some(nuevo_pedido(
                    &m,
                    json!([{ "articulo_id": m.taza, "cantidad": 1 }]),
                )),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        // El jefe de Compras sí crea.
        pedir(
            e,
            Method::POST,
            PEDIDOS,
            &m.jefe,
            Some(nuevo_pedido(
                &m,
                json!([{ "articulo_id": m.plato, "cantidad": 1 }]),
            )),
            StatusCode::CREATED,
        )
        .await;
        // Contabilidad registra la factura y su pago; Compras ni lo uno ni lo otro.
        let r = e
            .pedir(
                Method::POST,
                FACTURAS,
                Some(&m.compras),
                Some(factura(&m, "F-E01", 12_100, al_21(10_000, 2_100))),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        let alta = pedir(
            e,
            Method::POST,
            FACTURAS,
            &m.contable,
            Some(factura(&m, "F-E01", 12_100, al_21(10_000, 2_100))),
            StatusCode::CREATED,
        )
        .await;
        let pagos = format!("{FACTURAS}/{}/pagos", id(&alta));
        let r = e
            .pedir(Method::POST, &pagos, Some(&m.compras), Some(pago(1_000)))
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        pedir(
            e,
            Method::POST,
            &pagos,
            &m.contable,
            Some(pago(1_000)),
            StatusCode::CREATED,
        )
        .await;
    })
    .await;
}

#[tokio::test]
async fn rnf05_almacen_aun_no_registra_recepciones() {
    // T-COMP-E02 [PROVISIONAL · D-01]: hoy la recepción pide `compras.pedidos_modificar`. Si el
    // PO decide dar a Almacén un permiso propio, esta prueba cambia a 201.
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        enviar(e, &m, &ficha).await;
        let r = e
            .pedir(
                Method::POST,
                &format!("{ficha}/recepciones"),
                Some(&m.mozo),
                Some(entrega("ALB-E02", json!([{ "linea": 1, "cantidad": 1 }]))),
            )
            .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        assert_eq!(existencias(e, &m, &m.taza).await, 0);
    })
    .await;
}

#[tokio::test]
async fn p05_cada_consulta_de_pagos_queda_en_la_auditoria() {
    // T-COMP-E03
    probar(async |e| {
        let m = montar(e).await;
        let alta = pedir(
            e,
            Method::POST,
            FACTURAS,
            &m.contable,
            Some(factura(&m, "F-E03", 12_100, al_21(10_000, 2_100))),
            StatusCode::CREATED,
        )
        .await;
        let factura_id = id(&alta);
        let pagos = format!("{FACTURAS}/{factura_id}/pagos");
        let consultas = async || -> i64 {
            let (n,): (i64,) = sqlx::query_as(
                "SELECT COUNT(*) FROM nucleo_auditoria WHERE modulo = 'compras' \
                 AND accion = 'consulta' AND entidad_id = ?",
            )
            .bind(&factura_id)
            .fetch_one(&e.pool)
            .await
            .expect("auditoría");
            n
        };
        let antes = consultas().await;
        for _ in 0..2 {
            pedir(e, Method::GET, &pagos, &m.contable, None, StatusCode::OK).await;
        }
        assert_eq!(consultas().await - antes, 2);
    })
    .await;
}

// ---------------------------------------------------------------------------------------------
// F. Auditoría e integridad
// ---------------------------------------------------------------------------------------------

#[tokio::test]
async fn rf106_cada_cambio_de_estado_queda_con_su_usuario_y_su_motivo() {
    // T-COMP-F01
    probar(async |e| {
        let m = montar(e).await;
        let ficha = pedido(e, &m).await;
        let pedido_id = ficha.rsplit('/').next().expect("id").to_owned();
        enviar(e, &m, &ficha).await;
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/confirmar"),
            &m.jefe,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/cancelar?motivo=Proveedor%20sin%20existencias"),
            &m.compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        // T-COMP-A02: reactivar solo desde cancelado, y vuelve a borrador.
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/reactivar"),
            &m.compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let r = pedir(e, Method::GET, &ficha, &m.compras, None, StatusCode::OK).await;
        assert_eq!(r["estado"], "borrador", "{r}");
        let r = e
            .pedir(
                Method::POST,
                &format!("{ficha}/reactivar"),
                Some(&m.compras),
                None,
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let filas: Vec<(Option<u64>, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT a.usuario_id, JSON_VALUE(a.valores_despues, '$.estado'), \
             JSON_VALUE(a.valores_despues, '$.motivo') FROM nucleo_auditoria a \
             WHERE a.modulo = 'compras' AND a.entidad = 'compras_pedido' AND a.entidad_id = ? \
             AND a.resultado = 'ok' AND JSON_VALUE(a.valores_despues, '$.estado') IS NOT NULL \
             ORDER BY a.id",
        )
        .bind(&pedido_id)
        .fetch_all(&e.pool)
        .await
        .expect("auditoría");
        let estados: Vec<&str> = filas.iter().filter_map(|f| f.1.as_deref()).collect();
        assert_eq!(
            estados,
            ["borrador", "enviado", "confirmado", "cancelado", "borrador"],
            "{filas:?}"
        );
        assert!(filas.iter().all(|f| f.0.is_some()), "{filas:?}");
        assert_ne!(filas[1].0, filas[2].0, "el jefe confirma, no quien envía");
        assert_eq!(filas[3].2.as_deref(), Some("Proveedor sin existencias"));
    })
    .await;
}

#[tokio::test]
async fn rnf08_una_factura_con_pagos_no_se_corrige() {
    // T-COMP-F02 [PROVISIONAL · PI-112]: anularla y registrar otra está pendiente (el modelo de
    // datos no tiene estado de factura, D-07); de momento solo se comprueba que no se toca.
    probar(async |e| {
        let m = montar(e).await;
        let alta = pedir(
            e,
            Method::POST,
            FACTURAS,
            &m.contable,
            Some(factura(&m, "F-F02", 12_100, al_21(10_000, 2_100))),
            StatusCode::CREATED,
        )
        .await;
        let ficha = format!("{FACTURAS}/{}", id(&alta));
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/pagos"),
            &m.contable,
            Some(pago(500)),
            StatusCode::CREATED,
        )
        .await;
        let antes = pedir(e, Method::GET, &ficha, &m.contable, None, StatusCode::OK).await;
        let r = e
            .pedir(
                Method::PUT,
                &ficha,
                Some(&m.contable),
                Some(factura(&m, "F-F02-B", 12_100, al_21(10_000, 2_100))),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let despues = pedir(e, Method::GET, &ficha, &m.contable, None, StatusCode::OK).await;
        assert_eq!(despues, antes);
        // Y no hay forma de borrarla.
        let r = e
            .pedir(Method::DELETE, &ficha, Some(&m.contable), None)
            .await;
        estado(&r, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(
            numero(despues["id"].as_str().expect("id")),
            numero(&id(&alta))
        );
    })
    .await;
}
