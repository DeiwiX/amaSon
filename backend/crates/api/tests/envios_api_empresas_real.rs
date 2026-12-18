//! API para empresas de principio a fin, contra una MariaDB real (RF-147, RF-145; RL2 §3, §6.5;
//! [PROVISIONAL · PI-121, PI-123]).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, los
//! clientes, las claves y los envíos de prueba se borran al empezar y al terminar.

mod qa_comun;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use qa_comun::{Entorno, Respuesta, dni, enviar, preparar};
use serde_json::{Value, json};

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

/// Ficha de empresa cliente; con `usuario`, vinculada a esa cuenta del portal.
async fn empresa(e: &Entorno, ventas: &str, usuario: Option<&str>, n: u32) -> String {
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(ventas),
            Some(json!({
                "tipo": "particular",
                "nombre": format!("Empresa API {n}"),
                "apellidos": "Prueba",
                "documento_fiscal": dni(72_000_000 + n),
                "email": e.externo(&format!("apiemp{n}")),
                "telefono": format!("600 100 {n:03}"),
                "direccion": {
                    "linea1": format!("Calle de la Prueba API {n}"),
                    "codigo_postal": "41010",
                    "localidad": "Sevilla",
                    "provincia": "Sevilla",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id = r.cuerpo["id"].as_str().expect("id").to_string();
    if let Some(u) = usuario {
        sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
            .bind(u.parse::<u64>().expect("número"))
            .bind(id.parse::<u64>().expect("número"))
            .execute(&e.pool)
            .await
            .expect("vincula");
    }
    id
}

#[tokio::test]
async fn logistica_emite_claves_y_la_empresa_envia_por_api() {
    let Some(e) = preparar("api-empresas").await else {
        return;
    };
    let raiz = e.raiz().await;
    e.alta(
        &raiz,
        &e.interno("ventas"),
        "interno",
        "VENTAS",
        Some("VENT"),
    )
    .await;
    e.alta(&raiz, &e.interno("admin"), "interno", "ADMIN", Some("ADM"))
        .await;
    e.alta(
        &raiz,
        &e.interno("jefe"),
        "interno",
        "JEFE_DEPTO",
        Some("VENT"),
    )
    .await;
    let usuario_emp = e
        .alta(&raiz, &e.interno("emp"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let admin = e.entrar(&e.interno("admin")).await;
    let jefe = e.entrar(&e.interno("jefe")).await;
    let con_cuenta = empresa(&e, &ventas, Some(&usuario_emp), 1).await;
    let sin_cuenta = empresa(&e, &ventas, None, 2).await;

    // --- Emitir: solo con el permiso sobre Logística, y a un cliente con cuenta.
    let claves = "/api/v1/envios/credenciales-api";
    let pedir_clave =
        |cliente: &str| json!({ "cliente_id": cliente, "nombre": "ERP de la tienda" });
    let r = e
        .pedir(
            Method::POST,
            claves,
            Some(&ventas),
            Some(pedir_clave(&con_cuenta)),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            claves,
            Some(&jefe),
            Some(pedir_clave(&con_cuenta)),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "jefe de Ventas: {}",
        r.cuerpo
    );
    let r = e
        .pedir(
            Method::POST,
            claves,
            Some(&admin),
            Some(pedir_clave(&sin_cuenta)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            claves,
            Some(&admin),
            Some(json!({ "cliente_id": con_cuenta, "nombre": "  " })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            claves,
            Some(&admin),
            Some(pedir_clave(&con_cuenta)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let clave = r.cuerpo["clave"].as_str().expect("clave").to_string();
    let cred_id = r.cuerpo["id"].as_str().expect("id").to_string();
    assert_eq!(r.cuerpo["prefijo"], &clave[..8]);
    assert_eq!(r.cuerpo["estado"], "activa");

    // --- El listado no enseña la clave; basta el permiso con cualquier ámbito.
    let lista = format!("{claves}?cliente_id={con_cuenta}");
    let r = e.pedir(Method::GET, &lista, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let datos = r.cuerpo.as_array().expect("lista");
    assert_eq!(datos.len(), 1);
    assert!(datos[0].get("clave").is_none(), "{}", r.cuerpo);
    let r = e.pedir(Method::GET, &lista, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    // --- Sin clave o con una inventada: 401.
    let externo = "/api/v1/envios/externo/envios";
    let r = e.pedir(Method::GET, externo, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = con_clave(&e, Method::GET, externo, &"0".repeat(64), None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // --- Con la clave: contrata, lista, consulta, paga y cancela otro.
    let envio = json!({
        "tipo_paquete": "PAQ_PEQ",
        "peso_g": 1200,
        "destino": {
            "destinatario": "Tienda Destino",
            "linea1": "Calle Larios 1",
            "codigo_postal": "29005",
            "localidad": "Málaga",
            "provincia": "Málaga",
        },
    });
    let r = con_clave(&e, Method::POST, externo, &clave, Some(envio.clone())).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["tipo"], "directo");
    assert_eq!(r.cuerpo["precio"]["centimos"], 595);
    assert_eq!(r.cuerpo["pagado"], false);
    let id = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = con_clave(&e, Method::GET, externo, &clave, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let ficha = format!("{externo}/{id}");
    let r = con_clave(&e, Method::GET, &ficha, &clave, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let r = con_clave(&e, Method::POST, &format!("{ficha}/pago"), &clave, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["pagado"], true);
    let r = con_clave(&e, Method::POST, externo, &clave, Some(envio)).await;
    let otro = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = con_clave(
        &e,
        Method::POST,
        &format!("{externo}/{otro}/cancelacion"),
        &clave,
        Some(json!({ "motivo": "Pedido anulado" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "cancelada");

    // --- La cuenta del portal ve lo mismo en «Mis envíos».
    let portal = e.entrar(&e.interno("emp")).await;
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/envios/mis-envios",
            Some(&portal),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["total"], 2, "{}", r.cuerpo);

    // --- Revocar: deja de valer al momento; no se revoca dos veces.
    let revocar = format!("{claves}/{cred_id}/revocacion");
    let r = e.pedir(Method::POST, &revocar, Some(&jefe), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e.pedir(Method::POST, &revocar, Some(&admin), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "revocada");
    let r = e.pedir(Method::POST, &revocar, Some(&admin), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = con_clave(&e, Method::GET, externo, &clave, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // --- Como mucho 5 activas por empresa.
    for _ in 0..5 {
        let r = e
            .pedir(
                Method::POST,
                claves,
                Some(&admin),
                Some(pedir_clave(&con_cuenta)),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    }
    let r = e
        .pedir(
            Method::POST,
            claves,
            Some(&admin),
            Some(pedir_clave(&con_cuenta)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- La clave no queda en la auditoría.
    let (n,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM nucleo_auditoria WHERE valores_despues LIKE ?")
            .bind(format!("%{clave}%"))
            .fetch_one(&e.pool)
            .await
            .expect("auditoría");
    assert_eq!(n, 0);

    e.limpiar().await;
}
