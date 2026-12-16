//! Versión nueva de la aplicación de escritorio conectada (ADR-0019) [PROVISIONAL · PI-72].
//!
//! El servidor de la red local hace de origen de las actualizaciones, sin servicios en la nube
//! (RNF-18). `despliegue/publicar-escritorio.ps1` deja en el directorio de actualizaciones
//! (`AMASON_ACTUALIZACIONES_DIRECTORIO`) el instalador firmado y `escritorio/actual.json`:
//!
//! ```json
//! {"version": "0.1.512", "commit": "cb4d8a3", "fecha": "2026-12-16T12:00:00Z",
//!  "instalador": "amaSon-conectado_0.1.512_x64-setup.exe", "firma": "<contenido del .sig>"}
//! ```
//!
//! La aplicación pregunta al arrancar y el actualizador de Tauri comprueba la firma antes de
//! instalar. Estas rutas no piden sesión: la app pregunta antes de iniciarla y el instalador
//! sirve también para la primera instalación desde el navegador. No contienen reglas de negocio.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::error::ErrorApi;

/// Plataforma de Tauri del ejecutable de escritorio (Windows de 64 bits).
const PLATAFORMA: &str = "windows-x86_64";

/// Lo que deja `publicar-escritorio.ps1` en `escritorio/actual.json`.
#[derive(Debug, Deserialize)]
struct Publicada {
    version: String,
    #[serde(default)]
    commit: String,
    #[serde(default)]
    fecha: Option<String>,
    instalador: String,
    firma: String,
}

/// Instalador de una plataforma, en el formato del actualizador de Tauri 2.
#[derive(Debug, Serialize, ToSchema)]
pub struct InstaladorPlataforma {
    /// Dirección de descarga del instalador, en este mismo servidor.
    pub url: String,
    /// Firma del instalador (contenido del fichero `.sig`).
    pub signature: String,
}

/// Última versión publicada, en el formato que espera el actualizador de Tauri 2.
#[derive(Debug, Serialize, ToSchema)]
pub struct VersionEscritorio {
    /// Versión SemVer (`0.1.<commits de main>`).
    pub version: String,
    /// Commit del que se compiló.
    pub notes: String,
    /// Fecha de publicación (RFC 3339).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pub_date: Option<String>,
    /// Instalador por plataforma; hoy solo `windows-x86_64`.
    #[schema(value_type = Object)]
    pub platforms: std::collections::BTreeMap<String, InstaladorPlataforma>,
}

/// Rutas de `/api/v1/app`, con su propio estado: el directorio de actualizaciones.
pub fn rutas<S: Clone + Send + Sync + 'static>(directorio: PathBuf) -> Router<S> {
    Router::new()
        .route("/escritorio", get(version_escritorio))
        .route("/escritorio/instalador", get(instalador_escritorio))
        .with_state(Arc::new(directorio))
}

/// Última versión publicada de la aplicación de escritorio conectada.
///
/// Responde 204 si no hay ninguna publicada; el actualizador lo entiende como «no hay versión
/// nueva». Si la que hay no es más nueva que la instalada, lo decide la propia aplicación.
#[utoipa::path(
    get,
    path = "/api/v1/app/escritorio",
    tag = "nucleo",
    responses(
        (status = 200, description = "Última versión publicada", body = VersionEscritorio),
        (status = 204, description = "No hay ninguna versión publicada")
    )
)]
pub async fn version_escritorio(
    State(directorio): State<Arc<PathBuf>>,
    cabeceras: HeaderMap,
) -> Result<Response, ErrorApi> {
    let Some(publicada) = leer_publicada(&directorio).await? else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let equipo = equipo_de(&cabeceras).ok_or_else(|| {
        ErrorApi(ErrorNucleo::validacion(
            "Host",
            "falta la cabecera Host o no es un nombre o una IP con puerto",
        ))
    })?;
    let mut platforms = std::collections::BTreeMap::new();
    platforms.insert(
        PLATAFORMA.to_string(),
        InstaladorPlataforma {
            url: format!("http://{equipo}/api/v1/app/escritorio/instalador"),
            signature: publicada.firma,
        },
    );
    let notes = if publicada.commit.is_empty() {
        String::new()
    } else {
        format!("Compilada desde {}", publicada.commit)
    };
    Ok(Json(VersionEscritorio {
        version: publicada.version,
        notes,
        pub_date: publicada.fecha,
        platforms,
    })
    .into_response())
}

/// Descarga el instalador de la última versión publicada. También sirve para instalar la
/// aplicación por primera vez desde el navegador de cada equipo.
#[utoipa::path(
    get,
    path = "/api/v1/app/escritorio/instalador",
    tag = "nucleo",
    responses(
        (status = 200, description = "Instalador de Windows", content_type = "application/octet-stream"),
        (status = 404, description = "No hay ninguna versión publicada", body = crate::error::Problema)
    )
)]
pub async fn instalador_escritorio(
    State(directorio): State<Arc<PathBuf>>,
) -> Result<Response, ErrorApi> {
    let no_hay = || ErrorApi(ErrorNucleo::NoEncontrado("instalador".into()));
    let publicada = leer_publicada(&directorio).await?.ok_or_else(no_hay)?;
    let ruta = directorio.join("escritorio").join(&publicada.instalador);
    let contenido = tokio::task::spawn_blocking(move || std::fs::read(ruta))
        .await
        .map_err(|e| ErrorApi(ErrorNucleo::Interno(e.to_string())))?
        .map_err(|_| no_hay())?;
    let disposicion = HeaderValue::from_str(&format!(
        "attachment; filename=\"{}\"",
        publicada.instalador
    ))
    .map_err(|e| ErrorApi(ErrorNucleo::Interno(e.to_string())))?;
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            ),
            (header::CONTENT_DISPOSITION, disposicion),
            (header::CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        contenido,
    )
        .into_response())
}

/// Lee `escritorio/actual.json`. `None` si no existe; error si está mal escrito.
async fn leer_publicada(directorio: &Path) -> Result<Option<Publicada>, ErrorApi> {
    let ruta = directorio.join("escritorio").join("actual.json");
    let texto = match tokio::task::spawn_blocking(move || std::fs::read_to_string(ruta))
        .await
        .map_err(|e| ErrorApi(ErrorNucleo::Interno(e.to_string())))?
    {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ErrorApi(ErrorNucleo::Interno(e.to_string()))),
    };
    let publicada: Publicada = serde_json::from_str(texto.trim_start_matches('\u{feff}'))
        .map_err(|e| ErrorApi(ErrorNucleo::Interno(format!("actual.json: {e}"))))?;
    if !nombre_de_fichero_valido(&publicada.instalador) || publicada.firma.trim().is_empty() {
        return Err(ErrorApi(ErrorNucleo::Interno(
            "actual.json: instalador o firma no válidos".into(),
        )));
    }
    Ok(Some(publicada))
}

/// Solo un nombre de fichero `.exe`, sin carpetas: no se sirve nada fuera del directorio.
fn nombre_de_fichero_valido(nombre: &str) -> bool {
    !nombre.is_empty()
        && nombre.len() <= 128
        && nombre.ends_with(".exe")
        && !nombre.starts_with('.')
        && nombre
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Nombre o IP (con puerto) con el que la app ha llegado a este servidor, de la cabecera `Host`.
/// Así la dirección de descarga vale en cualquier red, aunque cambie la IP del servidor.
fn equipo_de(cabeceras: &HeaderMap) -> Option<String> {
    let host = cabeceras.get(header::HOST)?.to_str().ok()?.trim();
    let valido = !host.is_empty()
        && host.len() <= 255
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']'));
    valido.then(|| host.to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_nombres_de_instalador_sin_carpetas() {
        assert!(nombre_de_fichero_valido(
            "amaSon-conectado_0.1.512_x64-setup.exe"
        ));
        assert!(!nombre_de_fichero_valido("../secreto.exe"));
        assert!(!nombre_de_fichero_valido("carpeta\\a.exe"));
        assert!(!nombre_de_fichero_valido("a.txt"));
        assert!(!nombre_de_fichero_valido(".exe"));
    }

    #[test]
    fn host_valido_o_nada() {
        let mut c = HeaderMap::new();
        c.insert(header::HOST, HeaderValue::from_static("10.91.254.139:8080"));
        assert_eq!(equipo_de(&c).as_deref(), Some("10.91.254.139:8080"));
        c.insert(header::HOST, HeaderValue::from_static("equipo/../x"));
        assert_eq!(equipo_de(&c), None);
    }
}
