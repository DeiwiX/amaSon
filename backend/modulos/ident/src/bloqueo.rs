//! Bloqueo temporal de una cuenta tras varios intentos fallidos de inicio de sesión (ADR-0009).
//!
//! Lógica pura: recibe los datos y la hora actual y decide. Los valores por defecto son
//! provisionales y se ajustarán con API y frontend.

use chrono::{DateTime, Duration, Utc};

/// Parámetros del bloqueo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoliticaBloqueo {
    /// Intentos fallidos seguidos que provocan el bloqueo.
    pub max_intentos: u32,
    /// Duración del bloqueo.
    pub minutos_bloqueo: i64,
}

impl Default for PoliticaBloqueo {
    fn default() -> Self {
        Self {
            max_intentos: 5,
            minutos_bloqueo: 15,
        }
    }
}

/// Estado de los intentos de una cuenta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EstadoIntentos {
    pub fallidos_seguidos: u32,
    pub bloqueada_hasta: Option<DateTime<Utc>>,
}

impl PoliticaBloqueo {
    /// Indica si la cuenta está bloqueada en el momento `ahora`.
    pub fn esta_bloqueada(&self, estado: &EstadoIntentos, ahora: DateTime<Utc>) -> bool {
        estado.bloqueada_hasta.is_some_and(|hasta| ahora < hasta)
    }

    /// Nuevo estado tras un intento fallido.
    pub fn tras_fallo(&self, estado: &EstadoIntentos, ahora: DateTime<Utc>) -> EstadoIntentos {
        // Un bloqueo ya vencido reinicia la cuenta de intentos.
        let previos = match estado.bloqueada_hasta {
            Some(hasta) if ahora >= hasta => 0,
            _ => estado.fallidos_seguidos,
        };
        let fallidos = previos.saturating_add(1);
        if fallidos >= self.max_intentos {
            EstadoIntentos {
                fallidos_seguidos: fallidos,
                bloqueada_hasta: Some(ahora + Duration::minutes(self.minutos_bloqueo)),
            }
        } else {
            EstadoIntentos {
                fallidos_seguidos: fallidos,
                bloqueada_hasta: None,
            }
        }
    }

    /// Nuevo estado tras un inicio de sesión correcto.
    pub fn tras_exito(&self) -> EstadoIntentos {
        EstadoIntentos::default()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn bloquea_al_quinto_fallo_y_caduca() {
        let p = PoliticaBloqueo::default();
        let t0 = Utc::now();
        let mut e = EstadoIntentos::default();
        for _ in 0..4 {
            e = p.tras_fallo(&e, t0);
            assert!(!p.esta_bloqueada(&e, t0));
        }
        e = p.tras_fallo(&e, t0);
        assert!(p.esta_bloqueada(&e, t0));
        assert!(p.esta_bloqueada(&e, t0 + Duration::minutes(14)));
        assert!(!p.esta_bloqueada(&e, t0 + Duration::minutes(15)));

        // Tras vencer el bloqueo, la cuenta de intentos empieza de nuevo.
        let despues = p.tras_fallo(&e, t0 + Duration::minutes(16));
        assert_eq!(despues.fallidos_seguidos, 1);
        assert!(despues.bloqueada_hasta.is_none());
        assert_eq!(p.tras_exito(), EstadoIntentos::default());
    }
}
