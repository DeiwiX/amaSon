//! Política y cifrado de contraseñas (ADR-0009).
//!
//! Las contraseñas se guardan solo como hash Argon2id en formato PHC, con sal aleatoria. Nunca se
//! escriben en el registro ni en mensajes de error.

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use nucleo::{ErrorNucleo, Resultado};

/// Longitud mínima en caracteres.
pub const LONGITUD_MINIMA: usize = 10;
/// Longitud máxima en caracteres (evita abusos con entradas enormes).
pub const LONGITUD_MAXIMA: usize = 128;

/// Comprueba la política de contraseñas: longitud, sin espacios en los extremos y que no sea el
/// propio correo.
///
/// No se exigen mayúsculas ni símbolos: una contraseña larga es más segura que una corta con
/// reglas de composición. Los espacios en medio sí se admiten (frases de paso); en los extremos se
/// rechazan porque casi siempre se cuelan al copiar y pegar y luego la contraseña no coincide. Al
/// iniciar sesión la contraseña se compara tal cual, sin recortarla (RNF-05).
pub fn validar_politica(clave: &str, correo: &str) -> Resultado<()> {
    let longitud = clave.chars().count();
    if longitud < LONGITUD_MINIMA {
        return Err(ErrorNucleo::validacion(
            "contrasena",
            format!("debe tener al menos {LONGITUD_MINIMA} caracteres"),
        ));
    }
    if longitud > LONGITUD_MAXIMA {
        return Err(ErrorNucleo::validacion(
            "contrasena",
            format!("no puede superar {LONGITUD_MAXIMA} caracteres"),
        ));
    }
    if clave.starts_with(char::is_whitespace) || clave.ends_with(char::is_whitespace) {
        return Err(ErrorNucleo::validacion(
            "contrasena",
            "no puede empezar ni acabar en espacio",
        ));
    }
    let clave_min = clave.to_lowercase();
    let correo_min = correo.trim().to_lowercase();
    let usuario = correo_min.split('@').next().unwrap_or_default();
    if !correo_min.is_empty() && (clave_min == correo_min || clave_min == usuario) {
        return Err(ErrorNucleo::validacion(
            "contrasena",
            "no puede coincidir con el correo",
        ));
    }
    Ok(())
}

/// Genera el hash Argon2id (formato PHC) de una contraseña ya validada.
pub fn generar_hash(clave: &str) -> Resultado<String> {
    Argon2::default()
        .hash_password(clave.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| ErrorNucleo::Interno(format!("no se pudo cifrar la contraseña: {e}")))
}

/// Como [`generar_hash`], pero fuera del hilo de la petición: Argon2id tarda a propósito.
pub async fn generar_hash_aparte(clave: &str) -> Resultado<String> {
    let clave = clave.to_owned();
    tokio::task::spawn_blocking(move || generar_hash(&clave))
        .await
        .map_err(|e| ErrorNucleo::Interno(format!("cifrado de contraseña: {e}")))?
}

/// Comprueba una contraseña contra su hash. Devuelve `false` si no coincide o el hash no es válido.
pub fn verificar(clave: &str, hash: &str) -> bool {
    match PasswordHash::new(hash) {
        Ok(h) => Argon2::default()
            .verify_password(clave.as_bytes(), &h)
            .is_ok(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn politica() {
        assert!(validar_politica("una frase larga", "ana@amason.test").is_ok());
        assert!(validar_politica("corta", "ana@amason.test").is_err());
        assert!(validar_politica(&"x".repeat(129), "ana@amason.test").is_err());
        assert!(validar_politica("Ana.Garcia@amason.test", "ana.garcia@amason.test").is_err());
        assert!(validar_politica("anagarcia2026", "anagarcia2026@amason.test").is_err());
        // Cuenta caracteres, no bytes.
        assert!(validar_politica("ñandúñandú", "ana@amason.test").is_ok());
        // Espacios en los extremos no; en medio, sí.
        assert!(validar_politica(" una frase larga", "ana@amason.test").is_err());
        assert!(validar_politica("una frase larga ", "ana@amason.test").is_err());
        assert!(validar_politica("una frase larga\t", "ana@amason.test").is_err());
        assert!(validar_politica("una frase larga\u{a0}", "ana@amason.test").is_err());
    }

    #[test]
    fn hash_y_verificacion() {
        let h = generar_hash("una frase larga").expect("hash");
        assert!(h.starts_with("$argon2id$"));
        assert!(verificar("una frase larga", &h));
        assert!(!verificar("otra frase larga", &h));
        assert!(!verificar("una frase larga", "no-es-un-hash"));
        // Sal aleatoria: dos hashes de la misma contraseña son distintos.
        assert_ne!(h, generar_hash("una frase larga").expect("hash"));
    }
}
