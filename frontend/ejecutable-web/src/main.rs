//! Demostración web de amaSón: sirve el frontend compilado con `demo-local` y abre el navegador.
//! Con la característica `conectado` sirve, en cambio, el compilado con `conectado`, que habla con
//! el servidor real (ADR-0014); el servidor le permite el CORS del 4300 al 4320.
//!
//! Solo escucha en 127.0.0.1, así que no es accesible desde otros equipos de la red.

use std::io::Write;
use std::process::Command;

use include_dir::{Dir, include_dir};
use tiny_http::{Header, Method, Request, Response, Server};

#[cfg(not(feature = "conectado"))]
static WEB: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../dist/demo-local/browser");
#[cfg(feature = "conectado")]
static WEB: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/../dist/conectado/browser");

#[cfg(not(feature = "conectado"))]
const TITULO: &str = "amaSón - demostración web (datos ficticios)";
#[cfg(feature = "conectado")]
const TITULO: &str = "amaSón - web conectada al servidor real";

/// Puertos que se prueban en orden, por si alguno está ocupado.
const PUERTOS: std::ops::RangeInclusive<u16> = 4300..=4320;

fn main() {
    let Some((servidor, puerto)) = PUERTOS
        .into_iter()
        .find_map(|p| Server::http(("127.0.0.1", p)).ok().map(|s| (s, p)))
    else {
        eprintln!("No hay ningún puerto libre entre 4300 y 4320. Pulsa Intro para salir.");
        let _ = std::io::stdin().read_line(&mut String::new());
        std::process::exit(1);
    };

    let url = format!("http://127.0.0.1:{puerto}/");
    println!("{TITULO}\n");
    println!("Abierta en {url}");
    println!("Cierra esta ventana para terminar.");
    let _ = std::io::stdout().flush();

    if !std::env::args().any(|a| a == "--sin-navegador") {
        abrir_navegador(&url);
    }
    for peticion in servidor.incoming_requests() {
        atender(peticion);
    }
}

fn atender(peticion: Request) {
    if !matches!(peticion.method(), Method::Get | Method::Head) {
        let _ = peticion.respond(Response::empty(405));
        return;
    }
    let ruta = peticion.url().split(['?', '#']).next().unwrap_or("/");
    let (ruta, contenido) = match buscar(ruta) {
        Some(encontrado) => encontrado,
        None => {
            let _ = peticion.respond(Response::empty(404));
            return;
        }
    };
    let tipo = Header::from_bytes("Content-Type", tipo_mime(ruta)).expect("cabecera válida");
    let _ = peticion.respond(Response::from_data(contenido).with_header(tipo));
}

/// Fichero pedido o, si es una ruta de Angular (sin extensión), `index.html`.
fn buscar(ruta: &str) -> Option<(&str, &'static [u8])> {
    let ruta = ruta.trim_start_matches('/');
    if let Some(f) = WEB.get_file(ruta) {
        return Some((ruta, f.contents()));
    }
    let ultimo = ruta.rsplit('/').next().unwrap_or("");
    if ultimo.contains('.') {
        return None;
    }
    WEB.get_file("index.html")
        .map(|f| ("index.html", f.contents()))
}

fn tipo_mime(ruta: &str) -> &'static str {
    match ruta.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("json") => "application/json",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("webp") => "image/webp",
        Some("png") => "image/png",
        Some("svg") => "image/svg+xml",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn abrir_navegador(url: &str) {
    let resultado = if cfg!(windows) {
        Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(url).spawn()
    } else {
        Command::new("xdg-open").arg(url).spawn()
    };
    if resultado.is_err() {
        println!("Abre esa dirección en tu navegador.");
    }
}

#[cfg(test)]
mod pruebas {
    use super::buscar;

    #[test]
    fn las_rutas_de_angular_devuelven_el_indice() {
        for ruta in ["/", "/login", "/seguimiento/PED-2038"] {
            assert_eq!(buscar(ruta).map(|(r, _)| r), Some("index.html"), "{ruta}");
        }
    }

    #[test]
    fn un_fichero_inexistente_no_devuelve_el_indice() {
        assert!(buscar("/no-existe.js").is_none());
        assert!(buscar("/../Cargo.toml").is_none());
    }
}
