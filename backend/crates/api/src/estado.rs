//! Estado compartido por los manejadores HTTP.

use std::sync::Arc;

use nucleo::eventos::BusEventos;
use serde::Serialize;
use sqlx::MySqlPool;
use utoipa::ToSchema;

/// Pool de conexiones a MariaDB.
pub type PoolBd = MySqlPool;

/// Información pública de un módulo activo.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct InfoModulo {
    pub codigo: String,
    pub nombre: String,
    pub version: String,
}

/// Estado de la aplicación que reciben los manejadores.
#[derive(Clone)]
pub struct EstadoApp {
    pub pool: PoolBd,
    pub eventos: BusEventos,
    pub modulos: Arc<Vec<InfoModulo>>,
    /// Marca las cookies de sesión como `Secure` (solo HTTPS). Desactivado en desarrollo local.
    pub cookies_seguras: bool,
    /// Cuenta real del correo de fuera (`AMASON_CORREO_CUENTA`), para dar a cada buzón su
    /// dirección pública. `None` si no se ha configurado.
    pub correo_publico: Option<Arc<correo::publica::CuentaPublica>>,
    /// Entrega por el SMTP propio del correo entre trabajadores enviado desde la aplicación
    /// (`correo::interna`, decisión del 16 dic 2026). `None` si el SMTP propio no está en marcha:
    /// entonces las copias se dejan directamente en los buzones.
    pub correo_interno: Option<Arc<correo::interna::EntregaInterna>>,
}

impl EstadoApp {
    /// Indica si un módulo está activo; sus rutas solo se montan en ese caso (ADR-0005).
    pub fn modulo_activo(&self, codigo: &str) -> bool {
        self.modulos.iter().any(|m| m.codigo == codigo)
    }
}
