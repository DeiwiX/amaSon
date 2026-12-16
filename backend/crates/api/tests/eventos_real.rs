//! Canal de eventos `/api/v1/eventos` por WebSocket de verdad, contra una MariaDB real.
//!
//! Levanta el servidor en un puerto local y se conecta con un cliente WebSocket. Solo se ejecuta
//! si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); se borran al empezar y al terminar.

mod qa_comun;

use std::sync::Arc;
use std::time::Duration;

use api::estado::{EstadoApp, InfoModulo};
use axum::http::{Method, StatusCode};
use futures_util::{SinkExt, StreamExt};
use notif::interfaz::{self, Destino, NuevoAviso};
use nucleo::eventos::BusEventos;
use qa_comun::preparar;
use serde_json::Value;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{Error as ErrorWs, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Canal = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Abre el canal con la cabecera indicada y devuelve el canal o el código HTTP del rechazo.
async fn conectar(direccion: &str, cabecera: Option<(&'static str, String)>) -> Result<Canal, u16> {
    let mut peticion = format!("ws://{direccion}/api/v1/eventos")
        .into_client_request()
        .expect("petición");
    if let Some((nombre, valor)) = cabecera {
        peticion
            .headers_mut()
            .insert(nombre, HeaderValue::from_str(&valor).expect("cabecera"));
    }
    match tokio_tungstenite::connect_async(peticion).await {
        Ok((canal, _)) => Ok(canal),
        Err(ErrorWs::Http(r)) => Err(r.status().as_u16()),
        Err(e) => panic!("conexión: {e}"),
    }
}

/// Siguiente mensaje JSON del canal, esperando como mucho `segundos`.
async fn siguiente(canal: &mut Canal, segundos: u64) -> Value {
    loop {
        let m = tokio::time::timeout(Duration::from_secs(segundos), canal.next())
            .await
            .expect("el mensaje llega a tiempo")
            .expect("canal abierto")
            .expect("mensaje");
        if let Message::Text(t) = m {
            return serde_json::from_str(&t).expect("JSON");
        }
    }
}

/// Espera un mensaje de ese módulo y tipo, saltándose los demás.
async fn esperar(canal: &mut Canal, modulo: &str, tipo: &str, segundos: u64) -> Value {
    let limite = tokio::time::Instant::now() + Duration::from_secs(segundos);
    loop {
        let quedan = limite.saturating_duration_since(tokio::time::Instant::now());
        let m = siguiente(canal, quedan.as_secs().max(1)).await;
        if m["modulo"] == modulo && m["tipo"] == tipo {
            assert!(m["momento"].is_string());
            return m;
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn el_canal_envia_los_avisos_al_momento() {
    let Some(e) = preparar("eventos").await else {
        return;
    };
    // Un servidor de verdad con su propio bus de eventos, sobre la misma BD.
    let bus = BusEventos::new(64);
    let app = api::router(EstadoApp {
        pool: e.pool.clone(),
        eventos: bus.clone(),
        modulos: Arc::new(
            qa_comun::MODULOS
                .iter()
                .map(|c| InfoModulo {
                    codigo: (*c).into(),
                    nombre: (*c).into(),
                    version: "0.1.0".into(),
                })
                .collect(),
        ),
        cookies_seguras: true,
        correo_publico: None,
        correo_interno: None,
    });
    let escucha = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let direccion = escucha.local_addr().expect("dirección").to_string();
    tokio::spawn(async move {
        axum::serve(escucha, app).await.expect("servidor");
    });

    // --- Sin sesión, 401 y no se abre; con un token falso, también.
    assert_eq!(conectar(&direccion, None).await.err(), Some(401));
    assert_eq!(
        conectar(
            &direccion,
            Some(("authorization", format!("Bearer {}", "0".repeat(64))))
        )
        .await
        .err(),
        Some(401)
    );
    // Sin pedir WebSocket, la ruta también exige sesión (401 con formato de problema).
    let r = e.pedir(Method::GET, "/api/v1/eventos", None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.tipo(), "application/problem+json");

    // --- Un repartidor entra y abre el canal con su token.
    let raiz = e.raiz().await;
    let correo = e.interno("repartidor");
    let id: u64 = e
        .alta(&raiz, &correo, "interno", "REPARTIDOR", Some("LOG"))
        .await
        .parse()
        .expect("id");
    let token = e.entrar(&correo).await;
    let mut canal = conectar(
        &direccion,
        Some(("authorization", format!("Bearer {token}"))),
    )
    .await
    .expect("canal abierto");
    let m = siguiente(&mut canal, 5).await;
    assert_eq!(
        (m["modulo"].as_str(), m["tipo"].as_str()),
        (Some("nucleo"), Some("conectado"))
    );
    assert_eq!(m["datos"]["usuario_id"], id.to_string());
    let m = esperar(&mut canal, "notif", "resumen", 5).await;
    assert_eq!(m["datos"]["no_leidos"], 0);

    // --- Un aviso anunciado en el bus llega al momento (antes de la comprobación periódica).
    let mut conexion = e.pool.acquire().await.expect("conexión");
    let critico = interfaz::avisar(
        &mut conexion,
        &Destino::Usuario(id),
        &NuevoAviso::new("reparto.pedido_cancelado", "Pedido P-1 cancelado")
            .critico()
            .con_confirmacion(),
    )
    .await
    .expect("aviso");
    interfaz::anunciar(&bus, &[id]);
    let m = esperar(&mut canal, "notif", "aviso", 3).await;
    assert_eq!(m["datos"]["id"], critico.to_string());
    assert_eq!(m["datos"]["prioridad"], "critica");
    let m = esperar(&mut canal, "notif", "resumen", 3).await;
    assert_eq!(m["datos"]["criticos_no_leidos"], 1);

    // --- Un aviso que nadie anuncia llega igual con la comprobación periódica.
    let normal = interfaz::avisar(
        &mut conexion,
        &Destino::Usuario(id),
        &NuevoAviso::new("envios.estado_cambiado", "Envío E-1 en reparto"),
    )
    .await
    .expect("aviso");
    drop(conexion);
    let espera = api::eventos::COMPROBACION.as_secs() + 3;
    let m = esperar(&mut canal, "notif", "aviso", espera).await;
    assert_eq!(m["datos"]["id"], normal.to_string());

    // --- Otra pantalla abierta con los subprotocolos (como un navegador) se entera de que el
    //     usuario confirma el aviso crítico por HTTP.
    let mut navegador = conectar(
        &direccion,
        Some((
            "sec-websocket-protocol",
            format!("amason, amason.token.{token}"),
        )),
    )
    .await
    .expect("canal por subprotocolo");
    esperar(&mut navegador, "nucleo", "conectado", 5).await;
    let m = esperar(&mut navegador, "notif", "resumen", 5).await;
    assert_eq!(m["datos"]["sin_confirmar"], 1);
    let r = e
        .pedir(
            Method::POST,
            &format!("/api/v1/notif/avisos/{critico}/confirmar"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    // La prueba usa el router de qa_comun para la petición HTTP, que tiene otro bus: el cambio
    // llega por la comprobación periódica.
    let m = esperar(&mut navegador, "notif", "resumen", espera).await;
    assert_eq!(m["datos"]["sin_confirmar"], 0);

    // --- Cerrar sesión: el canal se cierra en la siguiente revalidación (no se espera aquí un
    //     minuto); el cliente puede cerrar cuando quiera.
    canal.send(Message::Close(None)).await.expect("cierre");
    navegador.send(Message::Close(None)).await.expect("cierre");

    e.limpiar().await;
}
