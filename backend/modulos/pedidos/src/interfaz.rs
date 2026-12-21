//! Interfaz pública de pedidos para otros módulos (ADR-0004).
//!
//! El Marketplace no escribe en las tablas `pedidos_*`: registra aquí el pedido comercial de cada
//! compra confirmada (RF-142, RF-143) y consulta los de su comprador. Estas funciones no comprueban
//! permisos: las llama el caso de uso del otro módulo, que ya ha comprobado los suyos, y se
//! ejecutan dentro de su transacción.
//!
//! El pedido sigue siendo un pedido comercial (RF-18, RN-22): la orden de envío la crea `envios`
//! aparte y cita al pedido.

use ident::interfaz as ident_if;
use nucleo::Resultado;
use nucleo::orden::Orden;
use nucleo::auditoria::{self, Accion, Apunte};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{Canal, ImportesLinea, sumar};
use crate::gestion::{
    ENTIDAD, LineaNueva, ResumenPedido, cliente_que_compra, comprobar_direccion,
    lineas_para_auditoria, preparar_lineas, resumenes,
};
use crate::repositorio::{self as repo, DatosPedido, FiltroPedidos};
use crate::servicio::DEPARTAMENTO_PEDIDOS;
use crate::{CODIGO, dominio};

/// Línea de una compra del Marketplace: artículo y cantidad. El precio y el impuesto se copian
/// del catálogo al registrar el pedido (RN-22); el comprador no los elige.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineaMarketplace {
    pub articulo_id: u64,
    pub cantidad: u32,
}

/// Datos de un pedido que llega del Marketplace.
#[derive(Debug, Clone)]
pub struct PedidoMarketplace<'a> {
    /// Ficha de cliente del comprador.
    pub cliente_id: u64,
    /// Una de las direcciones del cliente.
    pub direccion_entrega_id: u64,
    pub lineas: &'a [LineaMarketplace],
}

/// Pedido ya registrado.
#[derive(Debug, Clone, PartialEq)]
pub struct PedidoCreado {
    pub id: u64,
    /// `PED-2026-000123`.
    pub codigo: String,
    pub moneda: String,
    /// Base, impuestos y total del pedido, en céntimos.
    pub importes: ImportesLinea,
}

/// Registra el pedido comercial de una compra confirmada en el Marketplace, con canal
/// `marketplace` (RF-143, PI-10) **[PROPUESTA · RL2]**.
///
/// Aplica las mismas reglas que el alta desde la gestión: cliente de alta que compra en la
/// distribución, dirección suya, artículos de alta en una sola moneda, y copia del precio y del
/// impuesto actuales de cada artículo (RF-18, RN-22). Deja su apunte en la auditoría (RF-106) con
/// el usuario que compra.
pub async fn crear_pedido_marketplace(
    conexion: &mut MySqlConnection,
    datos: &PedidoMarketplace<'_>,
    creado_por: u64,
) -> Resultado<PedidoCreado> {
    let cliente = cliente_que_compra(conexion, datos.cliente_id).await?;
    comprobar_direccion(conexion, cliente.id, Some(datos.direccion_entrega_id)).await?;
    let lineas: Vec<LineaNueva> = datos
        .lineas
        .iter()
        .map(|l| LineaNueva {
            articulo_id: l.articulo_id,
            cantidad: l.cantidad,
            descuento_pct: None,
        })
        .collect();
    let (lineas, moneda) = preparar_lineas(conexion, &lineas).await?;
    let canal = Canal::Marketplace.como_texto();
    let (id, codigo, momento) = repo::crear_pedido(
        conexion,
        &DatosPedido {
            cliente_id: cliente.id,
            canal,
            direccion_entrega_id: Some(datos.direccion_entrega_id),
            moneda: &moneda,
            observaciones: None,
        },
        creado_por,
    )
    .await?;
    repo::crear_lineas(conexion, id, &lineas, creado_por).await?;
    let importes = sumar(
        &lineas
            .iter()
            .map(|l| {
                dominio::importes_linea(
                    l.cantidad,
                    l.precio_unitario_cent,
                    i64::from(l.descuento_centesimas),
                    l.porcentaje_centesimas,
                )
            })
            .collect::<Vec<_>>(),
    );
    let departamento = ident_if::id_de_departamento(conexion, DEPARTAMENTO_PEDIDOS).await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
            .con_usuario(creado_por)
            .con_entidad_id(id)
            .con_departamento(departamento)
            .con_despues(json!({
                "codigo": codigo,
                "cliente_id": cliente.id,
                "momento": momento.to_rfc3339(),
                "canal": canal,
                "direccion_entrega_id": datos.direccion_entrega_id,
                "moneda": moneda,
                "lineas": lineas_para_auditoria(&lineas),
            })),
    )
    .await?;
    Ok(PedidoCreado {
        id,
        codigo,
        moneda,
        importes,
    })
}

/// Valida el orden antes de abrir la consulta paginada.
pub fn orden_compras(texto: Option<&str>) -> Resultado<Orden> {
    Orden::analizar(texto, repo::ORDEN_MIS_COMPRAS)
}

/// Página de pedidos de un cliente, del más reciente al más antiguo, y el total que cumple el
/// filtro. Con `canal`, solo los de ese canal (el Marketplace pide los suyos).
pub async fn pedidos_de_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    canal: Option<Canal>,
    limite: u32,
    desplazamiento: u64,
    orden: Orden,
) -> Resultado<(Vec<ResumenPedido>, u64)> {
    let clientes = [cliente_id];
    let (filas, total) = repo::listar_pedidos(
        conexion,
        &FiltroPedidos {
            orden,
            canal: canal.map(Canal::como_texto),
            clientes: Some(&clientes),
            limite,
            desplazamiento,
            ..FiltroPedidos::default()
        },
    )
    .await?;
    Ok((resumenes(conexion, filas).await?, total))
}

/// Datos mínimos de un pedido para otros módulos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedidoBreve {
    pub id: u64,
    /// `PED-2026-000123`.
    pub codigo: String,
    pub cliente_id: u64,
    /// `marketplace`, `telefono`...
    pub canal: String,
    pub estado: String,
}

/// Un pedido por su identificador. El Marketplace lo usa para comprobar que una devolución es
/// de un pedido del cliente que la pide (RF-73).
pub async fn pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
) -> Resultado<Option<PedidoBreve>> {
    Ok(repo::pedido_por_id(conexion, pedido_id, false)
        .await?
        .map(|f| PedidoBreve {
            id: f.id,
            codigo: f.codigo,
            cliente_id: f.cliente_id,
            canal: f.canal,
            estado: f.estado,
        }))
}

/// Pone el pedido en el estado que corresponde al de su orden de envío de entrega (PI-12,
/// ADR-0023): así «Mis pedidos», la gestión de pedidos y la ficha muestran por dónde va, sin
/// que nadie lo cambie a mano. Lo llama el Marketplace al recibir el aviso firmado de Logística
/// (`orden.estado_cambiado`, ADR-0018) y al arrancar, para poner al día lo que se quedó atrás.
///
/// No toca un pedido cancelado ni uno ya recibido (la cancelación comercial manda y lo recibido
/// no vuelve atrás) ni lo deja igual si ya estaba en ese estado. Devuelve `true` si lo cambia, y
/// deja el apunte en la auditoría como cambio del sistema, sin usuario (RF-106).
pub async fn seguir_envio(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    estado_envio: &str,
    orden_codigo: &str,
) -> Resultado<bool> {
    let Some(destino) = dominio::EstadoPedido::desde_estado_envio(estado_envio) else {
        return Ok(false);
    };
    let Some(actual) = repo::pedido_por_id(conexion, pedido_id, true).await? else {
        return Ok(false);
    };
    let terminado = matches!(
        dominio::EstadoPedido::desde_texto(&actual.estado),
        Some(dominio::EstadoPedido::Recibido | dominio::EstadoPedido::Cancelado)
    );
    if terminado || actual.estado == destino.como_texto() {
        return Ok(false);
    }
    repo::cambiar_estado(conexion, pedido_id, destino.como_texto(), None).await?;
    let departamento = ident_if::id_de_departamento(conexion, DEPARTAMENTO_PEDIDOS).await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
            .con_entidad_id(pedido_id)
            .con_departamento(departamento)
            .con_antes(json!({ "estado": actual.estado }))
            .con_despues(json!({
                "estado": destino.como_texto(),
                "envio": { "orden_codigo": orden_codigo, "estado": estado_envio },
            })),
    )
    .await?;
    Ok(true)
}

/// Pedidos de un canal que aún no han terminado (ni recibidos ni cancelados), con su estado.
/// El Marketplace los repasa al arrancar para ponerlos al día con su envío ([`seguir_envio`]).
pub async fn pedidos_abiertos(conexion: &mut MySqlConnection, canal: Canal) -> Resultado<Vec<u64>> {
    repo::abiertos_de_canal(conexion, canal.como_texto()).await
}

/// Línea de pedido tal como la necesita `facturacion`: lo pedido y la copia del precio y del
/// impuesto (RN-22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineaParaFacturar {
    pub id: u64,
    pub pedido_id: u64,
    pub linea: u16,
    pub articulo_id: u64,
    pub cantidad: u32,
    pub precio_unitario_cent: i64,
    /// Descuento en centésimas de punto (12,5 % → 1250).
    pub descuento_centesimas: i64,
    /// Porcentaje del impuesto en centésimas (21 % → 2100).
    pub porcentaje_centesimas: i64,
}

impl LineaParaFacturar {
    /// Base de la línea sin impuestos, con el descuento aplicado y redondeada al céntimo (RF-18).
    /// Compras la usa para el margen venta − compra (PI-99).
    pub fn base_cent(&self) -> i64 {
        crate::dominio::importes_linea(
            self.cantidad,
            self.precio_unitario_cent,
            self.descuento_centesimas,
            self.porcentaje_centesimas,
        )
        .base
    }
}

impl From<repo::FilaLinea> for LineaParaFacturar {
    fn from(l: repo::FilaLinea) -> Self {
        Self {
            id: l.id,
            pedido_id: l.pedido_id,
            linea: l.linea,
            articulo_id: l.articulo_id,
            cantidad: l.cantidad,
            precio_unitario_cent: l.precio_unitario_cent,
            descuento_centesimas: l.descuento_centesimas,
            porcentaje_centesimas: l.porcentaje_centesimas,
        }
    }
}

/// Pedido con sus líneas, para facturarlo o hacer sus albaranes (PI-66, PI-102).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedidoParaFacturar {
    pub id: u64,
    /// `PED-2026-000123`.
    pub codigo: String,
    pub cliente_id: u64,
    pub estado: String,
    pub moneda: String,
    pub lineas: Vec<LineaParaFacturar>,
}

/// Un pedido con sus líneas; con `bloquear`, el pedido queda bloqueado hasta el final de la
/// transacción (para que no se cobre ni se sirva dos veces a la vez).
pub async fn pedido_para_facturar(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    bloquear: bool,
) -> Resultado<Option<PedidoParaFacturar>> {
    let Some(p) = repo::pedido_por_id(conexion, pedido_id, bloquear).await? else {
        return Ok(None);
    };
    let lineas = repo::lineas_de(conexion, &[p.id])
        .await?
        .into_iter()
        .map(Into::into)
        .collect();
    Ok(Some(PedidoParaFacturar {
        id: p.id,
        codigo: p.codigo,
        cliente_id: p.cliente_id,
        estado: p.estado,
        moneda: p.moneda,
        lineas,
    }))
}

/// Líneas de pedido por sus identificadores; las que no existen no aparecen.
pub async fn lineas_para_facturar(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<LineaParaFacturar>> {
    Ok(repo::lineas_por_ids(conexion, ids)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Códigos de varios pedidos (`PED-2026-000123`), por identificador.
pub async fn codigos_de_pedidos(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<(u64, String)>> {
    let mut codigos = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(p) = repo::pedido_por_id(conexion, *id, false).await? {
            codigos.push((p.id, p.codigo));
        }
    }
    Ok(codigos)
}

/// Línea de un pedido de venta que aún hay que servir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineaPendiente {
    pub pedido_id: u64,
    /// `PED-2026-000123`.
    pub codigo: String,
    pub creado_en: chrono::DateTime<chrono::Utc>,
    pub articulo_id: u64,
    pub cantidad: u32,
}

/// Líneas de los pedidos en preparación (sin cancelar), del pedido más antiguo al más nuevo.
/// `compras` calcula con ellas qué falta comprar al proveedor (PI-99).
///
/// **[PROVISIONAL]:** se cuenta la línea entera; las entregas parciales (PI-102) aún no restan
/// lo ya servido.
pub async fn lineas_pendientes_de_servir(
    conexion: &mut MySqlConnection,
) -> Resultado<Vec<LineaPendiente>> {
    Ok(repo::lineas_en_preparacion(conexion)
        .await?
        .into_iter()
        .map(|l| LineaPendiente {
            pedido_id: l.pedido_id,
            codigo: l.codigo,
            creado_en: l.creado_en,
            articulo_id: l.articulo_id,
            cantidad: l.cantidad,
        })
        .collect())
}
