//! Reparto de la versión nueva de la aplicación de escritorio conectada (ADR-0019), sin base de
//! datos: el pool apunta a un puerto cerrado.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use api::LimitesPeticiones;
use api::estado::EstadoApp;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use nucleo::eventos::BusEventos;
use sqlx::mysql::MySqlPoolOptions;
use tower::ServiceExt;

fn estado_sin_bd() -> EstadoApp {
    let pool = MySqlPoolOptions::new()
        .acquire_timeout(Duration::from_millis(300))
        .connect_lazy("mysql://nadie:nada@127.0.0.1:9/inexistente")
        .expect("URL válida");
    EstadoApp {
        pool,
        eventos: BusEventos::new(8),
        modulos: Arc::new(Vec::new()),
        cookies_seguras: true,
        correo_publico: None,
        correo_interno: None,
    }
}

async fn pedir(directorio: &Path, ruta: &str) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let r = api::router_completo(
        estado_sin_bd(),
        LimitesPeticiones::default(),
        Some(directorio.to_path_buf()),
    )
    .oneshot(
        Request::get(ruta)
            .header(header::HOST, "10.91.254.139:8080")
            .body(Body::empty())
            .expect("petición"),
    )
    .await
    .expect("respuesta");
    let status = r.status();
    let cabeceras = r.headers().clone();
    let bytes = to_bytes(r.into_body(), 1 << 20).await.expect("cuerpo");
    (status, cabeceras, bytes.to_vec())
}

fn directorio_temporal(nombre: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!(
        "amason-actualizaciones-{nombre}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("escritorio")).expect("directorio");
    d
}

#[tokio::test]
async fn sin_version_publicada_responde_204_y_404() {
    let d = directorio_temporal("vacio");
    let (status, _, _) = pedir(&d, "/api/v1/app/escritorio").await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _, _) = pedir(&d, "/api/v1/app/escritorio/instalador").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn da_la_version_en_formato_tauri_y_el_instalador() {
    let d = directorio_temporal("publicada");
    std::fs::write(
        d.join("escritorio/actual.json"),
        // Con BOM, como lo escribe PowerShell 5.
        "\u{feff}{\"version\":\"0.1.512\",\"commit\":\"cb4d8a3\",\"fecha\":\"2026-12-16T12:00:00Z\",\
         \"instalador\":\"amaSon-conectado_0.1.512_x64-setup.exe\",\"firma\":\"dW50cnVzdGVk\"}",
    )
    .expect("actual.json");
    std::fs::write(
        d.join("escritorio/amaSon-conectado_0.1.512_x64-setup.exe"),
        b"MZ...",
    )
    .expect("instalador");

    let (status, _, cuerpo) = pedir(&d, "/api/v1/app/escritorio").await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_slice(&cuerpo).expect("JSON");
    assert_eq!(json["version"], "0.1.512");
    assert_eq!(json["pub_date"], "2026-12-16T12:00:00Z");
    let windows = &json["platforms"]["windows-x86_64"];
    assert_eq!(
        windows["url"],
        "http://10.91.254.139:8080/api/v1/app/escritorio/instalador"
    );
    assert_eq!(windows["signature"], "dW50cnVzdGVk");

    let (status, cabeceras, cuerpo) = pedir(&d, "/api/v1/app/escritorio/instalador").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cuerpo, b"MZ...");
    assert!(
        cabeceras[header::CONTENT_DISPOSITION]
            .to_str()
            .expect("cabecera")
            .contains("amaSon-conectado_0.1.512_x64-setup.exe")
    );
}

#[tokio::test]
async fn no_sirve_ficheros_fuera_del_directorio() {
    let d = directorio_temporal("fuera");
    std::fs::write(
        d.join("escritorio/actual.json"),
        "{\"version\":\"0.1.1\",\"instalador\":\"../../secreto.exe\",\"firma\":\"x\"}",
    )
    .expect("actual.json");
    let (status, _, _) = pedir(&d, "/api/v1/app/escritorio/instalador").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn sin_directorio_no_hay_rutas() {
    let r = api::router(estado_sin_bd())
        .oneshot(
            Request::get("/api/v1/app/escritorio")
                .body(Body::empty())
                .expect("petición"),
        )
        .await
        .expect("respuesta");
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
}
