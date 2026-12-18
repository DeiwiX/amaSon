//! Almacén deja preparados los paquetes de una orden (RF-51, ADR-0023).
//!
//! Una orden que sale de un almacén propio pasa por «en preparación». Mientras el simulador está
//! apagado, nadie más marcaba sus paquetes como listos y el reparto automático no encontraba nada
//! que planificar (hallazgo LOG-01 de las pruebas de extremo a extremo del 18 dic 2026). Ahora lo
//! hace una persona de Almacén o de Logística con `envios.ordenes_gestionar`, por el mismo camino
//! que usa el simulador ([`crate::interfaz::marcar_preparada`]).
//!
//! La orden **no cambia de estado**: sigue «en preparación» hasta que el reparto la mete en una
//! ruta y pasa a «en tránsito» (PI-12, ADR-0023). Si el día ya está planificado, el servidor la
//! intenta meter en las rutas en marcha al oír el suceso `envios.orden_preparada`
//! ([`crate::interfaz::anunciar_preparada`]).

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::EstadoOrden;
use crate::interfaz::estado_de_texto;
use crate::ordenes::{FichaOrden, ficha, no_encontrada};
use crate::repositorio as repo;
use crate::servicio::{DEPARTAMENTO_ENVIOS, ENTIDAD_ORDEN, ServicioEnvios, denegar, permitido};
use crate::{CODIGO, permiso};

impl ServicioEnvios {
    /// Marca como preparados todos los paquetes de una orden en preparación (permiso
    /// `envios.ordenes_gestionar`; RF-51, ADR-0023). Lo apunta en la auditoría (RF-106) y
    /// devuelve la ficha con `preparada_en`.
    ///
    /// Errores: 403 sin permiso (apuntado), 404 si la orden no existe y 409 si no está en
    /// preparación o ya estaba preparada.
    pub async fn marcar_preparada(&self, actor: &Sujeto, id: u64) -> Resultado<FichaOrden> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::ORDENES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                Some(id),
                json!({ "preparada": true }),
                permiso::ORDENES_GESTIONAR,
            )
            .await);
        }
        let fila = repo::orden_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        if estado_de_texto(&fila.estado)? != EstadoOrden::EnPreparacion {
            return Err(ErrorNucleo::Conflicto(
                "solo se preparan los paquetes de una orden en preparación".into(),
            ));
        }
        let paquetes = repo::marcar_preparada(&mut tx, id).await?;
        if paquetes == 0 {
            return Err(ErrorNucleo::Conflicto(
                "los paquetes de esta orden ya estaban preparados".into(),
            ));
        }
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_ENVIOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_ORDEN)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_antes(json!({ "preparada": false }))
                .con_despues(json!({ "preparada": true, "paquetes": paquetes })),
        )
        .await?;
        let fila = repo::orden_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let ficha = ficha(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(ficha)
    }
}
