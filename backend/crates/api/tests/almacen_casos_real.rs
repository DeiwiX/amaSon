//! Casos de almacén contra AMASON_BD_URL_PRUEBAS. Datos ficticios (RF-06).
//! QA-28 (T-ALM-D02): con_alerta filtra por alerta abierta, no por existencias bajo el umbral.
//! QA-29 (T-ALM-G01): abrir una alerta de stock no emite avisos en notif.

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::http::{Method, StatusCode};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta};
use serde_json::{Value, json};
use tokio::sync::Mutex;

const ALMACENES: &str = "/api/v1/almacen/almacenes";
const EXISTENCIAS: &str = "/api/v1/almacen/existencias";
const MOVIMIENTOS: &str = "/api/v1/almacen/movimientos";
const ALERTAS: &str = "/api/v1/almacen/alertas";
const UMBRALES: &str = "/api/v1/almacen/umbrales";
const PREFIJO: &str = "prueba-almacen-api-";
const CODIGO: &str = "prueba-almacen-a-";
static TURNO: Mutex<()> = Mutex::const_new(());

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(mut e) = qa_comun::preparar("almacen-casos").await else {
        return;
    };
    e.prefijo = PREFIJO.into();
    limpiar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    limpiar(&e).await;
    if let Err(error) = resultado {
        resume_unwind(error);
    }
}

async fn limpiar(e: &Entorno) {
    let codigos = format!("{CODIGO}%");
    let nombres = format!("{PREFIJO}%");
    let interno = format!("{PREFIJO}%@amason.example");
    sqlx::query(
        "DELETE a FROM nucleo_auditoria a LEFT JOIN ident_usuario u ON u.id = a.usuario_id \
         LEFT JOIN ident_usuario alta ON a.modulo = 'ident' AND a.entidad = 'ident_usuario' \
             AND a.entidad_id = CAST(alta.id AS CHAR) AND a.usuario_id IS NULL \
         WHERE u.login LIKE ? OR alta.login LIKE ?",
    )
    .bind(&interno)
    .bind(&interno)
    .execute(&e.pool)
    .await
    .expect("limpieza de auditoría");
    for (sql, patron) in [
        (
            "DELETE x FROM compras_pedido x JOIN ident_usuario u ON u.id = x.creado_por \
             WHERE u.login LIKE ?",
            interno.as_str(),
        ),
        (
            "DELETE x FROM almacen_alerta_stock x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            &codigos,
        ),
        (
            "DELETE x FROM almacen_reserva x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            &codigos,
        ),
        (
            "DELETE x FROM almacen_movimiento x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            &codigos,
        ),
        (
            "DELETE x FROM almacen_existencia x JOIN almacen_almacen a ON a.id = x.almacen_id \
             WHERE a.codigo LIKE ?",
            &codigos,
        ),
        ("DELETE FROM almacen_almacen WHERE codigo LIKE ?", &codigos),
        (
            "DELETE FROM catalogo_articulo WHERE nombre LIKE ?",
            &nombres,
        ),
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza de almacén");
    }
    e.limpiar().await;
    sqlx::query("DELETE FROM terceros_direccion WHERE linea1 LIKE ?")
        .bind(nombres)
        .execute(&e.pool)
        .await
        .expect("limpieza de direcciones");
}

async fn sesion(e: &Entorno, raiz: &str, rol: &str, dpto: &str) -> (String, String) {
    let correo = e.interno(&format!("{rol}-{dpto}").to_ascii_lowercase());
    let id = e.alta(raiz, &correo, "interno", rol, Some(dpto)).await;
    (id, e.entrar(&correo).await)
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
    assert_eq!(r.status, esperado, "{metodo} {ruta}: {}", r.cuerpo,);
    r.cuerpo
}

fn problema(r: &Respuesta, esperado: StatusCode, codigo: &str, campo: Option<&str>) {
    assert_eq!(r.status, esperado, "{}", r.cuerpo);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["status"], esperado.as_u16());
    assert_eq!(r.cuerpo["codigo"], codigo);
    assert_eq!(
        r.cuerpo["type"],
        format!("https://amason.local/problemas/{codigo}"),
    );
    for texto in ["title", "detail"] {
        assert!(r.cuerpo[texto].as_str().is_some_and(|s| !s.is_empty()));
    }
    if let Some(campo) = campo {
        assert_eq!(r.cuerpo["campo"], campo);
    }
}

fn id(fila: &Value) -> &str {
    fila["id"].as_str().expect("identificador")
}

fn direccion() -> Value {
    json!({
        "linea1": format!("{PREFIJO}calle"),
        "codigo_postal": "29001",
        "localidad": "Málaga",
        "provincia": "Málaga",
    })
}

fn almacen_nuevo(codigo: &str) -> Value {
    json!({
        "codigo": codigo,
        "nombre": "Nave ficticia de QA",
        "direccion": direccion(),
    })
}

async fn almacen(e: &Entorno, token: &str, sufijo: &str) -> String {
    let alta = pedir(
        e,
        Method::POST,
        ALMACENES,
        token,
        Some(almacen_nuevo(&format!("{CODIGO}{sufijo}"))),
        StatusCode::CREATED,
    )
    .await;
    id(&alta).to_owned()
}

async fn articulo(e: &Entorno, token: &str, sufijo: &str, minimo: u32) -> String {
    let alta = pedir(
        e,
        Method::POST,
        "/api/v1/catalogo/articulos",
        token,
        Some(json!({
            "nombre": format!("{PREFIJO}{sufijo}"),
            "precio_venta": { "centimos": 1250, "moneda": "EUR" },
            "impuesto": "IVA21",
            "gestiona_stock": true,
            "stock_minimo": minimo,
        })),
        StatusCode::CREATED,
    )
    .await;
    id(&alta).to_owned()
}

fn movimiento(art: &str, alm: &str, tipo: &str, cantidad: i64) -> Value {
    json!({
        "articulo_id": art,
        "almacen_id": alm,
        "tipo": tipo,
        "cantidad": cantidad,
        "observaciones": "Prueba ficticia de almacén",
    })
}

async fn mover(e: &Entorno, token: &str, cuerpo: Value) -> Value {
    pedir(
        e,
        Method::POST,
        MOVIMIENTOS,
        token,
        Some(cuerpo),
        StatusCode::CREATED,
    )
    .await
}

async fn ver(e: &Entorno, token: &str, ruta: &str) -> Value {
    pedir(e, Method::GET, ruta, token, None, StatusCode::OK).await
}

async fn alertas(e: &Entorno, token: &str, art: &str, alm: &str) -> Value {
    let ruta = format!("{ALERTAS}?articulo_id={art}&almacen_id={alm}");
    ver(e, token, &ruta).await
}

// T-ALM-D01
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf30_gestion_de_almacenes_y_ubicaciones_por_http() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, jefe) = sesion(e, &raiz, "JEFE_DEPTO", "ALM").await;
        let alm = almacen(e, &jefe, "a").await;
        let ficha = format!("{ALMACENES}/{alm}");
        let duplicado = almacen_nuevo(&format!("{CODIGO}a"));
        let r = e
            .pedir(Method::POST, ALMACENES, Some(&jefe), Some(duplicado))
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        let invalido = almacen_nuevo("código inválido");
        let r = e
            .pedir(Method::POST, ALMACENES, Some(&jefe), Some(invalido))
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("codigo"),
        );
        pedir(
            e,
            Method::PATCH,
            &ficha,
            &jefe,
            Some(json!({ "nombre": "Nave ficticia ampliada" })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let ubicaciones = format!("{ficha}/ubicaciones");
        let alta = pedir(
            e,
            Method::POST,
            &ubicaciones,
            &jefe,
            Some(json!({ "codigo": "a-01", "tipo": "articulos", "capacidad": 10 })),
            StatusCode::CREATED,
        )
        .await;
        let hueco = format!("{ubicaciones}/{}", id(&alta));
        pedir(
            e,
            Method::PATCH,
            &hueco,
            &jefe,
            Some(json!({ "tipo": "muelle", "capacidad": null })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let datos = ver(e, &jefe, &ficha).await;
        assert_eq!(datos["nombre"], "Nave ficticia ampliada");
        assert_eq!(datos["ubicaciones"][0]["codigo"], "A-01");
        assert_eq!(datos["ubicaciones"][0]["tipo"], "muelle");
        assert!(datos["ubicaciones"][0]["capacidad"].is_null());
        pedir(
            e,
            Method::DELETE,
            &hueco,
            &jefe,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        pedir(
            e,
            Method::DELETE,
            &ficha,
            &jefe,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let baja = ver(e, &jefe, &ficha).await;
        assert_eq!(baja["estado"], "baja");
        assert_eq!(baja["ubicaciones"], json!([]));
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/reactivar"),
            &jefe,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        assert_eq!(ver(e, &jefe, &ficha).await["estado"], "alta");
        let pagina = ver(e, &jefe, &format!("{ALMACENES}?estado=alta&tam=200")).await;
        assert!(
            pagina["datos"]
                .as_array()
                .expect("almacenes")
                .iter()
                .any(|a| id(a) == alm)
        );
        let r = e
            .pedir(Method::GET, &format!("{ALMACENES}/0"), Some(&jefe), None)
            .await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
    })
    .await;
}

// T-ALM-D02
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf114_existencias_combina_almacen_articulo_y_alerta() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let a = almacen(e, &raiz, "a").await;
        let b = almacen(e, &raiz, "b").await;
        let pieza = articulo(e, &raiz, "pieza", 10).await;
        let caja = articulo(e, &raiz, "caja", 10).await;
        for (art, alm, cantidad) in [(&pieza, &a, 4), (&pieza, &b, 10), (&caja, &a, 3)] {
            mover(e, &raiz, movimiento(art, alm, "entrada", cantidad)).await;
        }
        for (filtro, total) in [
            (format!("almacen_id={a}"), 2),
            (format!("articulo_id={pieza}"), 2),
            (
                format!("articulo_id={pieza}&almacen_id={b}&con_alerta=true"),
                0,
            ),
        ] {
            let pagina = ver(e, &raiz, &format!("{EXISTENCIAS}?{filtro}")).await;
            assert_eq!(pagina["total"], total);
        }
        let ruta = format!("{EXISTENCIAS}?articulo_id={pieza}&almacen_id={a}&con_alerta=true");
        let pagina = ver(e, &raiz, &ruta).await;
        assert_eq!(pagina["total"], 1);
        assert_eq!(pagina["datos"][0]["articulo_id"], pieza);
        assert_eq!(pagina["datos"][0]["almacen_id"], a);
        assert_eq!(pagina["datos"][0]["cantidad"], 4);
        assert_eq!(pagina["datos"][0]["bajo_minimo"], true);
        let r = e
            .pedir(Method::GET, &format!("{ruta}&tam=0"), Some(&raiz), None)
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("tam"),
        );
    })
    .await;
}

// T-ALM-D02
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "QA-28: con_alerta incluye existencias recuperadas con una alerta pendiente"]
async fn rf114_el_filtro_de_stock_bajo_excluye_existencias_recuperadas() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let alm = almacen(e, &raiz, "a").await;
        let art = articulo(e, &raiz, "pieza", 10).await;
        mover(e, &raiz, movimiento(&art, &alm, "entrada", 4)).await;
        mover(e, &raiz, movimiento(&art, &alm, "entrada", 8)).await;
        let ruta = format!("{EXISTENCIAS}?articulo_id={art}&almacen_id={alm}&con_alerta=true");
        let pagina = ver(e, &raiz, &ruta).await;
        assert_eq!(pagina["total"], 0, "12 unidades quedan por encima de 10",);
    })
    .await;
}

// T-ALM-D03
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf31_registra_y_filtra_movimientos_por_fecha_y_tipo() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let alm = almacen(e, &raiz, "a").await;
        let art = articulo(e, &raiz, "pieza", 0).await;
        mover(e, &raiz, movimiento(&art, &alm, "entrada", 6)).await;
        let salida = mover(e, &raiz, movimiento(&art, &alm, "salida", 2)).await;
        assert_eq!(salida["variacion"], -2);
        assert_eq!(salida["existencias"], 4);
        let invalido = movimiento(&art, &alm, "salida", 0);
        let r = e
            .pedir(Method::POST, MOVIMIENTOS, Some(&raiz), Some(invalido))
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("cantidad"),
        );

        let base = format!("{MOVIMIENTOS}?articulo_id={art}&almacen_id={alm}");
        let lista = ver(e, &raiz, &format!("{base}&tipo=salida")).await;
        let momento = lista["datos"][0]["momento"].as_str().expect("momento UTC");
        let dia = chrono::DateTime::parse_from_rfc3339(momento)
            .expect("instante")
            .date_naive();
        let filtrada = ver(
            e,
            &raiz,
            &format!("{base}&tipo=salida&desde={dia}&hasta={dia}"),
        )
        .await;
        assert_eq!(filtrada["total"], 1);
        assert_eq!(filtrada["datos"][0]["id"], salida["id"]);
        assert_eq!(filtrada["datos"][0]["cantidad"], -2);
        let anterior = dia.pred_opt().expect("día anterior");
        let vacia = ver(e, &raiz, &format!("{base}&hasta={anterior}")).await;
        assert_eq!(vacia["total"], 0);
        let ruta = format!("{base}&desde={dia}&hasta={anterior}");
        let r = e.pedir(Method::GET, &ruta, Some(&raiz), None).await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("hasta"),
        );
    })
    .await;
}

// T-ALM-D04
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf117_cambiar_el_umbral_abre_una_alerta_que_se_puede_atender() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (actor, mozo) = sesion(e, &raiz, "ALMACEN", "ALM").await;
        let alm = almacen(e, &raiz, "a").await;
        let art = articulo(e, &raiz, "pieza", 0).await;
        mover(e, &mozo, movimiento(&art, &alm, "entrada", 4)).await;
        let ruta = format!("{UMBRALES}/{art}");
        let r = e
            .pedir(
                Method::PUT,
                &ruta,
                Some(&mozo),
                Some(json!({ "stock_minimo": 1_000_001 })),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("stock_minimo"),
        );
        let resultado = pedir(
            e,
            Method::PUT,
            &ruta,
            &mozo,
            Some(json!({ "stock_minimo": 5 })),
            StatusCode::OK,
        )
        .await;
        let lista = alertas(e, &mozo, &art, &alm).await;
        assert_eq!(lista["total"], 1);
        let abierta = &lista["datos"][0];
        assert_eq!(abierta["estado"], "abierta");
        assert_eq!(abierta["cantidad"], 4);
        assert_eq!(resultado["alertas_abiertas"], json!([id(abierta)]),);
        let atender = format!("{ALERTAS}/{}/atender", id(abierta));
        pedir(
            e,
            Method::POST,
            &atender,
            &mozo,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let atendidas = alertas(e, &mozo, &art, &alm).await;
        assert_eq!(atendidas["datos"][0]["estado"], "atendida");
        assert_eq!(atendidas["datos"][0]["atendida_por"], actor);
        let r = e.pedir(Method::POST, &atender, Some(&mozo), None).await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
    })
    .await;
}

// T-ALM-E01
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf05_almacen_registra_ventas_consulta_y_cada_ruta_exige_permiso() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, mozo) = sesion(e, &raiz, "ALMACEN", "ALM").await;
        let (_, ventas) = sesion(e, &raiz, "VENTAS", "VENT").await;
        let (_, repartidor) = sesion(e, &raiz, "REPARTIDOR", "LOG").await;
        let alm = almacen(e, &raiz, "a").await;
        let art = articulo(e, &raiz, "pieza", 5).await;
        let entrada = movimiento(&art, &alm, "entrada", 2);
        let alta = mover(e, &mozo, entrada.clone()).await;
        let alerta = alta["alerta_id"].as_str().expect("alerta");
        let stock = format!("{EXISTENCIAS}?articulo_id={art}&almacen_id={alm}");
        assert_eq!(ver(e, &ventas, &stock).await["datos"][0]["cantidad"], 2,);
        let ficha = format!("{ALMACENES}/{alm}");
        let ubicaciones = format!("{ficha}/ubicaciones");
        let hueco = pedir(
            e,
            Method::POST,
            &ubicaciones,
            &raiz,
            Some(json!({ "codigo": "a-01", "tipo": "articulos" })),
            StatusCode::CREATED,
        )
        .await;
        let ubicacion = format!("{ubicaciones}/{}", id(&hueco));
        let rutas = [
            (Method::GET, ALMACENES.into(), None, &repartidor),
            (Method::GET, ficha.clone(), None, &repartidor),
            (Method::GET, stock, None, &repartidor),
            (Method::GET, MOVIMIENTOS.into(), None, &repartidor),
            (Method::GET, ALERTAS.into(), None, &repartidor),
            (
                Method::POST,
                ALMACENES.into(),
                Some(almacen_nuevo("prueba-almacen-a-b")),
                &ventas,
            ),
            (
                Method::PATCH,
                ficha.clone(),
                Some(json!({ "nombre": "Otro nombre" })),
                &ventas,
            ),
            (Method::DELETE, ficha.clone(), None, &ventas),
            (Method::POST, format!("{ficha}/reactivar"), None, &ventas),
            (
                Method::POST,
                ubicaciones,
                Some(json!({ "codigo": "a-02", "tipo": "muelle" })),
                &ventas,
            ),
            (
                Method::PATCH,
                ubicacion.clone(),
                Some(json!({ "capacidad": 4 })),
                &ventas,
            ),
            (Method::DELETE, ubicacion, None, &ventas),
            (Method::POST, MOVIMIENTOS.into(), Some(entrada), &ventas),
            (
                Method::POST,
                format!("{ALERTAS}/{alerta}/atender"),
                None,
                &ventas,
            ),
            (
                Method::PUT,
                format!("{UMBRALES}/{art}"),
                Some(json!({ "stock_minimo": 1 })),
                &ventas,
            ),
        ];
        for (metodo, ruta, cuerpo, sin_permiso) in rutas {
            let r = e.pedir(metodo.clone(), &ruta, None, cuerpo.clone()).await;
            assert_eq!(
                r.status,
                StatusCode::UNAUTHORIZED,
                "{metodo} {ruta}: {}",
                r.cuerpo,
            );
            let r = e
                .pedir(metodo.clone(), &ruta, Some(sin_permiso), cuerpo)
                .await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{metodo} {ruta}: {}",
                r.cuerpo,
            );
        }
    })
    .await;
}

// T-ALM-E02
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rnf05_ajustes_y_mermas_exigen_permiso_de_movimientos_en_almacen() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, mozo) = sesion(e, &raiz, "ALMACEN", "ALM").await;
        let (_, jefe_ventas) = sesion(e, &raiz, "JEFE_DEPTO", "VENT").await;
        let art = articulo(e, &raiz, "pieza", 0).await;
        let alm = almacen(e, &raiz, "a").await;
        mover(e, &mozo, movimiento(&art, &alm, "entrada", 6)).await;
        // La matriz concede un mismo permiso para los movimientos y lo limita al departamento.
        for (tipo, unidades, quedan) in [("ajuste", -2, 4), ("merma", 1, 3)] {
            let datos = movimiento(&art, &alm, tipo, unidades);
            let r = e
                .pedir(Method::POST, MOVIMIENTOS, None, Some(datos.clone()))
                .await;
            problema(&r, StatusCode::UNAUTHORIZED, "no_autenticado", None);
            let r = e
                .pedir(
                    Method::POST,
                    MOVIMIENTOS,
                    Some(&jefe_ventas),
                    Some(datos.clone()),
                )
                .await;
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
            let resultado = mover(e, &mozo, datos).await;
            assert_eq!(resultado["existencias"], quedan);
        }
    })
    .await;
}

// T-ALM-F01
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf106_cada_movimiento_manual_audita_su_autor_y_origen() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (actor, mozo) = sesion(e, &raiz, "ALMACEN", "ALM").await;
        let art = articulo(e, &raiz, "pieza", 0).await;
        let alm = almacen(e, &raiz, "a").await;
        let casos = [("entrada", 6, "manual"), ("inventario", 4, "inventario")];
        for (tipo, cantidad, origen) in casos {
            let resultado = mover(e, &mozo, movimiento(&art, &alm, tipo, cantidad)).await;
            let ruta = format!("{MOVIMIENTOS}?articulo_id={art}&almacen_id={alm}&tipo={tipo}");
            let lista = ver(e, &mozo, &ruta).await;
            assert_eq!(lista["total"], 1);
            let fila = &lista["datos"][0];
            assert_eq!(id(fila), id(&resultado));
            assert_eq!(fila["usuario_id"], actor);
            assert_eq!(fila["origen_tipo"], origen);
            assert!(fila["origen_id"].is_null());
            let registros: Vec<(String, String)> = sqlx::query_as(
                "SELECT CAST(usuario_id AS CHAR), valores_despues FROM nucleo_auditoria \
                 WHERE modulo = 'almacen' AND entidad = 'almacen_movimiento' \
                   AND entidad_id = ? AND accion = 'alta' AND resultado = 'ok'",
            )
            .bind(id(fila))
            .fetch_all(&e.pool)
            .await
            .expect("auditoría del movimiento");
            assert_eq!(registros.len(), 1);
            assert_eq!(registros[0].0, actor);
            let detalle: Value = serde_json::from_str(&registros[0].1).expect("detalle JSON");
            assert_eq!(detalle["origen"], origen);
            assert_eq!(detalle["tipo"], tipo);
            assert_eq!(detalle["cantidad"], resultado["variacion"]);
        }
    })
    .await;
}

// T-ALM-F01
// [PROVISIONAL · D-01] Compras registra y audita la recepción del proveedor.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf106_la_recepcion_enlaza_autor_movimiento_y_documento_de_origen() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (actor, compras) = sesion(e, &raiz, "COMPRAS", "COMP").await;
        let alm = almacen(e, &raiz, "a").await;
        let art = articulo(e, &raiz, "pieza", 0).await;
        let proveedor = pedir(
            e,
            Method::POST,
            "/api/v1/terceros/proveedores",
            &raiz,
            Some(json!({
                "razon_social": "Proveedor ficticio de almacén",
                "documento_fiscal": qa_comun::dni(73_651_004),
                "email": e.externo("proveedor"),
                "telefono": "910123456",
                "direccion": direccion(),
            })),
            StatusCode::CREATED,
        )
        .await;
        pedir(
            e,
            Method::POST,
            &format!("/api/v1/catalogo/articulos/{art}/proveedores"),
            &raiz,
            Some(json!({
                "proveedor_id": id(&proveedor),
                "precio_compra": { "centimos": 200, "moneda": "EUR" },
            })),
            StatusCode::CREATED,
        )
        .await;
        let pedido = pedir(
            e,
            Method::POST,
            "/api/v1/compras/pedidos",
            &compras,
            Some(json!({
                "proveedor_id": id(&proveedor),
                "almacen_destino_id": alm,
                "lineas": [{ "articulo_id": art, "cantidad": 2 }],
            })),
            StatusCode::CREATED,
        )
        .await;
        let ficha = format!("/api/v1/compras/pedidos/{}", id(&pedido));
        pedir(
            e,
            Method::POST,
            &format!("{ficha}/enviar"),
            &compras,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let documento = "prueba-almacen-api-ab";
        let recepcion = pedir(
            e,
            Method::POST,
            &format!("{ficha}/recepciones"),
            &compras,
            Some(json!({
                "albaran_proveedor": documento,
                "lineas": [{ "linea": 1, "cantidad": 2 }],
            })),
            StatusCode::CREATED,
        )
        .await;
        let ruta = format!("{MOVIMIENTOS}?articulo_id={art}&almacen_id={alm}");
        let pagina = ver(e, &compras, &ruta).await;
        assert_eq!(pagina["total"], 1);
        let entrada = &pagina["datos"][0];
        let movimiento_id = id(entrada);
        assert_eq!(recepcion["movimientos"], json!([movimiento_id]));
        assert_eq!(entrada["usuario_id"], actor);
        assert_eq!(entrada["origen_tipo"], "compra");
        assert!(
            entrada["origen_id"]
                .as_str()
                .is_some_and(|id| !id.is_empty())
        );
        let referencia = entrada["observaciones"]
            .as_str()
            .expect("referencia al albarán");
        assert!(referencia.contains(documento));

        let detalle: String = sqlx::query_scalar(
            "SELECT valores_despues FROM nucleo_auditoria \
             WHERE modulo = 'compras' AND entidad = 'compras_pedido' AND entidad_id = ? \
               AND usuario_id = ? AND accion = 'modificacion' AND resultado = 'ok' \
               AND JSON_VALUE(valores_despues, '$.cambio') = 'recepcion'",
        )
        .bind(id(&pedido))
        .bind(actor.parse::<u64>().expect("identificador del comprador"))
        .fetch_one(&e.pool)
        .await
        .expect("auditoría de la recepción");
        let detalle: Value = serde_json::from_str(&detalle).expect("detalle JSON");
        assert_eq!(detalle["albaran_proveedor"], documento);
        let numero = movimiento_id
            .parse::<u64>()
            .expect("identificador del movimiento");
        assert_eq!(detalle["lineas"][0]["movimiento_id"], numero);
    })
    .await;
}

async fn bajar_del_umbral(e: &Entorno, token: &str, art: &str, alm: &str) -> String {
    let entrada = mover(e, token, movimiento(art, alm, "entrada", 12)).await;
    assert!(entrada["alerta_id"].is_null());
    let salida = mover(e, token, movimiento(art, alm, "salida", 3)).await;
    assert_eq!(salida["existencias"], 9);
    salida["alerta_id"]
        .as_str()
        .expect("nueva alerta")
        .to_owned()
}

// T-ALM-G01
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf117_bajar_del_umbral_abre_una_sola_alerta() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let alm = almacen(e, &raiz, "a").await;
        let art = articulo(e, &raiz, "pieza", 10).await;
        let alerta = bajar_del_umbral(e, &raiz, &art, &alm).await;
        let segunda = mover(e, &raiz, movimiento(&art, &alm, "salida", 1)).await;
        assert_eq!(segunda["existencias"], 8);
        assert!(segunda["alerta_id"].is_null());
        let lista = alertas(e, &raiz, &art, &alm).await;
        assert_eq!(lista["total"], 1);
        assert_eq!(id(&lista["datos"][0]), alerta);
        assert_eq!(lista["datos"][0]["estado"], "abierta");
        assert_eq!(lista["datos"][0]["cantidad"], 9);
    })
    .await;
}

// T-ALM-G01
// [PROVISIONAL · PI-100] El servicio deja pendiente el envío del aviso mediante notif.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "QA-29: abrir una alerta de stock no avisa al departamento de almacén por notif"]
async fn pi100_una_alerta_nueva_avisa_una_vez_al_departamento() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, mozo) = sesion(e, &raiz, "ALMACEN", "ALM").await;
        let (_, jefe) = sesion(e, &raiz, "JEFE_DEPTO", "ALM").await;
        let alm = almacen(e, &raiz, "a").await;
        let art = articulo(e, &raiz, "pieza", 10).await;
        let avisos = "/api/v1/notif/avisos?evento=almacen.stock_bajo";
        assert_eq!(ver(e, &jefe, avisos).await["total"], 0);
        bajar_del_umbral(e, &mozo, &art, &alm).await;
        assert_eq!(ver(e, &jefe, avisos).await["total"], 1);
        mover(e, &mozo, movimiento(&art, &alm, "salida", 1)).await;
        assert_eq!(ver(e, &jefe, avisos).await["total"], 1);
    })
    .await;
}

// T-ALM-G02
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rf117_reponer_por_encima_del_umbral_conserva_la_alerta_abierta() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let alm = almacen(e, &raiz, "a").await;
        let art = articulo(e, &raiz, "pieza", 10).await;
        let alerta = bajar_del_umbral(e, &raiz, &art, &alm).await;
        let reposicion = mover(e, &raiz, movimiento(&art, &alm, "entrada", 3)).await;
        assert_eq!(reposicion["existencias"], 12);
        let lista = alertas(e, &raiz, &art, &alm).await;
        assert_eq!(lista["total"], 1);
        assert_eq!(id(&lista["datos"][0]), alerta);
        assert_eq!(lista["datos"][0]["estado"], "abierta");
        let ruta = format!("{EXISTENCIAS}?articulo_id={art}&almacen_id={alm}");
        let stock = ver(e, &raiz, &ruta).await;
        assert_eq!(stock["datos"][0]["bajo_minimo"], false);
        assert_eq!(stock["datos"][0]["alerta_id"], alerta);
    })
    .await;
}
