//! Permisos con nombre que declara cada módulo (RF-14, RF-16, RN-17).
//!
//! Un permiso se escribe `modulo.accion`, donde la acción suele ser `dato_accion` (por ejemplo
//! `pedidos.pedidos_ver`; ADR-0011). La asignación a roles y departamentos se guarda en BD y la
//! gestiona el módulo `ident`; la matriz inicial es provisional hasta cerrar PI-67.

use crate::errores::{ErrorNucleo, Resultado};

/// Permiso declarado por un módulo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permiso {
    /// Código `modulo.accion`, en minúsculas ASCII y guiones bajos.
    pub codigo: &'static str,
    /// Descripción para el panel de administración.
    pub descripcion: &'static str,
}

impl Permiso {
    pub const fn new(codigo: &'static str, descripcion: &'static str) -> Self {
        Self {
            codigo,
            descripcion,
        }
    }

    /// Comprueba que el código tiene la forma `modulo.accion` y pertenece al módulo indicado.
    pub fn validar(&self, modulo: &str) -> Resultado<()> {
        let valido = |t: &str| {
            !t.is_empty()
                && t.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        match self.codigo.split_once('.') {
            Some((m, accion)) if m == modulo && valido(accion) && !accion.contains('.') => Ok(()),
            _ => Err(ErrorNucleo::validacion(
                "permiso",
                format!("«{}» debe tener la forma {modulo}.accion", self.codigo),
            )),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn formato_de_permisos() {
        assert!(Permiso::new("correo.enviar", "").validar("correo").is_ok());
        assert!(
            Permiso::new("correo.leer_departamento", "")
                .validar("correo")
                .is_ok()
        );
        assert!(Permiso::new("pedidos.ver", "").validar("correo").is_err());
        assert!(Permiso::new("correo", "").validar("correo").is_err());
        assert!(Permiso::new("correo.Enviar", "").validar("correo").is_err());
        assert!(Permiso::new("correo.a.b", "").validar("correo").is_err());
    }
}
