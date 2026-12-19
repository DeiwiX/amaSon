//! Casos de prueba de `envios` por HTTP (plan de pruebas, bloque de Kenneth; T-ENV-D, E, F y G).
//!
//! Complementan los recorridos de `envios_real.rs`, `envios_directos_real.rs`,
//! `envios_tarifas_real.rs`, `envios_api_empresas_real.rs` y `envios_preparar_cancelar_real.rs`,
//! que siguen vigentes. Cada caso lleva su identificador (`T-ENV-xxx`) en un comentario.
//!
//! Solo se ejecutan si existe `AMASON_BD_URL_PRUEBAS`, nunca contra la BD real. Datos ficticios
//! (RF-06) con prefijo propio por caso; se borran al empezar y al terminar.
//!
//! Los defectos encontrados llevan `#[ignore = "QA-xx: …"]` hasta su corrección
//! (`docs/qa/informe-qa.md`).

mod qa_comun;

use std::sync::Arc;
use std::time::Duration;

use api::estado::{EstadoApp, InfoModulo};
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::Utc;
use envios::interfaz::{self, DatosRecogida, DireccionDestino, NuevaOrden, Origen};
use nucleo::eventos::BusEventos;
use qa_comun::{Entorno, dni, enviar, preparar};
use serde_json::{Value, json};
use tokio::sync::Mutex;

/// Los casos comparten el superadministrador y la BD: van de uno en uno.
static TURNO: Mutex<()> = Mutex::const_new(());

const CALLE: &str = "Calle Casos Envios";
const NOMBRE: &str = "Prueba casos envios";

/// Borra lo que crean estos casos: envíos directos de sus clientes, órdenes de sus pedidos,
/// claves de API, clientes, artículos y usuarios.
async fn limpiar(e: &Entorno) {
    e.limpiar_facturacion().await;
    let externo = format!("{}%@externo.example", e.prefijo);
    let calle = format!("{CALLE}%");
    let nombre = format!("{NOMBRE}%");
    // Órdenes de los clientes de la prueba: por pedido (Marketplace) o por cuenta (directos).
    let ordenes = "SELECT o.id FROM envios_orden o \
         LEFT JOIN pedidos_pedido p ON p.id = o.pedido_id \
         LEFT JOIN terceros_cliente c ON c.id = p.cliente_id \
         LEFT JOIN terceros_cliente d ON d.usuario_id = o.cliente_usuario_id \
         WHERE c.email LIKE ? OR d.email LIKE ?";
    let ids: Vec<(u64,)> = sqlx::query_as(ordenes)
        .bind(&externo)
        .bind(&externo)
        .fetch_all(&e.pool)
        .await
        .expect("órdenes de la prueba");
    for (orden,) in ids {
        for sql in [
            "DELETE a FROM marketplace_aviso_logistica a JOIN envios_orden o \
             ON o.codigo = a.orden_codigo WHERE o.id = ?",
            "DELETE FROM envios_aviso WHERE orden_id = ?",
            "DELETE FROM envios_orden_recogida WHERE orden_id = ?",
            "DELETE x FROM envios_evento x JOIN envios_paquete q ON q.id = x.paquete_id \
             JOIN envios_envio v ON v.id = q.envio_id WHERE v.orden_id = ?",
            "DELETE x FROM envios_cancelacion x JOIN envios_envio v ON v.id = x.envio_id \
             WHERE v.orden_id = ?",
            "DELETE q FROM envios_paquete q JOIN envios_envio v ON v.id = q.envio_id \
             WHERE v.orden_id = ?",
            "DELETE FROM envios_envio WHERE orden_id = ?",
            "DELETE FROM envios_orden_evento WHERE orden_id = ?",
            "DELETE FROM envios_entrega_punto WHERE orden_id = ?",
            "DELETE FROM envios_orden WHERE id = ?",
        ] {
            sqlx::query(sql)
                .bind(orden)
                .execute(&e.pool)
                .await
                .unwrap_or_else(|error| panic!("limpieza: {sql}: {error}"));
        }
    }
    for (sql, patron) in [
        (
            "DELETE k FROM envios_credencial_api k JOIN terceros_cliente c ON c.id = k.cliente_id \
             WHERE c.email LIKE ?",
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
            .unwrap_or_else(|error| panic!("limpieza: {sql}: {error}"));
    }
    e.limpiar().await;
}

fn numero(texto: &str) -> u64 {
    texto.parse().expect("número")
}

/// Ficha de cliente del tipo indicado; con `usuario`, vinculada a esa cuenta del portal (PI-68).
async fn cliente(e: &Entorno, ventas: &str, tipo: &str, usuario: Option<&str>, n: u32) -> String {
    let mut ficha = json!({
        "tipo": tipo,
        "nombre": format!("Cliente casos {n}"),
        "documento_fiscal": dni(73_100_000 + n),
        "email": e.externo(&format!("cliente{n}")),
        "telefono": format!("600 200 {n:03}"),
        "direccion": {
            "linea1": format!("{CALLE} {n}"),
            "codigo_postal": "28001",
            "localidad": "Madrid",
            "provincia": "Madrid",
        },
    });
    if tipo == "particular" {
        ficha["apellidos"] = json!("Prueba");
    }
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(ventas),
            Some(ficha),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id = r.cuerpo["id"].as_str().expect("id").to_string();
    if let Some(u) = usuario {
        sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
            .bind(numero(u))
            .bind(numero(&id))
            .execute(&e.pool)
            .await
            .expect("vincula");
    }
    id
}

fn destino() -> Value {
    json!({
        "destinatario": "Rosario Destinataria Privada",
        "linea1": "Calle Secreta del Destino 7",
        "codigo_postal": "29005",
        "localidad": "Málaga",
        "provincia": "Málaga",
    })
}

fn cotizacion(tipo: &str, peso: u32, cp_origen: &str, cp_destino: &str) -> Value {
    json!({
        "tipo_paquete": tipo,
        "peso_g": peso,
        "codigo_postal_origen": cp_origen,
        "codigo_postal_destino": cp_destino,
    })
}

/// Logística y una clienta con cuenta que contrata y paga un envío directo. Devuelve los tokens
/// de Logística y de la clienta, el id de su cuenta y el id y el código del envío.
async fn directo_pagado(e: &Entorno) -> (String, String, String, String, String) {
    let raiz = e.raiz().await;
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    e.alta(
        &raiz,
        &e.interno("logistica"),
        "interno",
        "LOGISTICA",
        Some("LOG"),
    )
    .await;
    let usuario = e
        .alta(&raiz, &e.interno("clienta"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let clienta = e.entrar(&e.interno("clienta")).await;
    cliente(e, &ventas, "particular", Some(&usuario), 1).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/directos",
            Some(&clienta),
            Some(json!({
                "tipo_paquete": "PAQ_PEQ",
                "peso_g": 800,
                "destino": destino(),
                "destinatario_email": "rosario.privada@ejemplo.example",
                "destinatario_telefono": "699 111 222",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id = r.cuerpo["id"].as_str().expect("id").to_string();
    let codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/envios/directos/{id}/pago"),
            Some(&clienta),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    (logistica, clienta, usuario, id, codigo)
}

// T-ENV-D02 · RF-25, PI-12
#[tokio::test]
async fn pi12_el_cambio_de_estado_distingue_validacion_y_conflicto() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("envios-casos-estado").await else {
        return;
    };
    limpiar(&e).await;
    let (logistica, _, _, id, _) = directo_pagado(&e).await;
    let estado = format!("/api/v1/envios/ordenes/{id}/estado");
    let pedir = |cuerpo: Value| e.pedir(Method::POST, &estado, Some(&logistica), Some(cuerpo));

    // Un id que no existe: 404.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/ordenes/999999999/estado",
            Some(&logistica),
            Some(json!({ "estado": "recogida_pendiente" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    // Un estado que no existe: 422 con el campo.
    let r = pedir(json!({ "estado": "volando" })).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "estado");
    // Una incidencia sin nota: 422 en la nota.
    let r = pedir(json!({ "estado": "incidencia", "nota": "   " })).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "nota");
    // Un salto del recorrido: 409, y la orden sigue como estaba.
    let r = pedir(json!({ "estado": "entregada" })).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    assert_eq!(r.tipo(), "application/problem+json");
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/ordenes/{id}"),
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "recibida");
    // El paso siguiente sí vale y queda en el historial con su autor.
    let r = pedir(json!({ "estado": "recogida_pendiente", "nota": "Avisado el cliente" })).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "recogida_pendiente");
    let eventos = r.cuerpo["eventos"].as_array().expect("historial");
    let ultimo = eventos
        .iter()
        .find(|ev| ev["estado"] == "recogida_pendiente")
        .expect("el cambio está en el historial");
    assert_eq!(ultimo["nota"], "Avisado el cliente");
    assert!(
        ultimo["usuario_nombre"].is_string(),
        "con su autor: {ultimo}"
    );
    assert!(ultimo["momento"].is_string());
    // Los intentos rechazados no dejan rastro en el historial.
    assert!(
        !eventos
            .iter()
            .any(|ev| ev["estado"] == "entregada" || ev["estado"] == "incidencia"),
        "{}",
        r.cuerpo
    );

    limpiar(&e).await;
}

// T-ENV-D04 y T-ENV-D05 · RF-26, RNF-05, RNF-14 · [PROPUESTA · RL2] para el envío directo
#[tokio::test]
async fn rnf05_el_seguimiento_publico_omite_los_datos_privados() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("envios-casos-seguimiento").await else {
        return;
    };
    limpiar(&e).await;
    let (logistica, clienta, _, id, codigo) = directo_pagado(&e).await;
    let nota_interna = "Nota interna: portero con malas pulgas";
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/envios/ordenes/{id}/estado"),
            Some(&logistica),
            Some(json!({ "estado": "recogida_pendiente", "nota": nota_interna })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);

    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/seguimiento/{}", codigo.to_lowercase()),
            None,
            None,
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "con el código en minúsculas: {}",
        r.cuerpo
    );
    assert_eq!(r.cuerpo["estado"], "recogida_pendiente");
    let texto = r.cuerpo.to_string();
    for privado in [
        "Rosario",
        "Calle Secreta",
        "699 111 222",
        "rosario.privada",
        CALLE,
        "malas pulgas",
    ] {
        assert!(!texto.contains(privado), "{privado} en {texto}");
    }

    // Un número mal formado y uno bien formado que no existe dan la misma respuesta.
    let mal = e
        .pedir(
            Method::GET,
            "/api/v1/envios/seguimiento/%3Cscript%3E",
            None,
            None,
        )
        .await;
    let inexistente = e
        .pedir(
            Method::GET,
            "/api/v1/envios/seguimiento/ENV-1999-999999",
            None,
            None,
        )
        .await;
    assert_eq!(mal.status, StatusCode::NOT_FOUND);
    assert_eq!(inexistente.status, StatusCode::NOT_FOUND);
    assert_eq!(mal.cuerpo["detail"], inexistente.cuerpo["detail"]);
    assert_eq!(mal.cuerpo["codigo"], inexistente.cuerpo["codigo"]);

    // En el portal, el envío de otro cliente es como uno que no existe (RF-14, RNF-05).
    let raiz = e.token(&e.interno("root"), qa_comun::CLAVE_NUEVA).await;
    let otro = e
        .alta(&raiz, &e.interno("otra"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.token(&e.interno("ventas"), qa_comun::CLAVE_NUEVA).await;
    cliente(&e, &ventas, "particular", Some(&otro), 5).await;
    let otra = e.entrar(&e.interno("otra")).await;
    let ajeno = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/directos/{id}"),
            Some(&otra),
            None,
        )
        .await;
    let nada = e
        .pedir(
            Method::GET,
            "/api/v1/envios/directos/999999999",
            Some(&otra),
            None,
        )
        .await;
    assert_eq!(ajeno.status, StatusCode::NOT_FOUND);
    assert_eq!(nada.status, StatusCode::NOT_FOUND);
    assert_eq!(ajeno.cuerpo["detail"], nada.cuerpo["detail"]);
    let propio = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/directos/{id}"),
            Some(&clienta),
            None,
        )
        .await;
    assert_eq!(propio.status, StatusCode::OK, "{}", propio.cuerpo);

    limpiar(&e).await;
}

// T-ENV-D12 · RF-24, PI-15: Logística da de alta un extra y la cotización lo suma; uno que no
// existe o de baja es un dato no válido.
#[tokio::test]
async fn rf24_la_cotizacion_incorpora_los_extras_configurados() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("envios-casos-extras").await else {
        return;
    };
    let borrar = || async {
        sqlx::query("DELETE FROM envios_extra WHERE codigo = 'QA_SEGURO'")
            .execute(&e.pool)
            .await
            .expect("extra de la prueba");
    };
    limpiar(&e).await;
    borrar().await;
    let raiz = e.raiz().await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/extras",
            Some(&raiz),
            Some(
                json!({ "codigo": "qa_seguro", "nombre": "Seguro de prueba", "precio_cent": 250 }),
            ),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["codigo"], "QA_SEGURO");
    let publicos = e
        .pedir(Method::GET, "/api/v1/envios/extras", None, None)
        .await;
    let cotizar = |extras: Value| {
        let mut c = cotizacion("PAQ_PEQ", 800, "28001", "29005");
        c["extras"] = extras;
        e.pedir(Method::POST, "/api/v1/envios/cotizacion", None, Some(c))
    };
    let sin = cotizar(json!([])).await;
    let con = cotizar(json!(["QA_SEGURO", "qa_seguro"])).await;
    let desconocido = cotizar(json!(["NO_EXISTE"])).await;
    let baja = e
        .pedir(
            Method::POST,
            "/api/v1/envios/extras/QA_SEGURO/baja",
            Some(&raiz),
            Some(json!({ "motivo": "Fin de la prueba" })),
        )
        .await;
    let de_baja = cotizar(json!(["QA_SEGURO"])).await;
    borrar().await;
    limpiar(&e).await;

    assert_eq!(publicos.status, StatusCode::OK, "{}", publicos.cuerpo);
    assert!(
        publicos
            .cuerpo
            .as_array()
            .expect("lista")
            .iter()
            .any(|x| x["codigo"] == "QA_SEGURO"),
        "{}",
        publicos.cuerpo
    );
    assert_eq!(sin.status, StatusCode::OK, "{}", sin.cuerpo);
    assert_eq!(con.status, StatusCode::OK, "{}", con.cuerpo);
    let precio = |r: &Value| {
        r["precio"]["centimos"]
            .as_i64()
            .expect("precio en céntimos")
    };
    assert_eq!(
        precio(&con.cuerpo) - precio(&sin.cuerpo),
        250,
        "un extra repetido cuenta una vez"
    );
    assert_eq!(con.cuerpo["extras"][0]["codigo"], "QA_SEGURO");
    assert_eq!(con.cuerpo["extras"].as_array().map(Vec::len), Some(1));
    for r in [&desconocido, &de_baja] {
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["campo"], "extras");
    }
    assert_eq!(baja.status, StatusCode::OK, "{}", baja.cuerpo);
}

// T-ENV-A04 (segunda parte) · RF-28 · [PROVISIONAL · PI-31] para la fórmula y el calendario
#[tokio::test]
async fn rf28_el_plazo_responde_a_la_configuracion() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("envios-casos-plazos").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    let r = e
        .pedir(Method::GET, "/api/v1/ident/parametros", Some(&raiz), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let parametros = r.cuerpo["datos"]
        .as_array()
        .or_else(|| r.cuerpo.as_array())
        .cloned()
        .unwrap_or_default();
    let plazo = parametros.iter().find(|p| {
        p["clave"]
            .as_str()
            .is_some_and(|c| c == "envios.dias_misma_provincia")
    });
    let Some(plazo) = plazo.cloned() else {
        limpiar(&e).await;
        panic!("no hay ningún parámetro de plazos de entrega: {}", r.cuerpo);
    };
    // Mismo envío, con el parámetro cambiado: cambian los días y la fecha estimada.
    let clave = plazo["clave"].as_str().expect("clave").to_string();
    let original = plazo["valor"].as_str().expect("valor").to_string();
    let cotizar = || {
        e.pedir(
            Method::POST,
            "/api/v1/envios/cotizacion",
            None,
            Some(cotizacion("PAQ_PEQ", 800, "29001", "29590")),
        )
    };
    let antes = cotizar().await;
    let otro = (original.parse::<u32>().expect("entero") + 2).to_string();
    let cambio = format!("/api/v1/ident/parametros/{clave}");
    let r = e
        .pedir(
            Method::PATCH,
            &cambio,
            Some(&raiz),
            Some(json!({ "valor": otro })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let despues = cotizar().await;
    e.pedir(
        Method::PATCH,
        &cambio,
        Some(&raiz),
        Some(json!({ "valor": original })),
    )
    .await;
    limpiar(&e).await;
    assert_ne!(
        antes.cuerpo["dias_laborables"],
        despues.cuerpo["dias_laborables"]
    );
    assert_ne!(
        antes.cuerpo["fecha_estimada"],
        despues.cuerpo["fecha_estimada"]
    );
}

// T-ENV-D14 · RF-147 · [PROPUESTA · RL2] [PROVISIONAL · PI-121, PI-123]
#[tokio::test]
async fn rf147_solo_una_empresa_puede_recibir_claves() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("envios-casos-claves-tipo").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    let usuario = e
        .alta(&raiz, &e.interno("parti"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let particular = cliente(&e, &ventas, "particular", Some(&usuario), 2).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/credenciales-api",
            Some(&raiz),
            Some(json!({ "cliente_id": particular, "nombre": "Mi tienda" })),
        )
        .await;
    let rechazada =
        r.status == StatusCode::CONFLICT || r.status == StatusCode::UNPROCESSABLE_ENTITY;
    let (claves,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM envios_credencial_api WHERE cliente_id = ?")
            .bind(numero(&particular))
            .fetch_one(&e.pool)
            .await
            .expect("claves");
    limpiar(&e).await;
    assert!(rechazada, "a un particular: {} {}", r.status, r.cuerpo);
    assert_eq!(claves, 0, "no se crea ninguna clave");
}

// T-ENV-D14 (concurrencia) · RF-147, RNF-08 · [PROPUESTA · RL2] [PROVISIONAL · PI-121, PI-123]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rf147_dos_emisiones_no_superan_el_maximo_de_claves() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("envios-casos-claves-max").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    let usuario = e
        .alta(&raiz, &e.interno("empresa"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let empresa = cliente(&e, &ventas, "empresa", Some(&usuario), 3).await;
    let claves = "/api/v1/envios/credenciales-api";
    let pedir = |n: u32| {
        e.pedir(
            Method::POST,
            claves,
            Some(&raiz),
            Some(json!({ "cliente_id": empresa, "nombre": format!("Clave {n}") })),
        )
    };
    let mut superado = false;
    // Se repite: es una carrera; basta una vez para demostrarla.
    for intento in 0..10 {
        sqlx::query("DELETE FROM envios_credencial_api WHERE cliente_id = ?")
            .bind(numero(&empresa))
            .execute(&e.pool)
            .await
            .expect("borra las claves");
        for n in 0..4 {
            let r = pedir(n).await;
            assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        }
        let (a, b) = tokio::join!(pedir(10 + intento), pedir(20 + intento));
        let mut estados = [a.status, b.status];
        estados.sort();
        let (activas,): (i64,) = sqlx::query_as(
            "SELECT COUNT(*) FROM envios_credencial_api WHERE cliente_id = ? \
             AND revocada_en IS NULL",
        )
        .bind(numero(&empresa))
        .fetch_one(&e.pool)
        .await
        .expect("activas");
        // Una entra y la otra choca con el límite; quedan exactamente cinco.
        if estados != [StatusCode::CREATED, StatusCode::CONFLICT] || activas != 5 {
            superado = true;
            break;
        }
    }
    let (activas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM envios_credencial_api WHERE cliente_id = ? \
         AND revocada_en IS NULL",
    )
    .bind(numero(&empresa))
    .fetch_one(&e.pool)
    .await
    .expect("activas");
    limpiar(&e).await;
    assert!(
        !superado,
        "dos emisiones a la vez no dan un 201 y un 409, o dejan {activas} claves activas"
    );
}

// T-ENV-G04 · RF-25, RF-144, PI-122 · [PROPUESTA · RL2]
#[tokio::test]
async fn rf144_el_aviso_devuelve_fecha_y_detalle_comunicable() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("envios-casos-aviso").await else {
        return;
    };
    limpiar(&e).await;
    let raiz = e.raiz().await;
    for (nombre, rol, depto) in [
        ("logistica", "LOGISTICA", "LOG"),
        ("ventas", "VENTAS", "VENT"),
        ("compras", "COMPRAS", "COMP"),
    ] {
        e.alta(&raiz, &e.interno(nombre), "interno", rol, Some(depto))
            .await;
    }
    let comprador = e
        .alta(&raiz, &e.interno("comprador"), "cliente", "CLIENTE", None)
        .await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let compras = e.entrar(&e.interno("compras")).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/catalogo/articulos",
            Some(&compras),
            Some(json!({
                "nombre": format!("{NOMBRE} jarrón"),
                "precio_venta": { "centimos": 1500, "moneda": "EUR" },
                "impuesto": "IVA21",
                "gestiona_stock": false,
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let articulo = r.cuerpo["id"].as_str().expect("id").to_string();
    let cliente_id = cliente(&e, &ventas, "particular", Some(&comprador), 4).await;
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/pedidos/pedidos",
            Some(&ventas),
            Some(json!({
                "cliente_id": cliente_id,
                "canal": "portal",
                "lineas": [{ "articulo_id": articulo, "cantidad": 1 }],
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let pedido_id = numero(r.cuerpo["id"].as_str().expect("id"));
    let pedido_codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();

    // La orden, como la crea el Marketplace; la mercancía la tiene el vendedor (PI-120).
    let recogida = DireccionDestino {
        destinatario: "Vendedor Ficticio SL",
        linea1: "Polígono de Prueba 9",
        linea2: None,
        codigo_postal: "29590",
        localidad: "Campanillas",
        provincia: "Málaga",
        pais: "ES",
    };
    let recogidas = [DatosRecogida {
        proveedor_id: None,
        direccion: recogida,
        telefono: None,
        unidades: 1,
    }];
    let mut tx = e.pool.begin().await.expect("transacción");
    let orden = interfaz::crear_orden(
        &mut tx,
        &NuevaOrden {
            pedido_id,
            pedido_codigo: &pedido_codigo,
            cliente_usuario_id: Some(numero(&comprador)),
            origen: Origen::Vendedor,
            almacen_id: None,
            unidades: 1,
            destino: DireccionDestino {
                destinatario: "Comprador Ficticio",
                linea1: "Calle Casos Envios 99",
                linea2: None,
                codigo_postal: "29001",
                localidad: "Málaga",
                provincia: "Málaga",
                pais: "ES",
            },
            direccion_destino_id: None,
            punto_recogida: None,
            plazo_entrega: Utc::now().date_naive() + chrono::Days::new(3),
            peso_g: Some(900),
            recogidas: &recogidas,
        },
        numero(&comprador),
    )
    .await
    .expect("orden");
    tx.commit().await.expect("orden creada");

    let nota = "El paquete llegó con la caja rota; se repone";
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/envios/ordenes/{}/estado", orden.id),
            Some(&logistica),
            Some(json!({ "estado": "incidencia", "nota": nota })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let (contenido,): (String,) = sqlx::query_as(
        "SELECT contenido FROM envios_aviso WHERE orden_id = ? ORDER BY id DESC LIMIT 1",
    )
    .bind(orden.id)
    .fetch_one(&e.pool)
    .await
    .expect("aviso de la incidencia");
    limpiar(&e).await;
    let datos: Value = serde_json::from_str(&contenido).expect("JSON");
    assert_eq!(datos["estado"], "incidencia");
    // [PROPUESTA · RL2] Nombre del campo por acordar con Marketplace (PI-122): «nota».
    assert_eq!(
        datos["nota"], nota,
        "el aviso no lleva la nota de la incidencia: {datos}"
    );
}

// T-ENV-G05 · RF-88, RF-145, RNF-12, RNF-17 · [PROPUESTA · RL2]
#[tokio::test]
async fn rf145_el_cambio_manual_del_directo_actualiza_la_campana() {
    let _turno = TURNO.lock().await;
    let Some(e) = preparar("envios-casos-campana").await else {
        return;
    };
    limpiar(&e).await;
    let (logistica, _, usuario, id, _) = directo_pagado(&e).await;

    // Un servidor con su propio bus, para ver qué anuncia (como `eventos_real.rs`).
    let bus = BusEventos::new(64);
    let mut escucha = bus.suscribir();
    let app = api::router(EstadoApp {
        pool: e.pool.clone(),
        eventos: bus.clone(),
        modulos: Arc::new(
            qa_comun::MODULOS
                .iter()
                .map(|c| InfoModulo {
                    codigo: (*c).into(),
                    nombre: (*c).into(),
                    version: "0.1.0".into(),
                })
                .collect(),
        ),
        cookies_seguras: true,
        correo_publico: None,
        correo_interno: None,
    });
    let peticion = Request::builder()
        .method(Method::POST)
        .uri(format!("/api/v1/envios/ordenes/{id}/estado"))
        .header(header::AUTHORIZATION, format!("Bearer {logistica}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "estado": "recogida_pendiente" }).to_string(),
        ))
        .expect("petición");
    let r = enviar(&app, peticion).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);

    // El aviso se guarda (RF-88)…
    let (avisos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_notificacion WHERE usuario_id = ? \
         AND evento = 'envios.envio_directo_cambiado'",
    )
    .bind(numero(&usuario))
    .fetch_one(&e.pool)
    .await
    .expect("avisos");
    assert_eq!(avisos, 1);
    // …y la campana de la clienta se entera al momento (RNF-12).
    let mut anunciado = false;
    while let Ok(Ok(ev)) = tokio::time::timeout(Duration::from_millis(300), escucha.recv()).await {
        if ev.modulo == "notif"
            && ev.tipo == notif::interfaz::EVENTO_AVISOS_NUEVOS
            && ev.datos["usuarios"]
                .as_array()
                .is_some_and(|u| u.iter().any(|x| x == usuario.as_str()))
        {
            anunciado = true;
        }
    }
    limpiar(&e).await;
    assert!(anunciado, "la campana no recibe el aviso nuevo");
}
