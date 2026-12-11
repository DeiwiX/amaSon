//! Importes con moneda.
//!
//! Se guardan en céntimos (enteros) para no perder precisión y siempre con su moneda ISO 4217,
//! preparando el soporte de varias monedas (decisiones C-26 y D-04, pendiente de entrar en los
//! requisitos). En el MVP solo se usa EUR.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::errores::{ErrorNucleo, Resultado};

/// Código de moneda ISO 4217 en mayúsculas (`EUR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Moneda([u8; 3]);

impl Moneda {
    pub const EUR: Moneda = Moneda(*b"EUR");

    pub fn nueva(codigo: &str) -> Resultado<Self> {
        match codigo.as_bytes() {
            [a, b, c] if [a, b, c].iter().all(|x| x.is_ascii_uppercase()) => Ok(Self([*a, *b, *c])),
            _ => Err(ErrorNucleo::validacion(
                "moneda",
                format!("«{codigo}» no es un código ISO 4217"),
            )),
        }
    }

    pub fn codigo(&self) -> &str {
        // Siempre son tres letras ASCII mayúsculas, validadas al construir.
        std::str::from_utf8(&self.0).unwrap_or("???")
    }
}

impl TryFrom<String> for Moneda {
    type Error = ErrorNucleo;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::nueva(&s)
    }
}

impl From<Moneda> for String {
    fn from(m: Moneda) -> Self {
        m.codigo().to_string()
    }
}

/// Importe en céntimos con su moneda.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Importe {
    pub centimos: i64,
    pub moneda: Moneda,
}

impl Importe {
    pub fn new(centimos: i64, moneda: Moneda) -> Self {
        Self { centimos, moneda }
    }

    pub fn eur(centimos: i64) -> Self {
        Self::new(centimos, Moneda::EUR)
    }

    /// Suma dos importes de la misma moneda.
    pub fn sumar(self, otro: Importe) -> Resultado<Importe> {
        if self.moneda != otro.moneda {
            return Err(ErrorNucleo::Conflicto(format!(
                "no se pueden sumar {} y {}",
                self.moneda.codigo(),
                otro.moneda.codigo()
            )));
        }
        self.centimos
            .checked_add(otro.centimos)
            .map(|c| Importe::new(c, self.moneda))
            .ok_or_else(|| ErrorNucleo::validacion("importe", "desbordamiento"))
    }

    /// Comprueba que el importe no es negativo (precios, PI-97).
    pub fn no_negativo(self, campo: &str) -> Resultado<Importe> {
        if self.centimos < 0 {
            Err(ErrorNucleo::validacion(campo, "no puede ser negativo"))
        } else {
            Ok(self)
        }
    }
}

impl fmt::Display for Importe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let signo = if self.centimos < 0 { "-" } else { "" };
        let abs = self.centimos.unsigned_abs();
        write!(
            f,
            "{signo}{},{:02} {}",
            abs / 100,
            abs % 100,
            self.moneda.codigo()
        )
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn suma_y_formato() {
        let total = Importe::eur(1050)
            .sumar(Importe::eur(299))
            .expect("misma moneda");
        assert_eq!(total, Importe::eur(1349));
        assert_eq!(total.to_string(), "13,49 EUR");
        assert_eq!(Importe::eur(-5).to_string(), "-0,05 EUR");
    }

    #[test]
    fn monedas() {
        let usd = Moneda::nueva("USD").expect("válida");
        assert!(Importe::eur(1).sumar(Importe::new(1, usd)).is_err());
        assert!(Moneda::nueva("eur").is_err());
        assert!(Moneda::nueva("EURO").is_err());
        assert!(Importe::eur(-1).no_negativo("precio").is_err());
        let json = serde_json::to_string(&Importe::eur(100)).expect("json");
        assert_eq!(json, r#"{"centimos":100,"moneda":"EUR"}"#);
    }
}
