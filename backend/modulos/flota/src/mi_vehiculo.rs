//! «Mi vehículo»: el repartidor ve el vehículo que tiene asignado y sus próximas asignaciones
//! (RF-36; permiso `flota.mi_vehiculo_ver`, «lo suyo»).
//!
//! Solo lo ve si su cuenta está enlazada a una ficha de empleado (`rrhh`).

use chrono::Utc;
use ident::permisos::Sujeto;
use nucleo::{ErrorNucleo, Resultado};

use crate::asignaciones::{Asignacion, asignacion};
use crate::permiso;
use crate::repositorio::{self as repo, FiltroAsignaciones};
use crate::servicio::{Contexto, ServicioFlota, sin_permiso};
use crate::vehiculos::{Vehiculo, conductores, vehiculo};

/// Asignaciones sin terminar que se enseñan como mucho.
const MAXIMO_ASIGNACIONES: u32 = 20;

/// Lo que ve un repartidor de su vehículo.
#[derive(Debug, Clone)]
pub struct MiVehiculo {
    /// Vehículo que lleva ahora, si tiene una asignación vigente.
    pub vehiculo: Option<Vehiculo>,
    /// Asignación vigente y futuras, de la más próxima a la más lejana.
    pub asignaciones: Vec<Asignacion>,
}

impl ServicioFlota {
    /// Vehículo asignado al empleado enlazado a la cuenta (permiso `flota.mi_vehiculo_ver`).
    pub async fn mi_vehiculo(&self, actor: &Sujeto) -> Resultado<MiVehiculo> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.matriz.puede(actor, permiso::MI_VEHICULO_VER, None) {
            return Err(sin_permiso(permiso::MI_VEHICULO_VER));
        }
        let empleado = rrhh::interfaz::empleado_de_usuario(&mut conexion, actor.usuario_id)
            .await?
            .filter(|e| e.de_alta)
            .ok_or_else(|| {
                ErrorNucleo::NoEncontrado("ficha de empleado enlazada a tu cuenta".into())
            })?;
        let ahora = Utc::now().naive_utc();
        let (filas, _) = repo::listar_asignaciones(
            &mut conexion,
            &FiltroAsignaciones {
                empleado_id: Some(empleado.id),
                sin_terminar_en: Some(ahora),
                // La vigente primero y luego las futuras más próximas (QA-43).
                ascendente: true,
                limite: MAXIMO_ASIGNACIONES,
                ..Default::default()
            },
        )
        .await?;
        let actual = filas
            .iter()
            .find(|f| f.desde <= ahora)
            .map(|f| f.vehiculo_id);
        let quien = conductores(&mut conexion, [empleado.id]).await?;
        let vehiculo = match actual {
            Some(id) => repo::vehiculo_por_id(&mut conexion, id, false)
                .await?
                .map(|f| vehiculo(f, &quien)),
            None => None,
        };
        Ok(MiVehiculo {
            vehiculo,
            asignaciones: filas
                .into_iter()
                .map(|f| asignacion(f, &quien, ahora))
                .collect(),
        })
    }
}
