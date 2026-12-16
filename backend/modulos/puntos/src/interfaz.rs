//! Lo que otros módulos usan de «Puntos de recogida», sin leer las tablas `puntos_*` (ADR-0004).
//!
//! **[PROVISIONAL · PI-119]** «Colaborador» es una etiqueta común a los puntos de recogida
//! (Logística) y a los vendedores del Marketplace, pero cada uno tiene su ficha y sus
//! controladores (RL2 §5). El Marketplace pregunta aquí si el CIF de un vendedor es también el de
//! un punto, para enseñarlo y que use la misma cuenta. No comprueba permisos.

use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::repositorio as repo;

/// Datos mínimos de un punto de recogida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PuntoBreve {
    pub id: u64,
    /// `PR-000123`.
    pub codigo: String,
    pub nombre_comercio: String,
    /// `alta` o `baja`.
    pub estado: String,
    pub activo: bool,
    pub usuario_id: Option<u64>,
}

/// El punto con ese documento fiscal, si lo hay.
pub async fn punto_por_documento_fiscal(
    conexion: &mut MySqlConnection,
    documento_fiscal: &str,
) -> Resultado<Option<PuntoBreve>> {
    let cif = documento_fiscal.trim().to_ascii_uppercase();
    Ok(repo::punto_por_documento_fiscal(conexion, &cif)
        .await?
        .map(|f| PuntoBreve {
            id: f.id,
            codigo: f.codigo,
            nombre_comercio: f.nombre_comercio,
            estado: f.estado,
            activo: f.activo,
            usuario_id: f.usuario_id,
        }))
}
