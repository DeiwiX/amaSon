//! Lo que los demás módulos usan de recursos humanos sin leer sus tablas (ADR-0004).
//!
//! La usan `flota`, para asignar vehículos a repartidores (RF-36, RN-01), y la usará `reparto`
//! para no asignar rutas a quien está de vacaciones. Estas funciones **no comprueban permisos**:
//! devuelven solo datos no sensibles (nada de documento de identidad, dirección ni tipo de
//! ausencia) y el módulo que llama decide quién puede verlos. Trabajan con la conexión o la
//! transacción del llamante.

use chrono::NaiveDate;
use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::repositorio::{self as repo, FilaEmpleado};

/// Datos mínimos de un empleado, sin datos sensibles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmpleadoBreve {
    pub id: u64,
    /// `EMP-000012`.
    pub codigo: String,
    /// Nombre y apellidos.
    pub nombre_completo: String,
    pub departamento_id: u64,
    pub es_repartidor: bool,
    /// Clase del permiso de conducir (RN-01).
    pub permiso_conducir: Option<String>,
    /// Cuenta con la que entra en la aplicación, si está enlazada.
    pub usuario_id: Option<u64>,
    /// `true` si la ficha está de alta.
    pub de_alta: bool,
}

impl From<FilaEmpleado> for EmpleadoBreve {
    fn from(f: FilaEmpleado) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            nombre_completo: format!("{} {}", f.nombre, f.apellidos),
            departamento_id: f.departamento_id,
            es_repartidor: f.es_repartidor,
            permiso_conducir: f.permiso_conducir,
            usuario_id: f.usuario_id,
            de_alta: f.estado == "alta",
        }
    }
}

/// Un empleado por su identificador, esté de alta o no.
pub async fn empleado(conexion: &mut MySqlConnection, id: u64) -> Resultado<Option<EmpleadoBreve>> {
    Ok(repo::empleado_por_id(conexion, id, false)
        .await?
        .map(Into::into))
}

/// El empleado enlazado a una cuenta, si lo hay (para «Mi vehículo» del repartidor).
pub async fn empleado_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<EmpleadoBreve>> {
    Ok(repo::empleado_de_usuario(conexion, usuario_id)
        .await?
        .map(Into::into))
}

/// Empleados de alta que reparten, por apellidos y nombre (RF-36).
pub async fn repartidores_de_alta(conexion: &mut MySqlConnection) -> Resultado<Vec<EmpleadoBreve>> {
    Ok(repo::repartidores_de_alta(conexion)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Indica si el empleado tiene una ausencia aprobada ese día (vacaciones, permiso o baja), sin
/// decir de qué tipo.
pub async fn esta_ausente(
    conexion: &mut MySqlConnection,
    empleado_id: u64,
    fecha: NaiveDate,
) -> Resultado<bool> {
    repo::ausente_en(conexion, empleado_id, fecha).await
}
