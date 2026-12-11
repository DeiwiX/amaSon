//! Versiones semánticas sencillas (MAYOR.MENOR.PARCHE) para módulos y sus dependencias.

use std::fmt;
use std::str::FromStr;

use crate::errores::ErrorNucleo;

/// Versión semántica sin etiquetas de prelanzamiento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub mayor: u32,
    pub menor: u32,
    pub parche: u32,
}

impl Version {
    pub const fn new(mayor: u32, menor: u32, parche: u32) -> Self {
        Self {
            mayor,
            menor,
            parche,
        }
    }

    /// `self` satisface un requisito mínimo `minima` si comparten versión mayor y no es anterior.
    /// Un cambio de versión mayor indica un contrato incompatible.
    pub fn compatible_con(&self, minima: &Version) -> bool {
        self.mayor == minima.mayor && self >= minima
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.mayor, self.menor, self.parche)
    }
}

impl FromStr for Version {
    type Err = ErrorNucleo;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let partes: Vec<&str> = s.trim().split('.').collect();
        let num = |t: &str| {
            t.parse::<u32>().map_err(|_| {
                ErrorNucleo::validacion("version", format!("«{s}» no es MAYOR.MENOR.PARCHE"))
            })
        };
        match partes.as_slice() {
            [a, b, c] => Ok(Self::new(num(a)?, num(b)?, num(c)?)),
            _ => Err(ErrorNucleo::validacion(
                "version",
                format!("«{s}» no es MAYOR.MENOR.PARCHE"),
            )),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn analiza_y_compara() {
        let v: Version = "1.4.2".parse().expect("válida");
        assert_eq!(v, Version::new(1, 4, 2));
        assert!(v.compatible_con(&Version::new(1, 2, 0)));
        assert!(!v.compatible_con(&Version::new(1, 5, 0)));
        assert!(!v.compatible_con(&Version::new(2, 0, 0)));
        assert!(!Version::new(2, 0, 0).compatible_con(&Version::new(1, 0, 0)));
        assert!("1.2".parse::<Version>().is_err());
        assert_eq!(v.to_string(), "1.4.2");
    }
}
