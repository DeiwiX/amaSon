//! Simulador del mundo físico del reparto (ADR-0023, PR 6 del plan; RF-40, RF-48, PI-34, PI-35).
//!
//! La lógica es la real: planificar, iniciar una ruta, registrar un intento, meter un envío en
//! una ruta en marcha y cerrarla son las funciones de `envios::interfaz` y `reparto::interfaz`
//! que usarán los repartidores de verdad. Lo único simulado es lo que pasa fuera del sistema:
//!
//! - **Almacén:** una orden recibida pasa a «en preparación» y, pasados
//!   `simulador.minutos_preparacion ÷ velocidad`, sus paquetes quedan preparados.
//! - **Planificación y salida** ([`agenda`]): a la hora de los parámetros a x1; a x>1, la
//!   siguiente hora con la espera dividida por la velocidad (D-10).
//! - **Furgonetas** ([`movimiento`]): avanzan en línea recta hacia la parada siguiente a la
//!   velocidad media (con el rodeo de `LineaRecta`), su posición vive en memoria y se empuja por el
//!   canal de eventos cada paso (`reparto/posicion`, RNF-12). En la BD se guarda al salir, en cada
//!   parada y cada `max(5, reparto.intervalo_posicion_s ÷ velocidad)` segundos (D-07, PI-35).
//! - **Puertas:** en cada parada espera `reparto.minutos_servicio ÷ velocidad` y registra el
//!   intento: entregado, o ausente con probabilidad `simulador.prob_ausente` (D-12: sin DNI ni
//!   firma, [PROVISIONAL · PI-112]).
//!
//! Reglas de seguridad de los datos (D-08):
//! - El servidor lo trae solo con `AMASON_SIMULADOR=si` y el módulo `reparto` activo, y aun así
//!   arranca **apagado** (`simulador.activo = no`).
//! - Solo toca órdenes creadas después de `simulador.desde` (se fija al encenderlo por primera
//!   vez) y solo mueve rutas que planificó el sistema. Si un repartidor inicia su ruta desde la
//!   aplicación, el simulador no registra sus resultados.
//! - Cada paso es una transacción; tras un corte, todo se recalcula desde la BD y la posición sale
//!   de la última guardada (RNF-08).
//!
//! No tiene tablas ni reglas de negocio propias: sus parámetros (`simulador.*`) los siembra
//! `reparto`, y las rutas HTTP para encenderlo están en `api` (`/api/v1/reparto/simulador`).

pub mod agenda;
pub mod control;
pub mod motor;
pub mod movimiento;
pub mod parametros;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use nucleo::eventos::BusEventos;
use sqlx::MySqlPool;

pub use control::EstadoSimulador;
pub use motor::{ResumenPaso, Simulador};

/// Cada cuánto da un paso el simulador (ADR-0023).
pub const INTERVALO: Duration = Duration::from_secs(2);

/// El servidor tiene el simulador en marcha (`AMASON_SIMULADOR=si`), encendido o no.
static EN_MARCHA: AtomicBool = AtomicBool::new(false);

/// Indica si este servidor trae el simulador (`AMASON_SIMULADOR=si` y `reparto` activo).
pub fn disponible() -> bool {
    EN_MARCHA.load(Ordering::Relaxed)
}

/// Bucle del simulador: un paso cada [`INTERVALO`] con la hora real. Si está apagado no hace nada.
/// Un error en un paso se apunta y se sigue en el siguiente.
pub async fn ejecutar(pool: MySqlPool, eventos: BusEventos) {
    EN_MARCHA.store(true, Ordering::Relaxed);
    let mut simulador = Simulador::new(pool).con_eventos(eventos);
    let mut reloj = tokio::time::interval(INTERVALO);
    reloj.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        reloj.tick().await;
        if let Err(error) = simulador.paso(chrono::Utc::now()).await {
            tracing::warn!(%error, "simulador: fallo en un paso");
        }
    }
}
