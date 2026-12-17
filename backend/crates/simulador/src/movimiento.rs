//! Movimiento de una furgoneta en línea recta (ADR-0023, RNF-18: sin servicios de rutas).
//!
//! El tiempo de un tramo debe coincidir con el que estima la planificación (`LineaRecta`):
//! distancia en línea recta × rodeo a la velocidad media. Como la furgoneta se dibuja en línea
//! recta, avanza en línea recta a `velocidad media ÷ rodeo`.

use reparto::dominio::distancia_recta_m;
use reparto::interfaz::{LineaRecta, Punto};

/// Metros en línea recta que avanza la furgoneta en `segundos` de tiempo simulado.
pub fn metros_en_linea_recta(enrutador: &LineaRecta, segundos: f64) -> f64 {
    if !segundos.is_finite() || segundos <= 0.0 {
        return 0.0;
    }
    enrutador.velocidad_media_kmh * 1000.0 / 3600.0 / enrutador.factor_rodeo * segundos
}

/// Avanza `metros` en línea recta de `desde` hacia `hacia`. Devuelve la posición nueva y si ha
/// llegado.
pub fn avanzar(desde: Punto, hacia: Punto, metros: f64) -> (Punto, bool) {
    let total = distancia_recta_m(desde, hacia);
    if total <= metros.max(0.0) || total < 1.0 {
        return (hacia, true);
    }
    let f = metros.max(0.0) / total;
    (
        Punto::new(
            desde.latitud + (hacia.latitud - desde.latitud) * f,
            desde.longitud + (hacia.longitud - desde.longitud) * f,
        ),
        false,
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn avanza_y_llega() {
        let a = Punto::new(36.7213, -4.4214);
        // 1 km al norte.
        let b = Punto::new(36.7213 + 1_000.0 / 111_195.0, -4.4214);
        let (medio, llega) = avanzar(a, b, 500.0);
        assert!(!llega);
        assert!((distancia_recta_m(a, medio) - 500.0).abs() < 1.0);
        let (fin, llega) = avanzar(medio, b, 600.0);
        assert!(llega);
        assert_eq!(fin, b);
        // Sin avanzar, se queda donde está.
        assert_eq!(avanzar(a, b, 0.0), (a, false));
    }

    #[test]
    fn la_velocidad_cuadra_con_la_estimacion() {
        use reparto::interfaz::Enrutador;
        let e = LineaRecta::new(1.3, 25.0);
        let a = Punto::new(36.7213, -4.4214);
        let b = Punto::new(36.7213 + 2_000.0 / 111_195.0, -4.4214);
        // En el tiempo estimado del tramo recorre la línea recta entera.
        let t = e.tiempo_s(a, b);
        assert!((metros_en_linea_recta(&e, t) - distancia_recta_m(a, b)).abs() < 1.0);
        assert_eq!(metros_en_linea_recta(&e, -3.0), 0.0);
    }
}
