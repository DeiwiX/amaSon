//! Lo que los demás módulos usan de identidad sin leer sus tablas (ADR-0004).
//!
//! Un módulo que necesita comprobar un permiso pide aquí la matriz vigente y pregunta con
//! [`MatrizPermisos::alcance`] o [`MatrizPermisos::puede`]. Las concesiones se leen en cada
//! operación, para que un cambio de permisos valga al instante (P-21).

use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::permisos::MatrizPermisos;
use crate::repositorio as repo;

/// Concesiones vigentes en este momento. Usa la conexión (o la transacción) del llamante.
pub async fn matriz_vigente(conexion: &mut MySqlConnection) -> Resultado<MatrizPermisos> {
    Ok(MatrizPermisos::new(repo::concesiones(conexion).await?))
}

/// Identificador de un departamento de alta por su código, para anotarlo en la auditoría.
pub async fn id_de_departamento(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<u64>> {
    repo::departamento_de_alta(conexion, codigo).await
}
