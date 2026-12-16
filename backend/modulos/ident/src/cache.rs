//! Memoria de sesiones y permisos para no preguntar a la BD en cada petición (RNF-03).
//!
//! La BD está fuera de la red local (RNF-18) y cada viaje cuesta. Sin esta memoria, cada petición
//! con sesión consultaba la sesión, el usuario, sus roles y la matriz de permisos entera antes de
//! hacer nada. Con ella, una sesión ya comprobada y la matriz vigente se recuerdan unos segundos.
//!
//! **Efecto inmediato (P-21, RNF-05).** Un cambio de permisos, de roles, una baja o un cierre de
//! sesión deben valer al instante. Por eso:
//! - Toda escritura de identidad que afecta a sesiones, usuarios, roles o concesiones la vacía
//!   (desde el repositorio, antes de confirmar) y la vuelve a vaciar justo después de confirmar.
//! - Al guardar algo se comprueba que no ha habido ningún vaciado desde que se empezó a leer
//!   (contador de generación): así no se guarda nada leído antes de que otro cambio se confirmara.
//! - Solo se guarda lo leído con una conexión propia, fuera de cualquier transacción: ni lo que
//!   una transacción aún sin confirmar ve, ni la foto antigua que guarda una transacción larga de
//!   otro módulo, entran nunca en la memoria.
//! - Aun así, nada dura más de [`VIDA`]: lo que dependa de la fecha (roles con `desde`/`hasta`) se
//!   vuelve a leer enseguida.
//!
//! Solo hay un servidor (RNF-18, ADR-0016), así que esta memoria del proceso basta. Está apagada
//! salvo que el servidor la active al arrancar ([`activar`]); las pruebas trabajan sin ella.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use nucleo::Resultado;
use sqlx::MySqlPool;

use crate::permisos::Concesion;
use crate::servicio::SesionValida;

/// Cuánto se recuerda una sesión comprobada o la matriz de permisos.
pub const VIDA: Duration = Duration::from_secs(15);

/// Por encima de estas sesiones recordadas se tiran las caducadas (y, si no basta, todas).
const MAX_SESIONES: usize = 2_000;

struct SesionRecordada {
    valor: SesionValida,
    expira_en: DateTime<Utc>,
    guardada: Instant,
    generacion: u64,
}

struct MatrizRecordada {
    concesiones: Vec<Concesion>,
    guardada: Instant,
    generacion: u64,
}

struct Cache {
    activa: AtomicBool,
    /// Pool con el que se leen las concesiones para recordarlas.
    pool: Mutex<Option<MySqlPool>>,
    generacion: AtomicU64,
    sesiones: Mutex<HashMap<String, SesionRecordada>>,
    matriz: Mutex<Option<MatrizRecordada>>,
}

static CACHE: LazyLock<Cache> = LazyLock::new(|| Cache {
    activa: AtomicBool::new(false),
    pool: Mutex::new(None),
    generacion: AtomicU64::new(0),
    sesiones: Mutex::new(HashMap::new()),
    matriz: Mutex::new(None),
});

fn bloquear<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Si un hilo se cayó con el candado cogido, lo guardado sigue siendo coherente.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Enciende la memoria. Lo llama el servidor al arrancar, con su pool.
pub fn activar(pool: MySqlPool) {
    *bloquear(&CACHE.pool) = Some(pool);
    CACHE.activa.store(true, Ordering::SeqCst);
}

/// Apaga la memoria y la vacía.
pub fn desactivar() {
    CACHE.activa.store(false, Ordering::SeqCst);
    *bloquear(&CACHE.pool) = None;
    invalidar();
}

fn activa() -> bool {
    CACHE.activa.load(Ordering::SeqCst)
}

/// Olvida todo lo recordado. Se llama en cada escritura de identidad que pueda cambiar quién
/// puede qué, antes y después de confirmarla.
pub fn invalidar() {
    CACHE.generacion.fetch_add(1, Ordering::SeqCst);
    bloquear(&CACHE.sesiones).clear();
    *bloquear(&CACHE.matriz) = None;
}

/// Generación actual: hay que leerla ANTES de consultar la BD y pasarla al guardar.
pub fn generacion() -> u64 {
    CACHE.generacion.load(Ordering::SeqCst)
}

/// Sesión recordada para el hash del token, si sigue valiendo en `ahora`.
pub fn sesion(token_hash: &str, ahora: DateTime<Utc>) -> Option<SesionValida> {
    if !activa() {
        return None;
    }
    let generacion = generacion();
    let mut sesiones = bloquear(&CACHE.sesiones);
    let vale = sesiones.get(token_hash).is_some_and(|s| {
        s.generacion == generacion && s.guardada.elapsed() < VIDA && s.expira_en > ahora
    });
    if vale {
        sesiones.get(token_hash).map(|s| s.valor.clone())
    } else {
        sesiones.remove(token_hash);
        None
    }
}

/// Recuerda una sesión comprobada. No hace nada si ha habido un vaciado desde `generacion_leida`.
pub fn guardar_sesion(
    token_hash: &str,
    generacion_leida: u64,
    expira_en: DateTime<Utc>,
    valor: &SesionValida,
) {
    if !activa() {
        return;
    }
    let mut sesiones = bloquear(&CACHE.sesiones);
    // Se comprueba con el candado cogido: `invalidar` sube la generación antes de vaciar.
    if generacion() != generacion_leida {
        return;
    }
    if sesiones.len() >= MAX_SESIONES {
        sesiones.retain(|_, s| s.guardada.elapsed() < VIDA);
        if sesiones.len() >= MAX_SESIONES {
            sesiones.clear();
        }
    }
    sesiones.insert(
        token_hash.to_string(),
        SesionRecordada {
            valor: valor.clone(),
            expira_en,
            guardada: Instant::now(),
            generacion: generacion_leida,
        },
    );
}

/// Concesiones recordadas, si siguen valiendo.
pub fn concesiones() -> Option<Vec<Concesion>> {
    if !activa() {
        return None;
    }
    let generacion = generacion();
    let matriz = bloquear(&CACHE.matriz);
    matriz
        .as_ref()
        .filter(|m| m.generacion == generacion && m.guardada.elapsed() < VIDA)
        .map(|m| m.concesiones.clone())
}

/// Concesiones vigentes desde la memoria o, si no están, leídas con una conexión propia del pool
/// (no la del llamante, que puede estar dentro de una transacción) y recordadas.
/// `None` si la memoria está apagada: el llamante lee como siempre.
pub async fn concesiones_vigentes() -> Resultado<Option<Vec<Concesion>>> {
    if let Some(c) = concesiones() {
        return Ok(Some(c));
    }
    let Some(pool) = bloquear(&CACHE.pool).clone().filter(|_| activa()) else {
        return Ok(None);
    };
    let generacion_leida = generacion();
    let mut conexion = pool.acquire().await?;
    let leidas = crate::repositorio::concesiones(&mut conexion).await?;
    guardar_concesiones(generacion_leida, &leidas);
    Ok(Some(leidas))
}

/// Recuerda las concesiones. No hace nada si ha habido un vaciado desde `generacion_leida`.
fn guardar_concesiones(generacion_leida: u64, concesiones: &[Concesion]) {
    if !activa() {
        return;
    }
    let mut matriz = bloquear(&CACHE.matriz);
    if generacion() != generacion_leida {
        return;
    }
    *matriz = Some(MatrizRecordada {
        concesiones: concesiones.to_vec(),
        guardada: Instant::now(),
        generacion: generacion_leida,
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::permisos::{Ambito, Sujeto};

    // La memoria es del proceso: las pruebas que la tocan se ejecutan una detrás de otra.
    static TURNO: Mutex<()> = Mutex::new(());

    fn sesion_de_prueba() -> SesionValida {
        SesionValida {
            sesion_id: 7,
            sujeto: Sujeto {
                usuario_id: 3,
                activo: true,
                roles: Vec::new(),
            },
            login: "ana@amason.example".into(),
            nombre_visible: "Ana".into(),
            debe_cambiar_clave: false,
        }
    }

    fn pool() -> MySqlPool {
        sqlx::mysql::MySqlPoolOptions::new()
            .connect_lazy("mysql://nadie@127.0.0.1:1/nada")
            .expect("url válida")
    }

    fn concesion() -> Concesion {
        Concesion {
            rol: "administracion".into(),
            departamento: None,
            permiso: "ident.usuarios_ver".into(),
            ambito: Ambito::Todos,
        }
    }

    #[test]
    fn apagada_no_recuerda_nada() {
        let _t = bloquear(&TURNO);
        desactivar();
        let ahora = Utc::now();
        guardar_sesion(
            "h",
            generacion(),
            ahora + chrono::Duration::hours(1),
            &sesion_de_prueba(),
        );
        assert!(sesion("h", ahora).is_none());
        guardar_concesiones(generacion(), &[concesion()]);
        assert!(concesiones().is_none());
    }

    #[tokio::test]
    async fn recuerda_y_olvida_al_invalidar() {
        let _t = bloquear(&TURNO);
        activar(pool());
        invalidar();
        let ahora = Utc::now();
        let g = generacion();
        guardar_sesion(
            "h",
            g,
            ahora + chrono::Duration::hours(1),
            &sesion_de_prueba(),
        );
        guardar_concesiones(g, &[concesion()]);
        assert_eq!(sesion("h", ahora).map(|s| s.sesion_id), Some(7));
        assert_eq!(concesiones().map(|c| c.len()), Some(1));
        invalidar();
        assert!(sesion("h", ahora).is_none());
        assert!(concesiones().is_none());
        desactivar();
    }

    #[tokio::test]
    async fn no_guarda_lo_leido_antes_de_un_cambio() {
        let _t = bloquear(&TURNO);
        activar(pool());
        let ahora = Utc::now();
        let leida = generacion();
        // Otra petición cambia permisos mientras esta leía de la BD.
        invalidar();
        guardar_sesion(
            "h",
            leida,
            ahora + chrono::Duration::hours(1),
            &sesion_de_prueba(),
        );
        guardar_concesiones(leida, &[concesion()]);
        assert!(sesion("h", ahora).is_none());
        assert!(concesiones().is_none());
        desactivar();
    }

    #[tokio::test]
    async fn no_da_una_sesion_caducada() {
        let _t = bloquear(&TURNO);
        activar(pool());
        invalidar();
        let ahora = Utc::now();
        guardar_sesion(
            "h",
            generacion(),
            ahora + chrono::Duration::seconds(1),
            &sesion_de_prueba(),
        );
        assert!(sesion("h", ahora + chrono::Duration::seconds(2)).is_none());
        desactivar();
    }
}
