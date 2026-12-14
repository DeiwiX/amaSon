//! Rutas de `notif` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los usuarios y los
//! avisos de prueba se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use notif::interfaz::{self, Destino, NuevoAviso};
use qa_comun::preparar;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cada_usuario_gestiona_sus_avisos_por_http() {
    let Some(e) = preparar("notif").await else {
        return;
    };
    let avisos = "/api/v1/notif/avisos";

    // --- Sin sesión, 401 con formato de problema.
    let r = e.pedir(Method::GET, avisos, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.tipo(), "application/problem+json");

    // --- Un repartidor, un cliente del portal y un usuario con un rol sin permisos.
    let raiz = e.raiz().await;
    let correo_repartidor = e.interno("repartidor");
    let correo_cliente = e.interno("cliente");
    let correo_sin = e.interno("sin-permiso");
    let repartidor: u64 = e
        .alta(
            &raiz,
            &correo_repartidor,
            "interno",
            "REPARTIDOR",
            Some("LOG"),
        )
        .await
        .parse()
        .expect("id");
    let cliente: u64 = e
        .alta(&raiz, &correo_cliente, "cliente", "CLIENTE", None)
        .await
        .parse()
        .expect("id");
    let rol_vacio = format!("{}SIN_AVISOS", e.prefijo_rol);
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/ident/roles",
            Some(&raiz),
            Some(json!({ "codigo": rol_vacio, "nombre": "Rol de QA sin permisos" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    e.alta(&raiz, &correo_sin, "interno", &rol_vacio, Some("LOG"))
        .await;
    let t_repartidor = e.entrar(&correo_repartidor).await;
    let t_cliente = e.entrar(&correo_cliente).await;
    let t_sin = e.entrar(&correo_sin).await;

    // --- Otros módulos avisan desde el servidor (aquí, a mano con la interfaz).
    let mut conexion = e.pool.acquire().await.expect("conexión");
    let normal = interfaz::avisar(
        &mut conexion,
        &Destino::Usuario(repartidor),
        &NuevoAviso::new("envios.estado_cambiado", "Envío E-1 en reparto")
            .con_cuerpo("Sale hoy de Madrid.")
            .sobre("envios_envio", 1),
    )
    .await
    .expect("aviso normal");
    let critico = interfaz::avisar(
        &mut conexion,
        &Destino::Usuario(repartidor),
        &NuevoAviso::new("reparto.pedido_cancelado", "Pedido P-1 cancelado")
            .critico()
            .con_confirmacion(),
    )
    .await
    .expect("aviso crítico");
    let del_cliente = interfaz::avisar(
        &mut conexion,
        &Destino::Usuario(cliente),
        &NuevoAviso::new("envios.estado_cambiado", "Tu pedido está en camino"),
    )
    .await
    .expect("aviso al cliente");
    drop(conexion);

    // --- El repartidor ve los suyos, del más reciente al más antiguo.
    let r = e
        .pedir(Method::GET, avisos, Some(&t_repartidor), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 2);
    assert_eq!(r.cuerpo["datos"][0]["id"], critico.to_string());
    assert_eq!(r.cuerpo["datos"][0]["prioridad"], "critica");
    assert_eq!(r.cuerpo["datos"][0]["requiere_confirmacion"], true);
    assert_eq!(r.cuerpo["datos"][1]["evento"], "envios.estado_cambiado");
    assert_eq!(
        r.cuerpo["datos"][1]["referencia"]["entidad"],
        "envios_envio"
    );
    assert_eq!(r.cuerpo["datos"][1]["referencia"]["id"], "1");
    assert!(r.cuerpo["datos"][1].get("leido_en").is_none());

    let r = e
        .pedir(
            Method::GET,
            &format!("{avisos}?prioridad=critica&no_leidos=true"),
            Some(&t_repartidor),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);

    let r = e
        .pedir(
            Method::GET,
            &format!("{avisos}/resumen"),
            Some(&t_repartidor),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(
        r.cuerpo,
        json!({
            "no_leidos": 2,
            "criticos_no_leidos": 1,
            "sin_confirmar": 1,
            "ultimo_id": critico.to_string(),
        })
    );

    // --- El cliente del portal también tiene los suyos, y solo los suyos.
    let r = e.pedir(Method::GET, avisos, Some(&t_cliente), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["id"], del_cliente.to_string());
    let r = e
        .pedir(
            Method::GET,
            &format!("{avisos}/{normal}"),
            Some(&t_cliente),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e
        .pedir(
            Method::POST,
            &format!("{avisos}/{normal}/leer"),
            Some(&t_cliente),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- 404 con un id que no es un número; 422 con una página fuera de rango.
    let r = e
        .pedir(
            Method::GET,
            &format!("{avisos}/abc"),
            Some(&t_repartidor),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e
        .pedir(
            Method::GET,
            &format!("{avisos}?pagina=0"),
            Some(&t_repartidor),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "pagina");

    // --- Sin el permiso, 403.
    for (metodo, ruta) in [
        (Method::GET, avisos.to_string()),
        (Method::GET, format!("{avisos}/resumen")),
        (Method::POST, format!("{avisos}/leer-todos")),
        (Method::POST, format!("{avisos}/{critico}/confirmar")),
    ] {
        let r = e.pedir(metodo.clone(), &ruta, Some(&t_sin), None).await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{metodo} {ruta}");
        assert_eq!(r.tipo(), "application/problem+json");
    }

    // --- Leer uno, leer todos (sin tocar lo que espera confirmación) y confirmar.
    let r = e
        .pedir(
            Method::POST,
            &format!("{avisos}/{normal}/leer"),
            Some(&t_repartidor),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(r.cuerpo["leido_en"].is_string());
    let r = e
        .pedir(
            Method::POST,
            &format!("{avisos}/leer-todos"),
            Some(&t_repartidor),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["marcados"], 0);
    let r = e
        .pedir(
            Method::POST,
            &format!("{avisos}/{normal}/confirmar"),
            Some(&t_repartidor),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{avisos}/{critico}/confirmar"),
            Some(&t_repartidor),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(r.cuerpo["confirmado_en"].is_string());
    assert!(r.cuerpo["leido_en"].is_string());
    let r = e
        .pedir(
            Method::GET,
            &format!("{avisos}/resumen"),
            Some(&t_repartidor),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["no_leidos"], 0);
    assert_eq!(r.cuerpo["sin_confirmar"], 0);

    e.limpiar().await;
}
