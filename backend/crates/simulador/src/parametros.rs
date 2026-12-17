//! Parámetros del simulador y del reparto que usa en cada paso (`nucleo_parametro`, ADR-0023).
//! Se leen en una sola consulta por paso; sin un parámetro o mal escrito, el valor por defecto.

use std::collections::HashMap;

use chrono::{DateTime, NaiveTime, Utc};
use nucleo::Resultado;
use reparto::dominio::hora_de_parametro;
use reparto::interfaz::LineaRecta;
use sqlx::MySqlConnection;

/// Claves de los parámetros del simulador (los siembra `reparto`).
pub mod clave {
    pub const ACTIVO: &str = "simulador.activo";
    pub const VELOCIDAD: &str = "simulador.velocidad";
    pub const MINUTOS_PREPARACION: &str = "simulador.minutos_preparacion";
    pub const PROB_AUSENTE: &str = "simulador.prob_ausente";
    pub const DESDE: &str = "simulador.desde";
}

/// Velocidad más alta que se admite (x1000: un día en menos de un minuto y medio).
pub const VELOCIDAD_MAXIMA: u32 = 1000;

/// Valores vigentes.
#[derive(Debug, Clone, PartialEq)]
pub struct Parametros {
    pub activo: bool,
    pub velocidad: f64,
    pub minutos_preparacion: f64,
    pub prob_ausente: f64,
    /// Solo se tocan las órdenes creadas desde este instante (D-08). Sin él, nada.
    pub desde: Option<DateTime<Utc>>,
    pub hora_planificacion: NaiveTime,
    pub hora_salida: NaiveTime,
    pub minutos_servicio: f64,
    pub intervalo_posicion_s: f64,
    pub enrutador: LineaRecta,
}

/// Texto de `simulador.activo` que significa encendido.
pub fn es_si(valor: &str) -> bool {
    matches!(
        valor.trim().to_lowercase().as_str(),
        "si" | "sí" | "true" | "1"
    )
}

/// Instante de `simulador.desde` (RFC 3339), si lo tiene.
pub fn instante(valor: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(valor.trim())
        .ok()
        .map(|d| d.with_timezone(&Utc))
}

impl Parametros {
    /// A partir de las parejas `clave → valor`.
    pub fn desde_mapa(m: &HashMap<String, String>) -> Self {
        let num = |clave: &str, defecto: f64| {
            m.get(clave)
                .and_then(|v| v.trim().replace(',', ".").parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(defecto)
        };
        let hora = |clave: &str, defecto: (u32, u32)| {
            m.get(clave)
                .and_then(|v| hora_de_parametro(v))
                .or_else(|| NaiveTime::from_hms_opt(defecto.0, defecto.1, 0))
                .unwrap_or_default()
        };
        Self {
            activo: m.get(clave::ACTIVO).is_some_and(|v| es_si(v)),
            velocidad: num(clave::VELOCIDAD, 1.0).clamp(1.0, f64::from(VELOCIDAD_MAXIMA)),
            minutos_preparacion: num(clave::MINUTOS_PREPARACION, 120.0).max(0.0),
            prob_ausente: num(clave::PROB_AUSENTE, 0.10).clamp(0.0, 1.0),
            desde: m.get(clave::DESDE).and_then(|v| instante(v)),
            hora_planificacion: hora("reparto.hora_planificacion", (8, 0)),
            hora_salida: hora("reparto.hora_salida", (9, 0)),
            minutos_servicio: num("reparto.minutos_servicio", 3.0).max(0.0),
            intervalo_posicion_s: num("reparto.intervalo_posicion_s", 60.0).max(1.0),
            enrutador: LineaRecta::new(
                num("reparto.factor_rodeo", 1.3),
                num("reparto.velocidad_media_kmh", 25.0),
            ),
        }
    }

    /// Lee los parámetros vigentes.
    pub async fn leer(conexion: &mut MySqlConnection) -> Resultado<Self> {
        let mapa = nucleo::parametros::listar(conexion)
            .await?
            .into_iter()
            .filter(|p| p.clave.starts_with("simulador.") || p.clave.starts_with("reparto."))
            .map(|p| (p.clave, p.valor))
            .collect();
        Ok(Self::desde_mapa(&mapa))
    }

    /// Cada cuántos segundos reales se guarda la posición: `max(5, intervalo ÷ velocidad)` (D-07).
    pub fn segundos_entre_guardados(&self) -> f64 {
        (self.intervalo_posicion_s / self.velocidad).max(5.0)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn valores_por_defecto_y_limites() {
        let p = Parametros::desde_mapa(&HashMap::new());
        assert!(!p.activo);
        assert_eq!(p.velocidad, 1.0);
        assert_eq!(p.minutos_preparacion, 120.0);
        assert_eq!(p.desde, None);
        assert_eq!(
            p.hora_salida,
            NaiveTime::from_hms_opt(9, 0, 0).expect("hora")
        );
        assert_eq!(p.segundos_entre_guardados(), 60.0);

        let m: HashMap<String, String> = [
            ("simulador.activo", "si"),
            ("simulador.velocidad", "5000"),
            ("simulador.prob_ausente", "1,5"),
            ("simulador.desde", "2026-12-17T10:00:00Z"),
            ("reparto.hora_planificacion", "07:30"),
        ]
        .into_iter()
        .map(|(c, v)| (c.to_string(), v.to_string()))
        .collect();
        let p = Parametros::desde_mapa(&m);
        assert!(p.activo);
        assert_eq!(p.velocidad, 1000.0);
        assert_eq!(p.prob_ausente, 1.0);
        assert_eq!(p.desde, instante("2026-12-17T10:00:00Z"));
        assert_eq!(
            p.hora_planificacion,
            NaiveTime::from_hms_opt(7, 30, 0).expect("hora")
        );
        // A x1000 se guarda cada 5 s como mínimo.
        assert_eq!(p.segundos_entre_guardados(), 5.0);
        assert!(!es_si("no"));
        assert!(es_si(" Sí "));
    }
}
