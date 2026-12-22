//! Pago de una compra en el entorno de pruebas de Redsys (RF-124, PI-59)
//! **[PROVISIONAL · PI-112]**.
//!
//! 1. [`ServicioMarketplace::iniciar_pago`] ensaya la compra y la deshace: así sabe el total y que
//!    se puede servir. Guarda lo pedido en `marketplace_pago`, sin crear pedido ni reservar nada.
//! 2. El cliente paga en la página de Redsys y vuelve con el resultado firmado.
//! 3. [`ServicioMarketplace::completar_pago`] registra la compra si Redsys ha aceptado el pago.
//!
//! El resultado llega por el navegador del cliente y no por una notificación de servidor a
//! servidor, porque Redsys no puede llamar a un servidor de la red local (RNF-18). Va firmado, así
//! que el cliente no puede falsificarlo.

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado, parametros};
use serde_json::json;
use sqlx::Connection;

use crate::compras::{NuevaCompra, registrar_compra};
use crate::redsys::{self, Respuesta};
use crate::repositorio::{self as repo, FilaPago};
use crate::servicio::{ServicioMarketplace, denegar, prohibido};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "marketplace_pago";

/// Parámetro que enciende el pago con Redsys.
pub const PARAMETRO_REDSYS: &str = "marketplace.redsys_pruebas";

impl ServicioMarketplace {
    /// Si el pago con tarjeta pasa por el entorno de pruebas de Redsys.
    pub async fn redsys_activo(&self) -> Resultado<bool> {
        let mut conexion = self.pool.acquire().await?;
        Ok(parametros::por_clave(&mut conexion, PARAMETRO_REDSYS)
            .await?
            .is_some_and(|p| p.valor == "true"))
    }

    /// Prepara el pago de una compra (permiso `marketplace.comprar`) y devuelve su referencia.
    /// `peticion` es la misma compra tal como llegó, para registrarla cuando se pague.
    pub async fn iniciar_pago(
        &self,
        actor: &Sujeto,
        datos: &NuevaCompra<'_>,
        peticion: &str,
    ) -> Resultado<String> {
        if !self.redsys_activo().await? {
            return Err(ErrorNucleo::Conflicto(
                "el pago con Redsys está desactivado".into(),
            ));
        }
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::COMPRAR, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                json!({ "cambio": "alta" }),
                permiso::COMPRAR,
            )
            .await);
        }
        let ensayo = registrar_compra(&mut tx, actor.usuario_id, datos, None, None).await?;
        tx.rollback().await?;
        if ensayo.moneda != "EUR" || ensayo.total_cent <= 0 {
            return Err(ErrorNucleo::Conflicto(
                "con Redsys solo se pueden pagar compras en euros y con importe".into(),
            ));
        }
        let referencia = redsys::nueva_referencia()?;
        let mut conexion = self.pool.acquire().await?;
        repo::crear_pago(
            &mut conexion,
            &referencia,
            actor.usuario_id,
            ensayo.total_cent,
            &ensayo.moneda,
            peticion,
        )
        .await?;
        Ok(referencia)
    }

    /// Un pago por su referencia, sin comprobar de quién es: solo para la pasarela, que no lleva
    /// sesión. La referencia es aleatoria y no se debe enseñar nada de la compra.
    pub async fn pago(&self, referencia: &str) -> Resultado<FilaPago> {
        let mut conexion = self.pool.acquire().await?;
        repo::pago(&mut conexion, referencia, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("pago".into()))
    }

    /// Un pago de quien ha iniciado sesión (permiso `marketplace.comprar`). 404 si es de otro.
    pub async fn mi_pago(&self, actor: &Sujeto, referencia: &str) -> Resultado<FilaPago> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::COMPRAR, None) {
            return Err(prohibido(permiso::COMPRAR));
        }
        repo::pago(&mut conexion, referencia, false)
            .await?
            .filter(|p| p.usuario_id == actor.usuario_id)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("pago".into()))
    }

    /// Anota el resultado de Redsys, con la firma ya comprobada, y registra la compra si el pago
    /// está aceptado. Repetirlo (recargar la página) no hace nada. Devuelve el estado final.
    pub async fn completar_pago(
        &self,
        respuesta: &Respuesta,
        datos: &NuevaCompra<'_>,
        almacen: &facturacion::interfaz::Almacen,
    ) -> Resultado<String> {
        let mut tx = self.pool.begin().await?;
        let pago = repo::pago(&mut tx, &respuesta.referencia, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("pago".into()))?;
        if matches!(pago.estado.as_str(), "pagado" | "sin_pedido") {
            return Ok(pago.estado);
        }
        if respuesta.importe_cent != pago.importe_cent {
            return Err(ErrorNucleo::validacion(
                "Ds_Amount",
                "no es el importe del pago",
            ));
        }
        if !respuesta.aceptada() {
            repo::cerrar_pago(&mut tx, pago.id, "denegado", &respuesta.codigo, None, None).await?;
            tx.commit().await?;
            return Ok("denegado".into());
        }

        // Punto de guardado: si la compra ya no se puede servir, se deshace entera, pero queda
        // anotado que Redsys aceptó el pago (RNF-08).
        let referencia = format!("REDSYS {} {}", pago.referencia, respuesta.autorizacion);
        let mut intento = tx.begin().await?;
        let compra = registrar_compra(
            &mut intento,
            pago.usuario_id,
            datos,
            Some(referencia.trim()),
            Some(almacen),
        )
        .await
        .and_then(|c| {
            if c.total_cent == pago.importe_cent {
                Ok(c)
            } else {
                Err(ErrorNucleo::Conflicto(
                    "el precio ha cambiado mientras pagabas".into(),
                ))
            }
        });
        let estado = match compra {
            Ok(c) => {
                intento.commit().await?;
                let resultado = json!({
                    "pedido_id": c.pedido_id.to_string(),
                    "pedido_codigo": c.pedido_codigo,
                    "orden_codigo": c.orden_codigo,
                    "factura_codigo": c.factura_codigo,
                    "total": { "centimos": c.total_cent, "moneda": c.moneda },
                    "plazo_entrega": c.plazo_entrega.to_string(),
                })
                .to_string();
                repo::cerrar_pago(
                    &mut tx,
                    pago.id,
                    "pagado",
                    &respuesta.codigo,
                    None,
                    Some((c.pedido_id, &resultado)),
                )
                .await?;
                "pagado"
            }
            // Ya no quedan unidades, ha cambiado el precio… No tiene arreglo repitiéndolo.
            // shortcut: el reembolso no se pide a Redsys, hacerlo si algún día el cobro es real.
            Err(
                e @ (ErrorNucleo::Validacion { .. }
                | ErrorNucleo::Conflicto(_)
                | ErrorNucleo::NoEncontrado(_)),
            ) => {
                intento.rollback().await?;
                let motivo: String = e.to_string().chars().take(500).collect();
                repo::cerrar_pago(
                    &mut tx,
                    pago.id,
                    "sin_pedido",
                    &respuesta.codigo,
                    Some(&motivo),
                    None,
                )
                .await?;
                auditoria::registrar(
                    &mut tx,
                    &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                        .con_usuario(pago.usuario_id)
                        .con_entidad_id(pago.id)
                        .con_despues(json!({
                            "estado": "sin_pedido",
                            "referencia": pago.referencia,
                            "importe_cent": pago.importe_cent,
                            "motivo": motivo,
                        })),
                )
                .await?;
                "sin_pedido"
            }
            // Fallo del servidor o de la BD: el pago sigue pendiente y se puede recargar la página.
            Err(e) => return Err(e),
        };
        tx.commit().await?;
        Ok(estado.into())
    }
}
