//! API de Logística para empresas de principio a fin, contra una MariaDB real (RL2 §3, §6.5;
//! PI-121, PI-123) [PROPUESTA · RL2].
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): todo lo que crea la
//! prueba se borra al empezar y al terminar.

mod qa_comun;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use qa_comun::{Entorno, Respuesta, enviar, preparar};
use serde_json::{Value, json};

const CALLE: &str = "Calle de la Prueba API Empresas";

async fn limpiar(e: &Entorno) {
    let externo = format!("{}%@externo.example", e.prefijo);
    let calle = format!("{CALLE}%");
    for (sql, patron) in [
        (
            "DELETE k FROM envios_credencial_api k JOIN terceros_cliente c ON c.id = k.cliente_id \
             WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE v FROM envios_evento v JOIN envios_paquete p ON p.id = v.paquete_id \
             JOIN envios_envio s ON s.id = p.envio_id \
             JOIN terceros_cliente c ON c.id = s.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE p FROM envios_paquete p JOIN envios_envio s ON s.id = p.envio_id \
             JOIN terceros_cliente c ON c.id = s.cliente_id WHERE c.email LIKE ?",
            externo.as_str(),
        ),
        (
            "DELETE s FROM envios_envio s JOIN terceros_cliente c ON c.id = s.cliente_id \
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
    ] {
        sqlx::query(sql)
            .bind(patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
    e.limpiar().await;
}

/// Petición con la clave de la API en `X-Api-Key`.
async fn con_clave(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    clave: &str,
    cuerpo: Option<Value>,
) -> Respuesta {
    let peticion = Request::builder()
        .method(metodo)
        .uri(ruta)
        .header("x-api-key", clave);
    let peticion = match cuerpo {
        Some(v) => peticion
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string())),
        None => peticion.body(Body::empty()),
    }
    .expect("petición");
    enviar(&e.app, peticion).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn logistica_emite_credenciales_y_la_empresa_contrata_por_api() {
    let Some(e) = preparar("apiemp").await else {
        return;
    };
    limpiar(&e).await;

    let raiz = e.raiz().await;
    e.alta(
        &raiz,
        &e.interno("jefe"),
        "interno",
        "JEFE_DEPTO",
        Some("LOG"),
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
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    let usuario = e
        .alta(&raiz, &e.interno("tienda"), "cliente", "CLIENTE", None)
        .await;
    let jefe = e.entrar(&e.interno("jefe")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let ventas = e.entrar(&e.interno("ventas")).await;

    let mut clientes = Vec::new();
    for (n, nombre) in [(1, "tienda"), (2, "otra")] {
        let r = e
            .pedir(
                Method::POST,
                "/api/v1/terceros/clientes",
                Some(&ventas),
                Some(json!({
                    "tipo": "particular",
                    "nombre": "Empresa",
                    "apellidos": format!("Prueba API {nombre}"),
                    "documento_fiscal": qa_comun::dni(53_000_000 + n),
                    "email": e.externo(nombre),
                    "telefono": "600 000 501",
                    "direccion": {
                        "linea1": format!("{CALLE} {n}"),
                        "codigo_postal": "29001",
                        "localidad": "Málaga",
                        "provincia": "Málaga",
                    },
                })),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        clientes.push(r.cuerpo["id"].as_str().expect("id").to_string());
    }
    sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
        .bind(usuario.parse::<u64>().expect("id"))
        .bind(clientes[0].parse::<u64>().expect("id"))
        .execute(&e.pool)
        .await
        .expect("vincula");

    // --- Emitir: Logística sin el permiso 403; cliente sin cuenta del portal 409; con ella 201.
    let credenciales = "/api/v1/envios/credenciales-api";
    let peticion = |cliente: &str| json!({ "cliente_id": cliente, "nombre": "ERP de la tienda" });
    let r = e
        .pedir(
            Method::POST,
            credenciales,
            Some(&logistica),
            Some(peticion(&clientes[0])),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            credenciales,
            Some(&jefe),
            Some(peticion(&clientes[1])),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            credenciales,
            Some(&jefe),
            Some(peticion(&clientes[0])),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let clave = r.cuerpo["clave"].as_str().expect("clave").to_string();
    let credencial = r.cuerpo["credencial"]["id"]
        .as_str()
        .expect("id")
        .to_string();
    assert_eq!(r.cuerpo["credencial"]["prefijo"], &clave[..8]);
    // La clave no se guarda en claro ni vuelve a enseñarse.
    let r = e
        .pedir(
            Method::GET,
            &format!("{credenciales}?cliente_id={}", clientes[0]),
            Some(&jefe),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo.as_array().expect("lista").len(), 1);
    assert!(!r.cuerpo.to_string().contains(&clave));

    // --- API externa: sin clave o con una falsa, 401; con la buena contrata.
    let externo = "/api/v1/envios/externo/envios";
    let r = e.pedir(Method::GET, externo, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = con_clave(&e, Method::GET, externo, &"0".repeat(64), None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let envio = json!({
        "tipo_paquete": "PAQ_PEQ",
        "peso_g": 1200,
        "destinatario": { "nombre": "Cliente Final" },
        "destino": {
            "linea1": format!("{CALLE} destino"),
            "codigo_postal": "28001",
            "localidad": "Madrid",
            "provincia": "Madrid",
        },
    });
    let r = con_clave(&e, Method::POST, externo, &clave, Some(envio)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["etiqueta"], "particular");
    assert_eq!(r.cuerpo["precio"]["centimos"], 595);
    let codigo = r.cuerpo["codigo_seguimiento"]
        .as_str()
        .expect("código")
        .to_string();
    let r = con_clave(&e, Method::GET, externo, &clave, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let r = con_clave(
        &e,
        Method::GET,
        &format!("{externo}/{codigo}"),
        &clave,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["pasos"].as_array().expect("pasos").len(), 1);
    let r = con_clave(
        &e,
        Method::GET,
        &format!("{externo}/AMS-1999-000001"),
        &clave,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Revocar: deja de valer al momento; dos veces, 409.
    let revocar = format!("{credenciales}/{credencial}/revocacion");
    let r = e.pedir(Method::POST, &revocar, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "revocada");
    assert!(r.cuerpo["ultimo_uso_en"].is_string());
    let r = e.pedir(Method::POST, &revocar, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = con_clave(&e, Method::GET, externo, &clave, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    limpiar(&e).await;
}
