//! Rutas HTTP de `envios` (propuesta, ADR-0010): bandeja de órdenes de envío de Logística y
//! seguimiento público por número de pedido (HU-17, HU-20, RF-26, PI-71) [PROPUESTA · RL2].
//!
//! Las reglas (quién puede, qué estados se encadenan, a quién se avisa) están en
//! [`envios::ordenes`] y [`envios::seguimiento`]; aquí solo se valida el formato y se traduce el
//! resultado.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, handler::Handler, middleware};
use envios::dominio::{DestinoValido, EstadoOrden, Origen, Recorrido, TipoOrden};
use envios::ordenes::{EventoOrden, FichaOrden, FiltroOrdenes, Orden, Recogida};
use envios::pedidos_puntos::{CambiosPedido, NuevoPedidoEntrePuntos};
use envios::seguimiento::SeguimientoPublico;
use envios::servicio::ServicioEnvios;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};

/// Rutas del módulo, relativas a `/api/v1/envios`.
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let limite_seguimiento = middleware::from_fn_with_state(limites.seguimiento.clone(), limitar);
    Router::new()
        .route("/ordenes", get(listar_ordenes).post(crear_pedido))
        .route(
            "/ordenes/{id}",
            get(consultar_orden)
                .patch(modificar_pedido)
                .delete(eliminar_pedido),
        )
        .route("/ordenes/{id}/estado", post(cambiar_estado_orden))
        .route("/ordenes/{id}/preparada", post(marcar_orden_preparada))
        .route(
            "/mis-envios/{pedido_id}/cancelacion",
            post(cancelar_mi_envio),
        )
        .route("/mi-punto/paquetes", get(paquetes_de_mi_punto))
        .route(
            "/mi-punto/paquetes/{codigo}/llegada",
            post(registrar_llegada_a_mi_punto),
        )
        .route(
            "/mi-punto/paquetes/{codigo}/entrega",
            post(entregar_en_mi_punto),
        )
        .route(
            "/seguimiento/{numero_pedido}",
            get(seguimiento_publico.layer(limite_seguimiento)),
        )
        .merge(crate::envios_tarifas::rutas())
        .merge(crate::envios_directos::rutas(limites))
        .merge(crate::envios_api_empresas::rutas(limites))
}

fn servicio(estado: &EstadoApp) -> ServicioEnvios {
    ServicioEnvios::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("orden de envío".into())))
}

fn instante(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Estado de una orden de envío. Desde un almacén propio: `recibida` → `en_preparacion` →
/// `en_transito` → `en_reparto` → `entregada`; desde el vendedor: `recibida` →
/// `recogida_pendiente` → `recogida` → `en_transito` → `en_reparto` → `entregada`; una
/// devolución: `recibida` → `recogida_pendiente` → `recogida` → `en_transito` → `en_centro` →
/// `devuelta`; a un punto de recogida (RF-64), tras `en_reparto` va `en_punto` y después
/// `entregada`; además `incidencia` y `cancelada` (**[PROVISIONAL] PI-112, PI-120, PI-122**).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoOrdenApi {
    Recibida,
    EnPreparacion,
    RecogidaPendiente,
    Recogida,
    EnTransito,
    EnReparto,
    /// En el punto de recogida, esperando al cliente (RF-64, PI-45).
    EnPunto,
    Entregada,
    EnCentro,
    Devuelta,
    Incidencia,
    Cancelada,
}

impl From<EstadoOrdenApi> for EstadoOrden {
    fn from(e: EstadoOrdenApi) -> Self {
        match e {
            EstadoOrdenApi::Recibida => EstadoOrden::Recibida,
            EstadoOrdenApi::EnPreparacion => EstadoOrden::EnPreparacion,
            EstadoOrdenApi::RecogidaPendiente => EstadoOrden::RecogidaPendiente,
            EstadoOrdenApi::Recogida => EstadoOrden::Recogida,
            EstadoOrdenApi::EnTransito => EstadoOrden::EnTransito,
            EstadoOrdenApi::EnReparto => EstadoOrden::EnReparto,
            EstadoOrdenApi::EnPunto => EstadoOrden::EnPunto,
            EstadoOrdenApi::Entregada => EstadoOrden::Entregada,
            EstadoOrdenApi::EnCentro => EstadoOrden::EnCentro,
            EstadoOrdenApi::Devuelta => EstadoOrden::Devuelta,
            EstadoOrdenApi::Incidencia => EstadoOrden::Incidencia,
            EstadoOrdenApi::Cancelada => EstadoOrden::Cancelada,
        }
    }
}

impl From<EstadoOrden> for EstadoOrdenApi {
    fn from(e: EstadoOrden) -> Self {
        match e {
            EstadoOrden::Recibida => EstadoOrdenApi::Recibida,
            EstadoOrden::EnPreparacion => EstadoOrdenApi::EnPreparacion,
            EstadoOrden::RecogidaPendiente => EstadoOrdenApi::RecogidaPendiente,
            EstadoOrden::Recogida => EstadoOrdenApi::Recogida,
            EstadoOrden::EnTransito => EstadoOrdenApi::EnTransito,
            EstadoOrden::EnReparto => EstadoOrdenApi::EnReparto,
            EstadoOrden::EnPunto => EstadoOrdenApi::EnPunto,
            EstadoOrden::Entregada => EstadoOrdenApi::Entregada,
            EstadoOrden::EnCentro => EstadoOrdenApi::EnCentro,
            EstadoOrden::Devuelta => EstadoOrdenApi::Devuelta,
            EstadoOrden::Incidencia => EstadoOrdenApi::Incidencia,
            EstadoOrden::Cancelada => EstadoOrdenApi::Cancelada,
        }
    }
}

/// De dónde sale la mercancía; decide el recorrido (**[PROVISIONAL] PI-120**).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum OrigenApi {
    AlmacenPropio,
    Vendedor,
    /// Devolución: la mercancía sale de casa del comprador (**[PROVISIONAL] PI-112**).
    Cliente,
}

impl From<Origen> for OrigenApi {
    fn from(o: Origen) -> Self {
        match o {
            Origen::AlmacenPropio => OrigenApi::AlmacenPropio,
            Origen::Vendedor => OrigenApi::Vendedor,
            Origen::Cliente => OrigenApi::Cliente,
        }
    }
}

/// Recorrido de la orden: `desde_almacen`, `desde_vendedor`, `devolucion` o, hasta un punto de
/// recogida (RF-64), `desde_almacen_a_punto` y `desde_vendedor_a_punto`
/// (**[PROVISIONAL] PI-112, PI-120**).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum RecorridoApi {
    DesdeAlmacen,
    DesdeVendedor,
    Devolucion,
    DesdeAlmacenAPunto,
    DesdeVendedorAPunto,
}

/// Entrega al comprador, devolución (RF-73, **[PROVISIONAL] PI-112**) o envío directo de un
/// cliente sin pedido (RF-145 [PROPUESTA · RL2]).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoOrdenApi {
    Entrega,
    Devolucion,
    Directo,
}

impl From<TipoOrdenApi> for TipoOrden {
    fn from(t: TipoOrdenApi) -> Self {
        match t {
            TipoOrdenApi::Entrega => TipoOrden::Entrega,
            TipoOrdenApi::Devolucion => TipoOrden::Devolucion,
            TipoOrdenApi::Directo => TipoOrden::Directo,
        }
    }
}

impl From<TipoOrden> for TipoOrdenApi {
    fn from(t: TipoOrden) -> Self {
        match t {
            TipoOrden::Entrega => TipoOrdenApi::Entrega,
            TipoOrden::Devolucion => TipoOrdenApi::Devolucion,
            TipoOrden::Directo => TipoOrdenApi::Directo,
        }
    }
}

impl From<Recorrido> for RecorridoApi {
    fn from(r: Recorrido) -> Self {
        match r {
            Recorrido::DesdeAlmacen => RecorridoApi::DesdeAlmacen,
            Recorrido::DesdeVendedor => RecorridoApi::DesdeVendedor,
            Recorrido::Devolucion => RecorridoApi::Devolucion,
            Recorrido::DesdeAlmacenAPunto => RecorridoApi::DesdeAlmacenAPunto,
            Recorrido::DesdeVendedorAPunto => RecorridoApi::DesdeVendedorAPunto,
        }
    }
}

fn pasos(r: Recorrido) -> Vec<EstadoOrdenApi> {
    r.pasos().iter().map(|e| (*e).into()).collect()
}

/// Filtros combinables y página del listado de órdenes.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaOrdenes {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Solo entregas, devoluciones o envíos directos.
    pub tipo: Option<TipoOrdenApi>,
    pub estado: Option<EstadoOrdenApi>,
    /// Texto contenido en el código de la orden, el número de pedido, el destinatario, la
    /// localidad o el código postal.
    pub q: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `creada_en`, `actualizada_en`, `estado`, `tipo`, `plazo_entrega`.
    /// Sin él, de la más reciente a la más antigua.
    pub orden: Option<String>,
}

/// Dirección de entrega copiada en la orden al admitirla.
#[derive(Debug, Serialize, ToSchema)]
pub struct DestinoApi {
    pub destinatario: String,
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    /// ISO 3166-1 alfa-2.
    pub pais: String,
}

impl From<DestinoValido> for DestinoApi {
    fn from(d: DestinoValido) -> Self {
        Self {
            destinatario: d.destinatario,
            linea1: d.linea1,
            linea2: d.linea2,
            codigo_postal: d.codigo_postal,
            localidad: d.localidad,
            provincia: d.provincia,
            pais: d.pais,
        }
    }
}

/// Orden de envío en el listado de la bandeja de Logística.
#[derive(Debug, Serialize, ToSchema)]
pub struct OrdenListado {
    /// Identificador, como texto.
    pub id: String,
    /// `ENV-2026-000123` (entrega) o `DEV-2026-000123` (devolución).
    pub codigo: String,
    pub tipo: TipoOrdenApi,
    /// En una devolución, la orden de entrega de la que sale, como texto.
    pub orden_origen_id: Option<String>,
    /// Motivo que dio el comprador al pedir la devolución.
    pub motivo: Option<String>,
    /// Pago del envío de vuelta (RF-57): `no_aplica`, `pendiente` o `simulado` (marcado como
    /// pagado sin cobro real, **[PROVISIONAL] PI-112**, RN-03).
    pub pago_vuelta: String,
    /// Pedido comercial que la origina, como texto (RN-22); `null` en un envío directo, cuyo
    /// `pedido_codigo` es su propio número (RF-145).
    pub pedido_id: Option<String>,
    /// `PED-2026-000123`.
    pub pedido_codigo: String,
    pub origen: OrigenApi,
    pub recorrido: RecorridoApi,
    /// Estados del recorrido, del primero al último (sin incidencia ni cancelación).
    pub pasos: Vec<EstadoOrdenApi>,
    /// Almacén propio de salida, como texto; vacío si la mercancía está en el vendedor.
    pub almacen_id: Option<String>,
    /// Punto de entrega donde se recoge, como texto (hoja del cliente; ADR-0027).
    pub punto_origen_id: Option<String>,
    /// Punto de entrega al que va, como texto (RF-64).
    pub punto_destino_id: Option<String>,
    pub unidades: u32,
    pub destino: DestinoApi,
    /// Fecha comprometida de entrega (AAAA-MM-DD).
    #[schema(value_type = String, example = "2026-12-18")]
    pub plazo_entrega: String,
    pub estado: EstadoOrdenApi,
    /// Alta de la orden (ISO 8601, UTC).
    pub creada_en: String,
    /// Último cambio (ISO 8601, UTC); igual que `creada_en` si no ha cambiado.
    pub actualizada_en: String,
}

impl From<Orden> for OrdenListado {
    fn from(o: Orden) -> Self {
        Self {
            id: o.id.to_string(),
            codigo: o.codigo,
            tipo: o.tipo.into(),
            orden_origen_id: o.orden_origen_id.map(|i| i.to_string()),
            motivo: o.motivo,
            pago_vuelta: o.pago_vuelta,
            pedido_id: o.pedido_id.map(|p| p.to_string()),
            pedido_codigo: o.pedido_codigo,
            origen: o.origen.into(),
            recorrido: o.recorrido.into(),
            pasos: pasos(o.recorrido),
            almacen_id: o.almacen_id.map(|a| a.to_string()),
            punto_origen_id: o.punto_origen_id.map(|p| p.to_string()),
            punto_destino_id: o.punto_destino_id.map(|p| p.to_string()),
            unidades: o.unidades,
            destino: o.destino.into(),
            plazo_entrega: o.plazo_entrega.to_string(),
            estado: o.estado.into(),
            creada_en: instante(o.creada_en),
            actualizada_en: instante(o.actualizada_en),
        }
    }
}

/// Página del listado de órdenes.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaOrdenes {
    pub datos: Vec<OrdenListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Órdenes que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Paso del historial de una orden (RF-25).
#[derive(Debug, Serialize, ToSchema)]
pub struct EventoOrdenApi {
    pub estado: EstadoOrdenApi,
    /// ISO 8601, UTC.
    pub momento: String,
    pub nota: Option<String>,
    /// Trabajador que hizo el cambio; vacío si lo provocó el cliente o el sistema.
    pub usuario_nombre: Option<String>,
}

impl From<EventoOrden> for EventoOrdenApi {
    fn from(e: EventoOrden) -> Self {
        Self {
            estado: e.estado.into(),
            momento: instante(e.momento),
            nota: e.nota,
            usuario_nombre: e.usuario_nombre,
        }
    }
}

/// Sitio donde Logística recoge la mercancía que custodia el vendedor (**[PROVISIONAL]
/// PI-119, PI-120**).
#[derive(Debug, Serialize, ToSchema)]
pub struct RecogidaApi {
    /// Vendedor (por ahora, el proveedor preferente del artículo), como texto.
    pub proveedor_id: Option<String>,
    /// En `destinatario`, quién entrega la mercancía.
    pub direccion: DestinoApi,
    pub telefono: Option<String>,
    pub unidades: u32,
}

impl From<Recogida> for RecogidaApi {
    fn from(r: Recogida) -> Self {
        Self {
            proveedor_id: r.proveedor_id.map(|p| p.to_string()),
            direccion: r.direccion.into(),
            telefono: r.telefono,
            unidades: r.unidades,
        }
    }
}

/// Ficha de una orden con su historial, del más antiguo al más reciente.
#[derive(Debug, Serialize, ToSchema)]
pub struct FichaOrdenApi {
    #[serde(flatten)]
    pub orden: OrdenListado,
    /// Dónde recoger la mercancía; vacío si sale de un almacén propio.
    pub recogidas: Vec<RecogidaApi>,
    /// Estados a los que puede pasar ahora, el paso siguiente primero; vacío si está cerrada.
    pub siguientes: Vec<EstadoOrdenApi>,
    pub eventos: Vec<EventoOrdenApi>,
    /// Cuándo dejó Almacén preparados todos sus paquetes (RF-51, ADR-0023); nulo si falta alguno.
    /// Solo cuenta en una orden en preparación: hasta entonces no entra en el reparto.
    pub preparada_en: Option<String>,
}

impl From<FichaOrden> for FichaOrdenApi {
    fn from(f: FichaOrden) -> Self {
        Self {
            orden: f.orden.into(),
            recogidas: f.recogidas.into_iter().map(Into::into).collect(),
            siguientes: f.siguientes.into_iter().map(Into::into).collect(),
            eventos: f.eventos.into_iter().map(Into::into).collect(),
            preparada_en: f.preparada_en.map(instante),
        }
    }
}

/// Cambio de estado de una orden.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionEstadoOrden {
    /// Estado al que pasa (`en_preparacion`, `en_transito`…). Si no existe, 422.
    #[schema(example = "en_preparacion")]
    pub estado: String,
    /// Explicación, hasta 255 caracteres. Obligatoria al abrir una incidencia.
    pub nota: Option<String>,
}

/// Destino que ve cualquiera: solo el código postal y la localidad.
#[derive(Debug, Serialize, ToSchema)]
pub struct DestinoPublicoApi {
    pub codigo_postal: String,
    pub localidad: String,
}

/// Paso del historial que ve cualquiera (sin notas internas).
#[derive(Debug, Serialize, ToSchema)]
pub struct PasoPublicoApi {
    pub estado: EstadoOrdenApi,
    /// ISO 8601, UTC.
    pub momento: String,
}

/// Seguimiento público de un pedido (RF-26, PI-71).
#[derive(Debug, Serialize, ToSchema)]
pub struct SeguimientoApi {
    /// `PED-2026-000123`.
    pub numero_pedido: String,
    /// `ENV-2026-000123`.
    pub orden_codigo: String,
    pub estado: EstadoOrdenApi,
    /// Estados del recorrido de la orden, del primero al último, para dibujar el camino.
    pub pasos: Vec<EstadoOrdenApi>,
    pub destino: DestinoPublicoApi,
    /// Fecha comprometida de entrega (AAAA-MM-DD).
    #[schema(value_type = String, example = "2026-12-18")]
    pub plazo_entrega: String,
    /// Si el pedido se recoge en un punto (RF-63, RF-64): cuál. Sin él, va a domicilio.
    pub punto_recogida: Option<PuntoDelSeguimientoApi>,
    /// Si ya espera en el punto: hasta cuándo se puede recoger (PI-45). ISO 8601, UTC.
    pub recoger_antes_de: Option<String>,
    /// Del más antiguo al más reciente.
    pub eventos: Vec<PasoPublicoApi>,
    /// Reparto en directo (RF-135, PI-110): solo si el envío va en una ruta planificada o en curso
    /// del módulo `reparto` y su parada sigue pendiente.
    pub directo: Option<DirectoApi>,
    /// Lugar de espera del paquete en el mapa público [PROPUESTA · RF-135].
    pub ubicacion: Option<UbicacionEsperaApi>,
}

/// Punto de espera en el almacén o en el origen de la recogida [PROPUESTA · RF-135].
#[derive(Debug, Serialize, ToSchema)]
pub struct UbicacionEsperaApi {
    pub tipo: TipoUbicacionEsperaApi,
    pub nombre: Option<String>,
    pub localidad: Option<String>,
    pub latitud: f64,
    pub longitud: f64,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoUbicacionEsperaApi {
    Almacen,
    Origen,
}

impl From<::reparto::directo::EsperaPublica> for UbicacionEsperaApi {
    fn from(espera: ::reparto::directo::EsperaPublica) -> Self {
        use ::reparto::dominio::LugarEspera;

        Self {
            tipo: match espera.tipo {
                LugarEspera::Almacen => TipoUbicacionEsperaApi::Almacen,
                LugarEspera::Origen => TipoUbicacionEsperaApi::Origen,
            },
            nombre: espera.nombre,
            localidad: espera.localidad,
            latitud: espera.punto.latitud,
            longitud: espera.punto.longitud,
        }
    }
}

/// Reparto en directo de un envío, para cualquiera con su número (RF-135, RN-26; PI-109, PI-110;
/// ADR-0023). La posición y el destino van redondeados a unos 100 m **[PROVISIONAL · PI-112]**.
#[derive(Debug, Serialize, ToSchema)]
pub struct DirectoApi {
    /// La ruta ya ha salido del almacén.
    pub en_curso: bool,
    /// La ruta está en curso y el umbral permite mostrar la furgoneta.
    pub visible: bool,
    /// Parámetro `reparto.paradas_ver_posicion`: 0 por defecto, durante todo el reparto.
    pub umbral: u32,
    /// Paradas que el repartidor hará antes de la de este envío.
    pub paradas_antes: u32,
    /// Hora estimada de llegada (PI-31). ISO 8601, UTC.
    pub hora_estimada: Option<String>,
    /// Solo si `visible`: posición aproximada de la furgoneta.
    pub posicion: Option<PosicionDirectoApi>,
    /// Solo si `visible`: destino aproximado (nunca la dirección).
    pub destino: Option<CoordenadasApi>,
    /// Solo si `visible`: minutos que faltan, en línea recta (ADR-0023, RNF-18).
    pub minutos: Option<u32>,
}

/// Posición aproximada de la furgoneta.
#[derive(Debug, Serialize, ToSchema)]
pub struct PosicionDirectoApi {
    pub latitud: f64,
    pub longitud: f64,
    /// Cuándo se tomó. ISO 8601, UTC. Nulo si la ruta acaba de salir del centro y aún no ha
    /// mandado ninguna: entonces es la del centro logístico.
    pub momento: Option<String>,
}

/// Coordenadas aproximadas.
#[derive(Debug, Serialize, ToSchema)]
pub struct CoordenadasApi {
    pub latitud: f64,
    pub longitud: f64,
}

impl From<::reparto::directo::DirectoPublico> for DirectoApi {
    fn from(d: ::reparto::directo::DirectoPublico) -> Self {
        Self {
            en_curso: d.en_curso,
            visible: d.visible,
            umbral: d.umbral,
            paradas_antes: d.paradas_antes,
            hora_estimada: d.hora_estimada.map(instante),
            posicion: d.posicion.map(|p| PosicionDirectoApi {
                latitud: p.punto.latitud,
                longitud: p.punto.longitud,
                momento: p.momento.map(instante),
            }),
            destino: d.destino.map(|p| CoordenadasApi {
                latitud: p.latitud,
                longitud: p.longitud,
            }),
            minutos: d.minutos,
        }
    }
}

/// Punto de recogida del pedido: los datos públicos de RF-63.
#[derive(Debug, Serialize, ToSchema)]
pub struct PuntoDelSeguimientoApi {
    /// `PUN-000001`.
    pub codigo: String,
    pub nombre_comercio: String,
    pub linea1: String,
    pub codigo_postal: String,
    pub localidad: String,
}

impl From<SeguimientoPublico> for SeguimientoApi {
    fn from(s: SeguimientoPublico) -> Self {
        Self {
            numero_pedido: s.numero_pedido,
            orden_codigo: s.orden_codigo,
            estado: s.estado.into(),
            pasos: pasos(s.recorrido),
            destino: DestinoPublicoApi {
                codigo_postal: s.codigo_postal,
                localidad: s.localidad,
            },
            plazo_entrega: s.plazo_entrega.to_string(),
            punto_recogida: s.punto_recogida.map(|p| PuntoDelSeguimientoApi {
                codigo: p.codigo,
                nombre_comercio: p.nombre_comercio,
                linea1: p.linea1,
                codigo_postal: p.codigo_postal,
                localidad: p.localidad,
            }),
            recoger_antes_de: s.recoger_antes_de.map(instante),
            eventos: s
                .eventos
                .into_iter()
                .map(|e| PasoPublicoApi {
                    estado: e.estado.into(),
                    momento: instante(e.momento),
                })
                .collect(),
            directo: None,
            ubicacion: None,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Lista las órdenes de envío, de la más reciente a la más antigua (permiso
/// `envios.ordenes_ver`; HU-17) **[PROPUESTA · RL2]**.
#[utoipa::path(
    get,
    path = "/api/v1/envios/ordenes",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaOrdenes),
    responses(
        (status = 200, description = "Página de órdenes, por defecto de la más reciente a la más antigua", body = PaginaOrdenes),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Página, tamaño o búsqueda fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_ordenes(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaOrdenes>,
) -> Result<Json<PaginaOrdenes>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_ordenes(
            &actual.sesion.sujeto,
            &FiltroOrdenes {
                tipo: consulta.tipo.map(Into::into),
                estado: consulta.estado.map(Into::into),
                q: consulta.q.as_deref(),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaOrdenes {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Ficha de una orden de envío con su historial (permiso `envios.ordenes_ver`; RF-25).
#[utoipa::path(
    get,
    path = "/api/v1/envios/ordenes/{id}",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la orden")),
    responses(
        (status = 200, description = "Ficha de la orden", body = FichaOrdenApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La orden no existe", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn consultar_orden(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FichaOrdenApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .consultar_orden(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(ficha.into()))
}

/// Pasa una orden de envío a otro estado (permiso `envios.ordenes_gestionar`) y deja el aviso
/// para el Marketplace, que avisa al comprador (HU-20, **[PROVISIONAL] PI-122**). Devuelve la
/// ficha actualizada.
#[utoipa::path(
    post,
    path = "/api/v1/envios/ordenes/{id}/estado",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la orden")),
    request_body = PeticionEstadoOrden,
    responses(
        (status = 200, description = "Estado cambiado; ficha actualizada", body = FichaOrdenApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La orden no existe", body = crate::error::Problema),
        (status = 409, description = "La orden no puede pasar a ese estado", body = crate::error::Problema),
        (status = 422, description = "Estado inexistente o falta la nota de una incidencia", body = crate::error::Problema)
    )
)]
pub async fn cambiar_estado_orden(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionEstadoOrden>,
) -> Result<Json<FichaOrdenApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (ficha, avisado) = servicio(&estado)
        .cambiar_estado_orden(
            &actual.sesion.sujeto,
            id_de(&id)?,
            &peticion.estado,
            peticion.nota.as_deref(),
        )
        .await?;
    // Una cancelación se anuncia para que el reparto anule la parada y avise al repartidor
    // (RF-55, RF-74, ADR-0023).
    if ficha.orden.estado == envios::interfaz::Estado::Cancelada {
        envios::interfaz::anunciar_cancelacion(&estado.eventos, ficha.orden.id);
    }
    // El aviso al comprador lo da el Marketplace cuando le llega el de Logística (PI-122); al
    // cliente de un envío directo lo avisa Logística, y su campana se entera al momento (RNF-12).
    if let Some(usuario) = avisado {
        notif::interfaz::anunciar(&estado.eventos, &[usuario]);
    }
    Ok(Json(ficha.into()))
}

/// Almacén deja preparados los paquetes de una orden en preparación (permiso
/// `envios.ordenes_gestionar`; RF-51, ADR-0023). La orden sigue «en preparación» hasta que el
/// reparto la mete en una ruta; si el día ya está planificado, se intenta meter en las rutas en
/// marcha. Devuelve la ficha con `preparada_en`.
#[utoipa::path(
    post,
    path = "/api/v1/envios/ordenes/{id}/preparada",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la orden")),
    responses(
        (status = 200, description = "Paquetes preparados; ficha actualizada", body = FichaOrdenApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La orden no existe", body = crate::error::Problema),
        (status = 409, description = "La orden no está en preparación o ya estaba preparada", body = crate::error::Problema)
    )
)]
pub async fn marcar_orden_preparada(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FichaOrdenApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .marcar_preparada(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    // El reparto la mete en las rutas del día si ya está planificado (ADR-0023).
    envios::interfaz::anunciar_preparada(&estado.eventos, ficha.orden.id);
    Ok(Json(ficha.into()))
}

/// Cancelación de un envío propio.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCancelacion {
    /// Por qué se cancela, hasta 255 caracteres. Opcional.
    pub motivo: Option<String>,
}

/// Envío cancelado por su cliente.
#[derive(Debug, Serialize, ToSchema)]
pub struct EnvioCanceladoApi {
    pub pedido_id: String,
    #[schema(example = "PED-2026-000123")]
    pub pedido_codigo: String,
    #[schema(example = "ENV-2026-000123")]
    pub orden_codigo: String,
    /// Estado en el que estaba al cancelarlo.
    pub anterior: EstadoOrdenApi,
    /// Ya iba en la furgoneta: no se entrega y vuelve a la sede al terminar la ruta (RF-74,
    /// RN-10).
    pub durante_reparto: bool,
}

/// El cliente cancela el envío de un pedido suyo, también durante el reparto (permiso
/// `envios.mis_envios_cancelar_devolver`; RF-74, §7.3, RN-10) **[PROVISIONAL · PI-112]**. Se
/// avisa al repartidor si ya iba en reparto (RF-55) y al comprador por el Marketplace (PI-122).
/// No devuelve el dinero por sí sola: el reembolso lo tramita Contabilidad.
#[utoipa::path(
    post,
    path = "/api/v1/envios/mis-envios/{pedido_id}/cancelacion",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("pedido_id" = String, Path, description = "Pedido cuyo envío se cancela")),
    request_body = PeticionCancelacion,
    responses(
        (status = 200, description = "Envío cancelado", body = EnvioCanceladoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido no tiene envío o no es tuyo", body = crate::error::Problema),
        (status = 409, description = "Ya no se puede cancelar (entregado, cancelado…)", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn cancelar_mi_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(pedido_id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionCancelacion>,
) -> Result<Json<EnvioCanceladoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = pedido_id
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("pedido".into())))?;
    let cancelado = servicio(&estado)
        .cancelar_mi_envio(&actual.sesion.sujeto, id, peticion.motivo.as_deref())
        .await?;
    // El reparto anula la parada y avisa al repartidor (RF-55, ADR-0023).
    envios::interfaz::anunciar_cancelacion(&estado.eventos, cancelado.orden_id);
    Ok(Json(EnvioCanceladoApi {
        pedido_id: cancelado.pedido_id.to_string(),
        pedido_codigo: cancelado.pedido_codigo,
        orden_codigo: cancelado.orden_codigo,
        anterior: cancelado.anterior.into(),
        durante_reparto: cancelado.durante_reparto,
    }))
}

/// Seguimiento público de un pedido por su número, sin sesión (RF-26, PI-71) **[PROPUESTA ·
/// RL2]**. Enseña el estado, el plazo, el código postal y la localidad de destino y los pasos
/// del historial; nunca el destinatario, la calle ni las notas internas. Con el módulo `reparto`
/// activo añade `directo` para la ruta y `ubicacion` para mostrar el almacén o el origen
/// cuando corresponda **[PROPUESTA · RF-135, RN-26]**. Por defecto, la furgoneta se ve
/// durante todo el reparto. La posición de la furgoneta y la del origen de la recogida se
/// redondean a unos 100 m (PI-110) **[PROVISIONAL · PI-112]**.
#[utoipa::path(
    get,
    path = "/api/v1/envios/seguimiento/{numero_pedido}",
    tag = "envios",
    params(("numero_pedido" = String, Path, description = "Número del pedido (`PED-2026-000123`)")),
    responses(
        (status = 200, description = "Estado del envío del pedido", body = SeguimientoApi),
        (status = 404, description = "No hay ningún envío con ese número de pedido", body = crate::error::Problema),
        (status = 429, description = "Demasiadas consultas desde la misma IP (**[PROVISIONAL]** por defecto, 30 por minuto); `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn seguimiento_publico(
    State(estado): State<EstadoApp>,
    Path(numero_pedido): Path<String>,
) -> Result<Json<SeguimientoApi>, ErrorApi> {
    let seguimiento = servicio(&estado)
        .seguimiento_publico(&numero_pedido)
        .await?;
    let orden_id = seguimiento.orden_id;
    let mut respuesta = SeguimientoApi::from(seguimiento);
    if estado.modulo_activo(::reparto::CODIGO) {
        let reparto = ::reparto::servicio::ServicioReparto::new(estado.pool.clone());
        respuesta.directo = reparto.directo_publico(orden_id).await?.map(Into::into);
        let directo = respuesta.directo.as_ref();
        if !directo.is_some_and(|d| d.visible) {
            respuesta.ubicacion = reparto
                .espera_publica(orden_id, directo.map(|d| d.en_curso))
                .await?
                .map(Into::into);
        }
    }
    Ok(Json(respuesta))
}

// ---------------------------------------------------------------------------------------------
// «Mi punto»: paquetes del punto de recogida del comercio (RF-64, P-14)
// ---------------------------------------------------------------------------------------------

/// Paquete de un punto como lo ve su comercio: sin teléfono, dirección ni contenido (P-14).
#[derive(Debug, Serialize, ToSchema)]
pub struct PaqueteDePuntoApi {
    /// `ENV-2026-000123`: el número de la etiqueta.
    pub codigo: String,
    /// Nombre de quien lo recoge.
    pub destinatario: String,
    /// `en_transito` o `en_reparto` (viene), `en_punto` (espera), `entregada` (recogido) o
    /// `incidencia`.
    pub estado: EstadoOrdenApi,
    pub bultos: u32,
    /// Cuándo llegó al punto. ISO 8601, UTC.
    pub llegada_en: Option<String>,
    /// Hasta cuándo lo guarda el punto (PI-45). ISO 8601, UTC.
    pub vence_en: Option<String>,
    /// Sigue en el punto y ya pasó el plazo: vuelve al almacén (PI-46).
    pub plazo_vencido: bool,
    /// Cuándo lo recogió el cliente. ISO 8601, UTC.
    pub recogido_en: Option<String>,
}

impl From<envios::mi_punto::PaqueteDePunto> for PaqueteDePuntoApi {
    fn from(p: envios::mi_punto::PaqueteDePunto) -> Self {
        Self {
            codigo: p.codigo,
            destinatario: p.destinatario,
            estado: p.estado.into(),
            bultos: p.bultos,
            llegada_en: p.llegada_en.map(instante),
            vence_en: p.vence_en.map(instante),
            plazo_vencido: p.plazo_vencido,
            recogido_en: p.recogido_en.map(instante),
        }
    }
}

/// Paquetes del punto del comercio: los que vienen, los que esperan y los recogidos los últimos
/// 7 días.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaquetesDeMiPuntoApi {
    /// `PUN-000001`.
    pub punto_codigo: String,
    pub nombre_comercio: String,
    /// Días que el punto guarda un paquete (PI-45).
    pub dias_custodia: u8,
    pub capacidad_maxima: u32,
    /// Paquetes que vienen o esperan en el punto.
    pub ocupacion: u64,
    /// Primero los que esperan; después los que vienen y los recogidos.
    pub paquetes: Vec<PaqueteDePuntoApi>,
}

/// Datos de quien recoge el paquete (PI-48) **[PROVISIONAL] PI-112**.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionEntregaEnPunto {
    /// Nombre y apellidos de quien recoge.
    pub nombre: String,
    /// DNI o NIE (se admiten espacios y guiones).
    pub documento: String,
    /// Firma como imagen PNG en data URL (`data:image/png;base64,…`), hasta 300 KB.
    pub firma: String,
}

/// Paquetes del punto de recogida de la cuenta (permiso `puntos.mi_punto_gestionar`; RF-64,
/// P-14) **[PROPUESTA]**.
#[utoipa::path(
    get,
    path = "/api/v1/envios/mi-punto/paquetes",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Paquetes del punto", body = PaquetesDeMiPuntoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La cuenta no tiene punto de recogida vinculado", body = crate::error::Problema)
    )
)]
pub async fn paquetes_de_mi_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<PaquetesDeMiPuntoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .paquetes_de_mi_punto(&actual.sesion.sujeto)
        .await?;
    Ok(Json(PaquetesDeMiPuntoApi {
        punto_codigo: p.punto_codigo,
        nombre_comercio: p.nombre_comercio,
        dias_custodia: p.dias_custodia,
        capacidad_maxima: p.capacidad_maxima,
        ocupacion: p.ocupacion,
        paquetes: p.paquetes.into_iter().map(Into::into).collect(),
    }))
}

/// El comercio registra que un paquete ha llegado a su punto: pasa a `en_punto` y empieza el
/// plazo de custodia (permiso `puntos.mi_punto_gestionar`; RF-64, PI-45) **[PROPUESTA]**.
#[utoipa::path(
    post,
    path = "/api/v1/envios/mi-punto/paquetes/{codigo}/llegada",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Número de la etiqueta (`ENV-2026-000123`)")),
    responses(
        (status = 200, description = "Llegada registrada", body = PaqueteDePuntoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No es un paquete de su punto", body = crate::error::Problema),
        (status = 409, description = "Todavía no ha salido a reparto o ya está en el punto", body = crate::error::Problema)
    )
)]
pub async fn registrar_llegada_a_mi_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
) -> Result<Json<PaqueteDePuntoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .registrar_llegada_a_mi_punto(&actual.sesion.sujeto, &codigo)
        .await?;
    Ok(Json(p.into()))
}

/// El comercio entrega un paquete al cliente con su nombre, DNI o NIE y firma (permiso
/// `puntos.mi_punto_gestionar`; RF-64, PI-48) **[PROPUESTA]** **[PROVISIONAL] PI-112**.
#[utoipa::path(
    post,
    path = "/api/v1/envios/mi-punto/paquetes/{codigo}/entrega",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Número de la etiqueta (`ENV-2026-000123`)")),
    request_body = PeticionEntregaEnPunto,
    responses(
        (status = 200, description = "Entregado al cliente", body = PaqueteDePuntoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No es un paquete de su punto", body = crate::error::Problema),
        (status = 409, description = "El paquete no está en el punto", body = crate::error::Problema),
        (status = 422, description = "Faltan el nombre o la firma, o el documento no es un DNI ni un NIE válido", body = crate::error::Problema)
    )
)]
pub async fn entregar_en_mi_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionEntregaEnPunto>,
) -> Result<Json<PaqueteDePuntoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .entregar_en_mi_punto(
            &actual.sesion.sujeto,
            &codigo,
            &peticion.nombre,
            &peticion.documento,
            &peticion.firma,
        )
        .await?;
    Ok(Json(p.into()))
}

// ---------------------------------------------------------------------------------------------
// Pedidos con punto de origen y de destino (hoja del cliente, 21 dic 2026; ADR-0027)
// ---------------------------------------------------------------------------------------------

fn id_campo(campo: &str, texto: Option<&str>) -> Result<Option<u64>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            t.parse().map_err(|_| {
                ErrorApi(ErrorNucleo::validacion(
                    campo,
                    "debe ser un identificador numérico",
                ))
            })
        })
        .transpose()
}

fn fecha_campo(campo: &str, texto: Option<&str>) -> Result<Option<chrono::NaiveDate>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").map_err(|_| {
                ErrorApi(ErrorNucleo::validacion(
                    campo,
                    "debe ser una fecha AAAA-MM-DD",
                ))
            })
        })
        .transpose()
}

/// Pedido nuevo entre dos puntos de entrega.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionNuevoPedido {
    /// Punto donde se recoge (identificador, como texto). Obligatorio.
    pub punto_origen_id: Option<String>,
    /// Punto al que va (identificador, como texto). Obligatorio y distinto del de origen.
    pub punto_destino_id: Option<String>,
    /// Quién lo recibe; por defecto, el comercio del punto de destino.
    pub destinatario: Option<String>,
    /// Por defecto, 1.
    pub unidades: Option<u32>,
    /// Peso total en gramos; sin él, el de las unidades por defecto.
    pub peso_g: Option<u32>,
    /// `AAAA-MM-DD`; por defecto, dentro de dos días.
    pub plazo_entrega: Option<String>,
}

/// Cambios sobre un pedido que todavía no ha salido. Lo que no se envía no se toca;
/// `punto_origen_id: null` lo quita.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionModificarPedido {
    #[serde(default, deserialize_with = "crate::catalogo::anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub punto_origen_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "crate::catalogo::anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub punto_destino_id: Option<Option<String>>,
    pub destinatario: Option<String>,
    pub unidades: Option<u32>,
    /// `AAAA-MM-DD`.
    pub plazo_entrega: Option<String>,
}

/// Da de alta un pedido entre dos puntos de entrega (permiso `envios.envios_crear`). Sigue el
/// mismo camino que las demás órdenes (preparación, reparto, seguimiento).
#[utoipa::path(
    post,
    path = "/api/v1/envios/ordenes",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoPedido,
    responses(
        (status = 201, description = "Pedido creado; su ficha", body = FichaOrdenApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Falta un punto, son el mismo, no existe o está de baja, u otro dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionNuevoPedido>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .crear_pedido_entre_puntos(
            &actual.sesion.sujeto,
            &NuevoPedidoEntrePuntos {
                punto_origen_id: id_campo("punto_origen_id", p.punto_origen_id.as_deref())?,
                punto_destino_id: id_campo("punto_destino_id", p.punto_destino_id.as_deref())?,
                destinatario: p.destinatario.as_deref(),
                unidades: p.unidades,
                peso_g: p.peso_g,
                plazo_entrega: fecha_campo("plazo_entrega", p.plazo_entrega.as_deref())?,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(FichaOrdenApi::from(ficha))).into_response())
}

/// Cambia el punto de origen o de destino, el destinatario, las unidades o el plazo de un pedido
/// que todavía no ha salido (permiso `envios.envios_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/envios/ordenes/{id}",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la orden")),
    request_body = PeticionModificarPedido,
    responses(
        (status = 200, description = "Pedido modificado; su ficha", body = FichaOrdenApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La orden no existe", body = crate::error::Problema),
        (status = 409, description = "Ya ha salido", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido o no hay cambios", body = crate::error::Problema)
    )
)]
pub async fn modificar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionModificarPedido>,
) -> Result<Json<FichaOrdenApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let anulable =
        |campo: &str, v: &Option<Option<String>>| -> Result<Option<Option<u64>>, ErrorApi> {
            match v {
                None => Ok(None),
                Some(None) => Ok(Some(None)),
                Some(Some(t)) => Ok(Some(id_campo(campo, Some(t))?)),
            }
        };
    let ficha = servicio(&estado)
        .modificar_pedido(
            &actual.sesion.sujeto,
            id_de(&id)?,
            &CambiosPedido {
                punto_origen_id: anulable("punto_origen_id", &p.punto_origen_id)?,
                punto_destino_id: anulable("punto_destino_id", &p.punto_destino_id)?,
                destinatario: p.destinatario.as_deref(),
                unidades: p.unidades,
                plazo_entrega: fecha_campo("plazo_entrega", p.plazo_entrega.as_deref())?,
            },
        )
        .await?;
    Ok(Json(ficha.into()))
}

/// Borra un pedido entre puntos que dio de alta Logística y sigue «recibido» sin moverse
/// (permiso `envios.envios_eliminar`). Los demás se cancelan con `POST /ordenes/{id}/estado`.
#[utoipa::path(
    delete,
    path = "/api/v1/envios/ordenes/{id}",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la orden")),
    responses(
        (status = 204, description = "Pedido borrado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La orden no existe", body = crate::error::Problema),
        (status = 409, description = "Viene de una compra o de un cliente, o ya se ha movido: se cancela", body = crate::error::Problema)
    )
)]
pub async fn eliminar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_pedido(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
