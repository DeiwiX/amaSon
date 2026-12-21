//! Bloque 4 de la hoja del cliente (21 dic 2026): la auditoría apunta inicios y cierres de
//! sesión, intentos fallidos y correos enviados y recibidos con éxito; se filtra combinando tipo,
//! usuario, fechas y resultado, y se exporta lo filtrado. Solo la ve administración (eso lo
//! prueba `p11_solo_administracion_ve_y_exporta_la_auditoria` en `ident_casos_real`). Casos
//! T-HOJA-A01..A04 de `pruebas/informes/2026-12-21-hoja-bloques.md`. Lo de SFTP lo prueba
//! T-DOCS-G08 en `crates/sftp/tests/casos_real.rs`.
//! Requisitos: RF-106, RF-94, RF-98, RNF-05, RNF-13; P-11 (cambiada), PI-94, PI-112.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06).

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const AUDITORIA: &str = "/api/v1/ident/auditoria";

async fn apuntes(e: &Entorno, token: &str, filtro: &str) -> Vec<Value> {
    let r = e
        .pedir(
            Method::GET,
            &format!("{AUDITORIA}?tam=200&{filtro}"),
            Some(token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{filtro}: {}", r.cuerpo);
    r.cuerpo["datos"].as_array().expect("datos").clone()
}

/// Instante en UTC con «Z», que viaja bien en la URL.
fn iso(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

fn acciones(lista: &[Value]) -> Vec<&str> {
    lista
        .iter()
        .map(|a| a["accion"].as_str().unwrap_or_default())
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hoja_la_auditoria_apunta_sesiones_y_correo_y_filtra_combinado() {
    let Some(e) = preparar("hojaaudit").await else {
        return;
    };
    e.limpiar().await;
    let raiz = e.raiz().await;
    let desde = chrono::Utc::now() - chrono::Duration::seconds(5);
    let correo_admin = e.interno("admin");
    let admin_id = e
        .alta(&raiz, &correo_admin, "interno", "ADMIN", Some("ADM"))
        .await;
    let admin = e.entrar(&correo_admin).await;
    let correo_a = e.interno("ana");
    let correo_b = e.interno("bea");
    let ana_id = e
        .alta(&raiz, &correo_a, "interno", "VENTAS", Some("VENT"))
        .await;
    e.alta(&raiz, &correo_b, "interno", "VENTAS", Some("VENT"))
        .await;
    let ana = e.entrar(&correo_a).await;

    // T-HOJA-A01 · Sesiones: inicio, cierre e intento fallido, cada uno con su acción.
    let segunda = e.token(&correo_a, qa_comun::CLAVE_NUEVA).await;
    let r = e
        .pedir(Method::DELETE, "/api/v1/ident/sesion", Some(&segunda), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .iniciar(&correo_a, "clave-equivocada-de-la-hoja", "aplicacion")
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let sesiones = apuntes(&e, &admin, &format!("tipo=sesion&usuario={ana_id}")).await;
    let hay = acciones(&sesiones);
    for accion in ["inicio_sesion", "cierre_sesion", "fallo_sesion"] {
        assert!(hay.contains(&accion), "falta {accion}: {hay:?}");
    }
    assert!(
        hay.iter()
            .all(|a| ["inicio_sesion", "cierre_sesion", "fallo_sesion"].contains(a)),
        "{hay:?}"
    );

    // T-HOJA-A02 · Correo enviado con éxito (antes solo se apuntaban los denegados) y recibido
    // de fuera; sin asunto ni texto (PI-112).
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/mensajes",
            Some(&ana),
            Some(json!({
                "para": [correo_b],
                "asunto": "Asunto que no debe quedar en la auditoría",
                "cuerpo": "Texto ficticio de la hoja",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let enviados = apuntes(&e, &admin, &format!("tipo=correo&usuario={ana_id}")).await;
    let envio = enviados
        .iter()
        .find(|a| a["accion"] == "envio" && a["resultado"] == "ok")
        .expect("correo enviado en la auditoría");
    assert_eq!(envio["valores_despues"]["canal"], "aplicacion", "{envio}");
    assert_eq!(envio["valores_despues"]["para"][0], correo_b.as_str());
    assert!(!envio.to_string().contains("Asunto que no debe"), "{envio}");
    let remitente = e.externo("remitente");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/entrada",
            None,
            Some(json!({
                "nombre": "Remitente ficticio",
                "email": remitente,
                "para": correo_b,
                "asunto": "Hola",
                "cuerpo": "Correo ficticio de fuera",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let recibidos = apuntes(
        &e,
        &admin,
        &format!("accion=recepcion&desde={}", iso(desde)),
    )
    .await;
    assert!(
        recibidos
            .iter()
            .any(|a| a["valores_despues"]["de"] == remitente.as_str() && a["resultado"] == "ok"),
        "{recibidos:?}"
    );

    // T-HOJA-A03 · Filtro combinado: usuario + fechas + resultado (éxito / fallido) + tipo.
    let ventana = format!(
        "usuario={ana_id}&desde={}&hasta={}",
        iso(desde),
        iso(chrono::Utc::now() + chrono::Duration::seconds(5))
    );
    let fallidos = apuntes(&e, &admin, &format!("{ventana}&resultado=fallido")).await;
    assert!(!fallidos.is_empty());
    assert!(
        fallidos.iter().all(|a| a["resultado"] != "ok"),
        "{fallidos:?}"
    );
    let exitos = apuntes(&e, &admin, &format!("{ventana}&resultado=ok&tipo=sesion")).await;
    assert!(
        exitos
            .iter()
            .all(|a| a["resultado"] == "ok" && a["accion"] != "fallo_sesion")
    );
    assert!(acciones(&exitos).contains(&"inicio_sesion"));
    let nada = apuntes(&e, &admin, &format!("{ventana}&tipo=ftp")).await;
    assert!(nada.is_empty(), "{nada:?}");
    for (consulta, campo) in [("tipo=otra", "tipo"), ("resultado=regular", "resultado")] {
        let r = e
            .pedir(
                Method::GET,
                &format!("{AUDITORIA}?{consulta}"),
                Some(&admin),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["campo"], campo);
    }

    // T-HOJA-A04 · La exportación lleva solo lo filtrado.
    let r = e
        .pedir(
            Method::GET,
            &format!("{AUDITORIA}/exportar?formato=csv&{ventana}&tipo=sesion"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let csv = r.cuerpo.as_str().expect("CSV").to_string();
    let filas: Vec<&str> = csv.lines().skip(1).filter(|l| !l.is_empty()).collect();
    assert_eq!(
        filas.len(),
        apuntes(&e, &admin, &format!("{ventana}&tipo=sesion"))
            .await
            .len(),
        "{csv}"
    );
    assert!(filas.iter().all(|f| f.contains("sesion")), "{csv}");
    let r = e
        .pedir(
            Method::GET,
            &format!("{AUDITORIA}/exportar?formato=pdf&{ventana}&resultado=fallido"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    // La exportación queda apuntada con el filtro.
    let descargas = apuntes(&e, &admin, &format!("usuario={admin_id}&accion=descarga")).await;
    assert!(
        descargas
            .iter()
            .any(|a| a["valores_despues"]["tipo"] == "sesion"),
        "{descargas:?}"
    );

    e.limpiar().await;
}
