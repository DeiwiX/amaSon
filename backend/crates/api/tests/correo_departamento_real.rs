//! Buzones de departamento (RF-93, PI-87), contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): usuarios y
//! buzones `prueba-qa-depto-…`.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};

const MENSAJES: &str = "/api/v1/correo/mensajes";
const BUZONES: &str = "/api/v1/correo/buzones";

async fn limpiar_buzones(e: &Entorno) {
    let patron = format!("{}%", e.prefijo);
    for sql in [
        "DELETE m FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.departamento_id IS NOT NULL AND b.direccion LIKE ?",
        "DELETE FROM correo_buzon WHERE departamento_id IS NOT NULL AND direccion LIKE ?",
        "DELETE FROM correo_contacto_confianza WHERE email LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&patron)
            .execute(&e.pool)
            .await
            .expect("limpieza");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn buzones_de_departamento() {
    let Some(e) = preparar("depto").await else {
        return;
    };
    limpiar_buzones(&e).await;
    let raiz = e.raiz().await;
    let ana = e.interno("ana");
    let eva = e.interno("eva");
    let luis = e.interno("luis");
    e.alta(&raiz, &ana, "interno", "VENTAS", Some("VENT")).await;
    e.alta(&raiz, &eva, "interno", "VENTAS", Some("VENT")).await;
    e.alta(&raiz, &luis, "interno", "COMPRAS", Some("COMP"))
        .await;
    let t_ana = e.entrar(&ana).await;
    let t_eva = e.entrar(&eva).await;
    let t_luis = e.entrar(&luis).await;
    let ventas = e.interno("ventas");

    // --- Solo administración los crea (PI-87).
    let nuevo = json!({ "departamento": "VENT", "direccion": ventas });
    let r = e
        .pedir(Method::POST, BUZONES, Some(&t_ana), Some(nuevo.clone()))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            BUZONES,
            Some(&raiz),
            Some(json!({ "departamento": "NOEXISTE", "direccion": ventas })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            BUZONES,
            Some(&raiz),
            Some(json!({ "departamento": "VENT", "direccion": ana })),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::CONFLICT,
        "es de un trabajador: {}",
        r.cuerpo
    );
    let r = e
        .pedir(Method::POST, BUZONES, Some(&raiz), Some(nuevo.clone()))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e
        .pedir(Method::POST, BUZONES, Some(&raiz), Some(nuevo))
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Lo ven los de Ventas, no los de Compras.
    let accesibles = |token: String| {
        let e = &e;
        async move {
            let r = e.pedir(Method::GET, BUZONES, Some(&token), None).await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
            r.cuerpo
        }
    };
    let de_ana = accesibles(t_ana.clone()).await;
    let fila = de_ana
        .as_array()
        .expect("lista")
        .iter()
        .find(|b| b["id"] == id.as_str())
        .expect("Ana ve el buzón de Ventas")
        .clone();
    assert_eq!(fila["departamento"]["codigo"], "VENT");
    let de_luis = accesibles(t_luis.clone()).await;
    assert!(
        !de_luis
            .as_array()
            .expect("lista")
            .iter()
            .any(|b| b["id"] == id.as_str()),
        "Luis no lo ve: {de_luis}"
    );

    // --- Se le escribe como a un trabajador y aparece entre los destinatarios.
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/correo/destinatarios?buscar=prueba-qa-depto-ventas",
            Some(&t_luis),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo
            .as_array()
            .expect("lista")
            .iter()
            .any(|p| p["correo"] == ventas.as_str()),
        "{}",
        r.cuerpo
    );
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_luis),
            Some(
                json!({ "para": [ventas], "asunto": "Precios", "cuerpo": "¿Me pasáis la tarifa?" }),
            ),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);

    let carpeta = |token: String, consulta: String| {
        let e = &e;
        async move {
            let r = e
                .pedir(
                    Method::GET,
                    &format!("{MENSAJES}?{consulta}"),
                    Some(&token),
                    None,
                )
                .await;
            (r.status, r.cuerpo)
        }
    };
    let (st, lista) = carpeta(t_eva.clone(), format!("buzon={id}")).await;
    assert_eq!(st, StatusCode::OK, "{lista}");
    assert_eq!(lista["total"], 1);
    let recibido = lista["datos"][0]["id"].as_str().expect("id").to_string();
    let (st, _) = carpeta(t_luis.clone(), format!("buzon={id}")).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
    let (st, _) = carpeta(t_luis.clone(), "buzon=999999999".into()).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    // Sin `buzon`, Ana ve el suyo, donde no ha llegado nada.
    let (_, propio) = carpeta(t_ana.clone(), String::new()).await;
    assert_eq!(propio["total"], 0);

    // Lo que hace uno lo ven todos: Eva lo marca leído y Ana lo ve leído.
    let r = e
        .pedir(
            Method::PATCH,
            &format!("{MENSAJES}/{recibido}?buzon={id}"),
            Some(&t_eva),
            Some(json!({ "leido": true })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::GET,
            &format!("{MENSAJES}/{recibido}?buzon={id}"),
            Some(&t_ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["leido"], true);
    // Desde su buzón personal ese correo no existe.
    let r = e
        .pedir(
            Method::GET,
            &format!("{MENSAJES}/{recibido}"),
            Some(&t_ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);

    // --- Ana responde desde Ventas: a Luis le llega de la dirección del departamento.
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_ana),
            Some(json!({
                "para": [luis],
                "asunto": "Re: Precios",
                "cuerpo": "Te la adjunto en cuanto la tengamos.",
                "responde_a": recibido,
                "desde": id,
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let (_, entrada_luis) = carpeta(t_luis.clone(), String::new()).await;
    let respuesta: &Value = &entrada_luis["datos"][0];
    assert_eq!(respuesta["de"]["correo"], ventas.as_str());
    assert!(
        respuesta["de"]["nombre"]
            .as_str()
            .is_some_and(|n| n.contains("QA VENTAS")),
        "{respuesta}"
    );
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/correo/carpetas?buzon={id}"),
            Some(&t_ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let enviados = r
        .cuerpo
        .as_array()
        .expect("lista")
        .iter()
        .find(|t| t["carpeta"] == "enviados")
        .expect("enviados")
        .clone();
    assert_eq!(enviados["total"], 1);
    // Luis no puede escribir desde Ventas.
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_luis),
            Some(json!({ "para": [ana], "cuerpo": "Hola", "desde": id })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);

    // --- Un colaborador escribe al buzón de Ventas desde fuera: se le entrega.
    let socio = e.externo("socio");
    sqlx::query("INSERT INTO correo_contacto_confianza (email, nombre) VALUES (?, 'Socio')")
        .bind(&socio)
        .execute(&e.pool)
        .await
        .expect("contacto de confianza");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/correo/entrada",
            None,
            Some(json!({ "nombre": "Socio", "email": socio, "para": ventas, "asunto": "Pedido", "cuerpo": "Os confirmo el pedido 12." })),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let (_, lista) = carpeta(t_ana.clone(), format!("buzon={id}")).await;
    assert_eq!(lista["total"], 2, "{lista}");

    // --- Suspendido no recibe ni envía; se reactiva.
    let estado = format!("{BUZONES}/{id}");
    let r = e
        .pedir(
            Method::PATCH,
            &estado,
            Some(&t_ana),
            Some(json!({ "estado": "suspendido" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &estado,
            Some(&raiz),
            Some(json!({ "estado": "suspendido" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_luis),
            Some(json!({ "para": [ventas], "cuerpo": "¿Hola?" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_ana),
            Some(json!({ "para": [luis], "cuerpo": "Hola", "desde": id })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::PATCH,
            &estado,
            Some(&raiz),
            Some(json!({ "estado": "activo" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);

    limpiar_buzones(&e).await;
    e.limpiar().await;
}
