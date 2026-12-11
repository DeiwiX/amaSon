//! Tokens opacos de sesión (ADR-0009).
//!
//! El token es un valor aleatorio de 256 bits que solo conoce el cliente. En la base de datos se
//! guarda su SHA-256 (`ident_sesion.token_hash`): quien lea la tabla no puede suplantar a nadie.
//! Al ser aleatorio y largo no hace falta un hash lento como el de las contraseñas.

use nucleo::{ErrorNucleo, Resultado};
use sha2::{Digest, Sha256};

/// Bytes aleatorios de un token.
const BYTES_TOKEN: usize = 32;

fn a_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut salida, b| {
            let _ = write!(salida, "{b:02x}");
            salida
        })
}

/// Genera un token nuevo (64 caracteres hexadecimales) con el generador del sistema operativo.
pub fn generar() -> Resultado<String> {
    let mut bytes = [0u8; BYTES_TOKEN];
    getrandom::fill(&mut bytes)
        .map_err(|e| ErrorNucleo::Interno(format!("no hay fuente de aleatoriedad: {e}")))?;
    Ok(a_hex(&bytes))
}

/// SHA-256 del token, en hexadecimal (64 caracteres), tal como se guarda en la base de datos.
pub fn hash(token: &str) -> String {
    a_hex(&Sha256::digest(token.as_bytes()))
}

/// Indica si el texto tiene la forma de un token; evita consultar la base de datos con basura.
pub fn tiene_forma_valida(token: &str) -> bool {
    token.len() == BYTES_TOKEN * 2 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tokens_distintos_y_con_forma_valida() {
        let a = generar().expect("token");
        let b = generar().expect("token");
        assert_ne!(a, b);
        assert!(tiene_forma_valida(&a));
        assert!(!tiene_forma_valida("corto"));
        assert!(!tiene_forma_valida(&"z".repeat(64)));
    }

    #[test]
    fn hash_estable_y_distinto_del_token() {
        // Vector de prueba conocido de SHA-256.
        assert_eq!(
            hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let t = generar().expect("token");
        assert_eq!(hash(&t).len(), 64);
        assert_ne!(hash(&t), t);
    }
}
