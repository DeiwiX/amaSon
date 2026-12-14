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

/// Trabajador de amaSón: una cuenta interna que no está de baja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trabajador {
    pub id: u64,
    /// Su correo corporativo, que es también su nombre de acceso (RF-95).
    pub correo: String,
    pub nombre: String,
}

fn trabajador((id, correo, nombre): (u64, String, String)) -> Trabajador {
    Trabajador { id, correo, nombre }
}

/// El trabajador con ese identificador, si existe y no está de baja.
pub async fn trabajador_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<Trabajador>> {
    Ok(repo::trabajador_por_id(conexion, id).await?.map(trabajador))
}

/// El trabajador con ese correo corporativo, si existe y no está de baja.
pub async fn trabajador_por_correo(
    conexion: &mut MySqlConnection,
    correo: &str,
) -> Resultado<Option<Trabajador>> {
    Ok(repo::trabajador_por_login(conexion, correo)
        .await?
        .map(trabajador))
}

/// Trabajadores cuyo nombre o correo contiene el texto, ordenados por nombre.
pub async fn buscar_trabajadores(
    conexion: &mut MySqlConnection,
    texto: Option<&str>,
    limite: u32,
) -> Resultado<Vec<Trabajador>> {
    Ok(repo::buscar_trabajadores(conexion, texto, limite)
        .await?
        .into_iter()
        .map(trabajador)
        .collect())
}

/// Departamento de amaSón, con su identificador y su código.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Departamento {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    /// `false` si está dado de baja.
    pub de_alta: bool,
}

/// Todos los departamentos, de alta o no, por código. Sirve a los módulos que guardan el
/// identificador del departamento y comprueban los permisos por su código (P-16).
pub async fn departamentos(conexion: &mut MySqlConnection) -> Resultado<Vec<Departamento>> {
    Ok(repo::departamentos(conexion)
        .await?
        .into_iter()
        .map(|d| Departamento {
            id: d.id,
            codigo: d.codigo,
            nombre: d.nombre,
            de_alta: d.estado == "alta",
        })
        .collect())
}
