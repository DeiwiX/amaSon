//! Envíos directos de principio a fin, contra una MariaDB real (RF-145 [PROPUESTA · RL2], RF-23,
//! RF-24, RF-28, PI-124).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): los usuarios, los
//! clientes y los envíos de prueba se borran al empezar y al terminar.

mod qa_comun;

use axum::http::{Method, StatusCode};
use qa_comun::{Entorno, dni, preparar};
use serde_json::{Value, json};

async fn cliente_vinculado(e: &Entorno, ventas: &str, usuario: &str, nombre: &str, n: u32) {
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/terceros/clientes",
            Some(ventas),
            Some(json!({
                "tipo": "particular",
                "nombre": nombre,
                "apellidos": "Prueba Envíos Directos",
                "documento_fiscal": dni(71_000_000 + n),
                "email": e.externo(&format!("directo{n}")),
                "telefono": format!("600 000 {n:03}"),
                "direccion": {
                    "linea1": format!("Calle de la Prueba Directos {n}"),
                    "codigo_postal": "28001",
                    "localidad": "Madrid",
                    "provincia": "Madrid",
                },
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let cliente: u64 = r.cuerpo["id"]
        .as_str()
        .expect("id")
        .parse()
        .expect("número");
    // Cuenta y ficha vinculadas, como al aprobar el alta (PI-68).
    sqlx::query("UPDATE terceros_cliente SET usuario_id = ? WHERE id = ?")
        .bind(usuario.parse::<u64>().expect("número"))
        .bind(cliente)
        .execute(&e.pool)
        .await
        .expect("vincula");
}

fn destino() -> Value {
    json!({
        "destinatario": "Luisa Destino",
        "linea1": "Calle Larios 1",
        "codigo_postal": "29005",
        "localidad": "Málaga",
        "provincia": "Málaga",
    })
}

#[tokio::test]
async fn un_cliente_cotiza_contrata_paga_y_logistica_lo_recoge() {
    let Some(e) = preparar("envios-directos").await else {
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
    e.alta(
        &raiz,
        &e.interno("logistica"),
        "interno",
        "LOGISTICA",
        Some("LOG"),
    )
    .await;
    let usuario_ana = e
        .alta(&raiz, &e.interno("ana"), "cliente", "CLIENTE", None)
        .await;
    let usuario_luis = e
        .alta(&raiz, &e.interno("luis"), "cliente", "CLIENTE", None)
        .await;
    let ventas = e.entrar(&e.interno("ventas")).await;
    let logistica = e.entrar(&e.interno("logistica")).await;
    let ana = e.entrar(&e.interno("ana")).await;
    let luis = e.entrar(&e.interno("luis")).await;
    cliente_vinculado(&e, &ventas, &usuario_ana, "Ana", 1).await;
    cliente_vinculado(&e, &ventas, &usuario_luis, "Luis", 2).await;

    // --- Cotizar es público (RL2 §3): precio del tramo y fecha estimada.
    let cotizar = |tipo: &str, peso: u32| {
        json!({
            "tipo_paquete": tipo,
            "peso_g": peso,
            "codigo_postal_origen": "28001",
            "codigo_postal_destino": "29005",
        })
    };
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/cotizacion",
            None,
            Some(cotizar("paq_peq", 1500)),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["tipo_paquete"], "PAQ_PEQ");
    assert_eq!(r.cuerpo["precio"]["centimos"], 595);
    assert_eq!(r.cuerpo["dias_laborables"], 3, "otra provincia");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/cotizacion",
            None,
            Some(cotizar("PAQ_PEQ", 2500)),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "peso_g");
    let r = e
        .pedir(
            Method::POST,
            "/api/v1/envios/cotizacion",
            None,
            Some(cotizar("NO_EXISTE", 100)),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "tipo_paquete");

    // --- Las medidas son opcionales, pero si se dan tienen que caber en el tipo (RF-23).
    for (medidas, estado) in [
        (json!([150, 400, 300]), StatusCode::OK),
        (json!([401, 300, 150]), StatusCode::UNPROCESSABLE_ENTITY),
        (json!([400, 300, null]), StatusCode::UNPROCESSABLE_ENTITY),
    ] {
        let mut p = cotizar("PAQ_PEQ", 1500);
        p["largo_mm"] = medidas[0].clone();
        p["ancho_mm"] = medidas[1].clone();
        p["alto_mm"] = medidas[2].clone();
        let r = e
            .pedir(Method::POST, "/api/v1/envios/cotizacion", None, Some(p))
            .await;
        assert_eq!(r.status, estado, "{medidas}: {}", r.cuerpo);
        if estado != StatusCode::OK {
            assert_eq!(r.cuerpo["campo"], "medidas");
        }
    }

    // --- Contratar exige cuenta de cliente con el permiso.
    let mis = "/api/v1/envios/directos";
    let envio = json!({
        "tipo_paquete": "PAQ_MED",
        "peso_g": 6000,
        "largo_mm": 550,
        "ancho_mm": 350,
        "alto_mm": 205,
        "destino": destino(),
        "destinatario_email": "luisa@ejemplo.example",
    });
    let r = e.pedir(Method::POST, mis, None, Some(envio.clone())).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = e
        .pedir(Method::POST, mis, Some(&logistica), Some(envio.clone()))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e.pedir(Method::POST, mis, Some(&ana), Some(envio)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id = r.cuerpo["id"].as_str().expect("id").to_string();
    let codigo = r.cuerpo["codigo"].as_str().expect("código").to_string();
    assert!(codigo.starts_with("ENV-"), "{codigo}");
    assert_eq!(r.cuerpo["tipo"], "directo");
    assert!(r.cuerpo["pedido_id"].is_null(), "sin pedido (RN-22)");
    assert_eq!(r.cuerpo["pedido_codigo"], codigo.as_str());
    assert_eq!(r.cuerpo["origen"], "cliente");
    assert_eq!(r.cuerpo["recorrido"], "desde_vendedor");
    assert_eq!(r.cuerpo["estado"], "recibida");
    assert_eq!(r.cuerpo["precio"]["centimos"], 1195, "PAQ_MED de 5 a 10 kg");
    assert_eq!(r.cuerpo["pagado"], false);
    assert_eq!(r.cuerpo["tipo_paquete"], "PAQ_MED");
    let recogidas = r.cuerpo["recogidas"].as_array().expect("recogidas");
    assert_eq!(recogidas.len(), 1, "{}", r.cuerpo);
    assert_eq!(
        recogidas[0]["direccion"]["codigo_postal"], "28001",
        "se recoge en su dirección preferida"
    );

    // --- Lo ve en «Mis envíos»; otro cliente no.
    let r = e.pedir(Method::GET, mis, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    let ficha = format!("{mis}/{id}");
    let r = e.pedir(Method::GET, &ficha, Some(&luis), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e.pedir(Method::GET, &ficha, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["largo_mm"], 550);
    assert_eq!(r.cuerpo["ancho_mm"], 350);
    assert_eq!(r.cuerpo["alto_mm"], 205);

    // --- Logística lo ve en su bandeja; sin pagar no se recoge.
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/envios/ordenes?tipo=directo",
            Some(&logistica),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo["datos"]
            .as_array()
            .expect("datos")
            .iter()
            .any(|o| o["codigo"] == codigo.as_str()),
        "{}",
        r.cuerpo
    );
    let estado = format!("/api/v1/envios/ordenes/{id}/estado");
    let cambiar = |a: &str| json!({ "estado": a });
    let r = e
        .pedir(
            Method::POST,
            &estado,
            Some(&logistica),
            Some(cambiar("recogida_pendiente")),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &estado,
            Some(&logistica),
            Some(cambiar("recogida")),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "sin pagar: {}", r.cuerpo);

    // --- El reparto automático no va a recogerlo hasta que esté pagado (ADR-0023).
    let orden_id: u64 = id.parse().expect("número");
    let por_recoger = |e: &Entorno| {
        let pool = e.pool.clone();
        async move {
            let mut conexion = pool.acquire().await.expect("conexión");
            envios::interfaz::ordenes_por_recoger(&mut conexion)
                .await
                .expect("por recoger")
        }
    };
    assert!(!por_recoger(&e).await.contains(&orden_id), "sin pagar");

    // --- Pago simulado (PI-112): una vez.
    let pago = format!("{ficha}/pago");
    let r = e.pedir(Method::POST, &pago, Some(&luis), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e.pedir(Method::POST, &pago, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["pagado"], true);
    assert_eq!(r.cuerpo["pago_vuelta"], "simulado");
    let r = e.pedir(Method::POST, &pago, Some(&ana), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert!(
        por_recoger(&e).await.contains(&orden_id),
        "pagado: entra en el reparto"
    );
    let r = e
        .pedir(
            Method::POST,
            &estado,
            Some(&logistica),
            Some(cambiar("recogida")),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "pagado: {}", r.cuerpo);

    // --- Ya recogido: el cliente no lo cancela.
    let r = e
        .pedir(
            Method::POST,
            &format!("{ficha}/cancelacion"),
            Some(&ana),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Seguimiento público por su número, sin datos personales.
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/envios/seguimiento/{codigo}"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "recogida");
    assert!(!r.cuerpo.to_string().contains("Luisa"), "{}", r.cuerpo);

    // --- Al cliente se le avisa de cada cambio (RF-88), sin pasar por el Marketplace.
    let (avisos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_notificacion WHERE usuario_id = ? \
         AND evento = 'envios.envio_directo_cambiado'",
    )
    .bind(usuario_ana.parse::<u64>().expect("número"))
    .fetch_one(&e.pool)
    .await
    .expect("avisos");
    assert_eq!(avisos, 2, "recogida pendiente y recogida");
    let (al_marketplace,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM envios_aviso WHERE orden_id = ?")
            .bind(id.parse::<u64>().expect("número"))
            .fetch_one(&e.pool)
            .await
            .expect("avisos");
    assert_eq!(
        al_marketplace, 0,
        "el Marketplace no sabe de envíos directos"
    );

    // --- Otro envío con recogida en otra dirección, cancelado antes de recogerlo.
    let r = e
        .pedir(
            Method::POST,
            mis,
            Some(&luis),
            Some(json!({
                "tipo_paquete": "CARTA",
                "peso_g": 100,
                "recogida": {
                    "destinatario": "Luis en la oficina",
                    "linea1": "Avenida de Andalucía 2",
                    "codigo_postal": "29007",
                    "localidad": "Málaga",
                    "provincia": "Málaga",
                },
                "destino": destino(),
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(
        r.cuerpo["recogidas"][0]["direccion"]["codigo_postal"],
        "29007"
    );
    let otro = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e
        .pedir(
            Method::POST,
            &format!("{mis}/{otro}/cancelacion"),
            Some(&luis),
            Some(json!({ "motivo": "Ya no hace falta" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "cancelada");
    let r = e
        .pedir(
            Method::POST,
            &format!("{mis}/{otro}/pago"),
            Some(&luis),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "cancelado no se paga");

    e.limpiar().await;
}
