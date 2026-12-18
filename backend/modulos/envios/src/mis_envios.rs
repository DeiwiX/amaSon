//! El cliente cancela su propio envío (RF-74, §7.3, RN-10) **[PROVISIONAL · PI-112]**.
//!
//! - Permiso `envios.mis_envios_cancelar_devolver`, que solo tiene el rol Cliente y solo sobre
//!   lo suyo: la orden tiene que ser de su cuenta (`cliente_usuario_id`). Una ajena se contesta
//!   igual que si no existiera, para no revelar pedidos de otros.
//! - Se cancela la orden de entrega más reciente del pedido por el mismo camino que la cancela
//!   Logística ([`crate::transiciones::aplicar_cambio`]): mismas reglas de qué se puede cancelar
//!   (antes de salir, en tránsito o en reparto, o en incidencia), mismo historial, misma
//!   auditoría y mismo aviso al Marketplace, que avisa al comprador (PI-122). En el historial
//!   queda con origen `cliente`.
//! - Si ya iba en reparto, el paquete se queda en la furgoneta y vuelve a la sede al cerrar la
//!   ruta (RF-74, RN-10). El servidor anuncia la cancelación en el bus para que el reparto anule
//!   la parada y avise al repartidor (RF-55, [`crate::interfaz::anunciar_cancelacion`]).
//! - **[PROVISIONAL · PI-112]:** cancelar no tiene coste ni plazo propio y no devuelve el dinero
//!   por sí solo: el reembolso, si lo hay, lo tramita Contabilidad. Los plazos y el coste están
//!   pendientes de validación legal (nota de la matriz de permisos).
//! - Devolver lo ya entregado va por el Marketplace (RF-73, RF-75).

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::Accion;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, EstadoOrden, OrigenCambio, TipoOrden};
use crate::permiso;
use crate::repositorio as repo;
use crate::servicio::{ServicioEnvios, denegar};
use crate::transiciones;

/// Envío cancelado por su cliente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvioCancelado {
    pub pedido_id: u64,
    pub pedido_codigo: String,
    pub orden_id: u64,
    pub orden_codigo: String,
    /// Estado en el que estaba al cancelarlo.
    pub anterior: EstadoOrden,
    /// Ya iba en la furgoneta: vuelve a la sede al terminar la ruta (RF-74, RN-10).
    pub durante_reparto: bool,
}

impl ServicioEnvios {
    /// Cancela el envío de un pedido propio (permiso `envios.mis_envios_cancelar_devolver`;
    /// RF-74). `motivo` es opcional y queda en el historial.
    ///
    /// Errores: 403 sin permiso (apuntado); 404 si el pedido no tiene envío o no es suyo; 409
    /// si ya no se puede cancelar (entregado, cancelado, recogido al vendedor…); 422 si el motivo
    /// es demasiado largo.
    pub async fn cancelar_mi_envio(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<EnvioCancelado> {
        // El motivo va a la nota del historial: mismo límite, pero el campo es `motivo`.
        dominio::validar_nota(motivo, EstadoOrden::Cancelada).map_err(|e| match e {
            ErrorNucleo::Validacion { mensaje, .. } => ErrorNucleo::validacion("motivo", mensaje),
            otro => otro,
        })?;
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::MIS_ENVIOS_CANCELAR_DEVOLVER, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                None,
                json!({ "pedido_id": pedido_id, "estado": "cancelada" }),
                permiso::MIS_ENVIOS_CANCELAR_DEVOLVER,
            )
            .await);
        }
        let fila =
            repo::ultima_orden_de_pedido(&mut tx, pedido_id, TipoOrden::Entrega.como_texto(), true)
                .await?
                .filter(|f| f.cliente_usuario_id == Some(actor.usuario_id))
                .ok_or_else(|| ErrorNucleo::NoEncontrado("pedido".into()))?;
        let cambio = transiciones::aplicar_cambio(
            &mut tx,
            &fila,
            EstadoOrden::Cancelada,
            motivo,
            Some(actor.usuario_id),
            OrigenCambio::Cliente,
        )
        .await
        .map_err(|e| match e {
            ErrorNucleo::Conflicto(_) => ErrorNucleo::Conflicto(format!(
                "este pedido ya no se puede cancelar: su envío está en estado «{}»",
                crate::interfaz::estado_de_texto(&fila.estado)
                    .map(|e| e.nombre().to_string())
                    .unwrap_or_else(|_| fila.estado.clone())
            )),
            otro => otro,
        })?;
        tx.commit().await?;
        Ok(EnvioCancelado {
            pedido_id: fila.pedido_id,
            pedido_codigo: fila.pedido_codigo,
            orden_id: fila.id,
            orden_codigo: fila.codigo,
            anterior: cambio.anterior,
            durante_reparto: cambio.cancelada_en_reparto,
        })
    }
}
