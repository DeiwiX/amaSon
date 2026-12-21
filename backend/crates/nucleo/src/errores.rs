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
            sqlx::Error::Database(bd) => {
                de_restriccion(bd.as_ref()).unwrap_or_else(|| Self::Interno(bd.to_string()))
            }
            otro => Self::Interno(otro.to_string()),
        }
    }
}

/// Traduce las restricciones de integridad de la base de datos (claves únicas, claves ajenas,
/// `CHECK` y valores fuera de un `ENUM`) a errores que el usuario entiende, en vez de un error
/// interno (500). Es la última red: cada módulo valida antes con mensajes propios, y esto cubre
/// lo que se le escape (hoja del cliente, bloque 2; RNF-08: nada queda huérfano porque la base
/// de datos rechaza la operación entera).
fn de_restriccion(bd: &dyn sqlx::error::DatabaseError) -> Option<ErrorNucleo> {
    let numero = bd
        .try_downcast_ref::<sqlx::mysql::MySqlDatabaseError>()
        .map(|e| e.number());
    let mensaje = bd.message();
    match numero {
        // ER_DUP_ENTRY: «Duplicate entry 'X' for key '...'».
        Some(1062) | Some(1586) => {
            let valor = entre_comillas(mensaje)
                .map(|v| format!("ya existe un registro con «{v}»"))
                .unwrap_or_else(|| "ya existe un registro con esos datos".into());
            Some(ErrorNucleo::Conflicto(valor))
        }
        // ER_ROW_IS_REFERENCED(_2): se intenta borrar (o cambiar la clave de) algo que otros
        // registros citan.
        Some(1451) | Some(1217) => Some(ErrorNucleo::Conflicto(
            "no se puede borrar ni cambiar: hay otros registros que dependen de él. Quita antes \
             esas relaciones o dalo de baja"
                .into(),
        )),
        // ER_NO_REFERENCED_ROW(_2): se apunta a algo que no existe.
        Some(1452) | Some(1216) => Some(ErrorNucleo::validacion(
            "referencia",
            "apunta a un registro que no existe",
        )),
        // ER_CONSTRAINT_FAILED (MariaDB) y ER_CHECK_CONSTRAINT_VIOLATED (MySQL).
        Some(4025) | Some(3819) => Some(ErrorNucleo::validacion(
            "datos",
            "algún dato no cumple las reglas (formato, valores permitidos o combinación)",
        )),
        // WARN_DATA_TRUNCATED, ER_TRUNCATED_WRONG_VALUE_FOR_FIELD, ER_DATA_TOO_LONG: en modo
        // estricto, un valor que no cabe o que no está en la lista de un ENUM.
        Some(1265) | Some(1366) | Some(1406) => {
            let campo = columna_del_mensaje(mensaje).unwrap_or_else(|| "datos".into());
            Some(ErrorNucleo::validacion(
                campo,
                "el valor no es uno de los permitidos o es demasiado largo",
            ))
        }
        // ER_CHECKREAD y ER_LOCK_DEADLOCK: otra operación cambió los mismos datos a la vez (desde
        // MariaDB 11.6, `innodb_snapshot_isolation` da 1020 donde antes se esperaba el bloqueo).
        // Es el mismo caso que un conflicto de versión: se vuelve a intentar.
        Some(1020) | Some(1213) => Some(ErrorNucleo::Conflicto(
            "otra operación ha cambiado estos datos a la vez; vuelve a intentarlo".into(),
        )),
        // ER_BAD_NULL_ERROR: falta un dato obligatorio.
        Some(1048) => {
            let campo = columna_del_mensaje(mensaje).unwrap_or_else(|| "datos".into());
            Some(ErrorNucleo::validacion(campo, "es obligatorio"))
        }
        _ => None,
    }
}

/// Primer texto entre comillas simples del mensaje de MariaDB, si es corto (es el valor que ha
/// escrito el usuario; no deja ver nombres de tablas ni de índices).
fn entre_comillas(mensaje: &str) -> Option<&str> {
    let inicio = mensaje.find('\'')? + 1;
    let fin = inicio + mensaje[inicio..].find('\'')?;
    let valor = &mensaje[inicio..fin];
    (!valor.is_empty() && valor.chars().count() <= 80).then_some(valor)
}

/// Nombre de columna del mensaje («... for column `tipo` at row 1» o «Column 'tipo' cannot be
/// null»), si parece un nombre de columna.
fn columna_del_mensaje(mensaje: &str) -> Option<String> {
    let tras = mensaje
        .split_once("column ")
        .or_else(|| mensaje.split_once("Column "))?
        .1;
    let nombre: String = tras
        .trim_start_matches(['`', '\''])
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    (!nombre.is_empty()).then_some(nombre)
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
    fn lee_valor_y_columna_de_los_mensajes() {
        assert_eq!(
            entre_comillas("Duplicate entry 'MLG' for key 'uk_flota_base_codigo'"),
            Some("MLG")
        );
        assert_eq!(entre_comillas("sin comillas"), None);
        assert_eq!(
            columna_del_mensaje("Data truncated for column 'tipo' at row 1").as_deref(),
            Some("tipo")
        );
        assert_eq!(
            columna_del_mensaje("Column 'nombre' cannot be null").as_deref(),
            Some("nombre")
        );
    }

    #[test]
    fn interno_no_filtra_detalle() {
        let e = ErrorNucleo::Interno("detalle secreto".into());
        assert_eq!(e.to_string(), "error interno");
    }
}
