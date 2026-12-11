//! Tareas de desarrollo del backend.
//!
//! Uso (desde `backend/`):
//!
//! ```text
//! cargo xtask nuevo-modulo <codigo> "<Nombre visible>" [prefijo_tablas]
//! ```
//!
//! Crea `modulos/<codigo>` con la estructura común de todos los módulos y lo registra en el
//! workspace y en el servidor. No lo activa: eso se hace con `AMASON_MODULOS`.

mod plantilla;

use std::path::PathBuf;
use std::process::ExitCode;

fn raiz_backend() -> PathBuf {
    // `xtask/` cuelga directamente de `backend/`.
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

const AYUDA: &str = "\
Tareas de desarrollo del backend de amaSón

  cargo xtask nuevo-modulo <codigo> \"<Nombre visible>\" [prefijo_tablas]

    <codigo>          minúsculas ASCII, dígitos y guion bajo; empieza por letra (p. ej. correo)
    <Nombre visible>  nombre para el panel de administración (p. ej. \"Correo interno\")
    [prefijo_tablas]  prefijo de sus tablas, sin guion bajo final (por defecto, el código)
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["nuevo-modulo", codigo, nombre] => ejecutar(codigo, nombre, codigo),
        ["nuevo-modulo", codigo, nombre, prefijo] => ejecutar(codigo, nombre, prefijo),
        _ => {
            eprint!("{AYUDA}");
            ExitCode::FAILURE
        }
    }
}

fn ejecutar(codigo: &str, nombre: &str, prefijo: &str) -> ExitCode {
    match plantilla::nuevo_modulo(&raiz_backend(), codigo, nombre, prefijo) {
        Ok(creados) => {
            // Deja el código generado con el formato del proyecto. Si falla, no es grave:
            // `cargo fmt --all` lo arregla después.
            let _ = std::process::Command::new(env!("CARGO"))
                .args(["fmt", "-p", codigo, "-p", "servidor"])
                .current_dir(raiz_backend())
                .status();
            println!("Módulo «{codigo}» creado:");
            for f in creados {
                println!("  {f}");
            }
            println!(
                "\nSiguientes pasos:\n\
                 1. Define sus permisos y dependencias en modulos/{codigo}/src/lib.rs.\n\
                 2. Añade sus migraciones en modulos/{codigo}/migraciones/ (tablas {prefijo}_*).\n\
                 3. Monta sus rutas en crates/api/src/rutas.rs solo si el módulo está activo.\n\
                 4. Actívalo con AMASON_MODULOS={codigo} y ejecuta cargo test --workspace."
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}
