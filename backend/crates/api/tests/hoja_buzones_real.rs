//! Bloque 5 de la hoja del cliente (21 dic 2026): el administrador crea el buzón de correo al
//! dar de alta la cuenta, en lugar de esperar a que se abra por primera vez (RF-95). Caso
//! T-HOJA-B01 de `pruebas/informes/2026-12-21-hoja-bloques.md`.
//! Requisitos: RF-95, RF-04, RF-14, RF-106, RNF-05; PI-87.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06).

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{CLAVE_INICIAL, Entorno, preparar};
use serde_json::{Value, json};

const USUARIOS: &str = "/api/v1/ident/usuarios";
const PERSONALES: &str = "/api/v1/correo/buzones/personales";

/// Alta con `crear_buzon` (o sin él, con `None`); devuelve la respuesta entera.
async fn alta(
    e: &Entorno,
    token: &str,
    correo: &str,
    tipo: &str,
    rol: &str,
    departamento: Option<&str>,
    crear_buzon: Option<bool>,
) -> qa_comun::Respuesta {
    let mut cuerpo = json!({
        "correo": correo,
        "nombre_visible": "QA Buzón",
        "tipo": tipo,
        "rol": rol,
        "departamento": departamento,
        "contrasena_inicial": CLAVE_INICIAL,
    });
    if let Some(b) = crear_buzon {
        cuerpo["crear_buzon"] = json!(b);
    }
    e.pedir(Method::POST, USUARIOS, Some(token), Some(cuerpo))
        .await
}

async fn buzones_de(e: &Entorno, usuario_id: &str) -> Vec<(u64, String)> {
    let id: u64 = usuario_id.parse().expect("id");
    sqlx::query_as("SELECT id, direccion FROM correo_buzon WHERE usuario_id = ?")
        .bind(id)
        .fetch_all(&e.pool)
        .await
        .expect("buzones")
}

async fn existe_cuenta(e: &Entorno, login: &str) -> bool {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ident_usuario WHERE login = ?")
        .bind(login)
        .fetch_one(&e.pool)
        .await
        .expect("cuenta");
    n > 0
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hoja_el_administrador_crea_el_buzon_al_dar_de_alta() {
    let Some(e) = preparar("hojabuzon").await else {
        return;
    };
    e.limpiar().await;
    let raiz = e.raiz().await;
    let correo_admin = e.interno("admin");
    e.alta(&raiz, &correo_admin, "interno", "ADMIN", Some("ADM"))
        .await;
    let admin = e.entrar(&correo_admin).await;
    let correo_jefe = e.interno("jefe");
    e.alta(&raiz, &correo_jefe, "interno", "JEFE_DEPTO", Some("VENT"))
        .await;
    let jefe = e.entrar(&correo_jefe).await;

    // Sin el campo, el administrador crea la cuenta y el buzón a la vez.
    let correo_ana = e.interno("Ana");
    let r = alta(
        &e,
        &admin,
        &correo_ana,
        "interno",
        "VENTAS",
        Some("VENT"),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let ana_id = r.cuerpo["id"].as_str().expect("id").to_string();
    assert_eq!(r.cuerpo["buzon"]["direccion"], correo_ana.to_lowercase());
    assert!(r.cuerpo["aviso_buzon"].is_null(), "{}", r.cuerpo);
    let buzon_id = r.cuerpo["buzon"]["id"].as_str().expect("id del buzón");
    let en_bd = buzones_de(&e, &ana_id).await;
    assert_eq!(en_bd.len(), 1);
    assert_eq!(en_bd[0].0.to_string(), buzon_id);
    // Ana lo encuentra al entrar: es el mismo, no se crea otro.
    let ana = e.entrar(&correo_ana).await;
    let r = e
        .pedir(Method::GET, "/api/v1/correo/buzones", Some(&ana), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let suyos: Vec<&Value> = r
        .cuerpo
        .as_array()
        .expect("lista")
        .iter()
        .filter(|b| b["departamento"].is_null())
        .collect();
    assert_eq!(suyos.len(), 1);
    assert_eq!(suyos[0]["id"], buzon_id);
    assert_eq!(buzones_de(&e, &ana_id).await.len(), 1);
    // Queda en la auditoría como alta de buzón personal hecha por el administrador.
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/ident/auditoria?modulo=correo&accion=alta&tam=50",
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo["datos"]
            .as_array()
            .expect("datos")
            .iter()
            .any(|a| {
                a["entidad"] == "correo_buzon"
                    && a["entidad_id"] == buzon_id
                    && a["valores_despues"]["personal"] == true
                    && a["usuario"]["correo"] == correo_admin.to_lowercase()
            }),
        "{}",
        r.cuerpo
    );

    // Con `crear_buzon: false`, no; después lo crea desde «Usuarios y roles», y solo una vez.
    let correo_bea = e.interno("bea");
    let r = alta(
        &e,
        &admin,
        &correo_bea,
        "interno",
        "VENTAS",
        Some("VENT"),
        Some(false),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let bea_id = r.cuerpo["id"].as_str().expect("id").to_string();
    assert!(r.cuerpo["buzon"].is_null());
    assert!(buzones_de(&e, &bea_id).await.is_empty());
    let r = e
        .pedir(
            Method::POST,
            PERSONALES,
            Some(&admin),
            Some(json!({ "usuario_id": bea_id })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["direccion"], correo_bea.to_lowercase());
    let r = e
        .pedir(
            Method::POST,
            PERSONALES,
            Some(&admin),
            Some(json!({ "usuario_id": bea_id })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    // Un buzón vacío no impide eliminar la cuenta de baja sin historial (P-08).
    let ruta_bea = format!("{USUARIOS}/{bea_id}");
    let r = e
        .pedir(
            Method::POST,
            &format!("{ruta_bea}/eliminar"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "sin dar de baja: {}",
        r.cuerpo
    );
    assert_eq!(buzones_de(&e, &bea_id).await.len(), 1, "el buzón sigue");
    let r = e.pedir(Method::DELETE, &ruta_bea, Some(&admin), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ruta_bea}/eliminar"),
            Some(&admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    assert!(buzones_de(&e, &bea_id).await.is_empty());
    assert!(!existe_cuenta(&e, &correo_bea).await);

    // Validaciones: un comercio no tiene buzón corporativo y la cuenta no se crea; un id raro o
    // de una cuenta que no es de empleado, 422.
    let correo_comercio = e.interno("comercio");
    let r = alta(
        &e,
        &admin,
        &correo_comercio,
        "comercio",
        "COMERCIO",
        None,
        Some(true),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "crear_buzon");
    assert!(!existe_cuenta(&e, &correo_comercio).await);
    let r = alta(
        &e,
        &admin,
        &correo_comercio,
        "comercio",
        "COMERCIO",
        None,
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert!(r.cuerpo["buzon"].is_null());
    let comercio_id = r.cuerpo["id"].as_str().expect("id").to_string();
    for usuario_id in [comercio_id.as_str(), "no-es-un-id", "999999999"] {
        let r = e
            .pedir(
                Method::POST,
                PERSONALES,
                Some(&admin),
                Some(json!({ "usuario_id": usuario_id })),
            )
            .await;
        assert_eq!(
            r.status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{usuario_id}: {}",
            r.cuerpo
        );
        assert_eq!(r.cuerpo["campo"], "usuario_id");
    }

    // Un jefe da altas en su departamento, pero el buzón solo lo crea administración: sin el
    // campo, la cuenta se crea sin buzón; pidiéndolo, 403 y no se crea nada.
    let correo_carla = e.interno("carla");
    let r = alta(
        &e,
        &jefe,
        &correo_carla,
        "interno",
        "VENTAS",
        Some("VENT"),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert!(r.cuerpo["buzon"].is_null(), "{}", r.cuerpo);
    let carla_id = r.cuerpo["id"].as_str().expect("id").to_string();
    assert!(buzones_de(&e, &carla_id).await.is_empty());
    let correo_dani = e.interno("dani");
    let r = alta(
        &e,
        &jefe,
        &correo_dani,
        "interno",
        "VENTAS",
        Some("VENT"),
        Some(true),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    assert!(!existe_cuenta(&e, &correo_dani).await);
    let r = e
        .pedir(
            Method::POST,
            PERSONALES,
            Some(&jefe),
            Some(json!({ "usuario_id": carla_id })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    assert!(buzones_de(&e, &carla_id).await.is_empty());

    e.limpiar().await;
}
