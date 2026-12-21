//! Asignación de vehículos a repartidores (RF-36; RN-01).
//!
//! - Solo se asigna a empleados de alta que reparten y tienen permiso de conducir (lo dice
//!   `rrhh`, que ya exige el permiso a todo repartidor, RN-01).
//! - Un vehículo de baja o en el taller no se asigna.
//! - Ni el vehículo ni el repartidor pueden tener dos asignaciones que se solapen; en la base de
//!   datos, además, un disparador impide los solapes por vehículo.
//! - Si el repartidor tiene una ausencia aprobada el día que empieza la asignación, se asigna
//!   igual pero se avisa a quien asigna: decide una persona (RN-16).
//! - El repartidor recibe un aviso interno con el vehículo que se le ha asignado.
//! - Terminar una asignación que aún no ha empezado la borra; si ya ha empezado, la cierra en ese
//!   momento y queda en el historial.

use chrono::{NaiveDateTime, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};

use crate::dominio::{Estado, Situacion};
use crate::permiso;
use crate::repositorio::{self as repo, FilaAsignacion, FiltroAsignaciones};
use crate::servicio::{Contexto, Pagina, ServicioFlota, denegar, validar_paginacion};
use crate::vehiculos::{Conductor, conductores, no_encontrado as vehiculo_no_encontrado};

const ENTIDAD: &str = "flota_asignacion";
/// Evento del aviso al repartidor.
pub const EVENTO_ASIGNADO: &str = "flota.vehiculo_asignado";

/// Datos de una asignación nueva.
#[derive(Debug, Clone)]
pub struct NuevaAsignacion {
    pub vehiculo_id: u64,
    pub empleado_id: u64,
    /// Sin indicar, ahora (UTC).
    pub desde: Option<NaiveDateTime>,
    /// Sin indicar, hasta que se termine a mano.
    pub hasta: Option<NaiveDateTime>,
}

/// Resultado de asignar.
#[derive(Debug, Clone)]
pub struct Asignada {
    pub id: u64,
    /// El repartidor tiene una ausencia aprobada el día que empieza.
    pub repartidor_ausente: bool,
    /// Cuentas avisadas, para anunciarlo por el canal de eventos.
    pub avisados: Vec<u64>,
}

/// Filtros y página del listado.
#[derive(Debug, Clone)]
pub struct FiltroListado {
    pub orden: Option<String>,
    pub vehiculo_id: Option<u64>,
    pub empleado_id: Option<u64>,
    /// Solo las vigentes y las futuras.
    pub sin_terminar: bool,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListado {
    fn default() -> Self {
        Self {
            orden: None,
            vehiculo_id: None,
            empleado_id: None,
            sin_terminar: false,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Asignación tal como se muestra.
#[derive(Debug, Clone)]
pub struct Asignacion {
    pub id: u64,
    pub vehiculo_id: u64,
    pub matricula: String,
    pub empleado: Conductor,
    pub desde: NaiveDateTime,
    pub hasta: Option<NaiveDateTime>,
    /// `vigente`, `futura` o `terminada`.
    pub situacion: &'static str,
}

/// Repartidor que se puede elegir al asignar.
#[derive(Debug, Clone)]
pub struct Repartidor {
    pub empleado_id: u64,
    pub codigo: String,
    pub nombre: String,
    pub permiso_conducir: Option<String>,
    /// Tiene una ausencia aprobada hoy.
    pub ausente_hoy: bool,
    /// Matrícula del vehículo que lleva ahora, si lleva alguno.
    pub vehiculo_actual: Option<String>,
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("asignación".into())
}

pub(crate) fn situacion(
    desde: NaiveDateTime,
    hasta: Option<NaiveDateTime>,
    ahora: NaiveDateTime,
) -> &'static str {
    if desde > ahora {
        "futura"
    } else if hasta.is_some_and(|h| h <= ahora) {
        "terminada"
    } else {
        "vigente"
    }
}

pub(crate) fn asignacion(
    f: FilaAsignacion,
    quien: &std::collections::HashMap<u64, Conductor>,
    ahora: NaiveDateTime,
) -> Asignacion {
    Asignacion {
        empleado: quien.get(&f.empleado_id).cloned().unwrap_or(Conductor {
            empleado_id: f.empleado_id,
            codigo: String::new(),
            nombre: String::new(),
        }),
        situacion: situacion(f.desde, f.hasta, ahora),
        id: f.id,
        vehiculo_id: f.vehiculo_id,
        matricula: f.matricula,
        desde: f.desde,
        hasta: f.hasta,
    }
}

impl ServicioFlota {
    /// Asignaciones, de la más reciente a la más antigua (permiso `flota.vehiculos_ver`).
    pub async fn listar_asignaciones(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado,
    ) -> Resultado<Pagina<Asignacion>> {
        let orden = Orden::analizar(filtro.orden.as_deref(), repo::ORDEN_ASIGNACIONES)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::VEHICULOS_VER)? {
            return Ok(Pagina {
                datos: Vec::new(),
                pagina: filtro.pagina,
                tam: filtro.tam,
                total: 0,
            });
        }
        let ahora = Utc::now().naive_utc();
        let (filas, total) = repo::listar_asignaciones(
            &mut conexion,
            &FiltroAsignaciones {
                orden,
                vehiculo_id: filtro.vehiculo_id,
                empleado_id: filtro.empleado_id,
                sin_terminar_en: filtro.sin_terminar.then_some(ahora),
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
                ..Default::default()
            },
        )
        .await?;
        let ids: Vec<u64> = filas.iter().map(|f| f.empleado_id).collect();
        let quien = conductores(&mut conexion, ids).await?;
        Ok(Pagina {
            datos: filas
                .into_iter()
                .map(|f| asignacion(f, &quien, ahora))
                .collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Repartidores de alta para elegir al asignar, con su ausencia de hoy y el vehículo que
    /// llevan (permiso `flota.asignaciones_gestionar`).
    pub async fn repartidores(&self, actor: &Sujeto) -> Resultado<Vec<Repartidor>> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::ASIGNACIONES_GESTIONAR)? {
            return Ok(Vec::new());
        }
        let ahora = Utc::now().naive_utc();
        let hoy = ahora.date();
        let mut lista = Vec::new();
        for e in rrhh::interfaz::repartidores_de_alta(&mut conexion).await? {
            let ausente_hoy = rrhh::interfaz::esta_ausente(&mut conexion, e.id, hoy).await?;
            let (vigentes, _) = repo::listar_asignaciones(
                &mut conexion,
                &FiltroAsignaciones {
                    empleado_id: Some(e.id),
                    sin_terminar_en: Some(ahora),
                    empezadas_en: Some(ahora),
                    limite: 1,
                    ..Default::default()
                },
            )
            .await?;
            let vehiculo_actual = vigentes
                .into_iter()
                .find(|a| a.desde <= ahora)
                .map(|a| a.matricula);
            lista.push(Repartidor {
                empleado_id: e.id,
                codigo: e.codigo,
                nombre: e.nombre_completo,
                permiso_conducir: e.permiso_conducir,
                ausente_hoy,
                vehiculo_actual,
            });
        }
        Ok(lista)
    }

    /// Asigna un vehículo a un repartidor (permiso `flota.asignaciones_gestionar`; RF-36).
    pub async fn asignar_vehiculo(
        &self,
        actor: &Sujeto,
        datos: &NuevaAsignacion,
    ) -> Resultado<Asignada> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::ASIGNACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "vehiculo_id": datos.vehiculo_id, "empleado_id": datos.empleado_id }),
                permiso::ASIGNACIONES_GESTIONAR,
            )
            .await);
        }
        let vehiculo = repo::vehiculo_por_id(&mut tx, datos.vehiculo_id, true)
            .await?
            .ok_or_else(vehiculo_no_encontrado)?;
        if vehiculo.estado == Estado::Baja.como_texto() {
            return Err(ErrorNucleo::Conflicto("el vehículo está de baja".into()));
        }
        if vehiculo.situacion == Situacion::EnTaller.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "el vehículo está en el taller: registra la salida antes de asignarlo".into(),
            ));
        }
        let empleado = rrhh::interfaz::empleado(&mut tx, datos.empleado_id)
            .await?
            .ok_or_else(|| ErrorNucleo::validacion("empleado_id", "no existe ese empleado"))?;
        if !empleado.de_alta || !empleado.es_repartidor {
            return Err(ErrorNucleo::validacion(
                "empleado_id",
                "solo se asignan vehículos a repartidores de alta",
            ));
        }
        if empleado.permiso_conducir.is_none() {
            return Err(ErrorNucleo::validacion(
                "empleado_id",
                "el repartidor no tiene permiso de conducir en su ficha (RN-01)",
            ));
        }
        let ahora = Utc::now().naive_utc();
        let desde = datos.desde.unwrap_or(ahora);
        if datos.hasta.is_some_and(|h| h <= desde) {
            return Err(ErrorNucleo::validacion(
                "hasta",
                "debe ser posterior al inicio",
            ));
        }
        if let Some(con) = repo::solape(
            &mut tx,
            datos.vehiculo_id,
            datos.empleado_id,
            desde,
            datos.hasta,
            None,
        )
        .await?
        {
            return Err(ErrorNucleo::Conflicto(if con == "vehiculo" {
                "el vehículo ya está asignado en ese periodo".into()
            } else {
                "el repartidor ya lleva otro vehículo en ese periodo".into()
            }));
        }
        let id = repo::crear_asignacion(
            &mut tx,
            datos.vehiculo_id,
            datos.empleado_id,
            desde,
            datos.hasta,
            actor.usuario_id,
        )
        .await?;
        let repartidor_ausente =
            rrhh::interfaz::esta_ausente(&mut tx, datos.empleado_id, desde.date()).await?;
        let mut avisados = Vec::new();
        if let Some(usuario) = empleado.usuario_id {
            let titulo = format!("Te han asignado el vehículo {}", vehiculo.matricula);
            let cuerpo = format!(
                "Desde el {} (hora UTC){}.",
                desde.format("%d/%m/%Y %H:%M"),
                datos
                    .hasta
                    .map(|h| format!(" hasta el {}", h.format("%d/%m/%Y %H:%M")))
                    .unwrap_or_default()
            );
            let aviso = notif::interfaz::NuevoAviso::new(EVENTO_ASIGNADO, &titulo)
                .con_cuerpo(&cuerpo)
                .sobre("flota_vehiculo", datos.vehiculo_id)
                .por(actor.usuario_id);
            avisados = notif::interfaz::avisar_a_usuarios(&mut tx, &[usuario], &aviso)
                .await
                .map(|_| vec![usuario])?;
        }
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Alta, ENTIDAD, id)
                .con_despues(json!({
                    "vehiculo_id": datos.vehiculo_id,
                    "matricula": vehiculo.matricula,
                    "empleado_id": datos.empleado_id,
                    "desde": desde,
                    "hasta": datos.hasta,
                    "repartidor_ausente": repartidor_ausente,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(Asignada {
            id,
            repartidor_ausente,
            avisados,
        })
    }

    /// Termina una asignación (permiso `flota.asignaciones_gestionar`). Si aún no ha empezado,
    /// se borra; si ya ha empezado, se cierra ahora.
    pub async fn terminar_asignacion(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::ASIGNACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                Value::Null,
                permiso::ASIGNACIONES_GESTIONAR,
            )
            .await);
        }
        let fila = repo::asignacion_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let ahora = Utc::now().naive_utc();
        let antes = json!({ "desde": fila.desde, "hasta": fila.hasta });
        let accion = match situacion(fila.desde, fila.hasta, ahora) {
            "terminada" => {
                return Err(ErrorNucleo::Conflicto(
                    "la asignación ya ha terminado".into(),
                ));
            }
            "futura" => {
                repo::borrar_asignacion(&mut tx, id).await?;
                Accion::Eliminacion
            }
            _ => {
                repo::terminar_asignacion(&mut tx, id, ahora, actor.usuario_id).await?;
                Accion::Modificacion
            }
        };
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, accion, ENTIDAD, id)
                .con_antes(antes)
                .con_despues(json!({ "hasta": ahora, "vehiculo_id": fila.vehiculo_id })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_situacion_depende_de_ahora() {
        let t = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").expect("fecha");
        let ahora = t("2026-12-16 12:00");
        assert_eq!(situacion(t("2026-12-17 08:00"), None, ahora), "futura");
        assert_eq!(situacion(t("2026-12-16 08:00"), None, ahora), "vigente");
        assert_eq!(
            situacion(t("2026-12-15 08:00"), Some(t("2026-12-16 11:00")), ahora),
            "terminada"
        );
    }
}

/// Casos del plan de pruebas de flota (T-FLO-A05).
#[cfg(test)]
mod casos_qa {
    use super::*;

    // T-FLO-A05 · RF-36: la asignación está vigente en [desde, hasta).
    #[test]
    fn rf36_la_asignacion_esta_vigente_desde_el_inicio_hasta_el_fin() {
        let t = |s: &str| NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").expect("fecha");
        let desde = t("2026-12-18 08:00");
        let hasta = Some(t("2026-12-18 15:00"));
        assert_eq!(situacion(desde, hasta, t("2026-12-18 07:59")), "futura");
        assert_eq!(situacion(desde, hasta, desde), "vigente", "inicio exacto");
        assert_eq!(
            situacion(desde, hasta, t("2026-12-18 15:00")),
            "terminada",
            "fin exacto"
        );
        assert_eq!(
            situacion(desde, None, t("2030-01-01 00:00")),
            "vigente",
            "sin fin"
        );
    }
}
