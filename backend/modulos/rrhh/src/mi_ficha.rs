//! La ficha propia de cada empleado: datos, horario y ausencias (RF-118; permiso
//! `rrhh.mi_ficha_ver`, «lo suyo»).
//!
//! Es su propia información: no hace falta ningún permiso sensible para verla (P-05 protege los
//! datos de los demás). Solo la ve si su cuenta está enlazada a una ficha de alta.

use chrono::{Datelike, NaiveDate, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::{ErrorNucleo, Resultado};

use crate::ausencias::{Ausencia, ausencia};
use crate::empleados::{Empleado, ficha};
use crate::horarios::{HorarioEmpleado, horario_de};
use crate::permiso;
use crate::repositorio::{self as repo, FiltroAusencias};
use crate::servicio::{Departamentos, ServicioRrhh, sin_permiso};

/// Ausencias propias que se enseñan: como mucho, las de este año y el siguiente.
const MAXIMO_AUSENCIAS: u32 = 200;

/// Lo que ve un empleado de sí mismo.
#[derive(Debug, Clone)]
pub struct MiFicha {
    pub empleado: Empleado,
    /// Horario vigente hoy.
    pub horario: HorarioEmpleado,
    /// Ausencias de este año y del siguiente, de cualquier estado.
    pub ausencias: Vec<Ausencia>,
    /// Días laborables de vacaciones aprobadas o pedidas este año (orientativo, sin festivos).
    pub dias_vacaciones_anio: u32,
}

impl ServicioRrhh {
    /// Ficha, horario y ausencias del empleado enlazado a la cuenta (permiso
    /// `rrhh.mi_ficha_ver`).
    pub async fn mi_ficha(&self, actor: &Sujeto) -> Resultado<MiFicha> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::MI_FICHA_VER, None) {
            return Err(sin_permiso(permiso::MI_FICHA_VER));
        }
        let fila = repo::empleado_de_usuario(&mut conexion, actor.usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::NoEncontrado("ficha de empleado enlazada a tu cuenta".into())
            })?;
        let departamentos = Departamentos::leer(&mut conexion).await?;
        let hoy = Utc::now().date_naive();
        let turnos = repo::turnos_vigentes(&mut conexion, &[fila.id], hoy).await?;
        let horario = horario_de(&fila, &turnos, hoy, &departamentos);
        let inicio = NaiveDate::from_ymd_opt(hoy.year(), 1, 1).unwrap_or(hoy);
        let fin = NaiveDate::from_ymd_opt(hoy.year() + 1, 12, 31).unwrap_or(hoy);
        let (filas, _) = repo::listar_ausencias(
            &mut conexion,
            &FiltroAusencias {
                orden: Default::default(),
                empleado_id: Some(fila.id),
                departamentos: None,
                estado: None,
                desde: Some(inicio),
                hasta: Some(fin),
                limite: MAXIMO_AUSENCIAS,
                desplazamiento: 0,
            },
        )
        .await?;
        let ausencias: Vec<Ausencia> = filas
            .into_iter()
            .map(|a| ausencia(a, &departamentos))
            .collect();
        let fin_de_anio = NaiveDate::from_ymd_opt(hoy.year(), 12, 31).unwrap_or(hoy);
        let dias_vacaciones_anio = ausencias
            .iter()
            .filter(|a| a.tipo == "vacaciones" && a.estado != "rechazada")
            .filter(|a| a.desde <= fin_de_anio && a.hasta >= inicio)
            .map(|a| crate::dominio::dias_laborables(a.desde.max(inicio), a.hasta.min(fin_de_anio)))
            .sum();
        let direccion = terceros::interfaz::direccion(&mut conexion, fila.direccion_id).await?;
        Ok(MiFicha {
            empleado: ficha(fila, direccion, &departamentos),
            horario,
            ausencias,
            dias_vacaciones_anio,
        })
    }
}
