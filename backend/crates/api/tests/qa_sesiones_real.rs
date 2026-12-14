//! QA · Sesiones, tokens y contraseñas de principio a fin, contra una MariaDB real.
//!
//! Casos límite de ADR-0009 que no cubren las pruebas de `ident`: tokens manipulados o cerrados,
//! reutilización del token de renovación, cambio de contraseña con varias sesiones, política de
//! contraseñas en sus bordes y bloqueo sin revelar si la cuenta existe.
//! Requisitos: RF-94, RNF-05, PI-68 y PI-69.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{CLAVE_INICIAL, CLAVE_NUEVA, preparar};
use serde_json::json;

const SESION: &str = "/api/v1/ident/sesion";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sesiones_y_contrasenas_en_sus_limites() {
    let Some(e) = preparar("sesiones").await else {
        return;
    };
    let raiz = e.raiz().await;
    let ana = e.interno("ana");
    e.alta(&raiz, &ana, "interno", "VENTAS", Some("VENT")).await;

    // --- 1. Con la contraseña inicial solo se puede cambiar la contraseña (PI-69).
    let inicial = e.token(&ana, CLAVE_INICIAL).await;
    let r = e
        .pedir(Method::GET, "/api/v1/correo/buzon", Some(&inicial), None)
        .await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "usa la app sin cambiar la contraseña inicial: {}",
        r.cuerpo
    );

    // --- 2. Política de contraseñas en sus bordes: 10 a 128 caracteres y distinta del correo.
    let cambiar = format!("{SESION}/cambiar-contrasena");
    for (nueva, motivo) in [
        ("123456789".to_string(), "9 caracteres"),
        ("x".repeat(129), "129 caracteres"),
        (ana.clone(), "igual al correo"),
        (ana.to_uppercase(), "el correo en mayúsculas"),
    ] {
        let r = e
            .pedir(
                Method::POST,
                &cambiar,
                Some(&inicial),
                Some(json!({ "contrasena_actual": CLAVE_INICIAL, "contrasena_nueva": nueva })),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "acepta una contraseña de {motivo}"
        );
    }
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&inicial),
            Some(
                json!({ "contrasena_actual": "no-es-la-actual", "contrasena_nueva": CLAVE_NUEVA }),
            ),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "cambia sin la contraseña actual"
    );
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&inicial),
            Some(json!({ "contrasena_actual": CLAVE_INICIAL, "contrasena_nueva": "ñandú-ünïcódé-€" })),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::NO_CONTENT,
        "rechaza 10 caracteres Unicode: {}",
        r.cuerpo
    );
    let unicode = "ñandú-ünïcódé-€";
    let maxima = "a".repeat(128);
    let t = e.token(&ana, unicode).await;
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&t),
            Some(json!({ "contrasena_actual": unicode, "contrasena_nueva": maxima })),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::NO_CONTENT,
        "rechaza 128 caracteres: {}",
        r.cuerpo
    );

    // --- 3. Cambiar la contraseña cierra las demás sesiones, no la propia (ADR-0009).
    let una = e.token(&ana, &maxima).await;
    let otra = e.token(&ana, &maxima).await;
    let web = e.iniciar(&ana, &maxima, "web").await;
    assert_eq!(web.status, StatusCode::OK);
    let r = e
        .pedir(
            Method::POST,
            &cambiar,
            Some(&una),
            Some(json!({ "contrasena_actual": maxima, "contrasena_nueva": CLAVE_NUEVA })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    assert_eq!(
        e.pedir(Method::GET, SESION, Some(&una), None).await.status,
        StatusCode::OK
    );
    assert_eq!(
        e.pedir(Method::GET, SESION, Some(&otra), None).await.status,
        StatusCode::UNAUTHORIZED,
        "la otra sesión sigue viva tras cambiar la contraseña"
    );

    // --- 4. Tokens manipulados, vacíos o de otra forma: 401 y formato de problema.
    let valido = e.token(&ana, CLAVE_NUEVA).await;
    let mut cambiado = valido.clone();
    let ultimo = cambiado.pop().expect("token");
    cambiado.push(if ultimo == 'A' { 'B' } else { 'A' });
    for malo in [
        cambiado.as_str(),
        "",
        "x",
        "' OR '1'='1",
        &format!("{valido}{valido}"),
    ] {
        let r = e.pedir(Method::GET, SESION, Some(malo), None).await;
        assert_eq!(
            r.status,
            StatusCode::UNAUTHORIZED,
            "token «{malo}» aceptado"
        );
        assert_eq!(r.tipo(), "application/problem+json");
    }

    // --- 5. Cerrar sesión invalida el token al instante.
    let r = e.pedir(Method::DELETE, SESION, Some(&valido), None).await;
    assert!(r.status.is_success());
    let r = e.pedir(Method::GET, SESION, Some(&valido), None).await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "el token cerrado sigue sirviendo"
    );

    // --- 6. Renovar rota el token; reutilizar el antiguo revoca la sesión entera (ADR-0009).
    let renovar = format!("{SESION}/renovar");
    let viejo = e.token(&ana, CLAVE_NUEVA).await;
    let r = e.pedir(Method::POST, &renovar, Some(&viejo), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let nuevo = r.cuerpo["token"].as_str().expect("token nuevo").to_string();
    assert_ne!(nuevo, viejo);
    assert_eq!(
        e.pedir(Method::GET, SESION, Some(&nuevo), None)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        e.pedir(Method::GET, SESION, Some(&viejo), None)
            .await
            .status,
        StatusCode::UNAUTHORIZED,
        "el token rotado sigue sirviendo"
    );
    let r = e.pedir(Method::POST, &renovar, Some(&viejo), None).await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "renueva con un token ya rotado"
    );
    assert_eq!(
        e.pedir(Method::GET, SESION, Some(&nuevo), None)
            .await
            .status,
        StatusCode::UNAUTHORIZED,
        "reutilizar el token antiguo no revoca la sesión"
    );

    // --- 7. Una sesión web no se renueva como si fuera de la aplicación.
    let web = e.iniciar(&ana, CLAVE_NUEVA, "web").await;
    let cookie = web
        .cabeceras
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .and_then(|c| c.split(';').next())
        .and_then(|c| c.split_once('='))
        .map(|(_, v)| v.to_string())
        .expect("cookie");
    let r = e.pedir(Method::POST, &renovar, Some(&cookie), None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "renueva una sesión web");

    // --- 8. Bloqueo: el mismo error exista o no la cuenta, y bloqueada no entra ni con la buena.
    let nadie = e.interno("no-existe");
    let r_nadie = e.iniciar(&nadie, "clave-equivocada", "aplicacion").await;
    let r_ana = e.iniciar(&ana, "clave-equivocada", "aplicacion").await;
    assert_eq!(r_nadie.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r_nadie.status, r_ana.status);
    assert_eq!(
        r_nadie.cuerpo, r_ana.cuerpo,
        "el error revela si la cuenta existe"
    );
    for _ in 0..4 {
        e.iniciar(&ana, "clave-equivocada", "aplicacion").await;
    }
    let r = e.iniciar(&ana, CLAVE_NUEVA, "aplicacion").await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "entra con la cuenta bloqueada"
    );
    assert_eq!(
        r.cuerpo, r_nadie.cuerpo,
        "el error revela que la cuenta está bloqueada"
    );
    sqlx::query("UPDATE ident_usuario SET bloqueado_hasta = UTC_TIMESTAMP() - INTERVAL 1 MINUTE WHERE login = ?")
        .bind(&ana)
        .execute(&e.pool)
        .await
        .expect("vencer el bloqueo");
    let r = e.iniciar(&ana, CLAVE_NUEVA, "aplicacion").await;
    assert_eq!(
        r.status,
        StatusCode::OK,
        "no entra tras vencer el bloqueo: {}",
        r.cuerpo
    );

    // --- 9. Dar de baja cierra todas las sesiones del usuario (P-21).
    let t = r.cuerpo["token"].as_str().expect("token").to_string();
    let (id,): (u64,) = sqlx::query_as("SELECT id FROM ident_usuario WHERE login = ?")
        .bind(&ana)
        .fetch_one(&e.pool)
        .await
        .expect("id");
    let r = e
        .pedir(
            Method::DELETE,
            &format!("/api/v1/ident/usuarios/{id}"),
            Some(&raiz),
            None,
        )
        .await;
    assert!(r.status.is_success(), "baja: {} {}", r.status, r.cuerpo);
    let r = e.pedir(Method::GET, SESION, Some(&t), None).await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "la sesión de un usuario de baja sigue viva"
    );
    let r = e.iniciar(&ana, CLAVE_NUEVA, "aplicacion").await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "un usuario de baja inicia sesión"
    );

    e.limpiar().await;
}
