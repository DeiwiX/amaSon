//! Actualizador del ejecutable de escritorio conectado (ADR-0019) [PROVISIONAL · PI-72].
//!
//! La versión nueva la sirve el propio servidor de amaSón en la red local
//! (`GET /api/v1/app/escritorio`), sin servicios en la nube (RNF-18). El instalador va firmado
//! con la clave del equipo que lo compila y la app solo lo instala si la firma corresponde a la
//! clave pública que lleva dentro: un equipo de la red que se haga pasar por el servidor no puede
//! colar otro programa.

use serde::Serialize;
use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_updater::{Updater, UpdaterExt};

/// Versión que ofrece el servidor y la instalada.
#[derive(Debug, Serialize)]
pub struct VersionNueva {
    pub version: String,
    pub actual: String,
}

/// Dirección de la que se pide la versión nueva: `<servidor>/api/v1/app/escritorio`.
///
/// `servidor` es la dirección en uso que da la página (`http://IP:puerto`, sin `/api/v1`).
fn direccion_de_versiones(servidor: &str) -> Result<Url, String> {
    let base = Url::parse(servidor.trim_end_matches('/'))
        .map_err(|e| format!("dirección del servidor no válida: {e}"))?;
    if !matches!(base.scheme(), "http" | "https") || base.host_str().is_none() {
        return Err("la dirección del servidor tiene que ser http o https".into());
    }
    let mut punto = base;
    punto.set_query(None);
    punto.set_fragment(None);
    let ruta = format!(
        "{}/api/v1/app/escritorio",
        punto.path().trim_end_matches('/')
    );
    punto.set_path(&ruta);
    Ok(punto)
}

fn actualizador<R: Runtime>(app: &AppHandle<R>, servidor: &str) -> Result<Updater, String> {
    app.updater_builder()
        .endpoints(vec![direccion_de_versiones(servidor)?])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())
}

/// Pregunta al servidor si hay una versión más nueva que la instalada. `None` si no la hay.
#[tauri::command]
pub async fn buscar_actualizacion<R: Runtime>(
    app: AppHandle<R>,
    servidor: String,
) -> Result<Option<VersionNueva>, String> {
    let nueva = actualizador(&app, &servidor)?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    Ok(nueva.map(|u| VersionNueva {
        version: u.version,
        actual: u.current_version,
    }))
}

/// Descarga la versión nueva, comprueba su firma, la instala y vuelve a abrir la app. Antes de
/// instalar cierra el servidor de este equipo, si lo hay.
///
/// En Windows el instalador cierra la app mientras instala (modo `passive`: solo una barra de
/// progreso, sin preguntas).
#[tauri::command]
pub async fn instalar_actualizacion<R: Runtime>(
    app: AppHandle<R>,
    servidor: String,
) -> Result<(), String> {
    let Some(nueva) = actualizador(&app, &servidor)?
        .check()
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    let instalador = nueva
        .download(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    // En el equipo servidor, el instalador tiene que poder cambiar el servidor que va dentro:
    // se cierra y la app nueva lo vuelve a arrancar al abrirse (ADR-0021).
    crate::servidor_propio::cerrar();
    nueva.install(instalador).map_err(|e| e.to_string())?;
    app.restart();
}

#[cfg(test)]
mod pruebas {
    use super::direccion_de_versiones;

    #[test]
    fn construye_la_ruta_de_versiones() {
        let d = direccion_de_versiones("http://10.91.254.139:8080").unwrap();
        assert_eq!(
            d.as_str(),
            "http://10.91.254.139:8080/api/v1/app/escritorio"
        );
        let d = direccion_de_versiones("http://equipo.local:8080/").unwrap();
        assert_eq!(d.as_str(), "http://equipo.local:8080/api/v1/app/escritorio");
    }

    #[test]
    fn rechaza_lo_que_no_es_http() {
        assert!(direccion_de_versiones("file:///C:/x").is_err());
        assert!(direccion_de_versiones("no es una dirección").is_err());
    }
}
