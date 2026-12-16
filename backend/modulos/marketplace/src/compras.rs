//! Compras del cliente en el Marketplace (RF-142, RF-143, RF-144) **[PROPUESTA · RL2]**.
//!
//! - Confirma compras y consulta las suyas quien tiene `marketplace.comprar` (rol CLIENTE, «lo
//!   suyo»). El permiso no da acceso a compras ajenas: el servicio busca la ficha de cliente
//!   vinculada al usuario y solo trabaja con ella.
//! - El pago es ficticio y no hay pasarela (PI-112): confirmar es registrar la compra.
//! - Al confirmar, **en la misma transacción** (todo o nada, RNF-08):
//!   1. se registra el pedido comercial con canal `marketplace`, copiando precio e impuesto del
//!      catálogo ([`pedidos::interfaz::crear_pedido_marketplace`], RF-18, RN-22);
//!   2. se crea la orden de envío de Logística con el origen de la mercancía, el destino y el
//!      plazo ([`envios::interfaz::crear_orden`], RL2 §4). El pedido y la orden son documentos
//!      distintos (RN-22).
//! - Antes se comprueba que hay unidades suficientes de los artículos cuyas existencias lleva
//!   amaSón. Las unidades no se reservan ni se descuentan: eso llegará con la preparación en el
//!   almacén **[PROVISIONAL · PI-120, HU-19]**.
//! - «Mis compras» muestra los pedidos del canal `marketplace` del cliente con el estado de su
//!   orden de envío (RF-144, RF-26).

use chrono::{NaiveDate, Utc};
use envios::interfaz::{DireccionDestino, NuevaOrden, Origen};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use pedidos::dominio::Canal;
use pedidos::interfaz::{LineaMarketplace, PedidoMarketplace};
use serde_json::json;
use terceros::interfaz as terceros_if;

use crate::dominio::{self, LineaCompra};
use crate::escaparate::existencias_disponibles;
use crate::servicio::{
    Pagina, ServicioMarketplace, denegar, desplazamiento, prohibido, validar_paginacion,
};
use crate::{CODIGO, permiso};

/// Entidad de los apuntes de auditoría del módulo: la compra (pedido más orden de envío).
const ENTIDAD: &str = "marketplace_compra";

/// Tamaño de página máximo de «Mis compras» (ADR-0010).
pub const TAM_MAXIMO_COMPRAS: u32 = 200;

/// Datos de una compra.
#[derive(Debug, Clone)]
pub struct NuevaCompra<'a> {
    pub lineas: &'a [LineaCompra],
    /// Una de las direcciones del cliente. Sin ella, se usa su dirección de envío
    /// predeterminada.
    pub direccion_entrega_id: Option<u64>,
}

/// Compra confirmada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompraConfirmada {
    pub pedido_id: u64,
    /// `PED-2026-000123`.
    pub pedido_codigo: String,
    /// `ENV-2026-000123`.
    pub orden_codigo: String,
    /// Total con impuestos, en céntimos.
    pub total_cent: i64,
    pub moneda: String,
    pub plazo_entrega: NaiveDate,
}

/// Compra tal como se muestra en «Mis compras».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compra {
    pub pedido_id: u64,
    pub pedido_codigo: String,
    pub momento: chrono::DateTime<Utc>,
    pub numero_lineas: usize,
    /// Total con impuestos, en céntimos.
    pub total_cent: i64,
    pub moneda: String,
    /// Orden de envío de Logística, si ya existe.
    pub orden_codigo: Option<String>,
    /// Estado de la orden de envío (`recibida`, `en_preparacion`, `en_transito`, `en_reparto`,
    /// `entregada`, `incidencia` o `cancelada`).
    pub estado_envio: Option<String>,
    pub plazo_entrega: Option<NaiveDate>,
}

/// Página y filtro de «Mis compras».
#[derive(Debug, Clone)]
pub struct FiltroMisCompras {
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`TAM_MAXIMO_COMPRAS`].
    pub tam: u32,
}

impl Default for FiltroMisCompras {
    fn default() -> Self {
        Self { pagina: 1, tam: 50 }
    }
}

impl ServicioMarketplace {
    /// Confirma una compra del cliente que ha iniciado sesión: registra el pedido y la orden de
    /// envío en la misma operación (permiso `marketplace.comprar`; RF-142, RF-143).
    pub async fn comprar(
        &self,
        actor: &Sujeto,
        datos: &NuevaCompra<'_>,
    ) -> Resultado<CompraConfirmada> {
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
        let lineas = dominio::normalizar_lineas(datos.lineas)?;
        let cliente = terceros_if::cliente_de_usuario(&mut tx, actor.usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::Conflicto(
                    "tu cuenta no tiene ficha de cliente: pide a amaSón que la complete".into(),
                )
            })?;
        let direccion_id = match datos.direccion_entrega_id {
            Some(d) => d,
            None => terceros_if::direccion_de_envio_preferida(&mut tx, cliente.id)
                .await?
                .ok_or_else(|| {
                    ErrorNucleo::validacion(
                        "direccion_entrega_id",
                        "no tienes ninguna dirección de entrega guardada",
                    )
                })?,
        };

        // Artículos, disponibilidad y origen de la mercancía.
        let ids: Vec<u64> = lineas.iter().map(|l| l.articulo_id).collect();
        let articulos = ::catalogo::interfaz::articulos(&mut tx, &ids).await?;
        let mut origenes = Vec::with_capacity(lineas.len());
        let mut necesidades = Vec::new();
        for (i, l) in lineas.iter().enumerate() {
            let n = i + 1;
            let articulo = articulos
                .iter()
                .find(|a| a.id == l.articulo_id)
                .filter(|a| a.estado == ::catalogo::interfaz::ESTADO_ALTA)
                .ok_or_else(|| {
                    ErrorNucleo::validacion(
                        "lineas",
                        format!("línea {n}: ese artículo ya no está a la venta"),
                    )
                })?;
            origenes.push(articulo.origen_stock.as_str());
            if dominio::cuenta_existencias(articulo.gestiona_stock, &articulo.origen_stock) {
                let por_almacen = existencias_disponibles(&mut tx, articulo.id).await?;
                let disponibles: u64 = por_almacen.values().sum();
                if disponibles < u64::from(l.cantidad) {
                    return Err(ErrorNucleo::validacion(
                        "lineas",
                        format!(
                            "línea {n}: solo quedan {disponibles} unidades de «{}»",
                            articulo.nombre
                        ),
                    ));
                }
                necesidades.push((u64::from(l.cantidad), por_almacen));
            }
        }
        let origen = dominio::origen_de_la_orden(origenes);
        let origen = Origen::desde_texto(origen).unwrap_or(Origen::AlmacenPropio);
        let almacen_id = match origen {
            Origen::Vendedor => None,
            Origen::AlmacenPropio => match dominio::almacen_que_cubre(&necesidades) {
                Some(a) => Some(a),
                // [PROVISIONAL · PI-120, HU-19] Ningún almacén tiene él solo toda la mercancía (o
                // amaSón no lleva sus existencias): sale del primero de alta y Logística reparte.
                None => Some(
                    almacen::interfaz::almacenes_de_alta(&mut tx)
                        .await?
                        .first()
                        .copied()
                        .ok_or_else(|| {
                            ErrorNucleo::Conflicto(
                                "no hay ningún almacén de alta del que pueda salir la mercancía"
                                    .into(),
                            )
                        })?,
                ),
            },
        };
        let plazo_entrega = dominio::plazo_entrega(
            Utc::now().date_naive(),
            dominio::dias_de_plazo(origen.como_texto()),
        );
        let unidades: u32 = lineas.iter().map(|l| l.cantidad).sum();

        // 1. Pedido comercial (RF-18, RN-22).
        let lineas_pedido: Vec<LineaMarketplace> = lineas
            .iter()
            .map(|l| LineaMarketplace {
                articulo_id: l.articulo_id,
                cantidad: l.cantidad,
                precio_unitario_cent: None,
            })
            .collect();
        let pedido = pedidos::interfaz::crear_pedido_marketplace(
            &mut tx,
            &PedidoMarketplace {
                cliente_id: cliente.id,
                direccion_entrega_id: direccion_id,
                lineas: &lineas_pedido,
            },
            actor.usuario_id,
        )
        .await?;

        // 2. Orden de envío de Logística (RL2 §4).
        let direccion = terceros_if::direccion(&mut tx, direccion_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::validacion("direccion_entrega_id", "no es una de tus direcciones")
            })?;
        let orden = envios::interfaz::crear_orden(
            &mut tx,
            &NuevaOrden {
                pedido_id: pedido.id,
                pedido_codigo: &pedido.codigo,
                cliente_usuario_id: Some(actor.usuario_id),
                origen,
                almacen_id,
                unidades,
                destino: DireccionDestino {
                    destinatario: &cliente.nombre,
                    linea1: &direccion.linea1,
                    linea2: direccion.linea2.as_deref(),
                    codigo_postal: &direccion.codigo_postal,
                    localidad: &direccion.localidad,
                    provincia: &direccion.provincia,
                    pais: &direccion.pais,
                },
                direccion_destino_id: Some(direccion_id),
                plazo_entrega,
            },
            actor.usuario_id,
        )
        .await?;

        // 3. Venta de amaSón (sin vendedor ni comisión), para que las valoraciones y los
        //    totales del Marketplace cuenten todas las compras (RL2 §6.5).
        crate::repositorio::crear_venta(
            &mut tx,
            pedido.id,
            None,
            actor.usuario_id,
            pedido.importes.total,
            0,
            &pedido.moneda,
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
                    "orden_codigo": orden.codigo,
                    "cliente_id": cliente.id,
                    "origen": origen.como_texto(),
                    "almacen_id": almacen_id,
                    "plazo_entrega": plazo_entrega.to_string(),
                    "total_cent": pedido.importes.total,
                    "moneda": pedido.moneda,
                    "pago": "ficticio",
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(CompraConfirmada {
            pedido_id: pedido.id,
            pedido_codigo: pedido.codigo,
            orden_codigo: orden.codigo,
            total_cent: pedido.importes.total,
            moneda: pedido.moneda,
            plazo_entrega,
        })
    }

    /// Lista las compras del cliente que ha iniciado sesión, de la más reciente a la más
    /// antigua, con el estado de su orden de envío (permiso `marketplace.comprar`; RF-144).
    pub async fn listar_mis_compras(
        &self,
        actor: &Sujeto,
        filtro: &FiltroMisCompras,
    ) -> Resultado<Pagina<Compra>> {
        validar_paginacion(filtro.pagina, filtro.tam, TAM_MAXIMO_COMPRAS)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::COMPRAR, None) {
            return Err(prohibido(permiso::COMPRAR));
        }
        let vacia = Pagina {
            datos: Vec::new(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total: 0,
        };
        let Some(cliente) =
            terceros_if::cliente_de_usuario(&mut conexion, actor.usuario_id).await?
        else {
            return Ok(vacia);
        };
        let (pedidos, total) = pedidos::interfaz::pedidos_de_cliente(
            &mut conexion,
            cliente.id,
            Some(Canal::Marketplace),
            filtro.tam,
            desplazamiento(filtro.pagina, filtro.tam),
        )
        .await?;
        let ids: Vec<u64> = pedidos.iter().map(|p| p.id).collect();
        let ordenes = envios::interfaz::estados_por_pedidos(&mut conexion, &ids).await?;
        let datos = pedidos
            .into_iter()
            .map(|p| {
                let orden = ordenes.iter().find(|o| o.pedido_id == p.id);
                Compra {
                    pedido_id: p.id,
                    pedido_codigo: p.codigo,
                    momento: p.momento,
                    numero_lineas: p.numero_lineas,
                    total_cent: p.importes.total,
                    moneda: p.moneda,
                    orden_codigo: orden.map(|o| o.codigo.clone()),
                    estado_envio: orden.map(|o| o.estado.como_texto().to_string()),
                    plazo_entrega: orden.map(|o| o.plazo_entrega),
                }
            })
            .collect();
        Ok(Pagina {
            datos,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }
}
