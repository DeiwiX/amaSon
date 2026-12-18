//! Correo de bienvenida al cambiar la contraseña inicial (pedido del Product Owner del 18 dic
//! 2026; RN-20, RF-95, PI-68), contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): ningún correo sale
//! de la máquina (no se configura el SMTP del exterior, así que la cola se queda en pendiente).

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{CLAVE_INICIAL, preparar};
use serde_json::json;

const ASUNTO: &str = "Te damos la bienvenida a amaSón";

/// Correos de bienvenida en el buzón del usuario.
async fn bienvenidas_en_buzon(pool: &sqlx::MySqlPool, usuario: u64) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.usuario_id = ? AND m.asunto = ? AND m.carpeta = 'entrada'",
    )
    .bind(usuario)
    .bind(ASUNTO)
    .fetch_one(pool)
    .await
    .expect("consulta")
}

/// Avisos de bienvenida del usuario y cuántos se han dejado en la cola de correo real.
async fn bienvenidas_en_avisos(pool: &sqlx::MySqlPool, usuario: u64) -> (i64, i64) {
    sqlx::query_as(
        "SELECT COUNT(*), COUNT(c.notificacion_id) FROM notif_notificacion n \
         LEFT JOIN notif_correo c ON c.notificacion_id = n.id \
         WHERE n.usuario_id = ? AND n.evento = 'ident.bienvenida'",
    )
    .bind(usuario)
    .fetch_one(pool)
    .await
    .expect("consulta")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn la_bienvenida_llega_una_vez_al_cambiar_la_contrasena_inicial() {
    let Some(e) = preparar("bienvenida").await else {
        return;
    };
    let raiz = e.raiz().await;
    let correo_trabajador = e.interno("repartidor");
    let trabajador: u64 = e
        .alta(
            &raiz,
            &correo_trabajador,
            "interno",
            "REPARTIDOR",
            Some("LOG"),
        )
        .await
        .parse()
        .expect("id");
    let correo_cliente = e.interno("cliente");
    let cliente: u64 = e
        .alta(&raiz, &correo_cliente, "cliente", "CLIENTE", None)
        .await
        .parse()
        .expect("id");

    // Antes de entrar no hay bienvenida.
    assert_eq!(bienvenidas_en_buzon(&e.pool, trabajador).await, 0);
    assert_eq!(bienvenidas_en_avisos(&e.pool, cliente).await, (0, 0));

    // El trabajador cambia la contraseña inicial: la bienvenida le llega a su buzón, no como
    // aviso ni por la cuenta de Gmail (RN-20).
    let token_trabajador = e.entrar_con_bienvenida(&correo_trabajador).await;
    assert_eq!(bienvenidas_en_buzon(&e.pool, trabajador).await, 1);
    assert_eq!(bienvenidas_en_avisos(&e.pool, trabajador).await, (0, 0));
    let entrada = e
        .pedir(
            Method::GET,
            "/api/v1/correo/mensajes?carpeta=entrada",
            Some(&token_trabajador),
            None,
        )
        .await;
    assert_eq!(entrada.status, StatusCode::OK, "{}", entrada.cuerpo);
    let primero = &entrada.cuerpo["datos"][0];
    assert_eq!(primero["asunto"], ASUNTO);
    assert_eq!(primero["leido"], false);

    // El cliente: aviso en la aplicación y en la cola de correo real; sin buzón corporativo.
    e.entrar_con_bienvenida(&correo_cliente).await;
    assert_eq!(bienvenidas_en_avisos(&e.pool, cliente).await, (1, 1));
    assert_eq!(bienvenidas_en_buzon(&e.pool, cliente).await, 0);

    // Un cambio normal de contraseña no da otra bienvenida.
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/ident/sesion/cambiar-contrasena",
            Some(&token_trabajador),
            Some(json!({
                "contrasena_actual": qa_comun::CLAVE_NUEVA,
                "contrasena_nueva": "tercera-clave-bastante-larga",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    assert_eq!(bienvenidas_en_buzon(&e.pool, trabajador).await, 1);

    // Si le restablecen la contraseña y la vuelve a cambiar, tampoco se repite.
    for id in [trabajador, cliente] {
        let r = e
            .pedir(
                Method::POST,
                &format!("/api/v1/ident/usuarios/{id}/restablecer-contrasena"),
                Some(&raiz),
                Some(json!({ "contrasena_nueva": CLAVE_INICIAL })),
            )
            .await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    }
    e.entrar_con_bienvenida(&correo_trabajador).await;
    e.entrar_con_bienvenida(&correo_cliente).await;
    assert_eq!(bienvenidas_en_buzon(&e.pool, trabajador).await, 1);
    assert_eq!(bienvenidas_en_avisos(&e.pool, cliente).await, (1, 1));

    e.limpiar().await;
}
