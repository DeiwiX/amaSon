//! Vacaciones, permisos y bajas (RF-118; PI-101; P-05; decisión del 16 dic 2026).
//!
//! - Cada empleado pide sus vacaciones y permisos desde la aplicación
//!   (`rrhh.mis_ausencias_solicitar`, añadido a la matriz el 16 dic 2026 por decisión del Product
//!   Owner). La petición queda «solicitada» y avisa a quien puede aprobarla; mientras no se
//!   resuelva, el empleado puede retirarla.
//! - Administración (`rrhh.ausencias_gestionar`, sensible) las aprueba o las rechaza, y también
//!   registra directamente las que no pide el empleado (una baja médica, por ejemplo), que quedan
//!   aprobadas. El empleado recibe un aviso en cada caso.
//! - Consultar las ausencias con su tipo es sensible (`rrhh.ausencias_ver`): la consulta queda en
//!   la auditoría (P-05). La baja médica solo guarda tipo y fechas, nunca el motivo (PI-112).
//! - Un empleado no puede tener dos ausencias no rechazadas que se pisen.

use chrono::{NaiveDate, NaiveDateTime};
use ident::interfaz;
use ident::permisos::{Alcance, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, EstadoAusencia, EstadoEmpleado, TipoAusencia};
use crate::empleados::no_encontrado;
use crate::repositorio::{self as repo, DatosAusencia, FilaAusencia, FiltroAusencias};
use crate::servicio::{
    Departamentos, Pagina, ServicioRrhh, denegar, permitido, sin_permiso, validar_paginacion,
};
use crate::{CODIGO, permiso};

pub(crate) const ENTIDAD: &str = "rrhh_ausencia";

/// Suceso de los avisos de una petición nueva.
pub const EVENTO_SOLICITADA: &str = "rrhh.ausencia_solicitada";

/// Suceso de los avisos de una petición resuelta o de una ausencia registrada.
pub const EVENTO_RESUELTA: &str = "rrhh.ausencia_resuelta";

/// Datos de una ausencia que registra administración.
#[derive(Debug, Clone, Copy)]
pub struct NuevaAusencia {
    pub empleado_id: u64,
    pub tipo: TipoAusencia,
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
}

/// Filtros y página del listado de ausencias.
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub empleado_id: Option<u64>,
    /// Código del departamento.
    pub departamento: Option<&'a str>,
    pub estado: Option<EstadoAusencia>,
    /// Ausencias que tocan el periodo `[desde, hasta]`.
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListado<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            empleado_id: None,
            departamento: None,
            estado: None,
            desde: None,
            hasta: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Una ausencia, con el empleado al que pertenece.
#[derive(Debug, Clone)]
pub struct Ausencia {
    pub id: u64,
    pub empleado_id: u64,
    pub empleado_codigo: String,
    pub empleado_nombre: String,
    pub empleado_apellidos: String,
    /// Código del departamento del empleado.
    pub departamento: String,
    pub tipo: String,
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
    /// `solicitada`, `aprobada` o `rechazada`.
    pub estado: String,
    /// Quien la aprobó o la rechazó.
    pub resuelta_por: Option<u64>,
    /// Días de lunes a viernes del periodo (orientativo: sin festivos).
    pub dias_laborables: u32,
    pub registrada_en: NaiveDateTime,
    /// `true` si la pidió el propio empleado.
    pub pedida_por_el_empleado: bool,
}

pub(crate) fn ausencia(a: FilaAusencia, departamentos: &Departamentos) -> Ausencia {
    Ausencia {
        departamento: departamentos
            .codigo(a.departamento_id)
            .unwrap_or_default()
            .to_string(),
        dias_laborables: dominio::dias_laborables(a.desde, a.hasta),
        pedida_por_el_empleado: a.creado_por.is_some() && a.creado_por == a.empleado_usuario_id,
        id: a.id,
        empleado_id: a.empleado_id,
        empleado_codigo: a.empleado_codigo,
        empleado_nombre: a.empleado_nombre,
        empleado_apellidos: a.empleado_apellidos,
        tipo: a.tipo,
        desde: a.desde,
        hasta: a.hasta,
        estado: a.estado,
        resuelta_por: a.aprobada_por,
        registrada_en: a.creado_en,
    }
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("ausencia".into())
}

fn solapada() -> ErrorNucleo {
    ErrorNucleo::Conflicto(
        "el empleado ya tiene una ausencia pedida o aprobada en esas fechas".into(),
    )
}

fn periodo_texto(desde: NaiveDate, hasta: NaiveDate) -> String {
    let f = |d: NaiveDate| d.format("%d/%m/%Y").to_string();
    if desde == hasta {
        format!("el {}", f(desde))
    } else {
        format!("del {} al {}", f(desde), f(hasta))
    }
}

/// Deja un aviso al empleado, si tiene cuenta activa.
async fn avisar_al_empleado(
    conexion: &mut sqlx::MySqlConnection,
    usuario: Option<u64>,
    ausencia_id: u64,
    titulo: &str,
    cuerpo: &str,
    actor: u64,
) -> Resultado<Vec<u64>> {
    let Some(usuario) = usuario else {
        return Ok(Vec::new());
    };
    if !interfaz::usuario_activo(conexion, usuario).await? {
        return Ok(Vec::new());
    }
    let aviso = notif::interfaz::NuevoAviso::new(EVENTO_RESUELTA, titulo)
        .con_cuerpo(cuerpo)
        .sobre(ENTIDAD, ausencia_id)
        .por(actor);
    notif::interfaz::avisar(
        conexion,
        &notif::interfaz::Destino::Usuario(usuario),
        &aviso,
    )
    .await?;
    Ok(vec![usuario])
}

impl ServicioRrhh {
    /// Lista las ausencias con su tipo (permiso sensible `rrhh.ausencias_ver`). La consulta queda
    /// en la auditoría (P-05).
    pub async fn listar_ausencias(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<Ausencia>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_AUSENCIAS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        if let (Some(d), Some(h)) = (filtro.desde, filtro.hasta)
            && h < d
        {
            return Err(ErrorNucleo::validacion(
                "hasta",
                "no puede ser anterior a la fecha de inicio",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let alcance = matriz.alcance(actor, permiso::AUSENCIAS_VER);
        if alcance == Alcance::Ninguno {
            return Err(sin_permiso(permiso::AUSENCIAS_VER));
        }
        let departamentos = Departamentos::leer(&mut tx).await?;
        let mut ids = departamentos.ids_del_alcance(&alcance);
        if let Some(codigo) = filtro.departamento.map(str::trim).filter(|t| !t.is_empty()) {
            let id = departamentos.id_de_alta(codigo).ok_or_else(|| {
                ErrorNucleo::validacion("departamento", "no es un departamento de alta")
            })?;
            ids = Some(match ids {
                None => vec![id],
                Some(v) => v.into_iter().filter(|d| *d == id).collect(),
            });
        }
        let (filas, total) = repo::listar_ausencias(
            &mut tx,
            &FiltroAusencias {
                orden,
                empleado_id: filtro.empleado_id,
                departamentos: ids.as_deref(),
                estado: filtro.estado.map(EstadoAusencia::como_texto),
                desde: filtro.desde,
                hasta: filtro.hasta,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let mut apunte = Apunte::new(CODIGO, Accion::Consulta, ENTIDAD)
            .con_usuario(actor.usuario_id)
            .con_despues(json!({
                "empleado_id": filtro.empleado_id,
                "departamento": filtro.departamento,
                "estado": filtro.estado.map(EstadoAusencia::como_texto),
                "desde": filtro.desde.map(|d| d.to_string()),
                "hasta": filtro.hasta.map(|d| d.to_string()),
                "resultados": filas.len(),
            }));
        if let Some(e) = filtro.empleado_id {
            apunte = apunte.con_entidad_id(e);
        }
        auditoria::registrar(&mut tx, &apunte).await?;
        tx.commit().await?;
        Ok(Pagina {
            datos: filas
                .into_iter()
                .map(|a| ausencia(a, &departamentos))
                .collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Registra una ausencia ya aprobada de cualquier empleado de alta (permiso sensible
    /// `rrhh.ausencias_gestionar`). Avisa al empleado. Devuelve su identificador y a quién se ha
    /// avisado.
    pub async fn registrar_ausencia(
        &self,
        actor: &Sujeto,
        datos: &NuevaAusencia,
    ) -> Resultado<(u64, Vec<u64>)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let fila = repo::empleado_por_id(&mut tx, datos.empleado_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::AUSENCIAS_GESTIONAR,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "empleado_id": datos.empleado_id }),
                permiso::AUSENCIAS_GESTIONAR,
            )
            .await);
        }
        if fila.estado != EstadoEmpleado::Alta.como_texto() {
            return Err(ErrorNucleo::Conflicto("el empleado está de baja".into()));
        }
        dominio::periodo_ausencia(datos.desde, datos.hasta)?;
        if repo::ausencia_solapada(&mut tx, fila.id, datos.desde, datos.hasta, None).await? {
            return Err(solapada());
        }
        let id = repo::crear_ausencia(
            &mut tx,
            &DatosAusencia {
                empleado_id: fila.id,
                tipo: datos.tipo.como_texto(),
                desde: datos.desde,
                hasta: datos.hasta,
                estado: EstadoAusencia::Aprobada.como_texto(),
                aprobada_por: Some(actor.usuario_id),
            },
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(Some(fila.departamento_id))
                .con_despues(json!({
                    "empleado_id": fila.id,
                    "tipo": datos.tipo.como_texto(),
                    "desde": datos.desde.to_string(),
                    "hasta": datos.hasta.to_string(),
                    "estado": "aprobada",
                })),
        )
        .await?;
        let titulo = format!(
            "Se ha registrado una ausencia tuya: {}",
            datos.tipo.nombre()
        );
        let cuerpo = format!(
            "Administración ha registrado una ausencia tuya ({}) {}.",
            datos.tipo.nombre(),
            periodo_texto(datos.desde, datos.hasta)
        );
        let avisados = avisar_al_empleado(
            &mut tx,
            fila.usuario_id,
            id,
            &titulo,
            &cuerpo,
            actor.usuario_id,
        )
        .await?;
        tx.commit().await?;
        Ok((id, avisados))
    }

    /// Aprueba o rechaza una petición pendiente (permiso sensible `rrhh.ausencias_gestionar`).
    /// Avisa al empleado. Devuelve a quién se ha avisado.
    pub async fn resolver_ausencia(
        &self,
        actor: &Sujeto,
        ausencia_id: u64,
        aprobar: bool,
    ) -> Resultado<Vec<u64>> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let fila = repo::ausencia_por_id(&mut tx, ausencia_id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::AUSENCIAS_GESTIONAR,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(ausencia_id),
                json!({ "aprobar": aprobar }),
                permiso::AUSENCIAS_GESTIONAR,
            )
            .await);
        }
        if fila.estado != EstadoAusencia::Solicitada.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "la petición ya está resuelta".into(),
            ));
        }
        // Nadie aprueba ni rechaza sus propias peticiones: queda para otra persona (QA-61).
        if fila.empleado_usuario_id == Some(actor.usuario_id) {
            return Err(ErrorNucleo::Conflicto(
                "no puedes resolver tus propias peticiones de ausencia".into(),
            ));
        }
        let nuevo = if aprobar {
            EstadoAusencia::Aprobada
        } else {
            EstadoAusencia::Rechazada
        };
        repo::resolver_ausencia(&mut tx, ausencia_id, nuevo.como_texto(), actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(ausencia_id)
                .con_departamento(Some(fila.departamento_id))
                .con_antes(json!({ "estado": fila.estado }))
                .con_despues(json!({ "estado": nuevo.como_texto() })),
        )
        .await?;
        let tipo = TipoAusencia::desde_texto(&fila.tipo).unwrap_or(TipoAusencia::Otro);
        let palabra = if aprobar { "aprobada" } else { "rechazada" };
        let titulo = format!("Petición de {} {palabra}", tipo.nombre());
        let cuerpo = format!(
            "Tu petición de {} {} ha sido {palabra}.",
            tipo.nombre(),
            periodo_texto(fila.desde, fila.hasta)
        );
        let avisados = avisar_al_empleado(
            &mut tx,
            fila.empleado_usuario_id,
            ausencia_id,
            &titulo,
            &cuerpo,
            actor.usuario_id,
        )
        .await?;
        tx.commit().await?;
        Ok(avisados)
    }

    /// Anula una ausencia registrada por error (permiso sensible `rrhh.ausencias_gestionar`).
    /// Queda en la auditoría con sus datos.
    pub async fn anular_ausencia(&self, actor: &Sujeto, ausencia_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let fila = repo::ausencia_por_id(&mut tx, ausencia_id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::AUSENCIAS_GESTIONAR,
            departamentos.codigo(fila.departamento_id),
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(ausencia_id),
                json!({}),
                permiso::AUSENCIAS_GESTIONAR,
            )
            .await);
        }
        repo::eliminar_ausencia(&mut tx, ausencia_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(ausencia_id)
                .con_departamento(Some(fila.departamento_id))
                .con_antes(json!({
                    "empleado_id": fila.empleado_id,
                    "tipo": fila.tipo,
                    "desde": fila.desde.to_string(),
                    "hasta": fila.hasta.to_string(),
                    "estado": fila.estado,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// El empleado pide unas vacaciones o un permiso para sí (permiso
    /// `rrhh.mis_ausencias_solicitar`). Avisa a quien puede aprobarla. Devuelve su identificador
    /// y a quién se ha avisado.
    pub async fn solicitar_ausencia(
        &self,
        actor: &Sujeto,
        tipo: TipoAusencia,
        desde: NaiveDate,
        hasta: NaiveDate,
    ) -> Resultado<(u64, Vec<u64>)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_AUSENCIAS_SOLICITAR, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "propia": true }),
                permiso::MIS_AUSENCIAS_SOLICITAR,
            )
            .await);
        }
        // La ficha se bloquea, como en `registrar_ausencia`: dos peticiones a la vez del mismo
        // empleado se comprueban una detrás de otra y no se solapan (QA-62).
        let enlazada = repo::empleado_de_usuario(&mut tx, actor.usuario_id).await?;
        let fila = match enlazada {
            Some(f) => repo::empleado_por_id(&mut tx, f.id, true).await?,
            None => None,
        }
        .filter(|f| f.estado == EstadoEmpleado::Alta.como_texto())
        .ok_or_else(|| {
            ErrorNucleo::NoEncontrado("ficha de empleado enlazada a tu cuenta".into())
        })?;
        dominio::periodo_ausencia(desde, hasta)?;
        if desde < chrono::Utc::now().date_naive() {
            return Err(ErrorNucleo::validacion(
                "desde",
                "solo se pueden pedir fechas de hoy en adelante",
            ));
        }
        if repo::ausencia_solapada(&mut tx, fila.id, desde, hasta, None).await? {
            return Err(solapada());
        }
        let id = repo::crear_ausencia(
            &mut tx,
            &DatosAusencia {
                empleado_id: fila.id,
                tipo: tipo.como_texto(),
                desde,
                hasta,
                estado: EstadoAusencia::Solicitada.como_texto(),
                aprobada_por: None,
            },
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(Some(fila.departamento_id))
                .con_despues(json!({
                    "empleado_id": fila.id,
                    "tipo": tipo.como_texto(),
                    "desde": desde.to_string(),
                    "hasta": hasta.to_string(),
                    "estado": "solicitada",
                })),
        )
        .await?;
        let departamentos = Departamentos::leer(&mut tx).await?;
        // A quien aprueba se le dice solo «ausencia» si no son vacaciones: el tipo es sensible y
        // lo verá en la pantalla con su permiso (P-05).
        let titulo = format!(
            "{} {} pide {}",
            fila.nombre,
            fila.apellidos,
            if tipo == TipoAusencia::Vacaciones {
                "vacaciones"
            } else {
                "una ausencia"
            }
        );
        let cuerpo = format!(
            "Petición {} pendiente de aprobar.",
            periodo_texto(desde, hasta)
        );
        let aviso = notif::interfaz::NuevoAviso::new(EVENTO_SOLICITADA, &titulo)
            .con_cuerpo(&cuerpo)
            .sobre(ENTIDAD, id)
            .por(actor.usuario_id);
        let mut avisados = interfaz::usuarios_con_permiso(
            &mut tx,
            permiso::AUSENCIAS_GESTIONAR,
            departamentos.codigo(fila.departamento_id),
        )
        .await?;
        avisados.retain(|u| *u != actor.usuario_id);
        notif::interfaz::avisar_a_usuarios(&mut tx, &avisados, &aviso).await?;
        tx.commit().await?;
        Ok((id, avisados))
    }

    /// El empleado retira una petición suya que aún no está resuelta (permiso
    /// `rrhh.mis_ausencias_solicitar`).
    pub async fn retirar_solicitud(&self, actor: &Sujeto, ausencia_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_AUSENCIAS_SOLICITAR, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(ausencia_id),
                json!({ "propia": true }),
                permiso::MIS_AUSENCIAS_SOLICITAR,
            )
            .await);
        }
        let fila = repo::ausencia_por_id(&mut tx, ausencia_id, true)
            .await?
            .filter(|a| a.empleado_usuario_id == Some(actor.usuario_id))
            .ok_or_else(no_encontrada)?;
        if fila.estado != EstadoAusencia::Solicitada.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "la petición ya está resuelta: pide a administración que la cambie".into(),
            ));
        }
        repo::eliminar_ausencia(&mut tx, ausencia_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(ausencia_id)
                .con_departamento(Some(fila.departamento_id))
                .con_antes(json!({
                    "tipo": fila.tipo,
                    "desde": fila.desde.to_string(),
                    "hasta": fila.hasta.to_string(),
                    "estado": fila.estado,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
