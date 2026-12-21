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
//! También lo usan `reparto` y el simulador (ADR-0023): paquetes listos, avance de estado por el
//! mismo camino que el panel ([`avanzar`]), preparación, entrada en el centro y destino de cada
//! orden. La cancelación se anuncia en el bus ([`anunciar_cancelacion`]) para que `reparto` anule
//! la parada sin que `envios` dependa de él.
//!
//! **[PROPUESTA · RL2] [PROVISIONAL] PI-122:** el contrato de la orden (qué datos lleva y qué
//! estados devuelve) es una propuesta hasta que se cierre el esquema de eventos de retorno.

use chrono::{DateTime, NaiveDate, Utc};
use ident::interfaz as ident_interfaz;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::eventos::{BusEventos, EventoDominio};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, EstadoOrden};
use crate::repositorio::{self as repo, DatosOrden, FilaOrden};
use crate::servicio::{DEPARTAMENTO_ENVIOS, ENTIDAD_ORDEN};
use crate::{CODIGO, avisos, transiciones};

pub use crate::dominio::{
    DatosRecogida, DireccionDestino, EstadoOrden as Estado, Origen, TipoOrden,
};
pub use crate::dominio::{DestinoValido, OrigenCambio};
pub use crate::repositorio::FilaPaqueteListo as PaqueteListo;
pub use crate::transiciones::CambioAplicado;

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
    /// Código del punto de recogida (`PUN-000001`) si el comprador lo recoge allí (RF-63,
    /// RF-64). Entonces el destino es la dirección del punto con el nombre de `destino`, y
    /// `direccion_destino_id` no se guarda.
    pub punto_recogida: Option<&'a str>,
    /// Fecha comprometida de entrega.
    pub plazo_entrega: NaiveDate,
    /// Peso total en gramos, si se conoce el de todos los artículos; si no, cada unidad cuenta
    /// lo que diga el parámetro `envios.peso_defecto_g` (RN-01).
    pub peso_g: Option<u32>,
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
    /// Vacío en un envío directo (RF-145).
    pub pedido_id: Option<u64>,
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
    let mut destino = dominio::validar_destino(&datos.destino)?;
    let mut direccion_destino_id = datos.direccion_destino_id;
    let punto = match datos
        .punto_recogida
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(codigo) => {
            let punto = punto_que_admite(conexion, codigo).await?;
            destino = DestinoValido {
                destinatario: destino.destinatario,
                linea1: punto.direccion.linea1.clone(),
                linea2: Some(punto.nombre_comercio.clone()),
                codigo_postal: punto.direccion.codigo_postal.clone(),
                localidad: punto.direccion.localidad.clone(),
                provincia: punto.direccion.provincia.clone(),
                pais: punto.direccion.pais.clone(),
            };
            direccion_destino_id = None;
            Some(punto)
        }
        None => None,
    };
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
            pedido_id: Some(datos.pedido_id),
            pedido_codigo,
            cliente_usuario_id: datos.cliente_usuario_id,
            origen: datos.origen.como_texto(),
            almacen_id: datos.almacen_id,
            unidades,
            destino: &destino,
            direccion_destino_id,
            punto_destino_id: punto.as_ref().map(|p| p.id),
            plazo_entrega: plazo,
            estado: estado.como_texto(),
        },
        creado_por,
    )
    .await?;
    repo::crear_recogidas(conexion, id, &recogidas).await?;
    repo::apuntar_evento(
        conexion,
        id,
        estado.como_texto(),
        Some(creado_por),
        OrigenCambio::Sistema.como_texto(),
        None,
    )
    .await?;
    // Su envío y sus paquetes (RF-20, RF-21, RN-01, ADR-0023).
    transiciones::crear_envio_de_orden(
        conexion,
        &transiciones::EnvioDeOrden {
            orden_id: id,
            orden_codigo: &codigo,
            tipo: TipoOrden::Entrega,
            pedido_id: Some(datos.pedido_id),
            remitente: recogidas.first().map(|r| r.direccion.destinatario.as_str()),
            destinatario: &destino.destinatario,
            direccion_destino_id,
            punto_destino_id: punto.as_ref().map(|p| p.id),
            plazo_entrega: plazo,
            almacen_id: datos.almacen_id,
            peso_g: datos.peso_g,
            tipo_paquete_id: None,
            unidades,
            creado_por,
        },
    )
    .await?;
    avisos::apuntar(
        conexion,
        avisos::ORDEN_ADMITIDA,
        &avisos::DatosAviso {
            orden_id: id,
            orden_codigo: &codigo,
            tipo: TipoOrden::Entrega,
            pedido_id: Some(datos.pedido_id),
            pedido_codigo,
            cliente_usuario_id: datos.cliente_usuario_id,
            recorrido: dominio::Recorrido::de_orden(datos.origen, punto.is_some()),
            estado,
            anterior: None,
            plazo_entrega: plazo,
            nota: None,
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
                "recorrido": dominio::Recorrido::de_orden(datos.origen, punto.is_some()).como_texto(),
                "punto_recogida": punto.as_ref().map(|p| p.codigo.as_str()),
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

/// Punto de recogida por su código, si puede recibir un paquete más: de alta, activo y sin
/// llenar (capacidad máxima, contando lo que va de camino y lo que espera en él).
///
/// Errores: 422 si no existe y 409 si no admite envíos o está lleno.
async fn punto_que_admite(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<puntos::interfaz::PuntoDeEntrega> {
    let punto = puntos::interfaz::punto_por_codigo(conexion, codigo)
        .await?
        .ok_or_else(|| {
            ErrorNucleo::validacion("punto_recogida", "no existe ese punto de recogida")
        })?;
    if !punto.admite_envios {
        return Err(ErrorNucleo::Conflicto(
            "ese punto de recogida no admite envíos ahora mismo: elige otro".into(),
        ));
    }
    if repo::ocupacion_de_punto(conexion, punto.id).await? >= u64::from(punto.capacidad_maxima) {
        return Err(ErrorNucleo::Conflicto(
            "ese punto de recogida está lleno: elige otro".into(),
        ));
    }
    Ok(punto)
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
            punto_destino_id: None,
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
        OrigenCambio::Sistema.como_texto(),
        motivo.as_deref(),
    )
    .await?;
    // Su envío y sus paquetes, con el peso de la entrega que deshace (RF-20, RN-07).
    let peso_g = repo::peso_de_orden(conexion, entrega.id).await?;
    transiciones::crear_envio_de_orden(
        conexion,
        &transiciones::EnvioDeOrden {
            orden_id: id,
            orden_codigo: &codigo,
            tipo: TipoOrden::Devolucion,
            pedido_id: entrega.pedido_id,
            remitente: Some(&entrega.destinatario),
            destinatario: &destino.destinatario,
            direccion_destino_id: None,
            punto_destino_id: None,
            plazo_entrega: plazo,
            almacen_id: None,
            peso_g,
            tipo_paquete_id: None,
            unidades: entrega.unidades,
            creado_por,
        },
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
            nota: None,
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

// ---------------------------------------------------------------------------------------------
// Para el reparto automático y el simulador (ADR-0023)

/// Tipo del suceso que se publica en el bus al cancelar una orden (`envios.orden_cancelada`).
pub const SUCESO_ORDEN_CANCELADA: &str = "orden_cancelada";

/// Anuncia en el bus que una orden se ha cancelado, para que `reparto` anule su parada y avise
/// al repartidor (RF-55, RF-74). Se llama después de confirmar la transacción. Si nadie escucha
/// no pasa nada: la cancelación ya está guardada y `reparto` la ve al recalcular (RNF-08).
pub fn anunciar_cancelacion(bus: &BusEventos, orden_id: u64) {
    bus.publicar(EventoDominio::new(
        CODIGO,
        SUCESO_ORDEN_CANCELADA,
        json!({ "orden_id": orden_id }),
    ));
}

/// Tipo del suceso que se publica en el bus cuando Almacén deja preparada una orden
/// (`envios.orden_preparada`).
pub const SUCESO_ORDEN_PREPARADA: &str = "orden_preparada";

/// Anuncia en el bus que Almacén ha preparado una orden, para que `reparto` la meta en las rutas
/// del día si ya está planificado (ADR-0023). Se llama después de confirmar la transacción. Si
/// nadie escucha no pasa nada: la orden entra en la siguiente planificación.
pub fn anunciar_preparada(bus: &BusEventos, orden_id: u64) {
    bus.publicar(EventoDominio::new(
        CODIGO,
        SUCESO_ORDEN_PREPARADA,
        json!({ "orden_id": orden_id }),
    ));
}

/// Paquetes preparados en un almacén que aún esperan ruta (su orden sigue en preparación).
pub async fn paquetes_listos(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
) -> Resultado<Vec<PaqueteListo>> {
    repo::paquetes_listos(conexion, almacen_id).await
}

/// Pasa una orden a otro estado por el mismo camino que el cambio manual del panel: mismas
/// comprobaciones, historial, trazabilidad, auditoría y aviso (RF-25, RF-106, PI-122). No
/// comprueba permisos: lo hace quien llama. `usuario_id` es obligatorio para cancelar.
///
/// Si la orden va a un punto de recogida y está en reparto, pedir «entregada» (parada de entrega
/// completada) la deja «en el punto de recogida» (RF-64): el devuelto
/// [`CambioAplicado::estado`] dice el estado real.
///
/// Errores: 404 si la orden no existe, 409 si el recorrido no lo permite y 422 si falta la nota
/// de una incidencia.
pub async fn avanzar(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    estado: EstadoOrden,
    origen: OrigenCambio,
    usuario_id: Option<u64>,
    nota: Option<&str>,
) -> Resultado<CambioAplicado> {
    let fila = repo::orden_por_id(conexion, orden_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("orden de envío".into()))?;
    // En una orden a un punto de recogida, lo que el reparto da por entregado es la llegada al
    // punto: allí la recoge después el cliente (RF-64).
    let estado = if estado == EstadoOrden::Entregada
        && fila.punto_destino_id.is_some()
        && estado_de_texto(&fila.estado)? == EstadoOrden::EnReparto
    {
        EstadoOrden::EnPunto
    } else {
        estado
    };
    transiciones::aplicar_cambio(conexion, &fila, estado, nota, usuario_id, origen).await
}

/// Marca como preparados los paquetes de una orden que sale de un almacén propio y está en
/// preparación: quedan listos para la planificación del día (ADR-0023).
///
/// Errores: 404 si la orden no existe y 409 si no está en preparación.
pub async fn marcar_preparada(conexion: &mut MySqlConnection, orden_id: u64) -> Resultado<()> {
    let fila = repo::orden_por_id(conexion, orden_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("orden de envío".into()))?;
    if estado_de_texto(&fila.estado)? != EstadoOrden::EnPreparacion {
        return Err(ErrorNucleo::Conflicto(
            "solo se prepara una orden en preparación".into(),
        ));
    }
    repo::marcar_preparada(conexion, orden_id).await?;
    Ok(())
}

/// La mercancía de una orden entra en un almacén al cerrar la ruta (lo no entregado, lo
/// cancelado en reparto, lo recogido al vendedor o una devolución): los paquetes quedan en el
/// almacén, la cancelación apunta la hora de vuelta (RN-10) y una devolución en camino pasa a «en
/// el centro logístico» (RN-08). Sin `almacen_id`, el de la orden.
///
/// Errores: 404 si la orden no existe y 409 si no se sabe a qué almacén entra.
pub async fn registrar_entrada_centro(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    almacen_id: Option<u64>,
    usuario_id: Option<u64>,
) -> Resultado<()> {
    let fila = repo::orden_por_id(conexion, orden_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("orden de envío".into()))?;
    let almacen_id = almacen_id
        .or(fila.almacen_id)
        .ok_or_else(|| ErrorNucleo::Conflicto("la orden no tiene almacén al que volver".into()))?;
    repo::registrar_entrada_almacen(conexion, orden_id, almacen_id).await?;
    // La mercancía vuelve a las existencias (RF-32, RN-08, RN-10; QA-26, QA-27): la de una
    // devolución, citando la devolución; la de una entrega que no se hizo, citando el pedido.
    // Lo que no salió del almacén (vendedor, PI-120) o no tiene pedido (envío directo, RF-145)
    // no cambia nada.
    let devolucion = fila.tipo == TipoOrden::Devolucion.como_texto();
    if let Some(pedido_id) = fila.pedido_id
        && (devolucion || fila.tipo == TipoOrden::Entrega.como_texto())
    {
        let (tipo, origen, nota) = if devolucion {
            (
                almacen::dominio::TipoMovimiento::Devolucion,
                almacen::dominio::OrigenMovimiento::Devolucion(orden_id),
                "Devolución recibida en el centro logístico",
            )
        } else {
            (
                almacen::dominio::TipoMovimiento::Entrada,
                almacen::dominio::OrigenMovimiento::Pedido(pedido_id),
                "Vuelve del reparto sin entregar",
            )
        };
        almacen::interfaz::reponer_de_pedido(
            conexion,
            &almacen::interfaz::VueltaDePedido {
                pedido_id,
                almacen_id: Some(almacen_id),
                tipo,
                origen,
                usuario_id,
                observaciones: Some(nota),
            },
        )
        .await?;
    }
    if fila.tipo == TipoOrden::Devolucion.como_texto()
        && estado_de_texto(&fila.estado)? == EstadoOrden::EnTransito
    {
        transiciones::aplicar_cambio(
            conexion,
            &fila,
            EstadoOrden::EnCentro,
            None,
            usuario_id,
            OrigenCambio::Sistema,
        )
        .await?;
    }
    Ok(())
}

/// A dónde va una orden y de dónde se recoge, copiado en ella al admitirla (RNF-08). Las
/// coordenadas las pone `reparto` con el código postal (ADR-0023, RNF-18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestinoDeOrden {
    pub orden_id: u64,
    pub codigo: String,
    pub tipo: TipoOrden,
    pub estado: EstadoOrden,
    /// Almacén propio de salida o, en una devolución, al que vuelve.
    pub almacen_id: Option<u64>,
    pub destino: DestinoValido,
    /// Dirección de la libreta del cliente de la que se copió, si la hay.
    pub direccion_destino_id: Option<u64>,
    /// Punto de recogida al que va, si va a uno (RF-64); `destino` es entonces su dirección.
    pub punto_destino_id: Option<u64>,
    /// Sitios donde recoger la mercancía (vendedor o comprador en una devolución).
    pub recogidas: Vec<DestinoValido>,
    pub plazo_entrega: NaiveDate,
}

/// Destino y recogidas de una orden, o `None` si no existe.
pub async fn destino_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Option<DestinoDeOrden>> {
    let Some(f) = repo::orden_por_id(conexion, orden_id, false).await? else {
        return Ok(None);
    };
    let recogidas = repo::recogidas_de_orden(conexion, orden_id)
        .await?
        .into_iter()
        .map(|r| DestinoValido {
            destinatario: r.nombre,
            linea1: r.linea1,
            linea2: r.linea2,
            codigo_postal: r.codigo_postal,
            localidad: r.localidad,
            provincia: r.provincia,
            pais: r.pais,
        })
        .collect();
    Ok(Some(DestinoDeOrden {
        orden_id: f.id,
        tipo: TipoOrden::desde_texto(&f.tipo)
            .ok_or_else(|| ErrorNucleo::Interno(format!("tipo de orden: {}", f.tipo)))?,
        estado: estado_de_texto(&f.estado)?,
        almacen_id: f.almacen_id,
        destino: DestinoValido {
            destinatario: f.destinatario,
            linea1: f.linea1,
            linea2: f.linea2,
            codigo_postal: f.codigo_postal,
            localidad: f.localidad,
            provincia: f.provincia,
            pais: f.pais,
        },
        direccion_destino_id: f.direccion_destino_id,
        punto_destino_id: f.punto_destino_id,
        recogidas,
        plazo_entrega: f.plazo_entrega,
        codigo: f.codigo,
    }))
}

/// Órdenes con mercancía por recoger en el vendedor o en el comprador (devoluciones con la vuelta
/// pagada, RF-57), recibidas o con la recogida pendiente, por id.
pub async fn ordenes_por_recoger(conexion: &mut MySqlConnection) -> Resultado<Vec<u64>> {
    repo::ordenes_por_recoger(conexion).await
}

/// Paquetes de una orden: `(id, peso en gramos)`, por id.
pub async fn paquetes_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Vec<(u64, Option<u32>)>> {
    repo::paquetes_de_orden(conexion, orden_id).await
}

/// Paquete con ese código QR (el de su etiqueta, RF-21), o `None`. El código se busca tal cual
/// llega, sin espacios y en mayúsculas.
pub async fn paquete_por_qr(
    conexion: &mut MySqlConnection,
    codigo_qr: &str,
) -> Resultado<Option<u64>> {
    let codigo: String = codigo_qr
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect::<String>()
        .to_uppercase();
    if codigo.is_empty() || codigo.len() > 40 {
        return Ok(None);
    }
    repo::paquete_por_qr(conexion, &codigo).await
}

/// Código QR de un paquete, o `None` si no existe.
pub async fn codigo_qr_de_paquete(
    conexion: &mut MySqlConnection,
    paquete_id: u64,
) -> Resultado<Option<String>> {
    repo::codigo_qr_de_paquete(conexion, paquete_id).await
}

/// Entrega más reciente de un pedido por su número, con quién la compró, para el seguimiento del
/// cliente con sesión (D-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntregaDePedido {
    pub orden_id: u64,
    pub orden_codigo: String,
    pub estado: EstadoOrden,
    pub cliente_usuario_id: Option<u64>,
    pub plazo_entrega: NaiveDate,
}

/// Entrega más reciente del pedido con ese número, o `None` (también si el número no tiene buena
/// forma).
pub async fn entrega_por_numero_pedido(
    conexion: &mut MySqlConnection,
    numero_pedido: &str,
) -> Resultado<Option<EntregaDePedido>> {
    let numero = numero_pedido.trim().to_ascii_uppercase();
    if !dominio::numero_pedido_valido(&numero) {
        return Ok(None);
    }
    let Some(f) =
        repo::ultima_orden_por_numero_pedido(conexion, &numero, TipoOrden::Entrega.como_texto())
            .await?
    else {
        return Ok(None);
    };
    Ok(Some(EntregaDePedido {
        orden_id: f.id,
        estado: estado_de_texto(&f.estado)?,
        cliente_usuario_id: f.cliente_usuario_id,
        plazo_entrega: f.plazo_entrega,
        orden_codigo: f.codigo,
    }))
}

// ---------------------------------------------------------------------------------------------
// Para el simulador (PR 6 del plan, ADR-0023)

/// Orden que puede mover el simulador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrdenSimulable {
    pub id: u64,
    pub tipo: TipoOrden,
    /// Sale de un almacén propio (se prepara allí); si no, se recoge en el vendedor o en el
    /// comprador.
    pub desde_almacen: bool,
    pub estado: EstadoOrden,
    /// Último cambio de la orden (o su alta): desde cuándo está en su estado.
    pub cambiada_en: DateTime<Utc>,
    /// Sus paquetes ya están preparados en el almacén.
    pub preparada: bool,
}

/// Órdenes creadas desde `desde` que no han terminado, por id (D-08: el simulador solo toca las
/// creadas después de encenderlo).
pub async fn ordenes_simulables(
    conexion: &mut MySqlConnection,
    desde: DateTime<Utc>,
) -> Resultado<Vec<OrdenSimulable>> {
    repo::ordenes_simulables(conexion, desde)
        .await?
        .into_iter()
        .map(|f| {
            Ok(OrdenSimulable {
                id: f.id,
                tipo: TipoOrden::desde_texto(&f.tipo)
                    .ok_or_else(|| ErrorNucleo::Interno(format!("tipo de orden: {}", f.tipo)))?,
                desde_almacen: f.origen == "almacen_propio" && f.almacen_id.is_some(),
                estado: estado_de_texto(&f.estado)?,
                cambiada_en: f.cambiada_en,
                preparada: f.preparados > 0,
            })
        })
        .collect()
}

/// Cuenta del cliente dueño de una orden, si la tiene (para el mapa del seguimiento, RN-26).
pub async fn cliente_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Option<u64>> {
    repo::cliente_de_orden(conexion, orden_id).await
}

/// Contadores de un punto de recogida para su ficha (hoja del cliente, 21 dic 2026; RF-64).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContadoresPunto {
    /// Órdenes de entrega que van a ese punto, sin contar las canceladas.
    pub servicios: u64,
    /// Órdenes que el repartidor ha dejado en el punto (han pasado por `en_punto`).
    pub entregados: u64,
    /// Paquetes que el cliente ya ha recogido en el punto (con nombre, documento y firma).
    pub recogidos: u64,
}

/// Cuenta los servicios, las entregas en el punto y las recogidas de un punto de recogida.
pub async fn contadores_punto(
    conexion: &mut MySqlConnection,
    punto_id: u64,
) -> Resultado<ContadoresPunto> {
    let (servicios, entregados, recogidos): (i64, i64, i64) = sqlx::query_as(
        "SELECT \
           (SELECT COUNT(*) FROM envios_orden o \
             WHERE o.punto_destino_id = ? AND o.estado <> 'cancelada'), \
           (SELECT COUNT(DISTINCT e.orden_id) FROM envios_orden_evento e \
              JOIN envios_orden o ON o.id = e.orden_id \
             WHERE o.punto_destino_id = ? AND e.estado = 'en_punto'), \
           (SELECT COUNT(*) FROM envios_entrega_punto r WHERE r.punto_id = ?)",
    )
    .bind(punto_id)
    .bind(punto_id)
    .bind(punto_id)
    .fetch_one(conexion)
    .await?;
    Ok(ContadoresPunto {
        servicios: servicios.max(0) as u64,
        entregados: entregados.max(0) as u64,
        recogidos: recogidos.max(0) as u64,
    })
}
