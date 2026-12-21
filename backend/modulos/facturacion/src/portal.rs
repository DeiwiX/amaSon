//! «Mis facturas»: el cliente consulta, descarga y paga sus facturas (RF-26, RF-71).
//!
//! - Con `facturacion.mis_facturas_ver` el cliente ve solo las facturas de la ficha vinculada a
//!   su cuenta; una factura ajena responde como si no existiera (404).
//! - Con `facturacion.mis_pagos_realizar` paga lo pendiente de una factura suya, por ejemplo la
//!   mensual si tiene pagos acumulados. El pago es ficticio, sin pasarela todavía
//!   **[PROVISIONAL · PI-112]**.

use ident::permisos::Sujeto;
use nucleo::auditoria::Accion;
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::Modalidad;
use crate::emision::ENTIDAD_PAGO;
use crate::facturas::{self, Factura, FacturaDetalle, FiltroListado};
use crate::pagos::cobrar_factura_en;
use crate::permiso;
use crate::repositorio as repo;
use crate::servicio::{Contexto, Pagina, ServicioFacturacion, denegar, sin_permiso};

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("factura".into())
}

/// Ficha de cliente del usuario; sin ella no tiene facturas.
async fn cliente_del_actor(
    conexion: &mut sqlx::MySqlConnection,
    actor: &Sujeto,
) -> Resultado<Option<u64>> {
    Ok(
        terceros::interfaz::cliente_de_usuario(conexion, actor.usuario_id)
            .await?
            .map(|c| c.id),
    )
}

impl ServicioFacturacion {
    /// Página de facturas del cliente (`facturacion.mis_facturas_ver`).
    pub async fn mis_facturas(
        &self,
        actor: &Sujeto,
        pagina: u32,
        tam: u32,
        orden: Option<&str>,
    ) -> Resultado<Pagina<Factura>> {
        let orden = Orden::analizar(orden, repo::ORDEN_FACTURAS)?;
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.tiene(actor, permiso::MIS_FACTURAS_VER) {
            return Err(sin_permiso(permiso::MIS_FACTURAS_VER));
        }
        let Some(cliente) = cliente_del_actor(&mut conexion, actor).await? else {
            crate::servicio::validar_paginacion(pagina, tam)?;
            return Ok(Pagina {
                datos: Vec::new(),
                pagina,
                tam,
                total: 0,
            });
        };
        facturas::pagina_de_facturas(
            &mut conexion,
            &FiltroListado {
                cliente_id: Some(cliente),
                ..FiltroListado::default()
            },
            pagina,
            tam,
            orden,
        )
        .await
    }

    /// Una factura del cliente (`facturacion.mis_facturas_ver`).
    pub async fn mi_factura(&self, actor: &Sujeto, id: u64) -> Resultado<FacturaDetalle> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let fila = Self::fila_de_mi_factura(&mut tx, &ctx, actor, id).await?;
        let detalle = facturas::detalle_auditado(&mut tx, fila, &ctx, actor).await?;
        tx.commit().await?;
        Ok(detalle)
    }

    async fn fila_de_mi_factura(
        conexion: &mut sqlx::MySqlConnection,
        ctx: &Contexto,
        actor: &Sujeto,
        id: u64,
    ) -> Resultado<repo::FilaFacturaSaldo> {
        if !ctx.tiene(actor, permiso::MIS_FACTURAS_VER) {
            return Err(sin_permiso(permiso::MIS_FACTURAS_VER));
        }
        let cliente = cliente_del_actor(conexion, actor)
            .await?
            .ok_or_else(no_encontrada)?;
        repo::factura_con_saldo(conexion, id)
            .await?
            .filter(|f| f.factura.cliente_id == cliente)
            .ok_or_else(no_encontrada)
    }

    /// PDF de una factura del cliente (`facturacion.mis_facturas_ver`).
    pub async fn pdf_mi_factura(&self, actor: &Sujeto, id: u64) -> Resultado<(String, Vec<u8>)> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        let fila = Self::fila_de_mi_factura(&mut conexion, &ctx, actor, id).await?;
        let detalle = facturas::detalle(&mut conexion, fila, false).await?;
        crate::pdf::documento(&mut conexion, &detalle).await
    }

    /// El cliente paga con tarjeta lo pendiente de una factura suya
    /// (`facturacion.mis_pagos_realizar`). Devuelve el identificador del cobro.
    pub async fn pagar_mi_factura(&self, actor: &Sujeto, id: u64) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.tiene(actor, permiso::MIS_PAGOS_REALIZAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_PAGO,
                None,
                json!({ "factura_id": id }),
                permiso::MIS_PAGOS_REALIZAR,
            )
            .await);
        }
        let cliente = cliente_del_actor(&mut tx, actor)
            .await?
            .ok_or_else(no_encontrada)?;
        let factura = repo::factura_por_id(&mut tx, id, true)
            .await?
            .filter(|f| f.cliente_id == cliente)
            .ok_or_else(no_encontrada)?;
        let pago = cobrar_factura_en(
            &mut tx,
            factura.id,
            None,
            Modalidad::Tarjeta,
            None,
            actor.usuario_id,
        )
        .await?;
        tx.commit().await?;
        Ok(pago)
    }
}
