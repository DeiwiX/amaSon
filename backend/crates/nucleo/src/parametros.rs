//! Parámetros configurables sin tocar código (RN-14; tabla `nucleo_parametro`).
//!
//! Cada módulo siembra los suyos en sus migraciones, con la clave prefijada por su código
//! (`reparto.alerta_desvio_km`). Aquí están la lectura, la comprobación del valor contra su tipo
//! y el cambio. Quién puede cambiarlos lo decide el módulo de identidad
//! (`ident.parametros_gestionar`); este módulo solo aplica lo que recibe. No se crean ni se
//! borran parámetros desde la aplicación: eso lo hacen las migraciones.

use chrono::{DateTime, Utc};
use sqlx::MySqlConnection;

use crate::errores::{ErrorNucleo, Resultado};

/// Longitud máxima del valor (columna `valor`).
pub const LONGITUD_MAXIMA: usize = 1000;

/// Tipo del valor. Coincide con el `ENUM` de la columna `tipo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoParametro {
    Entero,
    Decimal,
    Texto,
    Booleano,
    Json,
}

impl TipoParametro {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoParametro::Entero => "entero",
            TipoParametro::Decimal => "decimal",
            TipoParametro::Texto => "texto",
            TipoParametro::Booleano => "booleano",
            TipoParametro::Json => "json",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        Some(match t {
            "entero" => TipoParametro::Entero,
            "decimal" => TipoParametro::Decimal,
            "texto" => TipoParametro::Texto,
            "booleano" => TipoParametro::Booleano,
            "json" => TipoParametro::Json,
            _ => return None,
        })
    }
}

/// Fila de `nucleo_parametro`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Parametro {
    pub clave: String,
    pub valor: String,
    pub tipo: String,
    pub descripcion: Option<String>,
    pub actualizado_en: Option<DateTime<Utc>>,
    pub actualizado_por: Option<u64>,
}

/// Todos los parámetros, ordenados por clave.
pub async fn listar(conexion: &mut MySqlConnection) -> Resultado<Vec<Parametro>> {
    Ok(sqlx::query_as::<_, Parametro>(
        "SELECT clave, valor, tipo, descripcion, actualizado_en, actualizado_por \
             FROM nucleo_parametro ORDER BY clave",
    )
    .fetch_all(conexion)
    .await?)
}

/// Un parámetro por su clave.
pub async fn por_clave(
    conexion: &mut MySqlConnection,
    clave: &str,
) -> Resultado<Option<Parametro>> {
    Ok(sqlx::query_as::<_, Parametro>(
        "SELECT clave, valor, tipo, descripcion, actualizado_en, actualizado_por \
             FROM nucleo_parametro WHERE clave = ?",
    )
    .bind(clave)
    .fetch_optional(conexion)
    .await?)
}

/// Como [`por_clave`], pero bloquea la fila hasta el final de la transacción.
pub async fn por_clave_bloqueando(
    conexion: &mut MySqlConnection,
    clave: &str,
) -> Resultado<Option<Parametro>> {
    Ok(sqlx::query_as::<_, Parametro>(
        "SELECT clave, valor, tipo, descripcion, actualizado_en, actualizado_por \
             FROM nucleo_parametro WHERE clave = ? FOR UPDATE",
    )
    .bind(clave)
    .fetch_optional(conexion)
    .await?)
}

/// Guarda un valor ya comprobado con [`normalizar_valor`].
pub async fn guardar_valor(
    conexion: &mut MySqlConnection,
    clave: &str,
    valor: &str,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE nucleo_parametro SET valor = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE clave = ?",
    )
    .bind(valor)
    .bind(actualizado_por)
    .bind(clave)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Comprueba que el valor casa con el tipo del parámetro y lo devuelve en su forma canónica
/// (sin espacios alrededor; los enteros sin ceros de más; los booleanos como `true` o `false`).
pub fn normalizar_valor(tipo: TipoParametro, valor: &str) -> Resultado<String> {
    let error = |mensaje: &str| ErrorNucleo::validacion("valor", mensaje);
    if valor.chars().count() > LONGITUD_MAXIMA {
        return Err(error("admite hasta 1000 caracteres"));
    }
    let limpio = valor.trim();
    match tipo {
        TipoParametro::Entero => limpio
            .parse::<i64>()
            .map(|n| n.to_string())
            .map_err(|_| error("debe ser un número entero")),
        TipoParametro::Decimal => {
            let sin_signo = limpio.strip_prefix('-').unwrap_or(limpio);
            let (entera, decimales) = sin_signo.split_once('.').unwrap_or((sin_signo, "0"));
            let digitos = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
            if digitos(entera) && digitos(decimales) && sin_signo.len() <= 30 {
                Ok(limpio.to_string())
            } else {
                Err(error(
                    "debe ser un número con punto decimal, por ejemplo 12.5",
                ))
            }
        }
        TipoParametro::Booleano => match limpio {
            "true" | "false" => Ok(limpio.to_string()),
            _ => Err(error("debe ser true o false")),
        },
        TipoParametro::Json => serde_json::from_str::<serde_json::Value>(limpio)
            .map(|_| limpio.to_string())
            .map_err(|_| error("debe ser JSON válido")),
        TipoParametro::Texto => {
            if limpio.is_empty() {
                Err(error("no puede quedar vacío"))
            } else if limpio.chars().any(char::is_control) {
                Err(error("no admite caracteres de control"))
            } else {
                Ok(limpio.to_string())
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_valor_debe_casar_con_el_tipo() {
        use TipoParametro::*;
        assert_eq!(
            normalizar_valor(Entero, " 0365 ").ok().as_deref(),
            Some("365")
        );
        assert_eq!(normalizar_valor(Entero, "-3").ok().as_deref(), Some("-3"));
        assert!(normalizar_valor(Entero, "3.5").is_err());
        assert!(normalizar_valor(Entero, "").is_err());
        assert_eq!(
            normalizar_valor(Decimal, "12.50").ok().as_deref(),
            Some("12.50")
        );
        assert_eq!(normalizar_valor(Decimal, "-7").ok().as_deref(), Some("-7"));
        for malo in ["12,5", "1e3", ".5", "5.", "--1", "NaN", ""] {
            assert!(normalizar_valor(Decimal, malo).is_err(), "{malo}");
        }
        assert_eq!(
            normalizar_valor(Booleano, "true").ok().as_deref(),
            Some("true")
        );
        assert!(normalizar_valor(Booleano, "sí").is_err());
        assert_eq!(
            normalizar_valor(Json, " {\"a\":1} ").ok().as_deref(),
            Some("{\"a\":1}")
        );
        assert!(normalizar_valor(Json, "{a:1}").is_err());
        assert_eq!(
            normalizar_valor(Texto, " EUR ").ok().as_deref(),
            Some("EUR")
        );
        assert!(normalizar_valor(Texto, "   ").is_err());
        assert!(normalizar_valor(Texto, &"x".repeat(1001)).is_err());
    }

    #[test]
    fn los_tipos_coinciden_con_la_columna() {
        for t in ["entero", "decimal", "texto", "booleano", "json"] {
            assert_eq!(
                TipoParametro::desde_texto(t).map(TipoParametro::como_texto),
                Some(t)
            );
        }
        assert!(TipoParametro::desde_texto("fecha").is_none());
    }
}
