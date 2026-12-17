//! Consultar, encender y apagar el simulador y cambiar su velocidad (ADR-0023, D-08, D-10).
//!
//! - Consultar: quien ve las rutas de Logística (`reparto.rutas_ver`), para la pantalla
//!   «Tráfico».
//! - Cambiar: quien gestiona los parámetros (`ident.parametros_gestionar`; hoy, solo el
//!   superadministrador, P-07). Cada cambio pasa por el cambio de parámetros de `ident`, que lo
//!   apunta en la auditoría con el valor anterior y el nuevo.
//!
//! La primera vez que se enciende se fija `simulador.desde`: solo se tocan las órdenes creadas
//! a partir de entonces, así que los datos de la demo no cambian (D-08).

use chrono::{DateTime, SecondsFormat, Utc};
use ident::permisos::Sujeto;
use ident::servicio::ServicioIdent;
use nucleo::{ErrorNucleo, Resultado};
use reparto::servicio::ServicioReparto;
use sqlx::MySqlPool;

use crate::parametros::{Parametros, VELOCIDAD_MAXIMA, clave};

/// Estado del simulador.
#[derive(Debug, Clone, PartialEq)]
pub struct EstadoSimulador {
    /// Este servidor lo trae (`AMASON_SIMULADOR=si`). Si no, encenderlo no hace nada.
    pub disponible: bool,
    pub activo: bool,
    /// Multiplicador (1, 10, 60…).
    pub velocidad: u32,
    /// Solo toca las órdenes creadas desde este instante; nada si nunca se ha encendido.
    pub desde: Option<DateTime<Utc>>,
    pub minutos_preparacion: f64,
    pub prob_ausente: f64,
}

/// Cambios pedidos; lo que no llega no cambia.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CambioSimulador {
    pub activo: Option<bool>,
    pub velocidad: Option<u32>,
}

async fn leer(pool: &MySqlPool) -> Resultado<EstadoSimulador> {
    let mut c = pool.acquire().await?;
    let p = Parametros::leer(&mut c).await?;
    Ok(EstadoSimulador {
        disponible: crate::disponible(),
        activo: p.activo,
        velocidad: p.velocidad.round() as u32,
        desde: p.desde,
        minutos_preparacion: p.minutos_preparacion,
        prob_ausente: p.prob_ausente,
    })
}

/// Estado del simulador (permiso `reparto.rutas_ver`).
pub async fn consultar(pool: &MySqlPool, actor: &Sujeto) -> Resultado<EstadoSimulador> {
    if !ServicioReparto::new(pool.clone()).ve_rutas(actor).await? {
        return Err(ErrorNucleo::Prohibido {
            permiso: reparto::permiso::RUTAS_VER.to_string(),
        });
    }
    leer(pool).await
}

/// Enciende, apaga o cambia la velocidad (permiso `ident.parametros_gestionar`).
///
/// Errores: 403 sin permiso y 422 si la velocidad no está entre 1 y 1000.
pub async fn cambiar(
    pool: &MySqlPool,
    actor: &Sujeto,
    cambio: CambioSimulador,
) -> Resultado<EstadoSimulador> {
    if let Some(v) = cambio.velocidad
        && !(1..=VELOCIDAD_MAXIMA).contains(&v)
    {
        return Err(ErrorNucleo::validacion(
            "velocidad",
            format!("debe estar entre 1 y {VELOCIDAD_MAXIMA}"),
        ));
    }
    let ident = ServicioIdent::new(pool.clone());
    if let Some(v) = cambio.velocidad {
        ident
            .cambiar_parametro(actor, clave::VELOCIDAD, &v.to_string())
            .await?;
    }
    if let Some(activo) = cambio.activo {
        // Primero el «desde», para que al encenderse ya sepa qué órdenes puede tocar.
        if activo && leer(pool).await?.desde.is_none() {
            let ahora = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
            ident.cambiar_parametro(actor, clave::DESDE, &ahora).await?;
        }
        ident
            .cambiar_parametro(actor, clave::ACTIVO, if activo { "si" } else { "no" })
            .await?;
    }
    if cambio == CambioSimulador::default() {
        // Sin cambios: al menos se comprueba el permiso, como si se cambiara.
        ident.listar_parametros(actor).await?;
    }
    leer(pool).await
}
