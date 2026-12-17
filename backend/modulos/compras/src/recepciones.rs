//! Recepción de la mercancía de un pedido de compra (RF-113, RN-22, RNF-08; PI-99).
//!
//! - El proveedor manda la mercancía al almacén destino del pedido (PI-99). Al llegar, se indica
//!   el número de su albarán y, por línea, cuántas unidades llegan y, si se quiere, en qué
//!   ubicación se dejan. Se puede recibir en varias veces.
//! - En **una sola transacción**: suma lo recibido a cada línea, registra cada entrada en el
//!   almacén con `almacen::interfaz::registrar_movimiento` (tipo `entrada`, origen la línea de
//!   compra) y pasa el pedido a `recibido_parcial` o `recibido`. Si algo falla, no queda nada a
//!   medias (RNF-08).
//! - No se puede recibir más de lo pedido (409).
//! - El historial de recepciones son esas entradas del almacén, que solo se añaden: no hay tablas
//!   de recepción propias porque el modelo de datos no las tiene (decidido el 17 dic 2026).
//! - **[PROVISIONAL · D-01]:** registra la recepción quien tiene `compras.pedidos_modificar`
//!   (Compras). Un permiso propio para Almacén cambiaría la matriz y lo decide el Product Owner.
//! - Cerrar un pedido con faltas (D-05) y adjuntar el PDF del albarán quedan para más adelante.

use std::collections::BTreeSet;

use almacen::dominio::{OrigenMovimiento, TipoMovimiento};
use almacen::interfaz::MovimientoExterno;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, EstadoCompra};
use crate::pedidos_compra::{ENTIDAD, no_encontrado};
use crate::repositorio as repo;
use crate::servicio::{DEPARTAMENTO_COMPRAS, ServicioCompras, denegar, permitido};
use crate::{CODIGO, permiso};

/// Lo que llega de una línea del pedido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineaRecibida {
    /// Número de línea del pedido de compra, desde 1.
    pub linea: u16,
    pub cantidad: u32,
    /// Ubicación del almacén destino donde se deja. Opcional.
    pub ubicacion_id: Option<u64>,
}

/// Una entrega del proveedor.
#[derive(Debug, Clone)]
pub struct NuevaRecepcion<'a> {
    /// Número del albarán del proveedor.
    pub albaran_proveedor: &'a str,
    pub lineas: &'a [LineaRecibida],
}

/// Resultado de registrar una recepción.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecepcionRegistrada {
    /// Estado del pedido después de la recepción.
    pub estado: EstadoCompra,
    /// Movimientos de almacén creados, uno por línea recibida.
    pub movimientos: Vec<u64>,
}

impl ServicioCompras {
    /// Registra una entrega del proveedor y la mete en el almacén (permiso
    /// `compras.pedidos_modificar` **[PROVISIONAL · D-01]**; RF-113, PI-99).
    pub async fn registrar_recepcion(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        datos: &NuevaRecepcion<'_>,
    ) -> Resultado<RecepcionRegistrada> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PEDIDOS_MODIFICAR,
            DEPARTAMENTO_COMPRAS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(pedido_id),
                json!({ "cambio": "recepcion" }),
                permiso::PEDIDOS_MODIFICAR,
            )
            .await);
        }
        let albaran = dominio::albaran_proveedor(datos.albaran_proveedor)?;
        if datos.lineas.is_empty() {
            return Err(ErrorNucleo::validacion(
                "lineas",
                "indica al menos una línea que llega",
            ));
        }
        let numeros: BTreeSet<u16> = datos.lineas.iter().map(|l| l.linea).collect();
        if numeros.len() != datos.lineas.len() {
            return Err(ErrorNucleo::validacion(
                "lineas",
                "cada línea del pedido solo puede aparecer una vez; suma las cantidades",
            ));
        }
        let pedido = repo::pedido_por_id(&mut tx, pedido_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        let origen = EstadoCompra::desde_texto(&pedido.estado)
            .ok_or_else(|| ErrorNucleo::Interno(format!("estado «{}»", pedido.estado)))?;
        if !origen.admite_recepcion() {
            return Err(ErrorNucleo::Conflicto(format!(
                "un pedido de compra «{}» no admite recepciones: tiene que estar enviado, \
                 confirmado o recibido en parte",
                origen.como_texto()
            )));
        }
        let lineas = repo::lineas_de(&mut tx, &[pedido_id]).await?;
        let observaciones = format!("Albarán del proveedor {albaran} · {}", pedido.codigo);
        let mut movimientos = Vec::with_capacity(datos.lineas.len());
        let mut detalle = Vec::with_capacity(datos.lineas.len());
        for r in datos.lineas {
            let n = r.linea;
            let linea = lineas.iter().find(|l| l.linea == n).ok_or_else(|| {
                ErrorNucleo::validacion("lineas", format!("el pedido no tiene la línea {n}"))
            })?;
            let cantidad = dominio::cantidad(r.cantidad).map_err(|_| {
                ErrorNucleo::validacion(
                    "lineas",
                    format!(
                        "línea {n}: la cantidad debe estar entre 1 y {}",
                        dominio::MAXIMO_CANTIDAD
                    ),
                )
            })?;
            let pendiente = linea.cantidad - linea.cantidad_recibida;
            if cantidad > pendiente
                || !repo::sumar_recibida(&mut tx, linea.id, cantidad, actor.usuario_id).await?
            {
                return Err(ErrorNucleo::Conflicto(format!(
                    "línea {n}: llegan {cantidad} y solo faltan {pendiente} por recibir"
                )));
            }
            let movimiento = almacen::interfaz::registrar_movimiento(
                &mut tx,
                &MovimientoExterno {
                    articulo_id: linea.articulo_id,
                    almacen_id: pedido.almacen_destino_id,
                    ubicacion_id: r.ubicacion_id,
                    tipo: TipoMovimiento::Entrada,
                    cantidad: i64::from(cantidad),
                    origen: OrigenMovimiento::Compra(linea.id),
                    usuario_id: Some(actor.usuario_id),
                    observaciones: Some(&observaciones),
                },
            )
            .await?;
            if let Some(id) = movimiento.id {
                movimientos.push(id);
            }
            detalle.push(json!({
                "linea": n,
                "articulo_id": linea.articulo_id,
                "cantidad": cantidad,
                "ubicacion_id": r.ubicacion_id,
                "movimiento_id": movimiento.id,
            }));
        }
        let despues = repo::lineas_de(&mut tx, &[pedido_id]).await?;
        let estado = dominio::estado_tras_recepcion(
            &despues
                .iter()
                .map(|l| (l.cantidad, l.cantidad_recibida))
                .collect::<Vec<_>>(),
        );
        repo::cambiar_estado(&mut tx, pedido_id, estado.como_texto(), actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_COMPRAS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(pedido_id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": pedido.estado }))
                .con_despues(json!({
                    "cambio": "recepcion",
                    "estado": estado.como_texto(),
                    "albaran_proveedor": albaran,
                    "almacen_id": pedido.almacen_destino_id,
                    "lineas": detalle,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(RecepcionRegistrada {
            estado,
            movimientos,
        })
    }
}
