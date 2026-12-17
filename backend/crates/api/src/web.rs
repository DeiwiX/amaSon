//! La web de amaSón servida por el propio servidor (ADR-0026) [PROVISIONAL · PI-72].
//!
//! `npm run ejecutables` publica la web conectada (`dist/conectado/browser`) en `web/` dentro del
//! directorio de actualizaciones (`AMASON_ACTUALIZACIONES_DIRECTORIO`), a la vez que el instalador
//! de escritorio (ADR-0019). Así cualquier equipo de la red local abre `http://<servidor>:8080` en
//! el navegador y tiene la misma versión que reparte el servidor, sin instalar nada ni servicios
//! en la nube (RNF-18).
//!
//! Solo responde a `GET` y `HEAD` fuera de `/api`: lo que no es un fichero publicado devuelve
//! `index.html`, porque las rutas de la web (`/panel`, `/correo`…) las resuelve Angular en el
//! navegador. Sin dependencias nuevas (RNF-03). No contiene reglas de negocio.

use std::path::{Path, PathBuf};

use axum::body::Body;
use axum::http::{HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use nucleo::ErrorNucleo;

use crate::error::ErrorApi;

/// Carpeta de la web dentro del directorio de actualizaciones.
pub const CARPETA: &str = "web";

/// Página de entrada de la web.
const INDICE: &str = "index.html";

/// Sirve la web publicada en `directorio` (`<actualizaciones>/web`), o 404 si no la hay.
pub async fn servir(directorio: &Path, metodo: &Method, uri: &Uri) -> Response {
    let ruta = uri.path();
    let no_encontrado = || ErrorApi(ErrorNucleo::NoEncontrado("ruta".into())).into_response();
    if (metodo != Method::GET && metodo != Method::HEAD) || es_de_la_api(ruta) {
        return no_encontrado();
    }
    let fichero = match relativa(ruta) {
        Some(r) if !r.as_os_str().is_empty() => directorio.join(r),
        _ => directorio.join(INDICE),
    };
    let (contenido, servido) = match leer(&fichero).await {
        Some(c) => (c, fichero),
        // Una ruta de Angular (o un fichero que ya no existe): la página de entrada.
        None => match leer(&directorio.join(INDICE)).await {
            Some(c) => (c, directorio.join(INDICE)),
            None => return no_encontrado(),
        },
    };
    let nombre = servido
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let mut respuesta = if metodo == Method::HEAD {
        Response::new(Body::empty())
    } else {
        Response::new(Body::from(contenido.clone()))
    };
    *respuesta.status_mut() = StatusCode::OK;
    let cabeceras = respuesta.headers_mut();
    cabeceras.insert(header::CONTENT_TYPE, HeaderValue::from_static(tipo(nombre)));
    cabeceras.insert(header::CONTENT_LENGTH, HeaderValue::from(contenido.len()));
    cabeceras.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(cache(nombre)),
    );
    cabeceras.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    respuesta
}

/// true si la ruta es de la API: ahí un 404 tiene que ser el de la API, no la web.
fn es_de_la_api(ruta: &str) -> bool {
    ruta == "/api" || ruta.starts_with("/api/")
}

/// Ruta relativa segura dentro de la carpeta de la web, o `None` si intenta salir de ella o trae
/// caracteres que la web compilada no usa (`..`, `\`, `:`, `%`…).
fn relativa(ruta: &str) -> Option<PathBuf> {
    let mut salida = PathBuf::new();
    for trozo in ruta.split('/').filter(|t| !t.is_empty()) {
        let valido = trozo != "."
            && trozo != ".."
            && trozo
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !valido {
            return None;
        }
        salida.push(trozo);
    }
    Some(salida)
}

/// Contenido del fichero, si existe y es un fichero (no una carpeta).
async fn leer(fichero: &Path) -> Option<Vec<u8>> {
    let meta = tokio::fs::metadata(fichero).await.ok()?;
    if !meta.is_file() {
        return None;
    }
    tokio::fs::read(fichero).await.ok()
}

/// Tipo MIME por extensión, solo de lo que genera Angular.
fn tipo(nombre: &str) -> &'static str {
    let extension = nombre.rsplit_once('.').map(|(_, e)| e).unwrap_or_default();
    match extension.to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "webmanifest" => "application/manifest+json",
        "txt" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "ttf" => "font/ttf",
        _ => "application/octet-stream",
    }
}

/// Los ficheros con huella en el nombre (`main-ABCD1234.js`) no cambian nunca: se guardan en el
/// navegador. El resto (`index.html`, `conexion.local.json`…) se pide de nuevo cada vez, para que
/// una versión publicada se vea al recargar.
fn cache(nombre: &str) -> &'static str {
    let base = nombre.rsplit_once('.').map(|(b, _)| b).unwrap_or(nombre);
    let huella = base
        .rsplit_once('-')
        .map(|(_, h)| h)
        .is_some_and(|h| h.len() >= 8 && h.chars().all(|c| c.is_ascii_alphanumeric()));
    if huella {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rutas_seguras() {
        assert_eq!(relativa("/"), Some(PathBuf::new()));
        assert_eq!(
            relativa("/assets/logo.png"),
            Some(PathBuf::from("assets").join("logo.png"))
        );
        assert_eq!(relativa("/../.env"), None);
        assert_eq!(relativa("/a/%2e%2e/b"), None);
        assert_eq!(relativa("/a\\b"), None);
        assert_eq!(relativa("/C:/x"), None);
    }

    #[test]
    fn api_aparte() {
        assert!(es_de_la_api("/api/v1/nada"));
        assert!(es_de_la_api("/api"));
        assert!(!es_de_la_api("/apis"));
    }

    #[test]
    fn cache_por_huella() {
        assert_eq!(
            cache("main-ABCD1234.js"),
            "public, max-age=31536000, immutable"
        );
        assert_eq!(cache("index.html"), "no-cache");
        assert_eq!(cache("conexion.local.json"), "no-cache");
        assert_eq!(cache("polyfills.js"), "no-cache");
    }
}
