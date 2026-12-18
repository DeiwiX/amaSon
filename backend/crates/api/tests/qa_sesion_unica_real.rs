//! QA · Una sola persona por cuenta, contra una MariaDB real.
//!
//! Con la regla encendida (como en el servidor), un segundo inicio de sesión en una cuenta que ya
//! está en uso en otro equipo se rechaza con 409 `sesion_en_uso` y un mensaje claro; una sesión
//! abandonada (más minutos sin uso que `ident.sesion_minutos_inactividad`) se cierra y se entra; y
//! los servicios de red propios (SFTP, POP3, IMAP, SMTP) ni se bloquean ni bloquean.
//! Desde el mismo equipo se sustituye la sesión anterior, y «Mantener la sesión iniciada» decide
//! si la cookie web sobrevive al cierre del navegador (RF-152).
//! Requisitos: RF-151, RF-152, RNF-05, RF-11.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use axum::http::{Method, StatusCode, header};
use chrono::{Duration, Utc};
use ident::servicio::{
    MINUTOS_INACTIVIDAD_DEFECTO, Origen, SESION_EN_USO, ServicioIdent, TipoSesion,
};
use qa_comun::{CLAVE_NUEVA, preparar};
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn una_cuenta_solo_se_usa_en_un_equipo_a_la_vez() {
    let Some(e) = preparar("sesionunica").await else {
        return;
    };
    // Como el servidor al arrancar. Cada archivo de pruebas es un proceso aparte: no afecta a otras.
    ident::servicio::encender_sesion_unica();

    let raiz = e.raiz().await;
    let ana = e.interno("ana");
    let ana_id: u64 = e
        .alta(&raiz, &ana, "interno", "VENTAS", Some("VENT"))
        .await
        .parse()
        .expect("id numérico");
    // Entra en el primer equipo (y cambia la contraseña inicial).
    let primero = e.entrar(&ana).await;

    // --- 1. Otro equipo con la contraseña correcta: 409 con mensaje claro, en web y en la app.
    for tipo in ["web", "aplicacion"] {
        let r = e.iniciar(&ana, CLAVE_NUEVA, tipo).await;
        assert_eq!(r.status, StatusCode::CONFLICT, "{tipo}: {}", r.cuerpo);
        assert_eq!(r.cuerpo["codigo"], SESION_EN_USO);
        let detalle = r.cuerpo["detail"].as_str().unwrap_or_default();
        assert!(detalle.contains("abierta en otro equipo"), "{detalle}");
    }

    // --- 2. Con la contraseña mal no revela nada: el mismo 401 de siempre.
    let r = e.iniciar(&ana, "no-es-la-clave", "web").await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.cuerpo);

    // --- 3. El primer equipo sigue dentro, sin enterarse de nada.
    let r = e
        .pedir(Method::GET, "/api/v1/ident/sesion", Some(&primero), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);

    // --- 4. Los servicios de red propios son la misma persona: ni se bloquean ni bloquean.
    let ident = ServicioIdent::new(e.pool.clone());
    let correo = ident
        .iniciar_sesion_protocolo(
            &ana,
            CLAVE_NUEVA,
            Origen {
                tipo: TipoSesion::Aplicacion,
                ip: Some("192.0.2.30"),
                agente: Some("imap"),
            },
            Utc::now(),
        )
        .await
        .expect("el programa de correo entra con la sesión abierta");
    // Un cliente HTTP que se haga pasar por «imap» no se libra.
    let r = e.iniciar(&ana, CLAVE_NUEVA, "aplicacion").await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- 5. Al cerrar la sesión en el primer equipo, el segundo entra (aunque el correo siga).
    let r = e
        .pedir(Method::DELETE, "/api/v1/ident/sesion", Some(&primero), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let segundo = e.token(&ana, CLAVE_NUEVA).await;

    // --- 6. Una sesión abandonada (equipo apagado sin salir) no deja la cuenta bloqueada: pasado
    //        el tiempo sin uso, el siguiente inicio de sesión la cierra y entra.
    let hace_rato = Utc::now() - Duration::minutes(MINUTOS_INACTIVIDAD_DEFECTO + 1);
    sqlx::query(
        "UPDATE ident_sesion SET ultimo_uso_en = ? \
         WHERE usuario_id = ? AND revocada_en IS NULL AND agente IS NULL",
    )
    .bind(hace_rato)
    .bind(ana_id)
    .execute(&e.pool)
    .await
    .expect("envejecer la sesión");
    let tercero = e.token(&ana, CLAVE_NUEVA).await;
    let r = e
        .pedir(Method::GET, "/api/v1/ident/sesion", Some(&segundo), None)
        .await;
    assert_eq!(
        r.status,
        StatusCode::UNAUTHORIZED,
        "la sesión abandonada queda cerrada"
    );
    let r = e
        .pedir(Method::GET, "/api/v1/ident/sesion", Some(&tercero), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);

    // --- 7. El rechazo y el cierre por inactividad quedan en la auditoría (RF-106).
    let (rechazos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE usuario_id = ? \
         AND accion = 'fallo_sesion' AND JSON_VALUE(valores_despues, '$.motivo') = 'sesion_en_uso'",
    )
    .bind(ana_id)
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert_eq!(rechazos, 3);
    let (cierres,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM nucleo_auditoria WHERE usuario_id = ? \
         AND JSON_VALUE(valores_despues, '$.evento') = 'cierre_por_inactividad'",
    )
    .bind(ana_id)
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert_eq!(cierres, 1);

    // --- 8. Desde el MISMO equipo (RF-152) no se queda fuera: cerró la app sin «Mantener la
    //        sesión iniciada» y vuelve a entrar enseguida. Su sesión anterior se sustituye.
    let equipo = "equipo-de-prueba-0123456789abcdef";
    let entrar_desde = |equipo: &'static str, mantener: bool| {
        e.pedir(
            Method::POST,
            "/api/v1/ident/sesion",
            None,
            Some(
                json!({ "correo": ana, "contrasena": CLAVE_NUEVA, "tipo": "web",
                          "mantener": mantener, "equipo": equipo }),
            ),
        )
    };
    let r = e
        .pedir(Method::DELETE, "/api/v1/ident/sesion", Some(&tercero), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = entrar_desde(equipo, false).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let cookie = |r: &qa_comun::Respuesta| {
        r.cabeceras
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    };
    assert!(
        !cookie(&r).contains("Max-Age"),
        "sin mantener, la cookie se borra al cerrar el navegador: {}",
        cookie(&r)
    );
    let r = entrar_desde(equipo, true).await;
    assert_eq!(r.status, StatusCode::OK, "mismo equipo: {}", r.cuerpo);
    assert!(cookie(&r).contains("Max-Age="), "{}", cookie(&r));
    // Otro equipo sigue fuera.
    let r = entrar_desde("otro-equipo-0123456789abcdef", false).await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let (vivas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM ident_sesion WHERE usuario_id = ? AND revocada_en IS NULL \
         AND (agente IS NULL OR agente <> 'imap')",
    )
    .bind(ana_id)
    .fetch_one(&e.pool)
    .await
    .expect("sesiones");
    assert_eq!(
        vivas, 1,
        "la sesión anterior del mismo equipo queda cerrada"
    );

    let _ = ident.cerrar_sesion(&correo.token, Utc::now()).await;
    e.limpiar().await;
}
