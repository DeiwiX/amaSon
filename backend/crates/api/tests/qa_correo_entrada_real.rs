//! QA · Ruta pública de correo de fuera (`POST /api/v1/correo/entrada`), contra una MariaDB real.
//!
//! Entradas hostiles y casos límite del formulario «Escribir a amaSón» (PI-86): validaciones,
//! Unicode, texto con marcado o SQL, cuerpos mal formados y una sola solicitud por remitente.
//! Requisitos: RF-96, RF-98, RN-20, RN-21 y RNF-05.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use qa_comun::{enviar, preparar};
use serde_json::{Value, json};

const ENTRADA: &str = "/api/v1/correo/entrada";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn la_entrada_publica_resiste_datos_hostiles() {
    let Some(e) = preparar("entrada").await else {
        return;
    };
    let raiz = e.raiz().await;
    let para = e.interno("destino");
    e.alta(&raiz, &para, "interno", "VENTAS", Some("VENT"))
        .await;
    let escribir = |email: &str, cambios: Value| {
        let mut cuerpo = json!({
            "nombre": "Empresa de QA, S. L.",
            "email": email,
            "para": para,
            "asunto": "Queremos colaborar",
            "cuerpo": "Hola, nos gustaría trabajar con amaSón.",
        });
        for (k, v) in cambios.as_object().expect("objeto") {
            cuerpo[k] = v.clone();
        }
        cuerpo
    };
    let pendientes = |buscar: String| {
        let raiz = raiz.clone();
        let e = &e;
        async move {
            let r = e
                .pedir(
                    Method::GET,
                    &format!("/api/v1/terceros/solicitudes?estado=pendiente&buscar={buscar}"),
                    Some(&raiz),
                    None,
                )
                .await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
            r.cuerpo
        }
    };

    // --- 1. Datos no válidos: 422 con el campo culpable y sin crear solicitud.
    let malo = e.externo("malo");
    for (cambios, campo) in [
        (json!({ "nombre": "   " }), "nombre"),
        (json!({ "nombre": "n".repeat(151) }), "nombre"),
        (json!({ "email": "no-es-un-correo" }), "email"),
        (json!({ "email": "a@b" }), "email"),
        (json!({ "para": "nadie" }), "para"),
        (json!({ "asunto": "Dos\nlíneas" }), "asunto"),
        (json!({ "asunto": "a".repeat(256) }), "asunto"),
        (json!({ "cuerpo": "c".repeat(100_001) }), "cuerpo"),
    ] {
        let r = e
            .pedir(
                Method::POST,
                ENTRADA,
                None,
                Some(escribir(&malo, cambios.clone())),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "acepta {cambios}"
        );
        assert_eq!(r.tipo(), "application/problem+json");
        assert_eq!(r.cuerpo["campo"], campo, "{cambios}: {}", r.cuerpo);
    }
    assert_eq!(pendientes(format!("{}malo", e.prefijo)).await["total"], 0);

    // --- 2. Cuerpos mal formados o de otro tipo: error de cliente con formato de problema,
    //        nunca 2xx ni 500.
    for (tipo, cuerpo) in [
        ("application/json", "{ esto no es json"),
        ("application/json", "[]"),
        ("application/json", ""),
        ("text/plain", "nombre=Hola"),
        (
            "application/x-www-form-urlencoded",
            "nombre=Hola&email=a%40b.es",
        ),
    ] {
        let peticion = Request::builder()
            .method(Method::POST)
            .uri(ENTRADA)
            .header(header::CONTENT_TYPE, tipo)
            .body(Body::from(cuerpo))
            .expect("petición");
        let r = enviar(&e.app, peticion).await;
        assert!(
            r.status.is_client_error(),
            "{tipo} «{cuerpo}» → {}",
            r.status
        );
        assert_eq!(r.tipo(), "application/problem+json", "{tipo} «{cuerpo}»");
    }

    // --- 3. Unicode, marcado y SQL se guardan tal cual, como texto (RNF-05).
    let raro = e.externo("raro");
    let texto = "<script>alert('x')</script> '; DROP TABLE terceros_solicitud; -- 🚚 ñ €";
    let r = e
        .pedir(
            Method::POST,
            ENTRADA,
            None,
            Some(escribir(
                &raro,
                json!({ "nombre": "Ñandú & Hijos <b>", "asunto": "Olé 🚚", "cuerpo": texto }),
            )),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let lista = pendientes(format!("{}raro", e.prefijo)).await;
    assert_eq!(lista["total"], 1);
    let id = lista["datos"][0]["id"].as_str().expect("id").to_string();
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/terceros/solicitudes/{id}"),
            Some(&raiz),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["texto"], texto, "el texto cambió al guardarlo");

    // --- 4. Una sola solicitud pendiente por remitente (RF-98), aunque escriba varias veces o
    //        a varios trabajadores.
    let insistente = e.externo("insistente");
    for destino in [para.as_str(), para.as_str(), raiz_correo(&e).as_str()] {
        let r = e
            .pedir(
                Method::POST,
                ENTRADA,
                None,
                Some(escribir(&insistente, json!({ "para": destino }))),
            )
            .await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    }
    let r = e
        .pedir(
            Method::POST,
            ENTRADA,
            None,
            Some(escribir(&insistente.to_uppercase(), json!({}))),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    assert_eq!(
        pendientes(format!("{}insistente", e.prefijo)).await["total"],
        1,
        "un remitente abre varias solicitudes (también si cambia mayúsculas)"
    );

    // --- 5. Un correo de fuera nunca llega al buzón del trabajador si el remitente no está
    //        validado (RF-95, RN-20).
    let t_destino = e.entrar(&para).await;
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/correo/mensajes",
            Some(&t_destino),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(
        r.cuerpo["total"], 0,
        "le llegó correo de no registrados: {}",
        r.cuerpo
    );

    // --- 6. Un remitente automático (no-reply@…) no abre solicitud: nadie respondería
    //        (decisión del 16 dic 2026).
    for local in ["no-reply", "noreply", "mailer-daemon"] {
        let automatico = format!("{local}+{}auto@externo.example", e.prefijo);
        let r = e
            .pedir(
                Method::POST,
                ENTRADA,
                None,
                Some(escribir(
                    &automatico,
                    json!({ "asunto": "Alerta de seguridad" }),
                )),
            )
            .await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
        assert_eq!(
            pendientes(format!("{}auto", e.prefijo)).await["total"],
            0,
            "{automatico} abrió una solicitud"
        );
    }

    e.limpiar().await;
}

fn raiz_correo(e: &qa_comun::Entorno) -> String {
    e.interno("root")
}
