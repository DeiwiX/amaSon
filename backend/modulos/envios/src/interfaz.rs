//! Lo que los demás módulos usan de Envíos, sin leer las tablas `envios_*` (ADR-0004).
//!
//! Hoy lo usa `marketplace` (HU-17, HU-18, RL2 §4): al confirmar una compra crea, **en la misma
//! transacción**, el pedido comercial y la orden de envío de Logística; y después muestra al
//! comprador el estado de esa orden en «Mis compras».
//!
//! - Las funciones trabajan con la conexión o la **transacción del módulo que llama**: si su
//!   operación se deshace, la orden también.
//! - **No comprueban permisos**: el caso de uso que llama ya ha comprobado los suyos (por
//!   ejemplo, `marketplace.comprar`). La orden la gestiona después Logística con
//!   `envios.ordenes_ver` y `envios.ordenes_gestionar`.
//! - [`crear_orden`] sí apunta el alta en la auditoría (RF-106) y su primer evento en el
//!   historial (RF-25).
//!
//! **[PROPUESTA · RL2] [PROVISIONAL] PI-122:** el contrato de la orden (qué datos lleva y qué
//! estados devuelve) es una propuesta hasta que se cierre el esquema de eventos de retorno.

use chrono::{DateTime, NaiveDate, Utc};
use ident::interfaz as ident_interfaz;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, EstadoOrden};
use crate::repositorio::{self as repo, DatosOrden, FilaOrden};
use crate::servicio::{DEPARTAMENTO_ENVIOS, ENTIDAD_ORDEN};
use crate::{CODIGO, avisos};

pub use crate::dominio::{
    DatosRecogida, DireccionDestino, EstadoOrden as Estado, Origen, TipoOrden,
};

/// Datos de una orden de envío nueva: el manifiesto que Logística necesita para admitir y
/// transportar la mercancía (RL2 §4). Nada de precios ni de condiciones de venta (RL2 §6.3).
#[derive(Debug, Clone)]
pub struct NuevaOrden<'a> {
    /// Pedido comercial que origina la orden (RN-22: la orden no es el pedido).
    pub pedido_id: u64,
    /// Número visible del pedido (`PED-2026-000123`): con él se hace el seguimiento público
    /// (RF-26, PI-71) sin que Envíos tenga que leer las tablas de pedidos.
    pub pedido_codigo: &'a str,
    /// Usuario del cliente al que avisar de los cambios de estado (HU-20), si tiene cuenta.
    pub cliente_usuario_id: Option<u64>,
    /// De dónde sale la mercancía (**[PROVISIONAL] PI-120**).
    pub origen: Origen,
    /// Almacén propio de salida; obligatorio con [`Origen::AlmacenPropio`] y vacío con
    /// [`Origen::Vendedor`].
    pub almacen_id: Option<u64>,
    /// Unidades a transportar (suma de las cantidades del pedido).
    pub unidades: u32,
    /// Dirección de entrega; se copia en la orden (RNF-08).
    pub destino: DireccionDestino<'a>,
    /// Dirección de la libreta del cliente de la que sale el destino, si sale de una.
    pub direccion_destino_id: Option<u64>,
    /// Fecha comprometida de entrega.
    pub plazo_entrega: NaiveDate,
    /// Dónde recoger la mercancía del vendedor: al menos uno con [`Origen::Vendedor`] y ninguno
    /// con [`Origen::AlmacenPropio`] (**[PROVISIONAL] PI-120**).
    pub recogidas: &'a [DatosRecogida<'a>],
}

/// Orden recién creada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrdenCreada {
    pub id: u64,
    /// `ENV-2026-000123`.
    pub codigo: String,
}

/// Estado de la orden de un pedido, para enseñárselo al comprador (RF-144 [PROPUESTA · RL2]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EstadoDeOrden {
    pub orden_id: u64,
    pub pedido_id: u64,
    /// `ENV-2026-000123` (o `DEV-…` en una devolución).
    pub codigo: String,
    pub tipo: TipoOrden,
    pub estado: EstadoOrden,
    pub plazo_entrega: NaiveDate,
    /// Último cambio (o el alta si no ha cambiado).
    pub actualizada_en: DateTime<Utc>,
}

impl EstadoDeOrden {
    /// Cuándo se entregó, si ya se entregó: como «entregada» es un estado final, es el último
    /// cambio de la orden. Desde ahí se cuenta el plazo de devolución (PI-55).
    pub fn entregada_en(&self) -> Option<DateTime<Utc>> {
        (self.tipo == TipoOrden::Entrega && self.estado == EstadoOrden::Entregada)
            .then_some(self.actualizada_en)
    }
}

impl TryFrom<FilaOrden> for EstadoDeOrden {
    type Error = ErrorNucleo;

    fn try_from(f: FilaOrden) -> Resultado<Self> {
        Ok(Self {
            orden_id: f.id,
            pedido_id: f.pedido_id,
            tipo: TipoOrden::desde_texto(&f.tipo)
                .ok_or_else(|| ErrorNucleo::Interno(format!("tipo de orden: {}", f.tipo)))?,
            estado: estado_de_texto(&f.estado)?,
            plazo_entrega: f.plazo_entrega,
            actualizada_en: f.actualizado_en.unwrap_or(f.creado_en),
            codigo: f.codigo,
        })
    }
}

pub(crate) fn estado_de_texto(texto: &str) -> Resultado<EstadoOrden> {
    EstadoOrden::desde_texto(texto)
        .ok_or_else(|| ErrorNucleo::Interno(format!("estado de orden desconocido: {texto}")))
}

/// Crea la orden de envío de un pedido en estado `recibida` (admitida por Logística), apunta
/// el primer evento del historial, deja el aviso `orden.admitida` para el Marketplace
/// ([`crate::avisos`]) y el alta en la auditoría. `creado_por` es el usuario
/// que provoca la orden (el comprador que confirma la compra).
///
/// Errores de validación (422): destino incompleto, origen y almacén que no casan, unidades
/// fuera de rango o plazo anterior a hoy.
pub async fn crear_orden(
    conexion: &mut MySqlConnection,
    datos: &NuevaOrden<'_>,
    creado_por: u64,
) -> Resultado<OrdenCreada> {
    let destino = dominio::validar_destino(&datos.destino)?;
    if datos.origen == Origen::Cliente {
        return Err(ErrorNucleo::validacion(
            "origen",
            "una entrega sale de un almacén propio o del vendedor",
        ));
    }
    dominio::validar_origen(datos.origen, datos.almacen_id)?;
    let recogidas = dominio::validar_recogidas(datos.origen, datos.recogidas)?;
    let unidades = dominio::validar_unidades(datos.unidades)?;
    let plazo = dominio::validar_plazo(datos.plazo_entrega, Utc::now().date_naive())?;
    let pedido_codigo = datos.pedido_codigo.trim();
    if !dominio::numero_pedido_valido(pedido_codigo) {
        return Err(ErrorNucleo::validacion(
            "pedido_codigo",
            "no es un número de pedido válido",
        ));
    }
    let estado = EstadoOrden::Recibida;
    let (id, codigo) = repo::crear_orden(
        conexion,
        &DatosOrden {
            tipo: TipoOrden::Entrega.como_texto(),
            orden_origen_id: None,
            motivo: None,
            pago_vuelta: "no_aplica",
            pedido_id: datos.pedido_id,
            pedido_codigo,
            cliente_usuario_id: datos.cliente_usuario_id,
            origen: datos.origen.como_texto(),
            almacen_id: datos.almacen_id,
            unidades,
            destino: &destino,
            direccion_destino_id: datos.direccion_destino_id,
            plazo_entrega: plazo,
            estado: estado.como_texto(),
        },
        creado_por,
    )
    .await?;
    repo::crear_recogidas(conexion, id, &recogidas).await?;
    repo::apuntar_evento(conexion, id, estado.como_texto(), Some(creado_por), None).await?;
    avisos::apuntar(
        conexion,
        avisos::ORDEN_ADMITIDA,
        &avisos::DatosAviso {
            orden_id: id,
            orden_codigo: &codigo,
            tipo: TipoOrden::Entrega,
            pedido_id: datos.pedido_id,
            pedido_codigo,
            cliente_usuario_id: datos.cliente_usuario_id,
            recorrido: dominio::Recorrido::de_origen(datos.origen),
            estado,
            anterior: None,
            plazo_entrega: plazo,
        },
    )
    .await?;
    let departamento = ident_interfaz::id_de_departamento(conexion, DEPARTAMENTO_ENVIOS).await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_ORDEN)
            .con_usuario(creado_por)
            .con_entidad_id(id)
            .con_departamento(departamento)
            .con_despues(json!({
                "codigo": codigo,
                "pedido_id": datos.pedido_id,
                "pedido_codigo": pedido_codigo,
                "origen": datos.origen.como_texto(),
                "almacen_id": datos.almacen_id,
                "unidades": unidades,
                "destino": {
                    "codigo_postal": destino.codigo_postal,
                    "localidad": destino.localidad,
                    "provincia": destino.provincia,
                    "pais": destino.pais,
                },
                "plazo_entrega": plazo.to_string(),
                "estado": estado.como_texto(),
                "recorrido": dominio::Recorrido::de_origen(datos.origen).como_texto(),
                "recogidas": recogidas
                    .iter()
                    .map(|r| json!({
                        "proveedor_id": r.proveedor_id,
                        "localidad": r.direccion.localidad,
                        "unidades": r.unidades,
                    }))
                    .collect::<Vec<_>>(),
            })),
    )
    .await?;
    Ok(OrdenCreada { id, codigo })
}

/// Estado de la orden de entrega más reciente de un pedido, o `None` si el pedido no tiene.
pub async fn estado_por_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
) -> Resultado<Option<EstadoDeOrden>> {
    repo::ultima_orden_de_pedido(conexion, pedido_id, TipoOrden::Entrega.como_texto(), false)
        .await?
        .map(EstadoDeOrden::try_from)
        .transpose()
}

/// Lo mismo que [`estado_por_pedido`] para varios pedidos a la vez (listado de «Mis compras»):
/// la orden más reciente de cada tipo de cada pedido que tenga alguna, en cualquier orden. Con
/// [`EstadoDeOrden::tipo`] se distingue la entrega de la devolución.
pub async fn estados_por_pedidos(
    conexion: &mut MySqlConnection,
    pedidos: &[u64],
) -> Resultado<Vec<EstadoDeOrden>> {
    let mut ultimas: Vec<EstadoDeOrden> = Vec::new();
    // Vienen de la más antigua a la más reciente: la última de cada pedido y tipo sustituye a las
    // demás.
    for fila in repo::ordenes_de_pedidos(conexion, pedidos).await? {
        let estado = EstadoDeOrden::try_from(fila)?;
        match ultimas
            .iter_mut()
            .find(|e| e.pedido_id == estado.pedido_id && e.tipo == estado.tipo)
        {
            Some(previa) => *previa = estado,
            None => ultimas.push(estado),
        }
    }
    Ok(ultimas)
}

/// Datos de una devolución nueva (RF-73, RF-75, RN-07, RN-08).
#[derive(Debug, Clone)]
pub struct NuevaDevolucion<'a> {
    /// Pedido cuya entrega se devuelve.
    pub pedido_id: u64,
    /// Motivo que da el comprador (opcional).
    pub motivo: Option<&'a str>,
    /// Almacén propio (centro logístico) al que vuelve la mercancía (RN-08).
    pub almacen_id: u64,
    /// Dirección de ese almacén: es el destino de la orden de vuelta.
    pub destino: DireccionDestino<'a>,
    /// Fecha comprometida para tenerla de vuelta.
    pub plazo_entrega: NaiveDate,
}

/// Crea la orden de vuelta de un pedido ya entregado (RF-75, RN-07): se recoge en la dirección a
/// la que se entregó, pasa por el centro logístico (RN-08) y termina «devuelta». Deja el aviso
/// `orden.admitida` para el Marketplace y el alta en la auditoría.
///
/// El pago del envío de vuelta (RN-03, RF-57) queda **simulado** (**[PROVISIONAL · PI-112]**). El
/// plazo para pedirla (RF-78) lo comprueba quien llama, que es quien conoce la política
/// comercial.
///
/// Errores: 404 si el pedido no tiene entrega; 409 si la entrega no ha terminado o ya hay una
/// devolución en curso o terminada; 422 si el motivo o el destino no valen.
pub async fn crear_devolucion(
    conexion: &mut MySqlConnection,
    datos: &NuevaDevolucion<'_>,
    creado_por: u64,
) -> Resultado<OrdenCreada> {
    let motivo = dominio::validar_motivo(datos.motivo)?;
    let destino = dominio::validar_destino(&datos.destino)?;
    let plazo = dominio::validar_plazo(datos.plazo_entrega, Utc::now().date_naive())?;
    let entrega = repo::ultima_orden_de_pedido(
        conexion,
        datos.pedido_id,
        TipoOrden::Entrega.como_texto(),
        true,
    )
    .await?
    .ok_or_else(|| ErrorNucleo::NoEncontrado("envío del pedido".into()))?;
    if estado_de_texto(&entrega.estado)? != EstadoOrden::Entregada {
        return Err(ErrorNucleo::Conflicto(
            "solo se puede devolver un pedido ya entregado".into(),
        ));
    }
    if let Some(previa) = repo::ultima_orden_de_pedido(
        conexion,
        datos.pedido_id,
        TipoOrden::Devolucion.como_texto(),
        true,
    )
    .await?
        && estado_de_texto(&previa.estado)? != EstadoOrden::Cancelada
    {
        return Err(ErrorNucleo::Conflicto(format!(
            "ese pedido ya tiene la devolución {}",
            previa.codigo
        )));
    }
    // Se recoge donde se entregó (copia de la orden de entrega, RNF-08).
    let recogida = dominio::RecogidaValida {
        proveedor_id: None,
        direccion: dominio::DestinoValido {
            destinatario: entrega.destinatario.clone(),
            linea1: entrega.linea1.clone(),
            linea2: entrega.linea2.clone(),
            codigo_postal: entrega.codigo_postal.clone(),
            localidad: entrega.localidad.clone(),
            provincia: entrega.provincia.clone(),
            pais: entrega.pais.clone(),
        },
        telefono: None,
        unidades: entrega.unidades,
    };
    let estado = EstadoOrden::Recibida;
    let (id, codigo) = repo::crear_orden(
        conexion,
        &DatosOrden {
            tipo: TipoOrden::Devolucion.como_texto(),
            orden_origen_id: Some(entrega.id),
            motivo: motivo.as_deref(),
            // [PROVISIONAL · PI-112] Sin pasarela: el pago de la vuelta se da por hecho (RN-03).
            pago_vuelta: "simulado",
            pedido_id: entrega.pedido_id,
            pedido_codigo: &entrega.pedido_codigo,
            cliente_usuario_id: entrega.cliente_usuario_id,
            origen: Origen::Cliente.como_texto(),
            almacen_id: Some(datos.almacen_id),
            unidades: entrega.unidades,
            destino: &destino,
            direccion_destino_id: None,
            plazo_entrega: plazo,
            estado: estado.como_texto(),
        },
        creado_por,
    )
    .await?;
    repo::crear_recogidas(conexion, id, std::slice::from_ref(&recogida)).await?;
    repo::apuntar_evento(
        conexion,
        id,
        estado.como_texto(),
        Some(creado_por),
        motivo.as_deref(),
    )
    .await?;
    avisos::apuntar(
        conexion,
        avisos::ORDEN_ADMITIDA,
        &avisos::DatosAviso {
            orden_id: id,
            orden_codigo: &codigo,
            tipo: TipoOrden::Devolucion,
            pedido_id: entrega.pedido_id,
            pedido_codigo: &entrega.pedido_codigo,
            cliente_usuario_id: entrega.cliente_usuario_id,
            recorrido: dominio::Recorrido::Devolucion,
            estado,
            anterior: None,
            plazo_entrega: plazo,
        },
    )
    .await?;
    let departamento = ident_interfaz::id_de_departamento(conexion, DEPARTAMENTO_ENVIOS).await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_ORDEN)
            .con_usuario(creado_por)
            .con_entidad_id(id)
            .con_departamento(departamento)
            .con_despues(json!({
                "codigo": codigo,
                "tipo": TipoOrden::Devolucion.como_texto(),
                "orden_origen": entrega.codigo,
                "pedido_codigo": entrega.pedido_codigo,
                "almacen_id": datos.almacen_id,
                "unidades": entrega.unidades,
                "motivo": motivo,
                "pago_vuelta": "simulado",
                "plazo_entrega": plazo.to_string(),
                "estado": estado.como_texto(),
            })),
    )
    .await?;
    Ok(OrdenCreada { id, codigo })
}
