//! Horas del simulador con un solo reloj (la hora real) y un multiplicador (D-10, ADR-0023).
//!
//! Las horas de los parámetros (`reparto.hora_planificacion`, `reparto.hora_salida`) son de la
//! España peninsular. A x1 se respetan; a x>1 la espera hasta la siguiente se divide por la
//! velocidad, así que las horas guardadas no coinciden con las de los parámetros: es lo esperado.
//! Nunca se guardan fechas futuras.

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use reparto::dominio::hora_peninsular_a_utc;

/// Hora peninsular de un instante UTC (UTC+1 en invierno y UTC+2 en verano, como
/// `hora_peninsular_a_utc`).
pub fn a_peninsular(instante: DateTime<Utc>) -> NaiveDateTime {
    for horas in [2, 1] {
        let local = instante.naive_utc() + Duration::hours(horas);
        if hora_peninsular_a_utc(local.date(), local.time()) == instante {
            return local;
        }
    }
    instante.naive_utc() + Duration::hours(1)
}

/// Día peninsular de un instante: el de la planificación y las rutas.
pub fn dia(instante: DateTime<Utc>) -> NaiveDate {
    a_peninsular(instante).date()
}

/// El día de hoy en hora peninsular (el de [`dia`] para ahora mismo).
pub fn hoy() -> NaiveDate {
    dia(Utc::now())
}

/// Divide una espera por la velocidad (x1 la deja igual). Una velocidad menor que 1 cuenta como 1.
pub fn dividir(espera: Duration, velocidad: f64) -> Duration {
    let v = if velocidad.is_finite() && velocidad > 1.0 {
        velocidad
    } else {
        1.0
    };
    Duration::milliseconds((espera.num_milliseconds().max(0) as f64 / v).round() as i64)
}

/// Siguiente vez que el reloj peninsular marca `hora` a partir de `desde` (incluido).
pub fn siguiente(desde: DateTime<Utc>, hora: NaiveTime) -> DateTime<Utc> {
    let hoy = dia(desde);
    let candidata = hora_peninsular_a_utc(hoy, hora);
    if candidata >= desde {
        candidata
    } else {
        hoy.succ_opt()
            .map(|manana| hora_peninsular_a_utc(manana, hora))
            .unwrap_or(candidata)
    }
}

/// Cuándo se planifica lo que está listo desde `listo_desde`: a la siguiente hora de
/// planificación, con la espera dividida por la velocidad.
pub fn momento_de_planificar(
    listo_desde: DateTime<Utc>,
    hora_planificacion: NaiveTime,
    velocidad: f64,
) -> DateTime<Utc> {
    let espera = siguiente(listo_desde, hora_planificacion) - listo_desde;
    listo_desde + dividir(espera, velocidad)
}

/// Cuándo sale una ruta planificada en `planificada_en`: lo que va de la hora de planificación a
/// la de salida (nada si la salida es antes), dividido por la velocidad.
pub fn momento_de_salida(
    planificada_en: DateTime<Utc>,
    hora_planificacion: NaiveTime,
    hora_salida: NaiveTime,
    velocidad: f64,
) -> DateTime<Utc> {
    let espera = (hora_salida - hora_planificacion).max(Duration::zero());
    planificada_en + dividir(espera, velocidad)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn utc(texto: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(texto)
            .expect("fecha")
            .with_timezone(&Utc)
    }

    fn hora(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).expect("hora")
    }

    #[test]
    fn hora_peninsular_en_invierno_y_en_verano() {
        // 17 dic: UTC+1.
        assert_eq!(a_peninsular(utc("2026-12-17T07:00:00Z")).time(), hora(8, 0));
        // 17 jun: UTC+2.
        assert_eq!(a_peninsular(utc("2026-06-17T06:00:00Z")).time(), hora(8, 0));
        // A las 23:30 UTC de invierno ya es el día siguiente en la península.
        assert_eq!(
            dia(utc("2026-12-17T23:30:00Z")),
            NaiveDate::from_ymd_opt(2026, 12, 18).expect("fecha")
        );
    }

    #[test]
    fn planificacion_a_x1_a_la_hora_del_parametro() {
        // Listo a las 7:00 peninsulares: se planifica a las 8:00 del mismo día.
        assert_eq!(
            momento_de_planificar(utc("2026-12-17T06:00:00Z"), hora(8, 0), 1.0),
            utc("2026-12-17T07:00:00Z")
        );
        // Listo a las 15:00: a las 8:00 del día siguiente.
        assert_eq!(
            momento_de_planificar(utc("2026-12-17T14:00:00Z"), hora(8, 0), 1.0),
            utc("2026-12-18T07:00:00Z")
        );
        // Justo a la hora: en ese momento.
        assert_eq!(
            momento_de_planificar(utc("2026-12-17T07:00:00Z"), hora(8, 0), 1.0),
            utc("2026-12-17T07:00:00Z")
        );
    }

    #[test]
    fn planificacion_a_x60_divide_la_espera() {
        // Listo a las 15:00: faltan 17 h para las 8:00; a x60, 17 minutos.
        assert_eq!(
            momento_de_planificar(utc("2026-12-17T14:00:00Z"), hora(8, 0), 60.0),
            utc("2026-12-17T14:17:00Z")
        );
        // Una velocidad rara cuenta como x1.
        assert_eq!(dividir(Duration::minutes(10), 0.0), Duration::minutes(10));
        assert_eq!(
            dividir(Duration::minutes(10), f64::NAN),
            Duration::minutes(10)
        );
    }

    #[test]
    fn salida_tras_la_planificacion() {
        let plan = utc("2026-12-17T07:00:00Z");
        assert_eq!(
            momento_de_salida(plan, hora(8, 0), hora(9, 0), 1.0),
            utc("2026-12-17T08:00:00Z")
        );
        assert_eq!(
            momento_de_salida(plan, hora(8, 0), hora(9, 0), 60.0),
            utc("2026-12-17T07:01:00Z")
        );
        // Salida antes que la planificación: sale al momento.
        assert_eq!(momento_de_salida(plan, hora(9, 0), hora(8, 0), 1.0), plan);
    }
}
