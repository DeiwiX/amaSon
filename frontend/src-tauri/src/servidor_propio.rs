//! Servidor de amaSón dentro de la app de escritorio conectada (ADR-0021) [PROVISIONAL · PI-72].
//!
//! El instalador lleva el servidor compilado (`amason-servidor.exe`, junto al de la app). En el
//! equipo marcado como servidor (uno solo en la red local, RNF-08), la app lo arranca al abrirse
//! si no está ya en marcha, sin ventanas ni scripts:
//!
//! - Lo lanza en la carpeta elegida al marcar el equipo, la que tiene el `.env` (base de datos,
//!   correo) y `datos/` (documentos, buzones, actualizaciones). Esa carpeta no la toca.
//! - Las direcciones que en el `.env` escuchan solo en este equipo (127.0.0.1) las pasa a la red
//!   local (0.0.0.0) por variables de entorno, que mandan sobre el `.env` (RNF-18).
//! - El servidor sigue en marcha al cerrar la app, porque los demás equipos lo usan. Solo se cierra
//!   para instalar una versión nueva; la app nueva lo vuelve a arrancar.
//! - Al marcar el equipo se abre el cortafuegos de Windows solo a la red local (pide permiso de
//!   administrador una vez).
//!
//! La marca es `servidor.json` en la carpeta de configuración de la app: `{"directorio": "…"}`.

use std::collections::HashMap;
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, Runtime};

const MARCA: &str = "servidor.json";
#[cfg(windows)]
const REGLA_CORTAFUEGOS: &str = "amaSon (red local)";
#[cfg(windows)]
const REGLA_PROGRAMA: &str = "amaSon servidor (red local)";
/// Lo que puede tardar en escuchar: conecta con la base de datos y aplica migraciones.
const ESPERA_ARRANQUE: Duration = Duration::from_secs(90);

/// Direcciones del servidor que se abren a la red local, con su valor por defecto.
const DIRECCIONES: [(&str, &str); 5] = [
    ("AMASON_DIRECCION", "127.0.0.1:8080"),
    ("AMASON_SFTP_DIRECCION", "127.0.0.1:2222"),
    ("AMASON_BUZON_POP3", "127.0.0.1:1100"),
    ("AMASON_BUZON_IMAP", "127.0.0.1:1430"),
    ("AMASON_BUZON_SMTP", "127.0.0.1:1587"),
];

#[derive(Debug, Serialize, Deserialize)]
struct Marca {
    directorio: PathBuf,
}

/// Lo que la pantalla «Servidor» enseña de este equipo.
#[derive(Debug, Serialize)]
pub struct EstadoServidorPropio {
    /// Carpeta del servidor si este equipo está marcado como servidor.
    pub directorio: Option<String>,
    /// true si la app lleva el servidor dentro.
    pub incluido: bool,
    /// true si responde en este equipo.
    pub en_marcha: bool,
}

/// Lee un `.env` sencillo: `CLAVE=valor`, con comillas y comentarios opcionales.
fn leer_env(texto: &str) -> HashMap<String, String> {
    let mut salida = HashMap::new();
    for linea in texto.lines() {
        let linea = linea.trim().trim_start_matches('\u{feff}');
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        let linea = linea.strip_prefix("export ").unwrap_or(linea);
        let Some((clave, valor)) = linea.split_once('=') else {
            continue;
        };
        let mut valor = valor.trim();
        if let Some(sin) = valor
            .strip_prefix('"')
            .and_then(|v| v.split_once('"'))
            .or_else(|| valor.strip_prefix('\'').and_then(|v| v.split_once('\'')))
        {
            valor = sin.0;
        } else if let Some((antes, _)) = valor.split_once(" #") {
            valor = antes.trim();
        }
        salida.insert(clave.trim().to_string(), valor.to_string());
    }
    salida
}

/// Variables que se ponen al servidor para que escuche en la red local (mandan sobre el `.env`).
fn variables_red_local(env: &HashMap<String, String>) -> Vec<(String, String)> {
    let mut salida = Vec::new();
    for (clave, defecto) in DIRECCIONES {
        let valor = env.get(clave).map(String::as_str).unwrap_or(defecto);
        if valor == "no" {
            continue;
        }
        let local = ["127.0.0.1:", "localhost:", "[::1]:"]
            .iter()
            .any(|p| valor.starts_with(p));
        if local && let Some(puerto) = valor.rsplit(':').next() {
            salida.push((clave.to_string(), format!("0.0.0.0:{puerto}")));
        }
    }
    // El correo solo acepta contraseñas cifradas desde fuera de este equipo (RNF-05): con
    // certificado propio, que el servidor crea la primera vez.
    if !env.contains_key("AMASON_BUZON_CERTIFICADO") {
        salida.push((
            "AMASON_BUZON_CERTIFICADO".into(),
            "datos/buzon_certificado.pem".into(),
        ));
        salida.push((
            "AMASON_BUZON_CLAVE_TLS".into(),
            "datos/buzon_clave.pem".into(),
        ));
    }
    salida
}

/// Puertos que hay que abrir en el cortafuegos.
fn puertos(env: &HashMap<String, String>) -> Vec<u16> {
    let mut salida: Vec<u16> = Vec::new();
    for (clave, defecto) in DIRECCIONES {
        let valor = env.get(clave).map(String::as_str).unwrap_or(defecto);
        if valor == "no" {
            continue;
        }
        if let Some(p) = valor.rsplit(':').next().and_then(|p| p.parse().ok())
            && !salida.contains(&p)
        {
            salida.push(p);
        }
    }
    salida
}

fn puerto_api(env: &HashMap<String, String>) -> u16 {
    env.get("AMASON_DIRECCION")
        .and_then(|v| v.rsplit(':').next())
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080)
}

fn responde(puerto: u16) -> bool {
    let dir = SocketAddr::from(([127, 0, 0, 1], puerto));
    TcpStream::connect_timeout(&dir, Duration::from_millis(500)).is_ok()
}

fn fichero_marca<R: Runtime>(app: &AppHandle<R>) -> Result<PathBuf, String> {
    app.path()
        .app_config_dir()
        .map(|d| d.join(MARCA))
        .map_err(|e| e.to_string())
}

fn leer_marca<R: Runtime>(app: &AppHandle<R>) -> Option<Marca> {
    let texto = fs::read_to_string(fichero_marca(app).ok()?).ok()?;
    serde_json::from_str(&texto).ok()
}

/// Ruta del servidor que va dentro de la app (Tauri lo deja junto al ejecutable, sin el triple).
fn binario_servidor() -> Option<PathBuf> {
    let carpeta = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let nombre = if cfg!(windows) {
        "amason-servidor.exe"
    } else {
        "amason-servidor"
    };
    let ruta = carpeta.join(nombre);
    ruta.is_file().then_some(ruta)
}

fn leer_env_de(directorio: &Path) -> Result<HashMap<String, String>, String> {
    let fichero = directorio.join(".env");
    fs::read_to_string(&fichero)
        .map(|t| leer_env(&t))
        .map_err(|_| {
            format!(
                "En {} no hay un fichero .env con la configuración del servidor (base de datos, correo).",
                directorio.display()
            )
        })
}

/// Lanza el servidor sin ventana, en su carpeta, con su registro en `datos/servidor.log`.
fn lanzar(
    binario: &Path,
    directorio: &Path,
    env: &HashMap<String, String>,
) -> Result<std::process::Child, String> {
    let datos = directorio.join("datos");
    fs::create_dir_all(&datos).map_err(|e| e.to_string())?;
    let registro = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(datos.join("servidor.log"))
        .map_err(|e| e.to_string())?;
    let errores = registro.try_clone().map_err(|e| e.to_string())?;
    let mut orden = Command::new(binario);
    orden
        .arg("servir")
        .current_dir(directorio)
        .envs(variables_red_local(env))
        // Registro legible en el fichero, sin códigos de color.
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(registro)
        .stderr(errores);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Sin ventana y en su propio grupo: sigue en marcha al cerrar la app.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        orden.creation_flags(CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP);
    }
    orden
        .spawn()
        .map_err(|e| format!("No se ha podido arrancar el servidor: {e}"))
}

/// Abre en el cortafuegos de Windows, solo para la red local, los puertos del servidor y el
/// propio programa (así Windows no pregunta ni lo bloquea). Pide permiso de administrador.
#[cfg(windows)]
fn abrir_cortafuegos(puertos: &[u16]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let lista = puertos
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let programa = binario_servidor()
        .map(|p| p.display().to_string().replace('\'', "''"))
        .unwrap_or_default();
    let mut dentro = format!(
        "Remove-NetFirewallRule -DisplayName '{REGLA_CORTAFUEGOS}' -ErrorAction SilentlyContinue; \
         New-NetFirewallRule -DisplayName '{REGLA_CORTAFUEGOS}' -Direction Inbound -Action Allow \
         -Protocol TCP -LocalPort {lista} -RemoteAddress LocalSubnet -Profile Any | Out-Null; \
         Remove-NetFirewallRule -DisplayName '{REGLA_PROGRAMA}' -ErrorAction SilentlyContinue"
    );
    if !programa.is_empty() {
        dentro.push_str(&format!(
            "; New-NetFirewallRule -DisplayName '{REGLA_PROGRAMA}' -Direction Inbound -Action Allow \
             -Program '{programa}' -RemoteAddress LocalSubnet -Profile Any | Out-Null"
        ));
    }
    let fuera = format!(
        "$p = Start-Process powershell -Verb RunAs -Wait -PassThru -WindowStyle Hidden \
         -ArgumentList '-NoProfile','-Command',\"{}\"; exit $p.ExitCode",
        dentro.replace('"', "`\"")
    );
    let estado = Command::new("powershell")
        .args(["-NoProfile", "-Command", &fuera])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| e.to_string())?;
    if estado.success() {
        Ok(())
    } else {
        Err("No se ha abierto el cortafuegos (¿se ha rechazado el permiso de administrador?). Los demás equipos no llegarán al servidor hasta que se abra: vuelve a marcar el equipo y acepta el permiso.".into())
    }
}

#[cfg(not(windows))]
fn abrir_cortafuegos(_puertos: &[u16]) -> Result<(), String> {
    Ok(())
}

/// Cierra el servidor de este equipo, si está en marcha (antes de instalar una versión nueva,
/// para que el instalador pueda cambiar su fichero).
pub fn cerrar() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("taskkill")
            .args(["/IM", "amason-servidor.exe", "/F"])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

/// Estado del servidor en este equipo, para la pantalla «Servidor».
#[tauri::command]
pub fn servidor_propio<R: Runtime>(app: AppHandle<R>) -> EstadoServidorPropio {
    let marca = leer_marca(&app);
    let en_marcha = marca
        .as_ref()
        .and_then(|m| leer_env_de(&m.directorio).ok())
        .map(|env| responde(puerto_api(&env)))
        .unwrap_or(false);
    EstadoServidorPropio {
        directorio: marca.map(|m| m.directorio.display().to_string()),
        incluido: binario_servidor().is_some(),
        en_marcha,
    }
}

/// Si este equipo es el servidor, lo arranca (si no lo está ya) y espera a que escuche.
/// Devuelve false si este equipo no es el servidor.
#[tauri::command]
pub async fn arrancar_servidor_propio<R: Runtime>(app: AppHandle<R>) -> Result<bool, String> {
    let Some(marca) = leer_marca(&app) else {
        return Ok(false);
    };
    tauri::async_runtime::spawn_blocking(move || arrancar_y_esperar(&marca.directorio))
        .await
        .map_err(|e| e.to_string())??;
    Ok(true)
}

fn arrancar_y_esperar(directorio: &Path) -> Result<(), String> {
    let binario = binario_servidor().ok_or(
        "Esta versión de la app no lleva el servidor dentro. Instala la última desde el instalador.",
    )?;
    arrancar_y_esperar_con(&binario, directorio)
}

fn arrancar_y_esperar_con(binario: &Path, directorio: &Path) -> Result<(), String> {
    let env = leer_env_de(directorio)?;
    let puerto = puerto_api(&env);
    if responde(puerto) {
        return Ok(());
    }
    let mut proceso = lanzar(binario, directorio, &env)?;
    let registro = directorio.join("datos").join("servidor.log");
    let limite = Instant::now() + ESPERA_ARRANQUE;
    while Instant::now() < limite {
        if responde(puerto) {
            return Ok(());
        }
        if let Ok(Some(_)) = proceso.try_wait() {
            return Err(format!(
                "El servidor se ha cerrado al arrancar. Mira {} (base de datos, .env).",
                registro.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    Err(format!(
        "El servidor no responde. Mira {} (base de datos, .env).",
        registro.display()
    ))
}

/// Marca este equipo como el servidor de la red local con la carpeta de su `.env` y `datos/`,
/// abre el cortafuegos y lo arranca. Con `None`, deja de serlo y cierra el servidor.
#[tauri::command]
pub async fn marcar_servidor<R: Runtime>(
    app: AppHandle<R>,
    directorio: Option<String>,
) -> Result<(), String> {
    let fichero = fichero_marca(&app)?;
    let Some(directorio) = directorio else {
        let _ = fs::remove_file(&fichero);
        cerrar();
        return Ok(());
    };
    let directorio = PathBuf::from(directorio.trim().trim_matches('"'));
    let env = leer_env_de(&directorio)?;
    if binario_servidor().is_none() {
        return Err("Esta versión de la app no lleva el servidor dentro. Instala la última desde el instalador.".into());
    }
    if let Some(carpeta) = fichero.parent() {
        fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    }
    let marca = serde_json::to_string_pretty(&Marca {
        directorio: directorio.clone(),
    })
    .map_err(|e| e.to_string())?;
    fs::write(&fichero, marca).map_err(|e| e.to_string())?;
    let lista = puertos(&env);
    tauri::async_runtime::spawn_blocking(move || {
        let cortafuegos = abrir_cortafuegos(&lista);
        arrancar_y_esperar(&directorio)?;
        cortafuegos
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_el_env() {
        let env = leer_env(
            "\u{feff}# comentario\nAMASON_DIRECCION=127.0.0.1:8080\nAMASON_BD_URL=\"mysql://u:p#x@h/bd\"\n\
             export AMASON_SFTP_DIRECCION = no # apagado\nSIN_IGUAL\n",
        );
        assert_eq!(env["AMASON_DIRECCION"], "127.0.0.1:8080");
        assert_eq!(env["AMASON_BD_URL"], "mysql://u:p#x@h/bd");
        assert_eq!(env["AMASON_SFTP_DIRECCION"], "no");
        assert_eq!(env.len(), 3);
    }

    #[test]
    fn abre_a_la_red_solo_lo_local() {
        let env = leer_env(
            "AMASON_DIRECCION=127.0.0.1:9090\nAMASON_SFTP_DIRECCION=no\nAMASON_BUZON_POP3=0.0.0.0:1100\n\
             AMASON_BUZON_CERTIFICADO=otro.pem\n",
        );
        let vars = variables_red_local(&env);
        assert!(vars.contains(&("AMASON_DIRECCION".into(), "0.0.0.0:9090".into())));
        assert!(vars.contains(&("AMASON_BUZON_IMAP".into(), "0.0.0.0:1430".into())));
        assert!(!vars.iter().any(|(c, _)| c == "AMASON_SFTP_DIRECCION"));
        assert!(!vars.iter().any(|(c, _)| c == "AMASON_BUZON_POP3"));
        assert!(!vars.iter().any(|(c, _)| c == "AMASON_BUZON_CERTIFICADO"));
        assert_eq!(puertos(&env), vec![9090, 1100, 1430, 1587]);
        assert_eq!(puerto_api(&env), 9090);
    }

    /// Arranca de verdad el servidor: `AMASON_SERVIDOR_PRUEBA=<ruta de amason> AMASON_CARPETA_PRUEBA=<carpeta
    /// con .env> cargo test --features conectado -- --ignored`.
    #[test]
    #[ignore]
    fn arranca_el_servidor_de_verdad() {
        let binario =
            PathBuf::from(std::env::var("AMASON_SERVIDOR_PRUEBA").expect("ruta del servidor"));
        let carpeta =
            PathBuf::from(std::env::var("AMASON_CARPETA_PRUEBA").expect("carpeta con .env"));
        arrancar_y_esperar_con(&binario, &carpeta).expect("el servidor tiene que responder");
        // Ya en marcha: no lanza otro.
        arrancar_y_esperar_con(&binario, &carpeta).expect("sigue respondiendo");
    }

    #[test]
    fn certificado_por_defecto() {
        let vars = variables_red_local(&HashMap::new());
        assert!(vars.contains(&(
            "AMASON_BUZON_CERTIFICADO".into(),
            "datos/buzon_certificado.pem".into()
        )));
        assert_eq!(puerto_api(&HashMap::new()), 8080);
    }
}
