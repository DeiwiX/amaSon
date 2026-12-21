//! Plantilla de un módulo nuevo y su registro en el workspace y en el servidor.

use std::fs;
use std::path::Path;

/// Marca que deben conservar `Cargo.toml`, `crates/servidor/Cargo.toml` y
/// `crates/servidor/src/main.rs` para que el generador sepa dónde insertar.
const MARCA: &str = "xtask:modulos";

fn identificador_valido(t: &str) -> bool {
    t.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && t.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !t.ends_with('_')
}

/// `puntos_recogida` → `PuntosRecogida`.
fn a_camel(codigo: &str) -> String {
    codigo
        .split('_')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next()
                .map(|x| x.to_ascii_uppercase().to_string() + c.as_str())
                .unwrap_or_default()
        })
        .collect()
}

fn rellenar(plantilla: &str, codigo: &str, nombre: &str, prefijo: &str) -> String {
    plantilla
        .replace("{{codigo}}", codigo)
        .replace("{{Tipo}}", &a_camel(codigo))
        .replace("{{nombre}}", nombre)
        .replace("{{prefijo}}", prefijo)
}

/// Inserta `linea` justo antes de la línea que contiene la marca, con su misma sangría.
fn insertar_antes_de_marca(ruta: &Path, linea: &str) -> Result<(), String> {
    let texto = fs::read_to_string(ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
    let mut salida = String::with_capacity(texto.len() + linea.len() + 8);
    let mut hecho = false;
    for l in texto.lines() {
        if !hecho && l.contains(MARCA) {
            let sangria: String = l.chars().take_while(|c| c.is_whitespace()).collect();
            salida.push_str(&sangria);
            salida.push_str(linea);
            salida.push('\n');
            hecho = true;
        }
        salida.push_str(l);
        salida.push('\n');
    }
    if !hecho {
        return Err(format!("{}: falta la marca «{MARCA}»", ruta.display()));
    }
    fs::write(ruta, salida).map_err(|e| format!("{}: {e}", ruta.display()))
}

/// Crea el esqueleto del módulo y lo registra. Devuelve las rutas creadas o modificadas.
pub fn nuevo_modulo(
    raiz: &Path,
    codigo: &str,
    nombre: &str,
    prefijo: &str,
) -> Result<Vec<String>, String> {
    if !identificador_valido(codigo) {
        return Err(format!(
            "código no válido «{codigo}»: usa minúsculas ASCII, dígitos y guion bajo, empezando por letra"
        ));
    }
    if !identificador_valido(prefijo) {
        return Err(format!("prefijo de tablas no válido «{prefijo}»"));
    }
    if ["nucleo", "api", "servidor", "xtask"].contains(&codigo) {
        return Err(format!("«{codigo}» es un nombre reservado del núcleo"));
    }
    let nombre = nombre.trim();
    if nombre.is_empty() || nombre.contains('"') || nombre.contains('\\') || nombre.contains('\n') {
        return Err("el nombre visible no puede estar vacío ni llevar comillas o barras".into());
    }

    let dir = raiz.join("modulos").join(codigo);
    if dir.exists() {
        return Err(format!("ya existe modulos/{codigo}"));
    }
    let manifiesto = raiz.join("Cargo.toml");
    let cargo_servidor = raiz.join("crates/servidor/Cargo.toml");
    let main_servidor = raiz.join("crates/servidor/src/main.rs");
    for f in [&manifiesto, &cargo_servidor, &main_servidor] {
        let t = fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        if !t.contains(MARCA) {
            return Err(format!("{}: falta la marca «{MARCA}»", f.display()));
        }
        // El código no puede coincidir con una dependencia ya declarada (sqlx, tokio…).
        let ya_declarado = t.lines().any(|l| {
            l.trim_start()
                .strip_prefix(codigo)
                .is_some_and(|resto| resto.starts_with([' ', '=', '.']))
        });
        if f != &main_servidor && ya_declarado {
            return Err(format!(
                "«{codigo}» ya es una dependencia en {}: elige otro código",
                f.display()
            ));
        }
    }

    let ficheros = [
        ("Cargo.toml", CARGO),
        ("build.rs", BUILD),
        ("src/lib.rs", LIB),
        ("src/dominio.rs", DOMINIO),
        ("src/servicio.rs", SERVICIO),
        ("src/repositorio.rs", REPOSITORIO),
        ("migraciones/LEEME.md", LEEME_MIGRACIONES),
    ];
    let mut creados = Vec::new();
    for (rel, plantilla) in ficheros {
        let destino = dir.join(rel);
        if let Some(padre) = destino.parent() {
            fs::create_dir_all(padre).map_err(|e| format!("{}: {e}", padre.display()))?;
        }
        fs::write(&destino, rellenar(plantilla, codigo, nombre, prefijo))
            .map_err(|e| format!("{}: {e}", destino.display()))?;
        creados.push(format!("modulos/{codigo}/{rel}"));
    }

    insertar_antes_de_marca(
        &manifiesto,
        &format!("{codigo} = {{ path = \"modulos/{codigo}\" }}"),
    )?;
    insertar_antes_de_marca(&cargo_servidor, &format!("{codigo}.workspace = true"))?;
    insertar_antes_de_marca(
        &main_servidor,
        &format!("registro.registrar({codigo}::Modulo{})?;", a_camel(codigo)),
    )?;
    creados.extend([
        "Cargo.toml (dependencia del workspace)".to_string(),
        "crates/servidor/Cargo.toml (dependencia)".to_string(),
        "crates/servidor/src/main.rs (registro)".to_string(),
    ]);
    Ok(creados)
}

const CARGO: &str = r#"[package]
name = "{{codigo}}"
description = "Módulo {{nombre}} del ERP amaSón."
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
publish.workspace = true

[dependencies]
nucleo.workspace = true
sqlx.workspace = true

[lints]
workspace = true
"#;

const BUILD: &str = r#"//! Vuelve a compilar el crate cuando cambia una migración: `sqlx::migrate!` las mete en el
//! binario al compilar y, sin esto, una compilación incremental no ve los ficheros nuevos.

fn main() {
    println!("cargo:rerun-if-changed=migraciones");
}
"#;

const LIB: &str = r#"//! Módulo «{{nombre}}».
//!
//! TODO: describe aquí qué hace el módulo y cita los requisitos que cubre (RF, RNF, RN, PI).
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`]: casos de uso; comprueban permisos, abren la transacción y llaman al repositorio.
//! - [`repositorio`]: consultas SQL sobre las tablas `{{prefijo}}_*`, siempre con parámetros.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod dominio;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos y de sus rutas.
pub const CODIGO: &str = "{{codigo}}";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `{{codigo}}.dato_accion` (ADR-0011).
pub mod permiso {
    pub const VER: &str = "{{codigo}}.ver";
}

/// Módulo «{{nombre}}».
pub struct Modulo{{Tipo}};

impl Modulo for Modulo{{Tipo}} {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "{{nombre}}",
            version: Version::new(0, 1, 0),
            // Módulos de los que depende, con su versión mínima:
            // Dependencia { modulo: "ident", version_minima: Version::new(0, 1, 0) }
            dependencias: vec![],
            permisos: vec![Permiso::new(permiso::VER, "Consultar {{nombre}}")],
        }
    }

    fn migraciones(&self) -> Option<&'static Migrator> {
        Some(&MIGRACIONES)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use nucleo::registro::RegistroModulos;

    #[test]
    fn el_modulo_se_registra_y_activa() {
        let mut registro = RegistroModulos::new();
        registro.registrar(Modulo{{Tipo}}).expect("código válido");
        // Si el módulo declara dependencias, regístralas y actívalas también en esta prueba.
        let activos = registro
            .resolver(&[CODIGO.to_string()])
            .expect("permisos bien formados");
        assert_eq!(activos.len(), 1);
    }
}
"#;

const DOMINIO: &str = r#"//! Dominio de «{{nombre}}»: tipos y reglas de negocio puras.
//!
//! Aquí no hay base de datos ni HTTP, para que las reglas se prueben con pruebas unitarias
//! rápidas. Los errores se devuelven como `nucleo::ErrorNucleo` y los importes como
//! `nucleo::importe::Importe`.
"#;

const SERVICIO: &str = r#"//! Casos de uso de «{{nombre}}».
//!
//! Cada función pública es un caso de uso: comprueba el permiso (denegado por defecto), valida
//! con las reglas de `dominio`, abre una transacción, llama al repositorio y publica los eventos
//! en `nucleo::eventos::BusEventos`. Todo cambio debe quedar auditado (RF-106).
"#;

const REPOSITORIO: &str = r#"//! Acceso a datos de «{{nombre}}».
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `{{prefijo}}_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública.
"#;

const LEEME_MIGRACIONES: &str = r#"# Migraciones de «{{nombre}}»

Un fichero por cambio de esquema, con el nombre `AAAAMMDDHHMMSS_{{prefijo}}_descripcion.sql`
(por ejemplo `20270115093000_{{prefijo}}_tablas_iniciales.sql`). El prefijo de fecha y hora evita
choques con las migraciones de otros módulos.

- Tablas con prefijo `{{prefijo}}_`, InnoDB, `utf8mb4` / `utf8mb4_unicode_ci`, fechas en UTC.
- Importes en céntimos (`BIGINT`) junto a su moneda (`CHAR(3)`), ADR-0007.
- Claves foráneas a otros módulos solo hacia su clave primaria y solo si este módulo depende de
  ellos; entre módulos, `ON DELETE RESTRICT`.
- Una migración ya fusionada en `main` no se modifica: se añade otra.
- Nunca se borran datos al desactivar el módulo (RNF-08).
"#;

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::PathBuf;

    fn raiz_temporal(nombre: &str) -> PathBuf {
        let raiz = std::env::temp_dir().join(format!("xtask-{nombre}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        fs::create_dir_all(raiz.join("crates/servidor/src")).expect("directorios");
        fs::write(
            raiz.join("Cargo.toml"),
            "[workspace.dependencies]\n# xtask:modulos\n",
        )
        .expect("Cargo.toml");
        fs::write(
            raiz.join("crates/servidor/Cargo.toml"),
            "[dependencies]\n# xtask:modulos\n",
        )
        .expect("Cargo.toml del servidor");
        fs::write(
            raiz.join("crates/servidor/src/main.rs"),
            "fn registrar() {\n    // xtask:modulos\n}\n",
        )
        .expect("main.rs");
        raiz
    }

    #[test]
    fn genera_y_registra_un_modulo() {
        let raiz = raiz_temporal("genera");
        let creados =
            nuevo_modulo(&raiz, "puntos_recogida", "Puntos de recogida", "puntos").expect("genera");
        assert_eq!(creados.len(), 10);

        let lib = fs::read_to_string(raiz.join("modulos/puntos_recogida/src/lib.rs")).expect("lib");
        assert!(lib.contains("pub struct ModuloPuntosRecogida;"));
        assert!(lib.contains("\"puntos_recogida.ver\""));
        assert!(!lib.contains("{{"));
        let leeme = fs::read_to_string(raiz.join("modulos/puntos_recogida/migraciones/LEEME.md"))
            .expect("leeme");
        assert!(leeme.contains("`puntos_`"));

        let cargo = fs::read_to_string(raiz.join("Cargo.toml")).expect("cargo");
        assert!(
            cargo.contains(
                "puntos_recogida = { path = \"modulos/puntos_recogida\" }\n# xtask:modulos"
            )
        );
        let main = fs::read_to_string(raiz.join("crates/servidor/src/main.rs")).expect("main");
        assert!(main.contains(
            "    registro.registrar(puntos_recogida::ModuloPuntosRecogida)?;\n    // xtask:modulos"
        ));

        // No se puede generar dos veces el mismo módulo.
        assert!(nuevo_modulo(&raiz, "puntos_recogida", "Otro", "puntos").is_err());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn rechaza_entradas_no_validas() {
        let raiz = raiz_temporal("rechaza");
        for codigo in [
            "Correo", "1correo", "correo-e", "correo_", "", "nucleo", "año",
        ] {
            assert!(
                nuevo_modulo(&raiz, codigo, "Nombre", "pre").is_err(),
                "{codigo}"
            );
        }
        // Coincide con una dependencia que ya existe en el workspace.
        fs::write(
            raiz.join("Cargo.toml"),
            "[workspace.dependencies]\nsqlx = { version = \"0.9\" }\n# xtask:modulos\n",
        )
        .expect("Cargo.toml");
        assert!(nuevo_modulo(&raiz, "sqlx", "Nombre", "pre").is_err());
        assert!(nuevo_modulo(&raiz, "correo", "", "correo").is_err());
        assert!(nuevo_modulo(&raiz, "correo", "Con \"comillas\"", "correo").is_err());
        assert!(nuevo_modulo(&raiz, "correo", "Correo", "Correo").is_err());
        assert!(!raiz.join("modulos").exists());
        let _ = fs::remove_dir_all(&raiz);
    }

    #[test]
    fn falla_sin_marca_y_no_deja_restos() {
        let raiz = raiz_temporal("sinmarca");
        fs::write(raiz.join("crates/servidor/src/main.rs"), "fn main() {}\n").expect("main");
        assert!(nuevo_modulo(&raiz, "correo", "Correo", "correo").is_err());
        assert!(!raiz.join("modulos/correo").exists());
        let _ = fs::remove_dir_all(&raiz);
    }
}
