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
}
