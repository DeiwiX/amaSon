//! Catálogo HTTP de facturación. Datos ficticios, aislados por prefijo.
//! T-FACT-D11 sigue [PROVISIONAL · PI-15] hasta que envíos ofrezca tarifas.

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::http::{Method, StatusCode};
use chrono::{Datelike, NaiveDate, Utc};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta};
use serde_json::{Value, json};
use tokio::sync::Mutex;

const BASE: &str = "/api/v1/facturacion";
const IVA: &str = "/iva";
const FACTURAS: &str = "/facturas";
const ALBARANES: &str = "/albaranes";
const MIS_FACTURAS: &str = "/mis-facturas";
const PAGOS: &str = "/pagos";
const RECLAMACIONES: &str = "/reclamaciones";

static TURNO: Mutex<()> = Mutex::const_new(());

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(mut e) = qa_comun::preparar("facturacion-casos").await else {
        return;
    };
    e.prefijo = "prueba-facturacion-api-".into();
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
    sqlx::query(
        "DELETE a FROM nucleo_auditoria a
         LEFT JOIN ident_usuario u ON u.id = a.usuario_id
         LEFT JOIN ident_usuario alta ON a.modulo = 'ident' AND a.entidad = 'ident_usuario'
             AND a.usuario_id IS NULL AND a.entidad_id = CAST(alta.id AS CHAR)
         LEFT JOIN terceros_cliente c ON a.modulo = 'facturacion'
             AND JSON_VALUE(a.valores_despues, '$.cliente_id') = c.id
         WHERE u.login LIKE ? OR alta.login LIKE ? OR c.email LIKE ?",
    )
    .bind(&interno)
    .bind(&interno)
    .bind(&externo)
    .execute(&e.pool)
    .await
    .expect("auditoría");

    e.limpiar_facturacion().await;
    sqlx::query(
        "DELETE p FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id
         WHERE c.email LIKE ?",
    )
    .bind(externo)
    .execute(&e.pool)
    .await
    .expect("pedidos");
    sqlx::query("DELETE FROM catalogo_articulo WHERE nombre = ?")
        .bind(format!("{}articulo", e.prefijo))
        .execute(&e.pool)
        .await
        .expect("artículos");
    e.limpiar().await;
}

async fn sesion(e: &Entorno, raiz: &str, rol: &str, dpto: Option<&str>) -> (String, String) {
    let nombre = format!("{rol}-{}", dpto.unwrap_or_default()).to_ascii_lowercase();
    let correo = e.interno(&nombre);
    let tipo = if rol == "CLIENTE" {
        "cliente"
    } else {
        "interno"
    };
    let id = e.alta(raiz, &correo, tipo, rol, dpto).await;
    (id, e.entrar(&correo).await)
}

fn estado(r: &Respuesta, esperado: StatusCode) {
    assert_eq!(r.status, esperado, "{}", r.cuerpo);
}

fn problema(r: &Respuesta, esperado: StatusCode, codigo: &str, campo: Option<&str>) {
    estado(r, esperado);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["status"], esperado.as_u16());
    assert_eq!(r.cuerpo["codigo"], codigo);
    assert_eq!(
        r.cuerpo["type"],
        format!("https://amason.local/problemas/{codigo}")
    );
    assert!(r.cuerpo["title"].is_string());
    assert!(r.cuerpo["detail"].is_string());
    assert_eq!(r.cuerpo["campo"].as_str(), campo, "{}", r.cuerpo);
}

fn id(v: &Value) -> &str {
    v["id"].as_str().expect("id")
}

fn numero(id: &str) -> u64 {
    id.parse().expect("id numérico")
}

async fn cliente(e: &Entorno, raiz: &str, n: u32) -> String {
    e.cliente(raiz, &format!("{}cliente-{n}", e.prefijo), n)
        .await
}

async fn articulo(e: &Entorno, raiz: &str) -> String {
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/catalogo/articulos",
            Some(raiz),
            Some(json!({
                "nombre": format!("{}articulo", e.prefijo),
                "precio_venta": { "centimos": 1000, "moneda": "EUR" },
                "impuesto": "IVA21",
                // Sin stock propio: el albarán no depende de las existencias (QA-25).
                "gestiona_stock": false,
            })),
        )
        .await;
    estado(&r, StatusCode::CREATED);
    id(&r.cuerpo).to_owned()
}

async fn pedido(e: &Entorno, token: &str, cliente: &str, articulo: &str) -> String {
    let direccion: u64 = sqlx::query_scalar(
        "SELECT direccion_id FROM terceros_cliente_direccion WHERE cliente_id = ?",
    )
    .bind(numero(cliente))
    .fetch_one(&e.pool)
    .await
    .expect("dirección");
    let r = e.pedir(Method::POST, "/api/v1/pedidos/pedidos", Some(token), Some(json!({
        "cliente_id": cliente, "canal": "telefono", "direccion_entrega_id": direccion.to_string(),
        "lineas": [{ "articulo_id": articulo, "cantidad": 2 }],
    }))).await;
    estado(&r, StatusCode::CREATED);
    id(&r.cuerpo).to_owned()
}

async fn vincular_usuario(e: &Entorno, cliente: &str, usuario: &str) {
    // Hasta que se vinculen por el registro del portal (PI-68).
    sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
        .bind(numero(usuario))
        .bind(numero(cliente))
        .execute(&e.pool)
        .await
        .expect("vincular cliente ficticio");
}

async fn pedir(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: &str,
    cuerpo: Option<Value>,
) -> Respuesta {
    e.pedir(metodo, &format!("{BASE}{ruta}"), Some(token), cuerpo)
        .await
}

async fn correcta(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: &str,
    cuerpo: Option<Value>,
    esperado: StatusCode,
) -> Value {
    let r = pedir(e, metodo, ruta, token, cuerpo).await;
    assert_eq!(r.status, esperado, "{ruta}: {}", r.cuerpo);
    r.cuerpo
}

fn nueva_salida(pedido: &str, fecha: Option<NaiveDate>, cantidad: u32) -> Value {
    json!({ "pedido_id": pedido, "fecha": fecha, "lineas": [{ "linea": 1, "cantidad": cantidad }] })
}

async fn albaran(
    e: &Entorno,
    token: &str,
    pedido: &str,
    fecha: Option<NaiveDate>,
    cantidad: u32,
) -> String {
    let r = correcta(
        e,
        Method::POST,
        ALBARANES,
        token,
        Some(nueva_salida(pedido, fecha, cantidad)),
        StatusCode::CREATED,
    )
    .await;
    id(&r).to_owned()
}

async fn emitir(e: &Entorno, token: &str, albaranes: &[&str]) -> Value {
    correcta(
        e,
        Method::POST,
        FACTURAS,
        token,
        Some(json!({ "albaranes": albaranes })),
        StatusCode::CREATED,
    )
    .await
}

async fn factura_pendiente(e: &Entorno, raiz: &str, token: &str, cliente: &str) -> Value {
    let articulo = articulo(e, raiz).await;
    let pedido = pedido(e, raiz, cliente, &articulo).await;
    let salida = albaran(e, token, &pedido, None, 2).await;
    emitir(e, token, &[&salida]).await
}

async fn consultar(e: &Entorno, token: &str, ruta: &str) -> Value {
    correcta(e, Method::GET, ruta, token, None, StatusCode::OK).await
}

async fn cobrar(e: &Entorno, token: &str, ficha: &str, importe: Option<i64>) -> Value {
    correcta(
        e,
        Method::POST,
        &format!("{ficha}/cobros"),
        token,
        Some(json!({ "modalidad": "efectivo", "importe_cent": importe })),
        StatusCode::CREATED,
    )
    .await
}

async fn reembolsar(e: &Entorno, token: &str, pago: &str, importe: i64) -> Value {
    correcta(
        e,
        Method::POST,
        &format!("{PAGOS}/{pago}/reembolsos"),
        token,
        Some(json!({ "motivo": "Compensación ficticia", "importe_cent": importe })),
        StatusCode::CREATED,
    )
    .await
}

async fn rectificar(e: &Entorno, token: &str, ficha: &str) -> Value {
    correcta(
        e,
        Method::POST,
        &format!("{ficha}/rectificar"),
        token,
        Some(json!({ "motivo": "Rectificación de prueba" })),
        StatusCode::CREATED,
    )
    .await
}

fn pdf(r: &Respuesta) {
    estado(r, StatusCode::OK);
    assert_eq!(r.tipo(), "application/pdf");
    assert!(
        r.cabeceras["content-disposition"]
            .to_str()
            .expect("cabecera válida")
            .starts_with("attachment;")
    );
    assert!(
        r.cuerpo
            .as_str()
            .expect("contenido del PDF")
            .starts_with("%PDF")
    );
}

#[tokio::test]
async fn rf07_crea_entrega_y_anula_albaranes_y_protege_el_facturado() {
    // T-FACT-D01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let cliente = cliente(e, &raiz, 3101).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = pedido(e, &raiz, &cliente, &articulo).await;
        let id_albaran = albaran(e, &conta, &pedido, None, 2).await;
        let ficha = format!("{ALBARANES}/{id_albaran}");
        let detalle = consultar(e, &conta, &ficha).await;
        assert_eq!(detalle["albaran"]["pedido_id"], pedido);
        assert_eq!(detalle["albaran"]["estado"], "emitido");
        assert_eq!(detalle["lineas"][0]["cantidad"], 2);
        for (accion, esperado) in [("entregar", "entregado"), ("anular", "anulado")] {
            correcta(
                e,
                Method::POST,
                &format!("{ficha}/{accion}"),
                &conta,
                None,
                StatusCode::NO_CONTENT,
            )
            .await;
            assert_eq!(
                consultar(e, &conta, &ficha).await["albaran"]["estado"],
                esperado
            );
        }
        let facturado = albaran(e, &conta, &pedido, None, 2).await;
        let factura = emitir(e, &conta, &[&facturado]).await;
        let ficha = format!("{ALBARANES}/{facturado}");
        let r = pedir(e, Method::POST, &format!("{ficha}/anular"), &conta, None).await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let detalle = consultar(e, &conta, &ficha).await;
        assert_eq!(detalle["albaran"]["factura_id"], id(&factura));
        assert_eq!(detalle["albaran"]["estado"], "emitido");
    })
    .await;
}

#[tokio::test]
async fn rf07_impide_anular_el_albaran_del_pedido_ya_facturado() {
    // T-FACT-D01
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 3141).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = pedido(e, &raiz, &cliente, &articulo).await;
        let cobrado = correcta(
            e,
            Method::POST,
            &format!("/pedidos/{pedido}/cobro"),
            &raiz,
            Some(json!({ "modalidad": "efectivo" })),
            StatusCode::CREATED,
        )
        .await;
        let salida = albaran(e, &raiz, &pedido, None, 2).await;
        let ficha = format!("{ALBARANES}/{salida}");
        let detalle = consultar(e, &raiz, &ficha).await;
        assert_eq!(detalle["albaran"]["factura_id"], id(&cobrado["factura"]));
        let r = pedir(e, Method::POST, &format!("{ficha}/anular"), &raiz, None).await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        assert_eq!(
            consultar(e, &raiz, &ficha).await["albaran"]["estado"],
            "emitido"
        );
    })
    .await;
}

// [PROVISIONAL · PI-112]
#[tokio::test]
async fn pi66_emite_consulta_y_descarga_la_factura_en_pdf() {
    // T-FACT-D02
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 3102).await;
        let factura = factura_pendiente(e, &raiz, &raiz, &cliente).await;
        let ficha = format!("{FACTURAS}/{}", id(&factura));
        let detalle = consultar(e, &raiz, &ficha).await;
        assert_eq!(detalle["factura"]["codigo"], factura["codigo"]);
        assert_eq!(detalle["factura"]["cliente_id"], cliente);
        assert_eq!(detalle["factura"]["total"]["centimos"], 2420);
        assert_eq!(detalle["lineas"][0]["cantidad"], 2);
        assert_eq!(
            detalle["albaranes"]
                .as_array()
                .expect("lista en la respuesta")
                .len(),
            1
        );
        pdf(&pedir(e, Method::GET, &format!("{ficha}/pdf"), &raiz, None).await);
        let r = pedir(
            e,
            Method::GET,
            &format!("{FACTURAS}/{}", u64::MAX),
            &raiz,
            None,
        )
        .await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
        let r = pedir(
            e,
            Method::POST,
            FACTURAS,
            &raiz,
            Some(json!({ "albaranes": [] })),
        )
        .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("albaranes"),
        );
    })
    .await;
}

#[tokio::test]
async fn pi104_la_factura_emitida_no_admite_edicion_ni_borrado() {
    // T-FACT-D03
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 3103).await;
        let factura = factura_pendiente(e, &raiz, &raiz, &cliente).await;
        let ficha = format!("{FACTURAS}/{}", id(&factura));
        let antes = consultar(e, &raiz, &ficha).await;
        for (metodo, cuerpo) in [
            (Method::PATCH, Some(json!({ "total_cent": 1 }))),
            (Method::DELETE, None),
        ] {
            let r = pedir(e, metodo, &ficha, &raiz, cuerpo).await;
            estado(&r, StatusCode::METHOD_NOT_ALLOWED);
        }
        assert_eq!(consultar(e, &raiz, &ficha).await, antes);
    })
    .await;
}

#[tokio::test]
async fn pi104_rectifica_en_serie_r_con_importes_negativos_y_referencia() {
    // T-FACT-A03, T-FACT-D04
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 3104).await;
        let factura = factura_pendiente(e, &raiz, &raiz, &cliente).await;
        let ficha = format!("{FACTURAS}/{}", id(&factura));
        let r = pedir(
            e,
            Method::POST,
            &format!("{ficha}/rectificar"),
            &raiz,
            Some(json!({ "motivo": "" })),
        )
        .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("motivo"),
        );
        let rectificada = rectificar(e, &raiz, &ficha).await;
        let nueva = consultar(e, &raiz, &format!("{FACTURAS}/{}", id(&rectificada))).await;
        assert!(
            nueva["factura"]["serie"]
                .as_str()
                .expect("serie de factura")
                .starts_with('R')
        );
        assert_eq!(nueva["factura"]["tipo"], "rectificativa");
        assert_eq!(nueva["factura"]["rectifica_id"], id(&factura));
        assert_eq!(nueva["rectifica"]["id"], id(&factura));
        assert_eq!(nueva["factura"]["base"]["centimos"], -2000);
        assert_eq!(nueva["factura"]["impuestos"]["centimos"], -420);
        assert_eq!(nueva["factura"]["total"]["centimos"], -2420);
        assert_eq!(nueva["lineas"][0]["base"]["centimos"], -2000);
        assert_eq!(nueva["lineas"][0]["cuota"]["centimos"], -420);
        let original = consultar(e, &raiz, &ficha).await;
        assert_eq!(original["rectificada_por"]["id"], id(&rectificada));
        assert_eq!(original["factura"]["total"]["centimos"], 2420);
        let r = pedir(
            e,
            Method::POST,
            &format!("{ficha}/rectificar"),
            &raiz,
            Some(json!({ "motivo": "Segunda rectificación" })),
        )
        .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
    })
    .await;
}

#[tokio::test]
async fn rf124_cobra_parcial_y_total_sin_exceder_el_pendiente() {
    // T-FACT-A04, T-FACT-D05
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 3105).await;
        let factura = factura_pendiente(e, &raiz, &raiz, &cliente).await;
        let ficha = format!("{FACTURAS}/{}", id(&factura));
        let antes = consultar(e, &raiz, &ficha).await;
        assert_eq!(antes["factura"]["estado_pago"], "pendiente");
        let primer_cobro = cobrar(e, &raiz, &ficha, Some(800)).await;
        let parcial = consultar(e, &raiz, &ficha).await;
        assert_eq!(parcial["factura"]["estado_pago"], "parcial");
        assert_eq!(parcial["factura"]["cobrado"]["centimos"], 800);
        assert_eq!(parcial["factura"]["pendiente"]["centimos"], 1620);

        let r = pedir(
            e,
            Method::POST,
            &format!("{ficha}/cobros"),
            &raiz,
            Some(json!({ "modalidad": "efectivo", "importe_cent": 1621 })),
        )
        .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("importe_cent"),
        );
        assert_eq!(consultar(e, &raiz, &ficha).await, parcial);

        let ultimo_cobro = cobrar(e, &raiz, &ficha, None).await;
        let pagada = consultar(e, &raiz, &ficha).await;
        assert_eq!(pagada["factura"]["estado_pago"], "pagada");
        assert_eq!(pagada["factura"]["pendiente"]["centimos"], 0);
        let cobros = pagada["cobros"].as_array().expect("lista en la respuesta");
        assert_eq!(cobros.len(), 2);
        for (pago, importe) in [(primer_cobro, 800), (ultimo_cobro, 1620)] {
            assert!(
                cobros
                    .iter()
                    .any(|c| c["pago_id"] == id(&pago) && c["importe"]["centimos"] == importe)
            );
        }
    })
    .await;
}

#[tokio::test]
async fn rf85_la_factura_refleja_el_reembolso_del_cobro() {
    // T-FACT-A04
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 3113).await;
        let factura = factura_pendiente(e, &raiz, &raiz, &cliente).await;
        let ficha = format!("{FACTURAS}/{}", id(&factura));
        let pago = cobrar(e, &raiz, &ficha, None).await;
        let reembolso = reembolsar(e, &raiz, id(&pago), 2420).await;
        let detalle = consultar(e, &raiz, &ficha).await;
        assert_eq!(detalle["factura"]["estado_pago"], "reembolsada");
        assert_eq!(detalle["factura"]["reembolsado"]["centimos"], 2420);
        assert_eq!(reembolso["factura_reembolsada"], true);
        assert_eq!(reembolso.get("rectificativa"), Some(&Value::Null));
        assert!(
            detalle["cobros"]
                .as_array()
                .expect("lista en la respuesta")
                .iter()
                .any(|c| c["pago_id"] == id(&reembolso) && c["tipo"] == "reembolso")
        );
    })
    .await;
}

#[tokio::test]
async fn rf127_registra_reembolsos_y_tramita_reclamaciones() {
    // T-FACT-D06
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let cliente = cliente(e, &raiz, 3106).await;
        let factura = factura_pendiente(e, &raiz, &conta, &cliente).await;
        let ficha = format!("{FACTURAS}/{}", id(&factura));
        let pago = cobrar(e, &conta, &ficha, None).await;
        let reembolso = reembolsar(e, &conta, id(&pago), 500).await;
        let r = consultar(
            e,
            &conta,
            &format!("{PAGOS}?cliente_id={cliente}&tipo=reembolso"),
        )
        .await;
        assert_eq!(r["total"], 1);
        let fila = &r["datos"][0];
        assert_eq!(fila["id"], id(&reembolso));
        assert_eq!(fila["pago_original_id"], id(&pago));
        assert_eq!(fila["tipo"], "reembolso");
        assert_eq!(fila["estado"], "confirmado");
        assert_eq!(fila["importe"]["centimos"], 500);

        let alta = correcta(
            e,
            Method::POST,
            RECLAMACIONES,
            &conta,
            Some(json!({
                "cliente_id": cliente, "factura_id": id(&factura), "tipo": "reembolso",
                "descripcion": "Consulta ficticia sobre un reembolso",
            })),
            StatusCode::CREATED,
        )
        .await;
        assert_eq!(alta["estado"], "abierta");
        assert_eq!(alta["factura_id"], id(&factura));
        let ruta = format!("{RECLAMACIONES}/{}/estado", id(&alta));
        let revision = correcta(
            e,
            Method::POST,
            &ruta,
            &conta,
            Some(json!({ "estado": "en_revision" })),
            StatusCode::OK,
        )
        .await;
        assert_eq!(revision["estado"], "en_revision");
        let r = pedir(
            e,
            Method::POST,
            &ruta,
            &conta,
            Some(json!({ "estado": "resuelta" })),
        )
        .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("resolucion"),
        );
        let cierre = correcta(
            e,
            Method::POST,
            &ruta,
            &conta,
            Some(json!({ "estado": "resuelta", "resolucion": "Reembolso verificado" })),
            StatusCode::OK,
        )
        .await;
        assert_eq!(cierre["estado"], "resuelta");
        assert_eq!(cierre["resolucion"], "Reembolso verificado");
        assert!(cierre["resuelta_en"].is_string());
        let r = consultar(
            e,
            &conta,
            &format!("{RECLAMACIONES}?cliente_id={cliente}&estado=resuelta"),
        )
        .await;
        assert_eq!(r["total"], 1);
        assert_eq!(r["datos"][0]["id"], id(&alta));
        let r = pedir(
            e,
            Method::POST,
            &ruta,
            &conta,
            Some(json!({ "estado": "en_revision" })),
        )
        .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let segunda = correcta(
            e,
            Method::POST,
            RECLAMACIONES,
            &conta,
            Some(json!({
                "cliente_id": cliente, "factura_id": id(&factura), "tipo": "reclamacion",
                "descripcion": "Segunda reclamación ficticia",
            })),
            StatusCode::CREATED,
        )
        .await;
        let rechazada = correcta(
            e,
            Method::POST,
            &format!("{RECLAMACIONES}/{}/estado", id(&segunda)),
            &conta,
            Some(json!({ "estado": "rechazada", "resolucion": "Solicitud duplicada" })),
            StatusCode::OK,
        )
        .await;
        assert_eq!(rechazada["estado"], "rechazada");
        assert!(rechazada["resuelta_en"].is_string());
    })
    .await;
}

#[tokio::test]
async fn pi66_el_cobro_de_un_cliente_acumulado_espera_al_cierre() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let cliente = cliente(e, &raiz, 3142).await;
        correcta(
            e,
            Method::PATCH,
            &format!("/clientes/{cliente}/condiciones"),
            &raiz,
            Some(json!({
                "modalidad_pago": "acumulado",
                "periodo_facturacion": "mensual",
                "dia_cobro": 15,
            })),
            StatusCode::OK,
        )
        .await;
        let articulo = articulo(e, &raiz).await;
        let pedido = pedido(e, &raiz, &cliente, &articulo).await;
        let hasta = Utc::now()
            .date_naive()
            .with_day(1)
            .expect("inicio de mes")
            .pred_opt()
            .expect("fin del mes anterior");
        let salida = albaran(e, &conta, &pedido, Some(hasta), 2).await;
        let ficha_albaran = format!("{ALBARANES}/{salida}");
        let ruta_cobro = format!("/pedidos/{pedido}/cobro");
        let datos = json!({ "modalidad": "efectivo" });
        let cobrado = correcta(
            e,
            Method::POST,
            &ruta_cobro,
            &conta,
            Some(datos.clone()),
            StatusCode::CREATED,
        )
        .await;
        assert_eq!(cobrado.get("factura"), Some(&Value::Null));
        let pago_id = cobrado["pago_id"].as_str().expect("id del cobro a cuenta");
        let registro: (u64, i64) = sqlx::query_as(
            "SELECT p.pedido_id, (SELECT COUNT(*) FROM facturacion_pago_aplicacion a
              WHERE a.pago_id = p.id)
             FROM facturacion_pago p WHERE p.id = ?",
        )
        .bind(numero(pago_id))
        .fetch_one(&e.pool)
        .await
        .expect("cobro a cuenta asociado al pedido");
        assert_eq!(registro, (numero(&pedido), 0));
        assert_eq!(
            consultar(e, &conta, &format!("{FACTURAS}?cliente_id={cliente}")).await["total"],
            0
        );
        assert_eq!(
            consultar(e, &conta, &ficha_albaran).await["albaran"]["factura_id"],
            Value::Null
        );
        let r = pedir(e, Method::POST, &ruta_cobro, &conta, Some(datos)).await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        assert_eq!(r.cuerpo["detail"], "conflicto: el pedido ya está cobrado");

        let cierre = correcta(
            e,
            Method::POST,
            &format!("{FACTURAS}/cierre"),
            &conta,
            None,
            StatusCode::OK,
        )
        .await;
        let emitidas: Vec<_> = cierre["emitidas"]
            .as_array()
            .expect("facturas emitidas")
            .iter()
            .filter(|f| f["cliente_id"] == cliente)
            .collect();
        assert_eq!(emitidas.len(), 1, "{cierre}");
        let factura_id = id(emitidas[0]);
        let detalle = consultar(e, &conta, &format!("{FACTURAS}/{factura_id}")).await;
        assert_eq!(detalle["factura"]["periodo_hasta"], hasta.to_string());
        let fecha_emision = detalle["factura"]["fecha_emision"]
            .as_str()
            .expect("fecha de emisión")
            .parse::<NaiveDate>()
            .expect("fecha ISO");
        assert!(fecha_emision > hasta);
        assert_eq!(detalle["albaranes"].as_array().expect("albaranes").len(), 1);
        assert_eq!(detalle["albaranes"][0]["id"], salida);
        assert_eq!(detalle["factura"]["estado_pago"], "pagada");
        assert_eq!(detalle["factura"]["pendiente"]["centimos"], 0);
        assert_eq!(
            detalle["cobros"]
                .as_array()
                .expect("cobros aplicados")
                .len(),
            1
        );
        assert_eq!(detalle["cobros"][0]["pago_id"], pago_id);
        assert_eq!(detalle["cobros"][0]["importe"]["centimos"], 2420);
    })
    .await;
}

#[tokio::test]
async fn rn23_cerrar_el_periodo_dos_veces_no_duplica_la_factura() {
    // T-FACT-D07
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let cliente = cliente(e, &raiz, 3107).await;
        correcta(e, Method::PATCH, &format!("/clientes/{cliente}/condiciones"), &raiz,
            Some(json!({ "modalidad_pago": "acumulado", "periodo_facturacion": "mensual", "dia_cobro": 15 })),
            StatusCode::OK).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = pedido(e, &raiz, &cliente, &articulo).await;
        let hoy = Utc::now().date_naive();
        let hasta = hoy.with_day(1).expect("inicio de mes").pred_opt().expect("fin del mes anterior");
        let anterior = albaran(e, &conta, &pedido, Some(hasta), 1).await;
        let actual = albaran(e, &conta, &pedido, Some(hoy), 1).await;
        let ruta = format!("{FACTURAS}/cierre");
        let primero = correcta(e, Method::POST, &ruta, &conta, None, StatusCode::OK).await;
        assert!(!primero["errores"].as_array().expect("lista en la respuesta").iter().any(|x| x["cliente_id"] == cliente));
        let emitidas: Vec<_> = primero["emitidas"].as_array().expect("lista en la respuesta").iter()
            .filter(|f| f["cliente_id"] == cliente).collect();
        assert_eq!(emitidas.len(), 1);
        let ficha = format!("{FACTURAS}/{}", id(emitidas[0]));
        let detalle = consultar(e, &conta, &ficha).await;
        assert_eq!(detalle["factura"]["periodo_hasta"], hasta.to_string());
        assert_eq!(detalle["albaranes"].as_array().expect("lista en la respuesta").len(), 1);
        assert_eq!(detalle["albaranes"][0]["id"], anterior);
        assert_eq!(consultar(e, &conta, &format!("{ALBARANES}/{actual}")).await["albaran"]["factura_id"], Value::Null);
        let segundo = correcta(e, Method::POST, &ruta, &conta, None, StatusCode::OK).await;
        assert!(!segundo["emitidas"].as_array().expect("lista en la respuesta").iter().any(|f| f["cliente_id"] == cliente));
        assert_eq!(consultar(e, &conta, &format!("{FACTURAS}?cliente_id={cliente}")).await["total"], 1);
    }).await;
}

// [PROVISIONAL · PI-112]
#[tokio::test]
async fn rf71_el_cliente_consulta_descarga_y_paga_solo_sus_facturas() {
    // T-FACT-D08
    probar(async |e| {
        let raiz = e.raiz().await;
        let propio = cliente(e, &raiz, 3108).await;
        let ajeno = cliente(e, &raiz, 3118).await;
        let (usuario, portal) = sesion(e, &raiz, "CLIENTE", None).await;
        vincular_usuario(e, &propio, &usuario).await;
        let articulo = articulo(e, &raiz).await;
        let mut ids = Vec::new();
        for cliente in [&propio, &ajeno] {
            let pedido = pedido(e, &raiz, cliente, &articulo).await;
            let salida = albaran(e, &raiz, &pedido, None, 2).await;
            ids.push(id(&emitir(e, &raiz, &[&salida]).await).to_owned());
        }
        let lista = consultar(e, &portal, MIS_FACTURAS).await;
        assert_eq!(lista["total"], 1);
        assert_eq!(lista["datos"][0]["id"], ids[0]);
        let mia = format!("{MIS_FACTURAS}/{}", ids[0]);
        let otra = format!("{MIS_FACTURAS}/{}", ids[1]);
        for (metodo, ruta) in [
            (Method::GET, otra.clone()),
            (Method::GET, format!("{otra}/pdf")),
            (Method::POST, format!("{otra}/pagar")),
        ] {
            let r = pedir(e, metodo, &ruta, &portal, None).await;
            problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
        }
        assert_eq!(
            consultar(e, &portal, &mia).await["factura"]["estado_pago"],
            "pendiente"
        );
        pdf(&pedir(e, Method::GET, &format!("{mia}/pdf"), &portal, None).await);
        let pago = correcta(
            e,
            Method::POST,
            &format!("{mia}/pagar"),
            &portal,
            None,
            StatusCode::CREATED,
        )
        .await;
        let despues = consultar(e, &portal, &mia).await;
        assert_eq!(despues["factura"]["estado_pago"], "pagada");
        assert_eq!(despues["cobros"], json!([]));
        assert!(despues["factura"].get("reembolsado").is_none());
        let factura_de_gestion = format!("{FACTURAS}/{}", ids[0]);
        let detalle = consultar(e, &raiz, &factura_de_gestion).await;
        assert_eq!(detalle["cobros"][0]["pago_id"], id(&pago));
        assert_eq!(detalle["cobros"][0]["modalidad"], "tarjeta");
        assert_eq!(
            consultar(e, &raiz, &format!("{FACTURAS}/{}", ids[1])).await["factura"]["estado_pago"],
            "pendiente"
        );
    })
    .await;
}

#[tokio::test]
async fn rf85_filtra_facturas_pagadas_y_pendientes() {
    // T-FACT-D09
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 3109).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = pedido(e, &raiz, &cliente, &articulo).await;
        let primera = albaran(e, &raiz, &pedido, None, 1).await;
        let segunda = albaran(e, &raiz, &pedido, None, 1).await;
        let pagada = emitir(e, &raiz, &[&primera]).await;
        let pendiente = emitir(e, &raiz, &[&segunda]).await;
        cobrar(e, &raiz, &format!("{FACTURAS}/{}", id(&pagada)), None).await;
        for (filtro, factura) in [("pagada", &pagada), ("pendiente", &pendiente)] {
            let r = consultar(
                e,
                &raiz,
                &format!("{FACTURAS}?cliente_id={cliente}&estado_pago={filtro}"),
            )
            .await;
            assert_eq!(r["total"], 1);
            assert_eq!(r["datos"][0]["id"], id(factura));
            assert_eq!(r["datos"][0]["estado_pago"], filtro);
        }
        let r = pedir(
            e,
            Method::GET,
            &format!("{FACTURAS}?estado_pago=otro"),
            &raiz,
            None,
        )
        .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("estado_pago"),
        );
    })
    .await;
}

#[tokio::test]
async fn pi64_consulta_y_cambia_las_condiciones_de_cobro() {
    // T-FACT-D10
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let cliente = cliente(e, &raiz, 3110).await;
        let ruta = format!("/clientes/{cliente}/condiciones");
        let antes = consultar(e, &conta, &ruta).await;
        assert_eq!(antes["cliente_id"], cliente);
        assert_eq!(antes["periodo_facturacion"], "por_envio");
        let cambio = json!({
            "modalidad_pago": "acumulado", "periodo_facturacion": "trimestral",
            "vencimiento_dias": 45, "dia_cobro": 15,
        });
        let r = correcta(
            e,
            Method::PATCH,
            &ruta,
            &raiz,
            Some(cambio.clone()),
            StatusCode::OK,
        )
        .await;
        for campo in [
            "modalidad_pago",
            "periodo_facturacion",
            "vencimiento_dias",
            "dia_cobro",
        ] {
            assert_eq!(r[campo], cambio[campo], "{campo}");
        }
        assert!(r["acumulado_autorizado_por"].is_string());
        assert_eq!(consultar(e, &conta, &ruta).await, r);
        let r = pedir(
            e,
            Method::PATCH,
            &ruta,
            &raiz,
            Some(json!({ "periodo_facturacion": "cuatrimestral" })),
        )
        .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("periodo_facturacion"),
        );
    })
    .await;
}

// [PROVISIONAL · PI-15]
#[test]
#[ignore = "PI-15: sin tarifas de envio"]
fn rf83_paga_envios_y_transporte_de_devoluciones() {
    // T-FACT-D11
    todo!("Crear y pagar las órdenes de envío y devolución cuando exista la API de tarifas.");
}

#[tokio::test]
async fn p09_ventas_consulta_los_albaranes_de_sus_pedidos_sin_gestionarlos() {
    // T-FACT-E01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, ventas) = sesion(e, &raiz, "VENTAS", Some("VENT")).await;
        let (_, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let cliente = cliente(e, &raiz, 3121).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = pedido(e, &ventas, &cliente, &articulo).await;
        let salida = albaran(e, &conta, &pedido, None, 1).await;
        let ficha = format!("{ALBARANES}/{salida}");
        let lista = consultar(e, &ventas, &format!("{ALBARANES}?pedido_id={pedido}")).await;
        assert_eq!(lista["total"], 1);
        assert_eq!(lista["datos"][0]["id"], salida);
        assert_eq!(
            consultar(e, &ventas, &ficha).await["albaran"]["pedido_id"],
            pedido
        );
        let r = pedir(
            e,
            Method::POST,
            ALBARANES,
            &ventas,
            Some(nueva_salida(&pedido, None, 1)),
        )
        .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        for accion in ["entregar", "anular"] {
            let r = pedir(e, Method::POST, &format!("{ficha}/{accion}"), &ventas, None).await;
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        }
        assert_eq!(
            consultar(e, &conta, &ficha).await["albaran"]["estado"],
            "emitido"
        );
        assert_eq!(
            consultar(e, &conta, &format!("{ALBARANES}?pedido_id={pedido}")).await["total"],
            1
        );
    })
    .await;
}

// [PROVISIONAL · PI-112] Descarga del PDF.
#[tokio::test]
async fn rnf05_contabilidad_gestiona_albaranes_y_facturas() {
    // T-FACT-E02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let cliente = cliente(e, &raiz, 3122).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = pedido(e, &raiz, &cliente, &articulo).await;
        let salida = albaran(e, &conta, &pedido, None, 1).await;
        let ficha_albaran = format!("{ALBARANES}/{salida}");
        correcta(
            e,
            Method::POST,
            &format!("{ficha_albaran}/entregar"),
            &conta,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        assert_eq!(
            consultar(e, &conta, &ficha_albaran).await["albaran"]["estado"],
            "entregado"
        );

        let factura = emitir(e, &conta, &[&salida]).await;
        let ficha_factura = format!("{FACTURAS}/{}", id(&factura));
        assert_eq!(
            consultar(e, &conta, &format!("{FACTURAS}?cliente_id={cliente}")).await["total"],
            1
        );
        assert_eq!(
            consultar(e, &conta, &ficha_factura).await["albaranes"][0]["id"],
            salida
        );
        pdf(&pedir(
            e,
            Method::GET,
            &format!("{ficha_factura}/pdf"),
            &conta,
            None,
        )
        .await);
        assert!(
            consultar(e, &conta, &format!("{IVA}?anio={}", Utc::now().year()))
                .await
                .is_array()
        );
        rectificar(e, &conta, &ficha_factura).await;
    })
    .await;
}

// Se usan recursos existentes para que el 404 no oculte una comprobación de permisos.
#[tokio::test]
async fn rnf05_todas_las_rutas_exigen_sesion_y_permiso() {
    // T-FACT-E02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, compras) = sesion(e, &raiz, "COMPRAS", Some("COMP")).await;
        let cliente = cliente(e, &raiz, 3132).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = pedido(e, &raiz, &cliente, &articulo).await;
        let salida = albaran(e, &raiz, &pedido, None, 1).await;
        let factura = emitir(e, &raiz, &[&salida]).await;
        let factura_id = id(&factura);
        let ficha = format!("{FACTURAS}/{factura_id}");
        let pago = cobrar(e, &raiz, &ficha, Some(100)).await;
        let pago_id = id(&pago);
        let reclamacion = json!({
            "cliente_id": cliente, "factura_id": factura_id, "tipo": "reclamacion",
            "descripcion": "Consulta ficticia",
        });
        let creada = correcta(
            e,
            Method::POST,
            RECLAMACIONES,
            &raiz,
            Some(reclamacion.clone()),
            StatusCode::CREATED,
        )
        .await;
        let reclamacion_id = id(&creada);
        let otra_salida = albaran(e, &raiz, &pedido, None, 1).await;
        let rutas = [
            (Method::GET, FACTURAS.to_owned(), None),
            (
                Method::POST,
                FACTURAS.to_owned(),
                Some(json!({ "albaranes": [otra_salida] })),
            ),
            (Method::POST, format!("{FACTURAS}/cierre"), None),
            (Method::GET, ficha.clone(), None),
            (Method::GET, format!("{ficha}/pdf"), None),
            (
                Method::POST,
                format!("{ficha}/rectificar"),
                Some(json!({ "motivo": "Prueba" })),
            ),
            (
                Method::POST,
                format!("{ficha}/cobros"),
                Some(json!({ "modalidad": "efectivo" })),
            ),
            (
                Method::GET,
                format!("{IVA}?anio={}", Utc::now().year()),
                None,
            ),
            (Method::GET, ALBARANES.to_owned(), None),
            (
                Method::POST,
                ALBARANES.to_owned(),
                Some(nueva_salida(&pedido, None, 1)),
            ),
            (Method::GET, format!("{ALBARANES}/{otra_salida}"), None),
            (
                Method::POST,
                format!("{ALBARANES}/{otra_salida}/entregar"),
                None,
            ),
            (
                Method::POST,
                format!("{ALBARANES}/{otra_salida}/anular"),
                None,
            ),
            (
                Method::POST,
                format!("/pedidos/{pedido}/cobro"),
                Some(json!({ "modalidad": "efectivo" })),
            ),
            (Method::GET, PAGOS.to_owned(), None),
            (
                Method::POST,
                format!("{PAGOS}/{pago_id}/reembolsos"),
                Some(json!({ "motivo": "Prueba" })),
            ),
            (
                Method::GET,
                format!("/clientes/{cliente}/condiciones"),
                None,
            ),
            (
                Method::PATCH,
                format!("/clientes/{cliente}/condiciones"),
                Some(json!({ "vencimiento_dias": 45 })),
            ),
            (Method::GET, RECLAMACIONES.to_owned(), None),
            (Method::POST, RECLAMACIONES.to_owned(), Some(reclamacion)),
            (
                Method::POST,
                format!("{RECLAMACIONES}/{reclamacion_id}/estado"),
                Some(json!({ "estado": "en_revision" })),
            ),
            (Method::GET, MIS_FACTURAS.to_owned(), None),
            (Method::GET, format!("{MIS_FACTURAS}/{factura_id}"), None),
            (
                Method::GET,
                format!("{MIS_FACTURAS}/{factura_id}/pdf"),
                None,
            ),
            (
                Method::POST,
                format!("{MIS_FACTURAS}/{factura_id}/pagar"),
                None,
            ),
        ];
        for (metodo, ruta, cuerpo) in rutas {
            let ruta = format!("{BASE}{ruta}");
            for (token, esperado, codigo) in [
                (None, StatusCode::UNAUTHORIZED, "no_autenticado"),
                (Some(compras.as_str()), StatusCode::FORBIDDEN, "prohibido"),
            ] {
                let r = e.pedir(metodo.clone(), &ruta, token, cuerpo.clone()).await;
                assert_eq!(r.status, esperado, "{metodo} {ruta}: {}", r.cuerpo);
                problema(&r, esperado, codigo, None);
            }
        }
    })
    .await;
}

#[tokio::test]
async fn p17_solo_los_roles_autorizados_cambian_condiciones_de_cobro() {
    // T-FACT-E03
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 3123).await;
        let ruta = format!("/clientes/{cliente}/condiciones");
        for (rol, departamento) in [
            ("ADMINISTRATIVO", "ADM"),
            ("CONTABILIDAD", "CONT"),
            ("VENTAS", "VENT"),
            ("JEFE_DEPTO", "LOG"),
        ] {
            let (_, token) = sesion(e, &raiz, rol, Some(departamento)).await;
            let r = pedir(
                e,
                Method::PATCH,
                &ruta,
                &token,
                Some(json!({ "vencimiento_dias": 99 })),
            )
            .await;
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        }
        assert_ne!(consultar(e, &raiz, &ruta).await["vencimiento_dias"], 99);
        let mut autorizados = vec![raiz.clone()];
        for (rol, departamento) in [
            ("ADMIN", "ADM"),
            ("JEFE_DEPTO", "CONT"),
            ("JEFE_DEPTO", "VENT"),
        ] {
            autorizados.push(sesion(e, &raiz, rol, Some(departamento)).await.1);
        }
        for (token, dias) in autorizados.iter().zip([31, 32, 33, 34]) {
            let r = correcta(
                e,
                Method::PATCH,
                &ruta,
                token,
                Some(json!({ "vencimiento_dias": dias })),
                StatusCode::OK,
            )
            .await;
            assert_eq!(r["vencimiento_dias"], dias);
            assert_eq!(consultar(e, &raiz, &ruta).await["vencimiento_dias"], dias);
        }
    })
    .await;
}

#[tokio::test]
async fn p05_listar_pagos_exige_permiso_sensible_y_deja_auditoria() {
    // T-FACT-E04
    probar(async |e| {
        let raiz = e.raiz().await;
        let (actor, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let (_, administrativo) = sesion(e, &raiz, "ADMINISTRATIVO", Some("ADM")).await;
        let cliente = cliente(e, &raiz, 3124).await;
        let factura = factura_pendiente(e, &raiz, &conta, &cliente).await;
        let pago = cobrar(e, &conta, &format!("{FACTURAS}/{}", id(&factura)), None).await;
        let ruta = format!("{PAGOS}?cliente_id={cliente}");
        let r = pedir(e, Method::GET, &ruta, &administrativo, None).await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        let lista = consultar(e, &conta, &ruta).await;
        assert_eq!(lista["total"], 1);
        assert_eq!(lista["datos"][0]["id"], id(&pago));

        let ruta = "/api/v1/ident/auditoria?modulo=facturacion&entidad=facturacion_pago&entidad_id=0&resultado=ok";
        let r = e.pedir(Method::GET, ruta, Some(&raiz), None).await;
        estado(&r, StatusCode::OK);
        let apuntes = r.cuerpo["datos"].as_array().expect("auditoría de consulta");
        assert!(apuntes.iter().any(|a| a["usuario"]["id"] == actor
            && a["accion"] == "consulta"
            && a["valores_despues"]["cliente_id"] == numero(&cliente)
            && a["valores_despues"]["resultados"] == 1));
    }).await;
}

#[tokio::test]
async fn p05_el_detalle_de_factura_reserva_datos_de_pago_al_permiso_sensible() {
    // T-FACT-E04
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, administrativo) = sesion(e, &raiz, "ADMINISTRATIVO", Some("ADM")).await;
        let cliente = cliente(e, &raiz, 3134).await;
        let factura = factura_pendiente(e, &raiz, &raiz, &cliente).await;
        let ficha = format!("{FACTURAS}/{}", id(&factura));
        let pago = cobrar(e, &raiz, &ficha, None).await;
        reembolsar(e, &raiz, id(&pago), 100).await;
        let r = pedir(e, Method::GET, &ficha, &administrativo, None).await;
        estado(&r, StatusCode::OK);
        assert_eq!(r.cuerpo["cobros"], json!([]));
        assert_eq!(r.cuerpo["rectificativas_parciales"], json!([]));
        assert!(r.cuerpo["factura"].get("reembolsado").is_none());

        let detalle = consultar(e, &raiz, &ficha).await;
        assert_eq!(detalle["factura"]["reembolsado"]["centimos"], 100);
        let rectificativas = detalle["rectificativas_parciales"]
            .as_array()
            .expect("rectificativas parciales");
        assert_eq!(rectificativas.len(), 1);
        let cobros = detalle["cobros"].as_array().expect("cobros y reembolsos");
        assert!(cobros.iter().any(|c| c["tipo"] == "reembolso"));
        let ruta = "/api/v1/ident/auditoria?modulo=facturacion&entidad=facturacion_pago\
                    &entidad_id=0&resultado=ok";
        let auditoria = e.pedir(Method::GET, ruta, Some(&raiz), None).await;
        estado(&auditoria, StatusCode::OK);
        let apuntes = auditoria.cuerpo["datos"]
            .as_array()
            .expect("lista de auditoría");
        assert!(apuntes.iter().any(|a| {
            a["accion"] == "consulta"
                && a["valores_despues"]["factura_id"] == numero(id(&factura))
                && a["valores_despues"]["resultados"] == 2
        }));
    })
    .await;
}

#[tokio::test]
async fn rf106_audita_emision_cobro_reembolso_y_rectificacion_con_su_actor() {
    // T-FACT-F01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (actor, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let cliente = cliente(e, &raiz, 3131).await;
        let factura = factura_pendiente(e, &raiz, &conta, &cliente).await;
        let ficha = format!("{FACTURAS}/{}", id(&factura));
        let pago = cobrar(e, &conta, &ficha, None).await;
        let reembolso = reembolsar(e, &conta, id(&pago), 100).await;
        // Un reembolso parcial ya emite su rectificativa (PI-104), así que la rectificación a
        // mano se prueba con otra factura del mismo cliente.
        let otra = factura_pendiente(e, &raiz, &conta, &cliente).await;
        let otra_ficha = format!("{FACTURAS}/{}", id(&otra));
        let rectificativa = rectificar(e, &conta, &otra_ficha).await;

        for (entidad, clave, accion, campo, valor) in [
            ("facturacion_factura", id(&factura), "alta", "codigo", factura["codigo"].clone()),
            ("facturacion_pago", id(&pago), "alta", "tipo", json!("cobro")),
            ("facturacion_pago", id(&reembolso), "alta", "reembolso_de", json!(numero(id(&pago)))),
            ("facturacion_factura", id(&rectificativa), "alta", "rectifica_id", json!(numero(id(&otra)))),
            ("facturacion_factura", id(&otra), "modificacion", "rectificada_por", rectificativa["codigo"].clone()),
        ] {
            let ruta = format!("/api/v1/ident/auditoria?modulo=facturacion&entidad={entidad}&entidad_id={clave}&resultado=ok");
            let r = e.pedir(Method::GET, &ruta, Some(&raiz), None).await;
            estado(&r, StatusCode::OK);
            let apuntes = r.cuerpo["datos"].as_array().expect("apuntes de auditoría");
            assert!(apuntes.iter().any(|a| a["accion"] == accion
                && a["usuario"]["id"] == actor
                && a["valores_despues"][campo] == valor), "{entidad}/{clave}: {apuntes:?}");
        }
    }).await;
}

#[tokio::test]
async fn rnf08_un_fallo_despues_de_emitir_revierte_factura_y_numero() {
    // T-FACT-F02
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 3133).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = pedido(e, &raiz, &cliente, &articulo).await;
        let salida = albaran(e, &raiz, &pedido, None, 2).await;
        let serie = format!("A{}", Utc::now().year());
        let obtener_maximo = async || {
            sqlx::query_scalar::<_, Option<u32>>(
                "SELECT MAX(numero) FROM facturacion_factura WHERE serie = ?",
            )
            .bind(&serie)
            .fetch_one(&e.pool)
            .await
            .expect("último número de factura")
        };
        let antes = obtener_maximo().await;

        // El cobro emite la cabecera y las líneas antes de validar la referencia.
        // Mezclar albaranes de dos clientes falla antes de asignar el número.
        let ruta = format!("/pedidos/{pedido}/cobro");
        let r = pedir(
            e,
            Method::POST,
            &ruta,
            &raiz,
            Some(json!({
                "modalidad": "efectivo", "referencia": "X".repeat(65),
            })),
        )
        .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("referencia"),
        );
        assert_eq!(obtener_maximo().await, antes);
        assert_eq!(
            consultar(e, &raiz, &format!("{FACTURAS}?cliente_id={cliente}")).await["total"],
            0
        );
        assert_eq!(
            consultar(e, &raiz, &format!("{PAGOS}?cliente_id={cliente}")).await["total"],
            0
        );
        let salida = consultar(e, &raiz, &format!("{ALBARANES}/{salida}")).await;
        assert_eq!(salida["albaran"]["factura_id"], Value::Null);

        let r = correcta(
            e,
            Method::POST,
            &ruta,
            &raiz,
            Some(json!({ "modalidad": "efectivo" })),
            StatusCode::CREATED,
        )
        .await;
        let ficha = format!("{FACTURAS}/{}", id(&r["factura"]));
        let factura = consultar(e, &raiz, &ficha).await;
        assert_eq!(factura["factura"]["serie"], serie);
        assert_eq!(factura["factura"]["numero"], antes.unwrap_or(0) + 1);
        assert_eq!(factura["factura"]["pedido_id"], pedido);
    })
    .await;
}
