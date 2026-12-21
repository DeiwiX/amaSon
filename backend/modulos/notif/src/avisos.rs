//! Los avisos de cada usuario: consultarlos, marcarlos como leídos y confirmarlos (PI-77).
//!
//! Cada usuario ve **solo los suyos** (permiso `notif.mis_avisos_ver`, «Lo suyo» en la matriz):
//! un aviso de otra persona responde como si no existiera. Nada se borra (RNF-08).
//!
//! Los avisos que piden confirmación (cancelaciones en reparto y cambios de ruta, RF-55 y
//! PI-107) no se dan por leídos con «marcar todos como leídos»: hay que confirmarlos uno a uno, y
//! la confirmación queda en la auditoría.
//!
//! Tiempo real (RNF-12): el canal WebSocket `/api/v1/eventos` (ADR-0010) envía cada aviso nuevo y
//! el resumen cuando cambia, con [`ServicioNotif::avisos_nuevos`] y [`ServicioNotif::mi_resumen`].

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::CODIGO;
use crate::dominio::{MAXIMO_CODIGO, Prioridad};
use crate::repositorio::{self as repo, FiltroAvisos};
use crate::servicio::{
    Aviso, ENTIDAD, Pagina, ServicioNotif, denegar, puede_ver_los_suyos, sin_permiso,
    validar_paginacion,
};

/// Filtros y página de los avisos propios.
#[derive(Debug, Clone)]
pub struct FiltroMisAvisos<'a> {
    pub orden: Option<&'a str>,
    pub solo_no_leidos: bool,
    /// Solo los que esperan confirmación.
    pub solo_sin_confirmar: bool,
    pub prioridad: Option<Prioridad>,
    /// Eventos que empiezan por este texto: `envios.` para todos los de envíos.
    pub evento: Option<&'a str>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::servicio::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroMisAvisos<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            solo_no_leidos: false,
            solo_sin_confirmar: false,
            prioridad: None,
            evento: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Recuento de los avisos propios, para el globo de la campana y el aviso en tiempo real.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Resumen {
    pub no_leidos: u64,
    /// Críticos sin leer: la aplicación los muestra en cuanto llegan (RNF-12).
    pub criticos_no_leidos: u64,
    /// Pendientes de confirmar (RF-55, PI-107).
    pub sin_confirmar: u64,
    /// Identificador del aviso más reciente: si cambia, hay avisos nuevos.
    pub ultimo_id: Option<u64>,
}

impl ServicioNotif {
    /// Avisos del usuario, del más reciente al más antiguo.
    pub async fn mis_avisos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroMisAvisos<'_>,
    ) -> Resultado<Pagina<Aviso>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_AVISOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let evento = match filtro.evento.map(str::trim) {
            None | Some("") => None,
            Some(e) if e.len() > MAXIMO_CODIGO => {
                return Err(ErrorNucleo::validacion(
                    "evento",
                    format!("admite como mucho {MAXIMO_CODIGO} caracteres"),
                ));
            }
            Some(e) => Some(e),
        };
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !puede_ver_los_suyos(&matriz, actor) {
            return Err(sin_permiso());
        }
        let (filas, total) = repo::avisos_de_usuario(
            &mut conexion,
            actor.usuario_id,
            &FiltroAvisos {
                orden,
                solo_no_leidos: filtro.solo_no_leidos,
                solo_sin_confirmar: filtro.solo_sin_confirmar,
                prioridad: filtro.prioridad.map(Prioridad::como_texto),
                evento,
            },
            filtro.pagina,
            filtro.tam,
        )
        .await?;
        Ok(Pagina {
            datos: filas.into_iter().map(Into::into).collect(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Cuántos avisos tiene el usuario sin leer, críticos y sin confirmar.
    pub async fn mi_resumen(&self, actor: &Sujeto) -> Resultado<Resumen> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !puede_ver_los_suyos(&matriz, actor) {
            return Err(sin_permiso());
        }
        let r = repo::resumen(&mut conexion, actor.usuario_id).await?;
        let n = |v: i64| u64::try_from(v).unwrap_or(0);
        Ok(Resumen {
            no_leidos: n(r.no_leidos),
            criticos_no_leidos: n(r.criticos_no_leidos),
            sin_confirmar: n(r.sin_confirmar),
            ultimo_id: r.ultimo_id,
        })
    }

    /// Un aviso del usuario. Consultarlo no lo marca como leído.
    pub async fn mi_aviso(&self, actor: &Sujeto, id: u64) -> Resultado<Aviso> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !puede_ver_los_suyos(&matriz, actor) {
            return Err(sin_permiso());
        }
        repo::aviso_de_usuario(&mut conexion, id, actor.usuario_id, false)
            .await?
            .map(Into::into)
            .ok_or_else(no_encontrado)
    }

    /// Marca un aviso como leído. Si ya lo estaba, no cambia nada.
    pub async fn marcar_leido(&self, actor: &Sujeto, id: u64) -> Resultado<Aviso> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !puede_ver_los_suyos(&matriz, actor) {
            return Err(denegar(tx, actor, "leer", Some(id)).await);
        }
        let aviso = repo::aviso_de_usuario(&mut tx, id, actor.usuario_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if aviso.leida_en.is_none() {
            repo::marcar_leido(&mut tx, id, actor.usuario_id).await?;
        }
        let aviso = repo::aviso_de_usuario(&mut tx, id, actor.usuario_id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        tx.commit().await?;
        Ok(aviso.into())
    }

    /// Marca como leídos todos los avisos del usuario, salvo los que esperan confirmación.
    /// Devuelve cuántos ha marcado.
    pub async fn marcar_todos_leidos(&self, actor: &Sujeto) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !puede_ver_los_suyos(&matriz, actor) {
            return Err(denegar(tx, actor, "leer_todos", None).await);
        }
        let n = repo::marcar_todos_leidos(&mut tx, actor.usuario_id).await?;
        tx.commit().await?;
        Ok(n)
    }

    /// Confirma que el usuario ha visto un aviso que lo pedía (RF-55, PI-107) y lo da por leído.
    /// Confirmar dos veces no cambia nada. La confirmación queda en la auditoría (RF-106).
    pub async fn confirmar(&self, actor: &Sujeto, id: u64) -> Resultado<Aviso> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !puede_ver_los_suyos(&matriz, actor) {
            return Err(denegar(tx, actor, "confirmar", Some(id)).await);
        }
        let aviso = repo::aviso_de_usuario(&mut tx, id, actor.usuario_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if !aviso.requiere_confirmacion {
            return Err(ErrorNucleo::Conflicto(
                "este aviso no necesita confirmación".into(),
            ));
        }
        if aviso.confirmada_en.is_none() {
            repo::confirmar(&mut tx, id, actor.usuario_id).await?;
            let apunte = Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_antes(json!({ "confirmada": false }))
                .con_despues(json!({
                    "confirmada": true,
                    "evento": aviso.evento,
                    "entidad": aviso.entidad,
                    "entidad_id": aviso.entidad_id,
                }));
            auditoria::registrar(&mut tx, &apunte).await?;
        }
        let aviso = repo::aviso_de_usuario(&mut tx, id, actor.usuario_id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        tx.commit().await?;
        Ok(aviso.into())
    }
}

impl ServicioNotif {
    /// Avisos del usuario posteriores a `despues_de`, del más antiguo al más reciente, como
    /// mucho [`MAXIMO_NUEVOS`]. Los usa el canal de eventos en tiempo real (RNF-12).
    pub async fn avisos_nuevos(&self, actor: &Sujeto, despues_de: u64) -> Resultado<Vec<Aviso>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !puede_ver_los_suyos(&matriz, actor) {
            return Err(sin_permiso());
        }
        Ok(
            repo::avisos_posteriores(&mut conexion, actor.usuario_id, despues_de, MAXIMO_NUEVOS)
                .await?
                .into_iter()
                .map(Into::into)
                .collect(),
        )
    }
}

/// Avisos nuevos que se envían de una vez por el canal de eventos.
pub const MAXIMO_NUEVOS: u32 = 50;

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("aviso".into())
}
