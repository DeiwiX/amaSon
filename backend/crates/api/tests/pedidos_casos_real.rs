//! Catálogo HTTP de Pedidos. Datos ficticios, aislados por prefijo (RF-06).

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::http::{Method, StatusCode};
use chrono::{DateTime, Days, Utc};
use envios::interfaz::{self as envios_if, DatosRecogida, DireccionDestino, NuevaOrden};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta};
use serde_json::{Value, json};
use tokio::sync::Mutex;

const BASE: &str = "/api/v1/pedidos";
const PEDIDOS: &str = "/pedidos";
const MIS_PEDIDOS: &str = "/mis-pedidos";
static TURNO: Mutex<()> = Mutex::const_new(());

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(mut e) = qa_comun::preparar("pedidos-casos").await else {
        return;
    };
    e.prefijo = "prueba-pedidos-api-".into();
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
    .expect("limpieza de auditoría");

    e.limpiar_facturacion().await;
    // Los envíos y albaranes se borran antes que los pedidos que citan.
    for sql in [
        "DELETE x FROM envios_cancelacion x JOIN pedidos_pedido p ON p.id = x.pedido_id
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
        "DELETE x FROM envios_evento x JOIN envios_paquete q ON q.id = x.paquete_id
         JOIN envios_envio s ON s.id = q.envio_id JOIN pedidos_pedido p ON p.id = s.pedido_id
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
        "DELETE q FROM envios_paquete q JOIN envios_envio s ON s.id = q.envio_id
         JOIN pedidos_pedido p ON p.id = s.pedido_id
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
        "DELETE s FROM envios_envio s JOIN pedidos_pedido p ON p.id = s.pedido_id
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
        "DELETE a FROM envios_aviso a JOIN envios_orden o ON o.id = a.orden_id
         JOIN pedidos_pedido p ON p.id = o.pedido_id
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
        "DELETE a FROM envios_orden_evento a JOIN envios_orden o ON o.id = a.orden_id
         JOIN pedidos_pedido p ON p.id = o.pedido_id
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
        "DELETE r FROM envios_orden_recogida r JOIN envios_orden o ON o.id = r.orden_id
         JOIN pedidos_pedido p ON p.id = o.pedido_id
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
        "DELETE o FROM envios_orden o JOIN pedidos_pedido p ON p.id = o.pedido_id
         JOIN terceros_cliente c ON c.id = p.cliente_id WHERE c.email LIKE ?",
        "DELETE p FROM pedidos_pedido p JOIN terceros_cliente c ON c.id = p.cliente_id
         WHERE c.email LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&externo)
            .execute(&e.pool)
            .await
            .expect(sql);
    }
    sqlx::query("DELETE FROM catalogo_articulo WHERE nombre LIKE ?")
        .bind(format!("{}articulo-%", e.prefijo))
        .execute(&e.pool)
        .await
        .expect("limpieza de artículos");
    e.limpiar().await;
}

async fn sesion(e: &Entorno, raiz: &str, rol: &str, dpto: Option<&str>) -> (String, String) {
    let correo = e.interno(&rol.to_ascii_lowercase());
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
                "nombre": format!("{}articulo-iva21", e.prefijo),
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

fn nuevo(cliente: &str, articulo: &str, canal: &str) -> Value {
    json!({
        "cliente_id": cliente, "canal": canal,
        "lineas": [{ "articulo_id": articulo, "cantidad": 2 }],
    })
}

async fn pedir(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: Option<&str>,
    cuerpo: Option<Value>,
) -> Respuesta {
    let ruta = format!("{BASE}{ruta}");
    e.pedir(metodo, &ruta, token, cuerpo).await
}

async fn correcta(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: &str,
    cuerpo: Option<Value>,
    esperado: StatusCode,
) -> Value {
    let r = pedir(e, metodo, ruta, Some(token), cuerpo).await;
    assert_eq!(r.status, esperado, "{ruta}: {}", r.cuerpo);
    r.cuerpo
}

async fn alta(e: &Entorno, token: &str, cliente: &str, articulo: &str, canal: &str) -> Value {
    correcta(
        e,
        Method::POST,
        PEDIDOS,
        token,
        Some(nuevo(cliente, articulo, canal)),
        StatusCode::CREATED,
    )
    .await
}

async fn consultar(e: &Entorno, token: &str, ruta: &str) -> Value {
    correcta(e, Method::GET, ruta, token, None, StatusCode::OK).await
}

async fn transicion(e: &Entorno, token: &str, ficha: &str, destino: &str) {
    correcta(
        e,
        Method::POST,
        &format!("{ficha}/estado"),
        token,
        Some(json!({ "estado": destino })),
        StatusCode::NO_CONTENT,
    )
    .await;
}

async fn accion(e: &Entorno, token: &str, ficha: &str, nombre: &str) {
    correcta(
        e,
        Method::POST,
        &format!("{ficha}/{nombre}"),
        token,
        None,
        StatusCode::NO_CONTENT,
    )
    .await;
}

async fn vincular_usuario(e: &Entorno, cliente: &str, usuario: &str) {
    sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
        .bind(numero(usuario))
        .bind(numero(cliente))
        .execute(&e.pool)
        .await
        .expect("vincular cliente ficticio");
}

#[tokio::test]
async fn rnf16_el_precio_y_los_importes_de_pedido_conservan_eur() {
    // T-PED-A05
    // [PROVISIONAL · PI-113]
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 4901).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = alta(e, &raiz, &cliente, &articulo, "telefono").await;
        let ficha = consultar(e, &raiz, &format!("{PEDIDOS}/{}", id(&pedido))).await;
        let importes = json!({
            "base": { "centimos": 2000, "moneda": "EUR" },
            "impuesto": { "centimos": 420, "moneda": "EUR" },
            "total": { "centimos": 2420, "moneda": "EUR" },
        });
        assert_eq!(ficha["importes"], importes);
        assert_eq!(ficha["lineas"][0]["importes"], importes);
        assert_eq!(
            ficha["lineas"][0]["precio_unitario"],
            json!({ "centimos": 1000, "moneda": "EUR" })
        );
    })
    .await;
}

#[tokio::test]
async fn rf18_crea_consulta_y_solo_modifica_en_preparacion() {
    // T-PED-D01
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 4902).await;
        let articulo = articulo(e, &raiz).await;
        for (cantidad, codigo, campo) in [
            (0, "validacion", Some("lineas")),
            (-1, "cuerpo_no_valido", Some("lineas[0].cantidad")),
        ] {
            // T-PED-A04 para la cantidad negativa, que JSON no puede convertir en u32.
            let mut cuerpo = nuevo(&cliente, &articulo, "portal");
            cuerpo["lineas"][0]["cantidad"] = json!(cantidad);
            let r = pedir(e, Method::POST, PEDIDOS, Some(&raiz), Some(cuerpo)).await;
            problema(&r, StatusCode::UNPROCESSABLE_ENTITY, codigo, campo);
        }
        let pedido = alta(e, &raiz, &cliente, &articulo, "portal").await;
        let ficha = format!("{PEDIDOS}/{}", id(&pedido));
        let antes = consultar(e, &raiz, &ficha).await;
        assert_eq!(antes["codigo"], pedido["codigo"]);
        assert_eq!(antes["cliente_id"], cliente);
        assert_eq!(antes["estado"], "en_preparacion");
        assert_eq!(antes["lineas"][0]["cantidad"], 2);

        let cambios = json!({
            "observaciones": "Ajuste de cantidad ficticio",
            "lineas": [{ "articulo_id": articulo, "cantidad": 3 }],
        });
        correcta(
            e,
            Method::PATCH,
            &ficha,
            &raiz,
            Some(cambios),
            StatusCode::NO_CONTENT,
        )
        .await;
        let modificada = consultar(e, &raiz, &ficha).await;
        assert_eq!(modificada["lineas"][0]["cantidad"], 3);
        assert_eq!(modificada["importes"]["total"]["centimos"], 3630);
        assert_eq!(modificada["observaciones"], "Ajuste de cantidad ficticio");
        transicion(e, &raiz, &ficha, "preparado").await;
        let r = pedir(
            e,
            Method::PATCH,
            &ficha,
            Some(&raiz),
            Some(json!({ "observaciones": "Cambio tardío" })),
        )
        .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let preparada = consultar(e, &raiz, &ficha).await;
        assert_eq!(preparada["estado"], "preparado");
        assert_eq!(preparada["observaciones"], modificada["observaciones"]);
    })
    .await;
}

#[tokio::test]
async fn rf74_cancela_un_pedido_antes_del_envio() {
    // T-PED-D02
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 4903).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = alta(e, &raiz, &cliente, &articulo, "correo").await;
        let ficha = format!("{PEDIDOS}/{}", id(&pedido));
        accion(e, &raiz, &ficha, "cancelar").await;
        assert_eq!(consultar(e, &raiz, &ficha).await["estado"], "cancelado");
        let r = pedir(
            e,
            Method::POST,
            &format!("{ficha}/cancelar"),
            Some(&raiz),
            None,
        )
        .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
    })
    .await;
}

async fn orden_de_envio(e: &Entorno, pedido: &Value, usuario_id: u64) -> envios_if::OrdenCreada {
    let destino = DireccionDestino {
        destinatario: "Destinatario ficticio",
        linea1: "Calle de prueba 1",
        linea2: None,
        codigo_postal: "29001",
        localidad: "Málaga",
        provincia: "Málaga",
        pais: "ES",
    };
    // [PROVISIONAL · PI-120] Origen vendedor para preparar el envío ficticio.
    let recogidas = [DatosRecogida {
        proveedor_id: None,
        direccion: DireccionDestino {
            destinatario: "Vendedor ficticio",
            linea1: "Calle de prueba 2",
            ..destino
        },
        telefono: Some("600000000"),
        unidades: 2,
    }];
    let mut tx = e.pool.begin().await.expect("transacción");
    let orden = envios_if::crear_orden(
        &mut tx,
        &NuevaOrden {
            pedido_id: numero(id(pedido)),
            pedido_codigo: pedido["codigo"].as_str().expect("código de pedido"),
            cliente_usuario_id: None,
            origen: envios_if::Origen::Vendedor,
            almacen_id: None,
            unidades: 2,
            destino,
            direccion_destino_id: None,
            plazo_entrega: Utc::now().date_naive() + Days::new(3),
            peso_g: Some(2000),
            recogidas: &recogidas,
            punto_recogida: None,
        },
        usuario_id,
    )
    .await
    .expect("orden de envío del pedido");
    tx.commit().await.expect("confirmar la orden");
    orden
}

#[tokio::test]
async fn rn22_el_envio_se_crea_aparte_y_cita_al_pedido_comercial() {
    // T-PED-C02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (ventas_id, ventas) = sesion(e, &raiz, "VENTAS", Some("VENT")).await;
        let cliente = cliente(e, &raiz, 4915).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = alta(e, &ventas, &cliente, &articulo, "telefono").await;
        let pedido_id = numero(id(&pedido));
        let mut conexion = e.pool.acquire().await.expect("conexión");
        assert!(
            envios_if::estado_por_pedido(&mut conexion, pedido_id)
                .await
                .expect("consultar envío antes de crearlo")
                .is_none()
        );
        drop(conexion);

        let orden = orden_de_envio(e, &pedido, numero(&ventas_id)).await;
        let fila: (u64, String) = sqlx::query_as(
            "SELECT pedido_id, codigo_seguimiento FROM envios_envio WHERE orden_id = ?",
        )
        .bind(orden.id)
        .fetch_one(&e.pool)
        .await
        .expect("envío de la orden");
        assert_eq!(fila.0, pedido_id);
        assert_eq!(fila.1, orden.codigo);
        let ficha = consultar(e, &ventas, &format!("{PEDIDOS}/{}", id(&pedido))).await;
        assert_ne!(ficha["codigo"], orden.codigo);
        assert_eq!(ficha["estado"], "en_preparacion");
    })
    .await;
}

#[tokio::test]
async fn rf74_cancelar_un_pedido_en_reparto_registra_la_cancelacion_en_envios() {
    // T-PED-D02
    probar(async |e| {
        use envios_if::{Estado, OrigenCambio};
        let raiz = e.raiz().await;
        let (ventas_id, ventas) = sesion(e, &raiz, "VENTAS", Some("VENT")).await;
        let cliente = cliente(e, &raiz, 4904).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = alta(e, &ventas, &cliente, &articulo, "telefono").await;
        let ficha = format!("{PEDIDOS}/{}", id(&pedido));
        let orden = orden_de_envio(e, &pedido, numero(&ventas_id)).await;
        let mut tx = e.pool.begin().await.expect("transacción");
        for destino in [
            Estado::RecogidaPendiente,
            Estado::Recogida,
            Estado::EnTransito,
            Estado::EnReparto,
        ] {
            envios_if::avanzar(&mut tx, orden.id, destino, OrigenCambio::Sistema, None, None)
                .await
                .expect("orden en camino");
        }
        tx.commit().await.expect("confirmar reparto");
        for destino in ["preparado", "enviado", "en_reparto"] {
            transicion(e, &ventas, &ficha, destino).await;
        }
        let estado_envio: String =
            sqlx::query_scalar("SELECT estado_codigo FROM envios_envio WHERE orden_id = ?")
                .bind(orden.id)
                .fetch_one(&e.pool)
                .await
                .expect("estado del envío antes de cancelar");
        assert_eq!(estado_envio, "en_reparto");

        accion(e, &ventas, &ficha, "cancelar?motivo=Prueba").await;
        assert_eq!(consultar(e, &ventas, &ficha).await["estado"], "cancelado");

        let efecto: (String, Option<String>, Option<bool>, Option<u64>, Option<String>) =
            sqlx::query_as(
                "SELECT s.estado_codigo, c.estado_al_cancelar, c.durante_reparto, c.solicitada_por, c.motivo
                 FROM envios_envio s LEFT JOIN envios_cancelacion c
                    ON c.envio_id = s.id AND c.pedido_id = s.pedido_id
                 WHERE s.orden_id = ? AND s.pedido_id = ?",
            )
            .bind(orden.id)
            .bind(numero(id(&pedido)))
            .fetch_one(&e.pool)
            .await
            .expect("estado y cancelación del envío");
        assert_eq!(
            efecto,
            (
                "cancelada".to_owned(),
                Some("en_reparto".to_owned()),
                Some(true),
                Some(numero(&ventas_id)),
                Some("Prueba".to_owned()),
            )
        );
    })
    .await;
}

#[tokio::test]
async fn rnf08_rechazar_la_cancelacion_de_la_orden_conserva_el_pedido() {
    probar(async |e| {
        use envios_if::{Estado, OrigenCambio};

        let raiz = e.raiz().await;
        let (ventas_id, ventas) = sesion(e, &raiz, "VENTAS", Some("VENT")).await;
        let cliente = cliente(e, &raiz, 4917).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = alta(e, &ventas, &cliente, &articulo, "telefono").await;
        let pedido_id = numero(id(&pedido));
        let ficha = format!("{PEDIDOS}/{pedido_id}");
        let orden = orden_de_envio(e, &pedido, numero(&ventas_id)).await;
        let mut tx = e.pool.begin().await.expect("transacción");
        for destino in [Estado::RecogidaPendiente, Estado::Recogida] {
            envios_if::avanzar(
                &mut tx,
                orden.id,
                destino,
                OrigenCambio::Sistema,
                None,
                None,
            )
            .await
            .expect("avance de la orden");
        }
        tx.commit().await.expect("confirmar la recogida");
        transicion(e, &ventas, &ficha, "preparado").await;

        let r = pedir(
            e,
            Method::POST,
            &format!("{ficha}/cancelar"),
            Some(&ventas),
            None,
        )
        .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        assert_eq!(consultar(e, &ventas, &ficha).await["estado"], "preparado");

        let mut conexion = e.pool.acquire().await.expect("conexión");
        let orden = envios_if::estado_por_pedido(&mut conexion, pedido_id)
            .await
            .expect("consulta del envío")
            .expect("estado del envío");
        assert_eq!(orden.estado, Estado::Recogida);
    })
    .await;
}

#[tokio::test]
async fn pi98_reactiva_la_baja_y_elimina_solo_tras_cancelar() {
    // T-PED-D03
    probar(async |e| {
        let raiz = e.raiz().await;
        let cliente = cliente(e, &raiz, 4905).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = alta(e, &raiz, &cliente, &articulo, "portal").await;
        let ficha = format!("{PEDIDOS}/{}", id(&pedido));
        let eliminar = format!("{ficha}/eliminar");
        let r = pedir(e, Method::POST, &eliminar, Some(&raiz), None).await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);

        accion(e, &raiz, &ficha, "cancelar").await;
        assert_eq!(consultar(e, &raiz, &ficha).await["estado"], "cancelado");
        accion(e, &raiz, &ficha, "reactivar").await;
        let reactivado = consultar(e, &raiz, &ficha).await;
        assert_eq!(reactivado["estado"], "en_preparacion");
        assert_eq!(reactivado["lineas"][0]["articulo_id"], articulo);
        accion(e, &raiz, &ficha, "cancelar").await;
        accion(e, &raiz, &ficha, "eliminar").await;
        let r = pedir(e, Method::GET, &ficha, Some(&raiz), None).await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
    })
    .await;
}

#[tokio::test]
async fn rf70_el_listado_del_cliente_solo_contiene_sus_pedidos() {
    // T-PED-D04
    probar(async |e| {
        let raiz = e.raiz().await;
        let (usuario, token) = sesion(e, &raiz, "CLIENTE", None).await;
        let titular = cliente(e, &raiz, 4906).await;
        let ajeno = cliente(e, &raiz, 4907).await;
        vincular_usuario(e, &titular, &usuario).await;
        let articulo = articulo(e, &raiz).await;
        let propio = alta(e, &raiz, &titular, &articulo, "portal").await;
        alta(e, &raiz, &ajeno, &articulo, "portal").await;
        let listado = consultar(e, &token, MIS_PEDIDOS).await;
        assert_eq!(listado["total"], 1);
        let datos = listado["datos"].as_array().expect("datos");
        assert_eq!(datos.len(), 1);
        assert_eq!(datos[0]["id"], propio["id"]);
        assert_eq!(datos[0]["cliente_id"], titular);
    })
    .await;
}

#[tokio::test]
async fn rf114_combina_filtros_de_cliente_estado_canal_y_fechas() {
    // T-PED-D05
    probar(async |e| {
        let raiz = e.raiz().await;
        let titular = cliente(e, &raiz, 4908).await;
        let otro = cliente(e, &raiz, 4909).await;
        let articulo = articulo(e, &raiz).await;
        let buscado = alta(e, &raiz, &titular, &articulo, "correo").await;
        let otro_cliente = alta(e, &raiz, &otro, &articulo, "correo").await;
        let otro_canal = alta(e, &raiz, &titular, &articulo, "portal").await;
        let anterior = alta(e, &raiz, &titular, &articulo, "correo").await;
        let posterior = alta(e, &raiz, &titular, &articulo, "correo").await;
        let otro_estado = alta(e, &raiz, &titular, &articulo, "correo").await;
        transicion(e, &raiz, &format!("{PEDIDOS}/{}", id(&otro_estado)), "preparado").await;
        for (pedido, momento) in [
            (&buscado, "2098-06-15 23:59:59.999"), (&otro_cliente, "2098-06-15 10:00:00"),
            (&otro_canal, "2098-06-15 10:00:00"), (&otro_estado, "2098-06-15 10:00:00"),
            (&anterior, "2098-06-14 23:59:59.999"), (&posterior, "2098-06-16 00:00:00"),
        ] {
            sqlx::query("UPDATE pedidos_pedido SET momento = ? WHERE id = ?")
                .bind(momento)
                .bind(numero(id(pedido)))
                .execute(&e.pool)
                .await.expect("fecha ficticia para el filtro");
        }
        let ruta = format!(
            "{PEDIDOS}?cliente_id={titular}&estado=en_preparacion&canal=correo&desde=2098-06-15&hasta=2098-06-15"
        );
        let resultado = consultar(e, &raiz, &ruta).await;
        assert_eq!(resultado["total"], 1);
        let datos = resultado["datos"].as_array().expect("datos");
        assert_eq!(datos.len(), 1);
        assert_eq!(datos[0]["id"], buscado["id"]);
        let r = pedir(e, Method::GET, &format!("{PEDIDOS}?desde=2098-06-16&hasta=2098-06-15"),
            Some(&raiz), None).await;
        problema(&r, StatusCode::UNPROCESSABLE_ENTITY, "validacion", Some("hasta"));
    }).await;
}

#[tokio::test]
async fn rnf05_ventas_gestiona_y_logistica_consulta_con_rutas_protegidas() {
    // T-PED-E01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, ventas) = sesion(e, &raiz, "VENTAS", Some("VENT")).await;
        let (_, logistica) = sesion(e, &raiz, "LOGISTICA", Some("LOG")).await;
        let (_, repartidor) = sesion(e, &raiz, "REPARTIDOR", Some("LOG")).await;
        let cliente = cliente(e, &raiz, 4910).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = alta(e, &ventas, &cliente, &articulo, "telefono").await;
        let ficha = format!("{PEDIDOS}/{}", id(&pedido));
        let listado = format!("{PEDIDOS}?cliente_id={cliente}");
        let cambios = json!({ "observaciones": "Cambio de Ventas" });
        correcta(
            e,
            Method::PATCH,
            &ficha,
            &ventas,
            Some(cambios.clone()),
            StatusCode::NO_CONTENT,
        )
        .await;
        assert_eq!(
            consultar(e, &logistica, &ficha).await["observaciones"],
            "Cambio de Ventas"
        );
        assert_eq!(
            consultar(e, &logistica, &listado).await["datos"][0]["id"],
            pedido["id"]
        );
        let rutas = [
            (Method::GET, listado, None, false),
            (
                Method::POST,
                PEDIDOS.into(),
                Some(nuevo(&cliente, &articulo, "telefono")),
                true,
            ),
            (Method::GET, ficha.clone(), None, false),
            (Method::PATCH, ficha.clone(), Some(cambios), true),
            (
                Method::POST,
                format!("{ficha}/estado"),
                Some(json!({ "estado": "preparado" })),
                true,
            ),
            (Method::POST, format!("{ficha}/cancelar"), None, true),
            (Method::POST, format!("{ficha}/reactivar"), None, true),
            (Method::POST, format!("{ficha}/eliminar"), None, true),
            (Method::GET, MIS_PEDIDOS.into(), None, false),
            (
                Method::GET,
                format!("{MIS_PEDIDOS}/{}", id(&pedido)),
                None,
                false,
            ),
        ];
        for (metodo, ruta, cuerpo, escritura) in rutas {
            let r = pedir(e, metodo.clone(), &ruta, None, cuerpo.clone()).await;
            assert_eq!(
                r.status,
                StatusCode::UNAUTHORIZED,
                "{metodo} {ruta}: {}",
                r.cuerpo
            );
            problema(&r, StatusCode::UNAUTHORIZED, "no_autenticado", None);
            let r = pedir(e, metodo.clone(), &ruta, Some(&repartidor), cuerpo.clone()).await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{metodo} {ruta}: {}",
                r.cuerpo
            );
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
            if escritura {
                let r = pedir(e, metodo, &ruta, Some(&logistica), cuerpo).await;
                problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
            }
        }
        let r = pedir(
            e,
            Method::POST,
            &format!("{ficha}/eliminar"),
            Some(&ventas),
            None,
        )
        .await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
    })
    .await;
}

#[tokio::test]
async fn rf70_un_cliente_recibe_404_al_pedir_un_pedido_ajeno() {
    // T-PED-E02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (usuario, token) = sesion(e, &raiz, "CLIENTE", None).await;
        let titular = cliente(e, &raiz, 4911).await;
        let otro = cliente(e, &raiz, 4912).await;
        vincular_usuario(e, &titular, &usuario).await;
        let articulo = articulo(e, &raiz).await;
        let propio = alta(e, &raiz, &titular, &articulo, "portal").await;
        let ajeno = alta(e, &raiz, &otro, &articulo, "portal").await;
        let ficha_propia = consultar(e, &token, &format!("{MIS_PEDIDOS}/{}", id(&propio))).await;
        assert_eq!(ficha_propia["id"], propio["id"]);
        let r = pedir(
            e,
            Method::GET,
            &format!("{MIS_PEDIDOS}/{}", id(&ajeno)),
            Some(&token),
            None,
        )
        .await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
    })
    .await;
}

#[tokio::test]
async fn rf106_audita_quien_cambio_el_estado_y_cuando() {
    // T-PED-F01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (usuario, ventas) = sesion(e, &raiz, "VENTAS", Some("VENT")).await;
        let cliente = cliente(e, &raiz, 4913).await;
        let articulo = articulo(e, &raiz).await;
        let pedido = alta(e, &raiz, &cliente, &articulo, "telefono").await;
        let ficha = format!("{PEDIDOS}/{}", id(&pedido));
        let inicio: DateTime<Utc> = sqlx::query_scalar("SELECT CURRENT_TIMESTAMP(3)")
            .fetch_one(&e.pool)
            .await
            .expect("inicio del cambio");
        transicion(e, &ventas, &ficha, "preparado").await;
        let fin: DateTime<Utc> = sqlx::query_scalar("SELECT CURRENT_TIMESTAMP(3)")
            .fetch_one(&e.pool)
            .await
            .expect("fin del cambio");
        let apuntes: Vec<(Option<u64>, DateTime<Utc>, String, String)> = sqlx::query_as(
            "SELECT usuario_id, momento, JSON_UNQUOTE(JSON_EXTRACT(valores_antes, '$.estado')),
                    JSON_UNQUOTE(JSON_EXTRACT(valores_despues, '$.estado'))
             FROM nucleo_auditoria WHERE modulo = 'pedidos' AND entidad = 'pedidos_pedido'
                 AND entidad_id = ? AND accion = 'modificacion'",
        )
        .bind(id(&pedido))
        .fetch_all(&e.pool)
        .await
        .expect("apuntes del pedido");
        assert_eq!(apuntes.len(), 1);
        let (actor, momento, anterior, posterior) = &apuntes[0];
        assert_eq!(*actor, Some(numero(&usuario)));
        assert_eq!(anterior, "en_preparacion");
        assert_eq!(posterior, "preparado");
        assert!(
            (inicio..=fin).contains(momento),
            "momento del apunte: {momento}"
        );
    })
    .await;
}

#[tokio::test]
async fn rnf08_protege_pedidos_referenciados_por_albaran_o_factura() {
    // T-PED-F02. T-PED-C02: albarán, factura y cobro conservan sus propias referencias.
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, conta) = sesion(e, &raiz, "CONTABILIDAD", Some("CONT")).await;
        let cliente = cliente(e, &raiz, 4914).await;
        let articulo = articulo(e, &raiz).await;
        let con_albaran = alta(e, &raiz, &cliente, &articulo, "telefono").await;
        let con_factura = alta(e, &raiz, &cliente, &articulo, "telefono").await;
        let r = e
            .pedir(
                Method::POST,
                "/api/v1/facturacion/albaranes",
                Some(&conta),
                Some(json!({
                    "pedido_id": id(&con_albaran), "lineas": [{ "linea": 1, "cantidad": 2 }],
                })),
            )
            .await;
        estado(&r, StatusCode::CREATED);
        let albaran = r.cuerpo;
        let r = e
            .pedir(
                Method::POST,
                &format!("/api/v1/facturacion/pedidos/{}/cobro", id(&con_factura)),
                Some(&conta),
                Some(json!({ "modalidad": "efectivo" })),
            )
            .await;
        estado(&r, StatusCode::CREATED);
        let cobro = r.cuerpo;

        for pedido in [&con_albaran, &con_factura] {
            let ficha = format!("{PEDIDOS}/{}", id(pedido));
            accion(e, &raiz, &ficha, "cancelar").await;
            let r = pedir(
                e,
                Method::POST,
                &format!("{ficha}/eliminar"),
                Some(&raiz),
                None,
            )
            .await;
            problema(&r, StatusCode::CONFLICT, "conflicto", None);
            let conservado = consultar(e, &raiz, &ficha).await;
            assert_eq!(conservado["estado"], "cancelado");
            assert_eq!(conservado["lineas"][0]["cantidad"], 2);
        }
        let referencia_albaran: u64 =
            sqlx::query_scalar("SELECT pedido_id FROM facturacion_albaran WHERE id = ?")
                .bind(numero(id(&albaran)))
                .fetch_one(&e.pool)
                .await
                .expect("albarán conservado");
        assert_eq!(referencia_albaran, numero(id(&con_albaran)));
        let referencia_factura: Option<u64> =
            sqlx::query_scalar("SELECT pedido_id FROM facturacion_factura WHERE id = ?")
                .bind(numero(id(&cobro["factura"])))
                .fetch_one(&e.pool)
                .await
                .expect("factura conservada");
        assert_eq!(referencia_factura, Some(numero(id(&con_factura))));
        let factura_del_cobro: u64 = sqlx::query_scalar(
            "SELECT factura_id FROM facturacion_pago_aplicacion WHERE pago_id = ?",
        )
        .bind(numero(cobro["pago_id"].as_str().expect("id del pago")))
        .fetch_one(&e.pool)
        .await
        .expect("aplicación del cobro");
        assert_eq!(factura_del_cobro, numero(id(&cobro["factura"])));
        assert_ne!(albaran["codigo"], con_albaran["codigo"]);
        assert_ne!(cobro["factura"]["codigo"], con_factura["codigo"]);
    })
    .await;
}
