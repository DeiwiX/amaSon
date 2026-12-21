//! Lo que los demás módulos usan de flota sin leer sus tablas (ADR-0004).
//!
//! La usa `reparto` para saber qué vehículo lleva cada repartidor y si es adecuado para la
//! carga de su ruta (RN-01). Estas funciones **no comprueban permisos** y trabajan con la
//! conexión o la transacción del llamante.

use chrono::NaiveDateTime;
use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::dominio;
use crate::repositorio::{self as repo, FiltroAsignaciones};

/// Datos de un vehículo que necesita el reparto.
#[derive(Debug, Clone, PartialEq)]
pub struct VehiculoBreve {
    pub id: u64,
    pub matricula: String,
    pub carga_max_kg: f64,
    pub caracteristicas: Vec<String>,
    /// `furgoneta` o `monovolumen`.
    pub tipo: String,
    /// Código de la base (`MLG`).
    pub base: String,
    /// `disponible`, `en_ruta` o `en_taller`.
    pub situacion: String,
    /// `alta` o `baja`.
    pub estado: String,
    /// Ruta fija que cubre (hoja del cliente; ADR-0027).
    pub ruta_fija_id: Option<u64>,
}

impl VehiculoBreve {
    /// Indica si aguanta el peso y tiene las características que pide la carga (RN-01).
    pub fn es_adecuado(&self, peso_kg: f64, necesarias: &[&str]) -> bool {
        dominio::es_adecuado(
            self.carga_max_kg,
            &self.caracteristicas,
            peso_kg,
            necesarias,
        )
    }
}

/// Vehículo disponible para repartir y su repartidor.
#[derive(Debug, Clone, PartialEq)]
pub struct VehiculoConRepartidor {
    pub vehiculo: VehiculoBreve,
    /// Empleado (repartidor) asignado en ese instante.
    pub empleado_id: u64,
}

/// Vehículos de alta, fuera del taller y con un repartidor asignado en ese instante (UTC), por
/// id. Si el repartidor está ausente lo decide `reparto` con `rrhh` (ADR-0023).
pub async fn vehiculos_con_repartidor(
    conexion: &mut MySqlConnection,
    instante: NaiveDateTime,
) -> Resultado<Vec<VehiculoConRepartidor>> {
    Ok(repo::vehiculos_con_repartidor(conexion, instante)
        .await?
        .into_iter()
        .map(|(v, empleado_id)| VehiculoConRepartidor {
            vehiculo: VehiculoBreve {
                caracteristicas: dominio::lista_caracteristicas(v.caracteristicas.as_deref()),
                id: v.id,
                matricula: v.matricula,
                carga_max_kg: v.carga_max_kg,
                tipo: v.tipo,
                base: v.base,
                situacion: v.situacion,
                estado: v.estado,
                ruta_fija_id: v.ruta_fija_id,
            },
            empleado_id,
        })
        .collect())
}

/// Vehículo que lleva un empleado en un instante (UTC), si tiene una asignación vigente.
pub async fn vehiculo_de_empleado(
    conexion: &mut MySqlConnection,
    empleado_id: u64,
    instante: NaiveDateTime,
) -> Resultado<Option<VehiculoBreve>> {
    let (filas, _) = repo::listar_asignaciones(
        conexion,
        &FiltroAsignaciones {
            empleado_id: Some(empleado_id),
            sin_terminar_en: Some(instante),
            empezadas_en: Some(instante),
            limite: 1,
            ..Default::default()
        },
    )
    .await?;
    let Some(a) = filas.into_iter().find(|a| a.desde <= instante) else {
        return Ok(None);
    };
    Ok(repo::vehiculo_por_id(conexion, a.vehiculo_id, false)
        .await?
        .map(|v| VehiculoBreve {
            caracteristicas: dominio::lista_caracteristicas(v.caracteristicas.as_deref()),
            id: v.id,
            matricula: v.matricula,
            carga_max_kg: v.carga_max_kg,
            tipo: v.tipo,
            base: v.base,
            situacion: v.situacion,
            estado: v.estado,
            ruta_fija_id: v.ruta_fija_id,
        }))
}

/// Un vehículo por su id (de alta o de baja), o `None` si no existe.
pub async fn vehiculo(conexion: &mut MySqlConnection, id: u64) -> Resultado<Option<VehiculoBreve>> {
    Ok(repo::vehiculo_por_id(conexion, id, false)
        .await?
        .map(|v| VehiculoBreve {
            caracteristicas: dominio::lista_caracteristicas(v.caracteristicas.as_deref()),
            id: v.id,
            matricula: v.matricula,
            carga_max_kg: v.carga_max_kg,
            tipo: v.tipo,
            base: v.base,
            situacion: v.situacion,
            estado: v.estado,
            ruta_fija_id: v.ruta_fija_id,
        }))
}

/// Lo que otro módulo necesita saber de una ruta fija (hoja del cliente; ADR-0027).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RutaFijaBreve {
    pub id: u64,
    pub codigo: String,
    /// Código de la base de la que sale.
    pub base: String,
    /// `alta` o `baja`.
    pub estado: String,
    /// Puntos de entrega por los que pasa, en orden.
    pub puntos: Vec<u64>,
}

/// Una ruta fija por su id (de alta o de baja), o `None` si no existe.
pub async fn ruta_fija(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<RutaFijaBreve>> {
    let Some(r) = repo::ruta_fija_por_id(conexion, id).await? else {
        return Ok(None);
    };
    let puntos = repo::puntos_de_ruta_fija(conexion, id)
        .await?
        .into_iter()
        .map(|(p, _)| p)
        .collect();
    Ok(Some(RutaFijaBreve {
        id: r.id,
        codigo: r.codigo,
        base: r.base,
        estado: r.estado,
        puntos,
    }))
}
