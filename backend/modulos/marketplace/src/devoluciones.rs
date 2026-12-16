//! Devoluciones pedidas por el comprador en el Marketplace (RF-73, RF-75, RF-78, RN-07, RN-08,
//! RN-09) **[PROVISIONAL · PI-112]**.
//!
//! - Las pide quien tiene `marketplace.comprar`, y solo de sus propios pedidos del canal
//!   `marketplace` (el permiso no da acceso a pedidos ajenos).
//! - Solo de un pedido ya entregado y dentro del plazo: los días del parámetro
//!   [`dominio::PARAMETRO_PLAZO_DEVOLUCION`] contados desde la entrega, sin excepciones (PI-55).
//!   RN-09 dice 3 días; por decisión del 16 de diciembre de 2026 se siembran 14 (desistimiento
//!   legal) hasta que se valide (**PI-112**).
//! - Pedirla crea, en la misma transacción, la orden de vuelta en Logística
//!   ([`envios::interfaz::crear_devolucion`]): se recoge donde se entregó, pasa por el centro
//!   logístico (RN-08) y termina «devuelta». El envío de vuelta (RN-03, RF-57) queda **marcado
//!   como pagado sin cobro real**: no hay pasarela (PI-112).
//! - La mercancía devuelta **no vuelve a sumar existencias**: las compras tampoco las descuentan
//!   todavía (HU-19, **[PROVISIONAL · PI-120]**); sumarlas las contaría dos veces. No se hacen
//!   reembolsos ni abonos: no hay facturación (PI-112, PI-66).

use chrono::{NaiveDate, Utc};
use envios::interfaz::{DireccionDestino, NuevaDevolucion};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;
use terceros::interfaz as terceros_if;

use crate::dominio;
use crate::servicio::{ServicioMarketplace, denegar};
use crate::{CODIGO, permiso};

/// Entidad de los apuntes de auditoría: la devolución.
const ENTIDAD: &str = "marketplace_devolucion";

/// Devolución ya pedida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevolucionPedida {
    pub pedido_id: u64,
    pub pedido_codigo: String,
    /// `DEV-2026-000123`.
    pub devolucion_codigo: String,
    /// Fecha comprometida para tenerla de vuelta en el centro logístico.
    pub plazo_entrega: NaiveDate,
    /// Siempre `simulado`: marcado como pagado sin cobro real (**[PROVISIONAL · PI-112]**).
    pub pago_vuelta: &'static str,
}

/// Días del plazo de devolución vigentes (parámetro, o 14 si falta).
pub(crate) async fn dias_de_devolucion(conexion: &mut MySqlConnection) -> Resultado<u32> {
    let parametro =
        nucleo::parametros::por_clave(conexion, dominio::PARAMETRO_PLAZO_DEVOLUCION).await?;
    Ok(dominio::dias_de_devolucion(
        parametro.as_ref().map(|p| p.valor.as_str()),
    ))
}

impl ServicioMarketplace {
    /// Pide la devolución de un pedido propio ya entregado (permiso `marketplace.comprar`;
    /// RF-73, RF-75). `motivo` es opcional.
    ///
    /// Errores: 403 sin permiso (apuntado); 404 si el pedido no existe o no es suyo; 409 si no
    /// está entregado, el plazo ha pasado, ya tiene una devolución o no hay centro logístico de
    /// alta; 422 si el motivo es demasiado largo.
    pub async fn solicitar_devolucion(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<DevolucionPedida> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::COMPRAR, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                json!({ "pedido_id": pedido_id }),
                permiso::COMPRAR,
            )
            .await);
        }
        let no_encontrado = || ErrorNucleo::NoEncontrado("pedido".into());
        // El pedido tiene que ser del cliente vinculado a la cuenta y del Marketplace. Si no, se
        // contesta igual que si no existiera, para no revelar pedidos ajenos.
        let cliente = terceros_if::cliente_de_usuario(&mut tx, actor.usuario_id)
            .await?
            .ok_or_else(no_encontrado)?;
        let pedido = pedidos::interfaz::pedido(&mut tx, pedido_id)
            .await?
            .filter(|p| p.cliente_id == cliente.id && p.canal == "marketplace")
            .ok_or_else(no_encontrado)?;

        // Plazo (RF-78, RN-09, PI-55) desde la entrega.
        let entrega = envios::interfaz::estado_por_pedido(&mut tx, pedido.id).await?;
        let entregada = entrega
            .as_ref()
            .and_then(envios::interfaz::EstadoDeOrden::entregada_en)
            .ok_or_else(|| {
                ErrorNucleo::Conflicto("solo se puede devolver un pedido ya entregado".into())
            })?;
        let dias = dias_de_devolucion(&mut tx).await?;
        let hoy = Utc::now().date_naive();
        let hasta = dominio::devolver_hasta(entregada.date_naive(), dias);
        if hoy > hasta {
            return Err(ErrorNucleo::Conflicto(format!(
                "el plazo para devolver este pedido terminó el {}",
                hasta.format("%d/%m/%Y")
            )));
        }

        // Vuelve al centro logístico (RN-08): de momento, el primer almacén propio de alta
        // [PROVISIONAL · PI-120].
        let sin_centro = || {
            ErrorNucleo::Conflicto(
                "no hay ningún almacén de alta al que pueda volver la mercancía".into(),
            )
        };
        let almacen_id = *almacen::interfaz::almacenes_de_alta(&mut tx)
            .await?
            .first()
            .ok_or_else(sin_centro)?;
        let centro = almacen::interfaz::almacen(&mut tx, almacen_id)
            .await?
            .ok_or_else(sin_centro)?;
        let direccion = terceros_if::direccion(&mut tx, centro.direccion_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::Interno(format!("dirección del almacén {}", centro.codigo))
            })?;
        let plazo_entrega = dominio::plazo_entrega(hoy, dominio::DIAS_VUELTA);
        let orden = envios::interfaz::crear_devolucion(
            &mut tx,
            &NuevaDevolucion {
                pedido_id: pedido.id,
                motivo,
                almacen_id: centro.id,
                destino: DireccionDestino {
                    destinatario: &centro.nombre,
                    linea1: &direccion.linea1,
                    linea2: direccion.linea2.as_deref(),
                    codigo_postal: &direccion.codigo_postal,
                    localidad: &direccion.localidad,
                    provincia: &direccion.provincia,
                    pais: &direccion.pais,
                },
                plazo_entrega,
            },
            actor.usuario_id,
        )
        .await?;

        let departamento = interfaz::id_de_departamento(&mut tx, "VENT").await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(pedido.id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "pedido_codigo": pedido.codigo,
                    "devolucion_codigo": orden.codigo,
                    "cliente_id": cliente.id,
                    "almacen_id": centro.id,
                    "plazo_dias": dias,
                    "devolver_hasta": hasta.to_string(),
                    "pago_vuelta": "simulado",
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(DevolucionPedida {
            pedido_id: pedido.id,
            pedido_codigo: pedido.codigo,
            devolucion_codigo: orden.codigo,
            plazo_entrega,
            pago_vuelta: "simulado",
        })
    }
}
