//! Error común de dominio. La capa `api` lo traduce a respuestas RFC 9457.

use thiserror::Error;

/// Resultado con el error común del núcleo.
pub type Resultado<T> = Result<T, ErrorNucleo>;

/// Errores que cualquier servicio de dominio puede devolver.
///
/// Los mensajes se escriben para el usuario final; el detalle técnico va al registro.
#[derive(Debug, Error)]
pub enum ErrorNucleo {
    /// Un dato de entrada no cumple una regla (PI-97).
    #[error("dato no válido en «{campo}»: {mensaje}")]
    Validacion { campo: String, mensaje: String },
    /// El recurso pedido no existe o no es visible para el usuario.
    #[error("no encontrado: {0}")]
    NoEncontrado(String),
    /// Falta iniciar sesión.
    #[error("es necesario iniciar sesión")]
    NoAutenticado,
    /// El usuario no tiene el permiso necesario (RF-14, RF-16).
    #[error("no tienes permiso para esta operación ({permiso})")]
    Prohibido { permiso: String },
    /// La operación choca con el estado actual (duplicado, estado no válido...).
    #[error("conflicto: {0}")]
    Conflicto(String),
    /// Un servicio necesario (BD, correo...) no está disponible.
    #[error("servicio no disponible: {0}")]
    NoDisponible(String),
    /// Error inesperado. El mensaje no se muestra al usuario.
    #[error("error interno")]
    Interno(String),
}

impl ErrorNucleo {
    /// Atajo para errores de validación.
    pub fn validacion(campo: impl Into<String>, mensaje: impl Into<String>) -> Self {
        Self::Validacion {
            campo: campo.into(),
            mensaje: mensaje.into(),
        }
    }

    /// Código estable del tipo de error, útil para el frontend y las pruebas.
    pub fn codigo(&self) -> &'static str {
        match self {
            Self::Validacion { .. } => "validacion",
            Self::NoEncontrado(_) => "no_encontrado",
            Self::NoAutenticado => "no_autenticado",
            Self::Prohibido { .. } => "prohibido",
            Self::Conflicto(_) => "conflicto",
            Self::NoDisponible(_) => "no_disponible",
            Self::Interno(_) => "interno",
        }
    }
}

impl From<sqlx::Error> for ErrorNucleo {
    fn from(e: sqlx::Error) -> Self {
        match e {
            sqlx::Error::RowNotFound => Self::NoEncontrado("registro".into()),
            sqlx::Error::PoolTimedOut | sqlx::Error::PoolClosed | sqlx::Error::Io(_) => {
                Self::NoDisponible("base de datos".into())
            }
            otro => Self::Interno(otro.to_string()),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn codigos_estables() {
        assert_eq!(
            ErrorNucleo::validacion("dni", "letra").codigo(),
            "validacion"
        );
        assert_eq!(ErrorNucleo::NoAutenticado.codigo(), "no_autenticado");
        assert_eq!(
            ErrorNucleo::from(sqlx::Error::RowNotFound).codigo(),
            "no_encontrado"
        );
        assert_eq!(
            ErrorNucleo::from(sqlx::Error::PoolTimedOut).codigo(),
            "no_disponible"
        );
    }

    #[test]
    fn interno_no_filtra_detalle() {
        let e = ErrorNucleo::Interno("detalle secreto".into());
        assert_eq!(e.to_string(), "error interno");
    }
}
