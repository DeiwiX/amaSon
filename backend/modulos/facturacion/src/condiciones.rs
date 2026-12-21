//! Condiciones de cobro de un cliente (RF-124; RN-12, RN-23; PI-63, PI-64, PI-66, PI-103).
//!
//! - Las consultan quienes tienen `facturacion.pagos_ver`.
//! - Las cambian quienes tienen `terceros.clientes_condiciones_modificar` (PI-103, P-17).
//! - Cambiar la modalidad a pago acumulado o a plazos exige además
//!   `facturacion.pagos_aplazados_autorizar` (PI-64). Queda quién lo autorizó (PI-63) y el cobro
//!   acumulado necesita el día del mes en que se cobra (RN-12).
//! - Los datos están en la ficha del cliente (`terceros`); se cambian por su interfaz pública.

use ident::permisos::Sujeto;
use nucleo::auditoria::Accion;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use terceros::interfaz::{self as terceros_if, CondicionesCobro};

use crate::dominio::{self, Modalidad, Periodo};
use crate::permiso;
use crate::servicio::{Contexto, ServicioFacturacion, denegar, sin_permiso};

const ENTIDAD: &str = "terceros_cliente";

/// Condiciones que se piden. Lo que va a `None` no cambia.
#[derive(Debug, Clone, Default)]
pub struct CambioCondiciones<'a> {
    pub modalidad_pago: Option<&'a str>,
    pub periodo_facturacion: Option<&'a str>,
    pub vencimiento_dias: Option<u16>,
    /// `Some(None)` borra el día de cobro.
    pub dia_cobro: Option<Option<u8>>,
}

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("cliente".into())
}

impl ServicioFacturacion {
    /// Condiciones de cobro de un cliente (`facturacion.pagos_ver`).
    pub async fn condiciones_de_cliente(
        &self,
        actor: &Sujeto,
        cliente_id: u64,
    ) -> Resultado<CondicionesCobro> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::PAGOS_VER) {
            return Err(sin_permiso(permiso::PAGOS_VER));
        }
        terceros_if::condiciones_cobro(&mut conexion, cliente_id, false)
            .await?
            .ok_or_else(no_encontrado)
    }

    /// Cambia las condiciones de cobro con `terceros.clientes_condiciones_modificar` (PI-103, P-17).
    /// Cambiar la modalidad a plazos o acumulado exige `facturacion.pagos_aplazados_autorizar`
    /// (PI-64). El cobro acumulado requiere un día de cobro (RN-12).
    pub async fn cambiar_condiciones(
        &self,
        actor: &Sujeto,
        cliente_id: u64,
        cambio: &CambioCondiciones<'_>,
    ) -> Resultado<CondicionesCobro> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        // El permiso se mira antes de buscar al cliente: no se revela si existe (QA-63).
        if !ctx.tiene(actor, permiso::CLIENTES_CONDICIONES_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(cliente_id),
                json!({ "condiciones_de_cobro": cliente_id }),
                permiso::CLIENTES_CONDICIONES_MODIFICAR,
            )
            .await);
        }
        let actuales = terceros_if::condiciones_cobro(&mut tx, cliente_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let modalidad_actual = Modalidad::desde_texto(&actuales.modalidad_pago);
        let modalidad = match cambio.modalidad_pago {
            Some(m) => Modalidad::desde_texto(m.trim()).ok_or_else(|| {
                ErrorNucleo::validacion(
                    "modalidad_pago",
                    "debe ser efectivo, tarjeta, plazos o acumulado",
                )
            })?,
            None => modalidad_actual.unwrap_or(Modalidad::Tarjeta),
        };
        if modalidad.es_periodica()
            && modalidad_actual != Some(modalidad)
            && !ctx.tiene(actor, permiso::PAGOS_APLAZADOS_AUTORIZAR)
        {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(cliente_id),
                json!({ "condiciones_de_cobro": cliente_id }),
                permiso::PAGOS_APLAZADOS_AUTORIZAR,
            )
            .await);
        }
        let periodo = match cambio.periodo_facturacion {
            Some(p) => Periodo::desde_texto(p.trim()).ok_or_else(|| {
                ErrorNucleo::validacion(
                    "periodo_facturacion",
                    "debe ser por_envio, mensual, bimestral o trimestral",
                )
            })?,
            None => {
                Periodo::desde_texto(&actuales.periodo_facturacion).unwrap_or(Periodo::PorEnvio)
            }
        };
        let vencimiento = dominio::dias_vencimiento(
            cambio.vencimiento_dias.unwrap_or(actuales.vencimiento_dias),
        )?;
        let dia_cobro = match cambio.dia_cobro {
            Some(d) => d,
            None => actuales.dia_cobro,
        };
        if let Some(d) = dia_cobro
            && !(1..=31).contains(&d)
        {
            return Err(ErrorNucleo::validacion(
                "dia_cobro",
                "debe estar entre 1 y 31",
            ));
        }
        if modalidad == Modalidad::Acumulado && dia_cobro.is_none() {
            return Err(ErrorNucleo::validacion(
                "dia_cobro",
                "el cobro acumulado necesita el día del mes en que se cobra (RN-12)",
            ));
        }
        // Pasar a pago aplazado es autorizarlo (PI-63); si ya lo estaba, se conserva quién.
        let autorizado_por = if modalidad.es_periodica() {
            let ya = modalidad_actual.is_some_and(Modalidad::es_periodica);
            if ya {
                actuales.acumulado_autorizado_por.or(Some(actor.usuario_id))
            } else {
                Some(actor.usuario_id)
            }
        } else {
            None
        };
        let nuevas = CondicionesCobro {
            cliente_id,
            modalidad_pago: modalidad.como_texto().to_string(),
            periodo_facturacion: periodo.como_texto().to_string(),
            vencimiento_dias: vencimiento,
            dia_cobro,
            acumulado_autorizado_por: autorizado_por,
        };
        terceros_if::cambiar_condiciones_cobro(&mut tx, &nuevas, actor.usuario_id).await?;
        tx.commit().await?;
        Ok(nuevas)
    }
}
