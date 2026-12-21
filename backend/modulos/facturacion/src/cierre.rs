//! Cierre del periodo de facturación (PI-66, PI-103; RN-23; RF-122).
//!
//! A los clientes con **pagos acumulados o a plazos** se les factura a periodo vencido: al
//! terminar su periodo (el mes por defecto; hasta tres meses si así lo tiene configurado), la
//! aplicación emite sola una factura con los albaranes pendientes de ese periodo y de antes. La
//! factura sale directa, sin validación de administración (decisión del 16 dic 2026), y vence a
//! los días que diga el cliente.
//! Por decisión del Product Owner (PI-66, RN-12, 17 dic 2026), los cobros de pedidos de estos
//! clientes quedan a cuenta hasta emitir la factura. En la misma transacción se aplica el saldo
//! disponible de los cobros de los pedidos de sus albaranes, hasta cubrir el total de la factura.
//!
//! Lo lanza el servidor de vez en cuando ([`ServicioFacturacion::cerrar_periodos_hoy`]); también
//! se puede lanzar a mano con `facturacion.facturas_emitir`. Es repetible: un albarán facturado
//! ya no está pendiente, así que lanzarlo dos veces no duplica nada. Cada cliente se factura en
//! su propia transacción: si uno falla, los demás siguen.

use chrono::{NaiveDate, Utc};
use ident::permisos::Sujeto;
use nucleo::Resultado;
use nucleo::auditoria::Accion;

use crate::dominio::{self, Periodo};
use crate::emision::{self, ENTIDAD_FACTURA, FacturaEmitida};
use crate::permiso;
use crate::repositorio as repo;
use crate::servicio::{Contexto, ServicioFacturacion, exigir};

/// Resultado de un cierre.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResultadoCierre {
    pub emitidas: Vec<FacturaEmitida>,
    /// Clientes que no se han podido facturar, con el motivo.
    pub errores: Vec<(u64, String)>,
}

impl ServicioFacturacion {
    /// Cierre automático con la fecha de hoy (lo llama el servidor; sin usuario).
    pub async fn cerrar_periodos_hoy(&self) -> Resultado<ResultadoCierre> {
        self.cerrar_periodos(Utc::now().date_naive(), None).await
    }

    /// Cierre lanzado a mano (`facturacion.facturas_emitir`).
    pub async fn cerrar_periodos_a_mano(&self, actor: &Sujeto) -> Resultado<ResultadoCierre> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let tx = exigir(
            tx,
            &ctx,
            actor,
            permiso::FACTURAS_EMITIR,
            Accion::Alta,
            ENTIDAD_FACTURA,
            None,
        )
        .await?;
        tx.commit().await?;
        self.cerrar_periodos(Utc::now().date_naive(), Some(actor.usuario_id))
            .await
    }

    /// Factura a periodo vencido, con fecha `hoy`, a cada cliente con pagos aplazados.
    pub async fn cerrar_periodos(
        &self,
        hoy: NaiveDate,
        emitida_por: Option<u64>,
    ) -> Resultado<ResultadoCierre> {
        let clientes = {
            let mut conexion = self.pool.acquire().await?;
            terceros::interfaz::clientes_con_cobro_periodico(&mut conexion).await?
        };
        let mut resultado = ResultadoCierre::default();
        for c in clientes {
            match self.cerrar_cliente(&c, hoy, emitida_por).await {
                Ok(mut emitidas) => resultado.emitidas.append(&mut emitidas),
                Err(e) => resultado.errores.push((c.cliente_id, e.to_string())),
            }
        }
        Ok(resultado)
    }

    async fn cerrar_cliente(
        &self,
        condiciones: &terceros::interfaz::CondicionesCobro,
        hoy: NaiveDate,
        emitida_por: Option<u64>,
    ) -> Resultado<Vec<FacturaEmitida>> {
        let periodo =
            Periodo::desde_texto(&condiciones.periodo_facturacion).unwrap_or(Periodo::Mensual);
        let (_, hasta) = dominio::ultimo_periodo_cerrado(hoy, periodo);
        let mut tx = self.pool.begin().await?;
        let pendientes = repo::albaranes_pendientes(&mut tx, hasta).await?;
        let grupos = emision::agrupar_por_cliente(&mut tx, pendientes).await?;
        let mut emitidas = Vec::new();
        for grupo in grupos
            .into_iter()
            .filter(|g| g.cliente_id == condiciones.cliente_id)
        {
            let desde = grupo
                .albaranes
                .iter()
                .map(|a| a.fecha)
                .min()
                .unwrap_or(hasta);
            emitidas.push(
                emision::facturar_albaranes(
                    &mut tx,
                    &grupo,
                    hoy,
                    Some((desde, hasta)),
                    condiciones.vencimiento_dias,
                    "automatica",
                    emitida_por,
                )
                .await?,
            );
        }
        tx.commit().await?;
        Ok(emitidas)
    }
}
