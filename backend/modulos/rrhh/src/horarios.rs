//! Horarios y calendario de vacaciones (RF-118; PI-101; P-03, P-05).
//!
//! - Cada empleado tiene un horario semanal con vigencia: al cambiarlo desde una fecha, el
//!   anterior queda cerrado el día antes y se conserva como historial.
//! - Consultan horarios y calendario quienes tienen `rrhh.horarios_ver` (administración, y cada
//!   jefe los de su departamento); los cambian quienes tienen `rrhh.horarios_gestionar`.
//! - El calendario enseña las ausencias aprobadas sin datos sensibles: las vacaciones como
//!   «vacaciones» y todo lo demás como «ausencia» (P-05). El detalle de cada ausencia es de
//!   `rrhh.ausencias_ver` (ver [`crate::ausencias`]).

use chrono::{NaiveDate, Utc};
use ident::interfaz;
use ident::permisos::{Alcance, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, EstadoEmpleado, TipoAusencia, Turno};
use crate::empleados::no_encontrado;
use crate::repositorio::{self as repo, FilaEmpleado, FilaTurno, FiltroEmpleados};
use crate::servicio::{
    Departamentos, Pagina, ServicioRrhh, denegar, permitido, sin_permiso, validar_paginacion,
};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "rrhh_horario";

/// Días que, como mucho, abarca una consulta del calendario (un trimestre).
pub const DIAS_MAXIMOS_CALENDARIO: i64 = 93;

/// Un turno tal como llega: día 1 (lunes) a 7 (domingo) y horas `HH:MM`.
#[derive(Debug, Clone, Copy)]
pub struct DatosTurno<'a> {
    pub dia_semana: u8,
    pub hora_inicio: &'a str,
    pub hora_fin: &'a str,
}

/// Horario de un empleado en una fecha.
#[derive(Debug, Clone)]
pub struct HorarioEmpleado {
    pub empleado_id: u64,
    pub codigo: String,
    pub nombre: String,
    pub apellidos: String,
    /// Código del departamento.
    pub departamento: String,
    /// Fecha a la que se refiere.
    pub fecha: NaiveDate,
    /// Desde cuándo vale este horario; `None` si no tiene.
    pub vigente_desde: Option<NaiveDate>,
    pub turnos: Vec<Turno>,
    /// Horas a la semana, en minutos.
    pub minutos_semanales: i64,
}

/// Filtros del listado de horarios.
#[derive(Debug, Clone)]
pub struct FiltroHorarios<'a> {
    pub orden: Option<&'a str>,
    /// Código del departamento.
    pub departamento: Option<&'a str>,
    /// Fecha en la que se mira el horario; hoy si no se indica.
    pub fecha: Option<NaiveDate>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroHorarios<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            departamento: None,
            fecha: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Una ausencia aprobada vista en el calendario: sin motivo ni tipo sensible.
#[derive(Debug, Clone)]
pub struct AusenciaEnCalendario {
    pub empleado_id: u64,
    pub codigo: String,
    pub nombre: String,
    pub apellidos: String,
    /// Código del departamento.
    pub departamento: String,
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
    /// `vacaciones` o `ausencia`.
    pub tipo: &'static str,
    /// Días de lunes a viernes dentro del periodo consultado.
    pub dias_laborables: u32,
}

pub(crate) fn turnos_de(filas: &[FilaTurno], empleado_id: u64) -> Vec<Turno> {
    filas
        .iter()
        .filter(|t| t.empleado_id == empleado_id)
        .map(|t| Turno {
            dia_semana: t.dia_semana,
            hora_inicio: t.hora_inicio,
            hora_fin: t.hora_fin,
        })
        .collect()
}

pub(crate) fn horario_de(
    f: &FilaEmpleado,
    filas: &[FilaTurno],
    fecha: NaiveDate,
    departamentos: &Departamentos,
) -> HorarioEmpleado {
    let turnos = turnos_de(filas, f.id);
    HorarioEmpleado {
        empleado_id: f.id,
        codigo: f.codigo.clone(),
        nombre: f.nombre.clone(),
        apellidos: f.apellidos.clone(),
        departamento: departamentos
            .codigo(f.departamento_id)
            .unwrap_or_default()
            .to_string(),
        fecha,
        vigente_desde: filas
            .iter()
            .filter(|t| t.empleado_id == f.id)
            .map(|t| t.vigente_desde)
            .max(),
        minutos_semanales: dominio::minutos_semanales(&turnos),
        turnos,
    }
}

fn hoy() -> NaiveDate {
    Utc::now().date_naive()
}

/// Identificadores de los departamentos que puede ver, cruzados con el que se pide.
fn departamentos_pedidos(
    departamentos: &Departamentos,
    alcance: &Alcance,
    pedido: Option<&str>,
) -> Resultado<Option<Vec<u64>>> {
    let ids = departamentos.ids_del_alcance(alcance);
    match pedido.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(ids),
        Some(codigo) => {
            let id = departamentos.id_de_alta(codigo).ok_or_else(|| {
                ErrorNucleo::validacion("departamento", "no es un departamento de alta")
            })?;
            Ok(Some(match ids {
                None => vec![id],
                Some(v) => v.into_iter().filter(|d| *d == id).collect(),
            }))
        }
    }
}

impl ServicioRrhh {
    /// Horarios vigentes en una fecha de los empleados de alta que puede ver
    /// (permiso `rrhh.horarios_ver`): administración, todos; un jefe, los de su departamento.
    /// Solo lleva el nombre y el horario, nunca datos sensibles.
    pub async fn listar_horarios(
        &self,
        actor: &Sujeto,
        filtro: &FiltroHorarios<'_>,
    ) -> Resultado<Pagina<HorarioEmpleado>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_HORARIOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        let alcance = matriz.alcance(actor, permiso::HORARIOS_VER);
        if alcance == Alcance::Ninguno {
            return Err(sin_permiso(permiso::HORARIOS_VER));
        }
        let departamentos = Departamentos::leer(&mut conexion).await?;
        let ids = departamentos_pedidos(&departamentos, &alcance, filtro.departamento)?;
        let fecha = filtro.fecha.unwrap_or_else(hoy);
        let (filas, total) = repo::listar_empleados(
            &mut conexion,
            &FiltroEmpleados {
                orden,
                departamentos: ids.as_deref(),
                estado: Some(EstadoEmpleado::Alta.como_texto()),
                es_repartidor: None,
                usuario_id: None,
                buscar: None,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let empleados: Vec<u64> = filas.iter().map(|f| f.id).collect();
        let turnos = repo::turnos_vigentes(&mut conexion, &empleados, fecha).await?;
        Ok(Pagina {
            datos: filas
                .iter()
                .map(|f| horario_de(f, &turnos, fecha, &departamentos))
                .collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Horario de un empleado en una fecha, hoy si no se indica (permiso `rrhh.horarios_ver`
    /// sobre su departamento).
    pub async fn consultar_horario(
        &self,
        actor: &Sujeto,
        empleado_id: u64,
        fecha: Option<NaiveDate>,
    ) -> Resultado<HorarioEmpleado> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        // Sin el permiso en ningún departamento, 403 antes de buscar la ficha: no se revela si
        // existe (QA-63).
        if matriz.alcance(actor, permiso::HORARIOS_VER) == Alcance::Ninguno {
            return Err(sin_permiso(permiso::HORARIOS_VER));
        }
        let fila = repo::empleado_por_id(&mut conexion, empleado_id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        let departamentos = Departamentos::leer(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::HORARIOS_VER,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(sin_permiso(permiso::HORARIOS_VER));
        }
        let fecha = fecha.unwrap_or_else(hoy);
        let turnos = repo::turnos_vigentes(&mut conexion, &[empleado_id], fecha).await?;
        Ok(horario_de(&fila, &turnos, fecha, &departamentos))
    }

    /// Cambia el horario semanal de un empleado desde una fecha, hoy o posterior (permiso
    /// `rrhh.horarios_gestionar` sobre su departamento). El horario anterior se conserva cerrado
    /// el día antes; una lista vacía deja al empleado sin horario fijo desde esa fecha.
    pub async fn cambiar_horario(
        &self,
        actor: &Sujeto,
        empleado_id: u64,
        desde: NaiveDate,
        turnos: &[DatosTurno<'_>],
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        // Sin el permiso en ningún departamento, 403 antes de buscar la ficha (QA-63).
        let fila = if matriz.alcance(actor, permiso::HORARIOS_GESTIONAR) == Alcance::Ninguno {
            None
        } else {
            Some(
                repo::empleado_por_id(&mut tx, empleado_id, true)
                    .await?
                    .ok_or_else(no_encontrado)?,
            )
        };
        let departamentos = Departamentos::leer(&mut tx).await?;
        let Some(fila) = fila.filter(|f| {
            permitido(
                &matriz,
                actor,
                permiso::HORARIOS_GESTIONAR,
                departamentos.codigo(f.departamento_id),
            )
        }) else {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(empleado_id),
                json!({ "vigente_desde": desde.to_string() }),
                permiso::HORARIOS_GESTIONAR,
            )
            .await);
        };
        if fila.estado != EstadoEmpleado::Alta.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "el empleado está de baja: no se le puede cambiar el horario".into(),
            ));
        }
        if desde < hoy() {
            return Err(ErrorNucleo::validacion(
                "vigente_desde",
                "el horario nuevo empieza hoy o más adelante; el pasado no se reescribe",
            ));
        }
        let entrada: Vec<(u8, &str, &str)> = turnos
            .iter()
            .map(|t| (t.dia_semana, t.hora_inicio, t.hora_fin))
            .collect();
        let horario = dominio::horario(&entrada)?;
        let antes = repo::turnos_vigentes(&mut tx, &[empleado_id], desde).await?;
        repo::cambiar_horario(&mut tx, empleado_id, desde, &horario, actor.usuario_id).await?;
        let texto = |t: &[Turno]| {
            t.iter()
                .map(|t| {
                    json!({
                        "dia_semana": t.dia_semana,
                        "hora_inicio": t.hora_inicio.format("%H:%M").to_string(),
                        "hora_fin": t.hora_fin.format("%H:%M").to_string(),
                    })
                })
                .collect::<Vec<_>>()
        };
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(empleado_id)
                .con_departamento(Some(fila.departamento_id))
                .con_antes(json!({ "turnos": texto(&turnos_de(&antes, empleado_id)) }))
                .con_despues(json!({
                    "vigente_desde": desde.to_string(),
                    "turnos": texto(&horario),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Calendario de vacaciones y ausencias aprobadas de un periodo de hasta un trimestre
    /// (permiso `rrhh.horarios_ver`): administración, de todos; un jefe, de su departamento. No
    /// enseña el tipo de las ausencias que no son vacaciones (P-05).
    pub async fn calendario(
        &self,
        actor: &Sujeto,
        departamento: Option<&str>,
        desde: NaiveDate,
        hasta: NaiveDate,
    ) -> Resultado<Vec<AusenciaEnCalendario>> {
        if hasta < desde {
            return Err(ErrorNucleo::validacion(
                "hasta",
                "no puede ser anterior a la fecha de inicio",
            ));
        }
        if (hasta - desde).num_days() >= DIAS_MAXIMOS_CALENDARIO {
            return Err(ErrorNucleo::validacion(
                "hasta",
                format!("el calendario abarca como mucho {DIAS_MAXIMOS_CALENDARIO} días"),
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        let alcance = matriz.alcance(actor, permiso::HORARIOS_VER);
        if alcance == Alcance::Ninguno {
            return Err(sin_permiso(permiso::HORARIOS_VER));
        }
        let departamentos = Departamentos::leer(&mut conexion).await?;
        let ids = departamentos_pedidos(&departamentos, &alcance, departamento)?;
        let filas =
            repo::ausencias_aprobadas_en(&mut conexion, ids.as_deref(), desde, hasta).await?;
        Ok(filas
            .into_iter()
            .map(|a| {
                let tipo = TipoAusencia::desde_texto(&a.tipo).unwrap_or(TipoAusencia::Otro);
                AusenciaEnCalendario {
                    dias_laborables: dominio::dias_laborables(
                        a.desde.max(desde),
                        a.hasta.min(hasta),
                    ),
                    departamento: departamentos
                        .codigo(a.departamento_id)
                        .unwrap_or_default()
                        .to_string(),
                    empleado_id: a.empleado_id,
                    codigo: a.empleado_codigo,
                    nombre: a.empleado_nombre,
                    apellidos: a.empleado_apellidos,
                    desde: a.desde,
                    hasta: a.hasta,
                    tipo: tipo.en_calendario(),
                }
            })
            .collect())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use chrono::NaiveTime;

    #[test]
    fn el_horario_se_monta_por_empleado() {
        let t = |h: u32| NaiveTime::from_hms_opt(h, 0, 0).expect("hora");
        let dia = NaiveDate::from_ymd_opt(2026, 12, 1).expect("fecha");
        let filas = vec![
            FilaTurno {
                empleado_id: 1,
                dia_semana: 1,
                hora_inicio: t(8),
                hora_fin: t(15),
                vigente_desde: dia,
                vigente_hasta: None,
            },
            FilaTurno {
                empleado_id: 2,
                dia_semana: 1,
                hora_inicio: t(9),
                hora_fin: t(14),
                vigente_desde: dia,
                vigente_hasta: None,
            },
        ];
        let turnos = turnos_de(&filas, 1);
        assert_eq!(turnos.len(), 1);
        assert_eq!(dominio::minutos_semanales(&turnos), 7 * 60);
    }
}
