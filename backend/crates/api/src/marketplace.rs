//! Rutas HTTP de `marketplace` (propuesta, ADR-0010) **[PROPUESTA · RL2]**: escaparate público y
//! compras del cliente (RF-142, RF-143, RF-144; HU-18).
//!
//! El escaparate se consulta sin sesión y solo desde la red local (RNF-18, ADR-0016,
//! decisión del Product Owner del 18 dic 2026).
//!
//! Las reglas (qué se ve, quién compra, qué se crea al confirmar) están en
//! [`marketplace::escaparate`] y [`marketplace::compras`]. La capa HTTP aplica el filtro de red,
//! valida el formato y traduce el resultado.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router, handler::Handler, middleware};
use marketplace::compras::{Compra, DireccionNueva, FiltroMisCompras, MiDireccion, NuevaCompra};
use marketplace::dominio::{LineaCompra, TAM_ESCAPARATE};
use marketplace::escaparate::{ArticuloEscaparate, FiltroEscaparate};
use marketplace::logistica::AvisoLogistica;
use marketplace::productos::{
    EstadoProducto, FichaProducto, FiltroProductos, Producto, Publicacion,
};
use marketplace::servicio::{Pagina, ServicioMarketplace};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::ImporteApi;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};
use crate::red_local::solo_red_local;

/// Tamaño máximo del cuerpo de un aviso de Logística. Un aviso es un JSON pequeño; sin este
/// tope, cualquiera podría mandar cuerpos de 10 MiB y hacer que el servidor calcule su firma.
const LIMITE_AVISO: usize = 64 * 1024;
use crate::terceros::DireccionApi;

/// Rutas del módulo, relativas a `/api/v1/marketplace`.
///
/// Todas las del comprador llevan límite de peticiones por IP (QA-01, RF-142 a RF-144): las
/// lecturas comparten un cupo y las compras y devoluciones tienen otro más estricto. El aviso de
/// Logística no lo lleva, porque llega en ráfagas desde el propio servidor de Logística y sin
/// firma válida no toca la base de datos; solo tiene un tope de tamaño. Las fichas de productos
/// de clientes (RF-146) exigen sesión y permiso, como el resto del ERP, y no llevan límite.
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let lecturas = middleware::from_fn_with_state(limites.marketplace.clone(), limitar);
    let compras = middleware::from_fn_with_state(limites.marketplace_compras.clone(), limitar);
    // El escaparate público solo responde en la red local (QA-16, RNF-18, ADR-0016).
    let escaparate = Router::new()
        .route(
            "/escaparate",
            get(listar_escaparate.layer(lecturas.clone())),
        )
        .route(
            "/escaparate/{articulo_id}",
            get(consultar_articulo.layer(lecturas.clone())),
        )
        .route_layer(middleware::from_fn(solo_red_local));
    Router::new()
        .merge(escaparate)
        .route("/compras", post(comprar.layer(compras.clone())))
        .route(
            "/mis-compras",
            get(listar_mis_compras.layer(lecturas.clone())),
        )
        .route(
            "/mis-direcciones",
            get(listar_mis_direcciones.layer(lecturas)),
        )
        .route(
            "/compras/{pedido_id}/devolucion",
            post(solicitar_devolucion.layer(compras)),
        )
        .route(
            "/logistica/avisos",
            post(recibir_aviso_logistica.layer(DefaultBodyLimit::max(LIMITE_AVISO))),
        )
        .merge(rutas_productos())
        .merge(crate::marketplace_pagos::rutas(limites))
}

pub(crate) fn servicio(estado: &EstadoApp) -> ServicioMarketplace {
    ServicioMarketplace::new(estado.pool.clone())
}

fn instante(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Búsqueda y página del escaparate.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaEscaparate {
    /// Texto contenido en el nombre, el código, el EAN o el fabricante (hasta 100 caracteres).
    pub q: Option<String>,
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 24.
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `nombre`, `codigo`, `precio_venta`.
    /// Sin él, por nombre.
    pub orden: Option<String>,
}

/// Artículo del escaparate.
#[derive(Debug, Serialize, ToSchema)]
pub struct ArticuloEscaparateApi {
    pub id: String,
    pub codigo: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    /// Precio de venta sin impuestos.
    pub precio_venta: ImporteApi,
    /// Porcentaje del impuesto (21.0 es el 21 %).
    #[schema(example = 21.0)]
    pub porcentaje_impuesto: f64,
    pub disponible: bool,
    /// Unidades disponibles, si amaSón lleva las existencias del artículo; si no (mercancía del
    /// vendedor o dropshipping), `null` [PROVISIONAL · PI-120].
    pub existencias: Option<u64>,
    /// `almacen_propio` o `vendedor` [PROVISIONAL · PI-120].
    #[schema(example = "almacen_propio")]
    pub origen_stock: String,
    /// URL de su foto, relativa a `/api/v1`, si tiene; cambia cuando cambia la foto.
    /// [PROPUESTA · RF-142]
    #[schema(example = "/catalogo/articulos/12/imagen?v=3f2a9c0d1b4e5f60")]
    pub imagen: Option<String>,
}

impl From<ArticuloEscaparate> for ArticuloEscaparateApi {
    fn from(a: ArticuloEscaparate) -> Self {
        Self {
            id: a.id.to_string(),
            codigo: a.codigo,
            nombre: a.nombre,
            descripcion: a.descripcion,
            precio_venta: ImporteApi {
                centimos: a.precio_venta_cent,
                moneda: a.moneda,
            },
            porcentaje_impuesto: a.porcentaje_impuesto_centesimas as f64 / 100.0,
            disponible: a.disponible,
            existencias: a.existencias,
            imagen: crate::catalogo::url_imagen(a.id, a.imagen_huella.as_deref()),
            origen_stock: a.origen_stock,
        }
    }
}

/// Página del escaparate.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaEscaparate {
    pub datos: Vec<ArticuloEscaparateApi>,
    pub pagina: u32,
    pub tam: u32,
    /// Artículos que cumplen la búsqueda, en todas las páginas.
    pub total: u64,
}

/// Línea del carrito.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct LineaCompraApi {
    /// Identificador del artículo, como texto.
    pub articulo_id: String,
    /// Unidades, entre 1 y 999. Si el artículo se repite, se suman.
    #[schema(example = 1)]
    pub cantidad: u32,
}

/// Datos de una compra.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct PeticionCompra {
    /// Entre 1 y 50 artículos distintos.
    pub lineas: Vec<LineaCompraApi>,
    /// Una de las direcciones del cliente. Sin ella (o `null`), se usa su dirección de envío
    /// predeterminada.
    pub direccion_entrega_id: Option<String>,
    /// Dirección nueva escrita al comprar: se comprueba, se guarda entre las de envío del
    /// cliente y la compra va a ella. No se envía junto con `direccion_entrega_id`.
    #[serde(default)]
    pub direccion_nueva: Option<DireccionNuevaApi>,
    /// Código del punto de recogida (`PUN-000001`, de `GET /puntos/disponibles`) para recogerlo
    /// allí en lugar de en casa (RF-63, RF-64) **[PROPUESTA]**. 409 si el punto no admite envíos
    /// o está lleno.
    #[serde(default)]
    pub punto_recogida: Option<String>,
}

/// Dirección nueva para recibir una compra (RF-142).
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct DireccionNuevaApi {
    #[serde(flatten)]
    pub direccion: DireccionApi,
    /// Si pasa a ser la dirección de envío por defecto. Por defecto, no.
    #[serde(default)]
    pub predeterminada: bool,
}

/// Dirección guardada del comprador.
#[derive(Debug, Serialize, ToSchema)]
pub struct MiDireccionApi {
    pub id: String,
    /// La que se usa si no se elige ninguna.
    pub predeterminada: bool,
    pub direccion: DireccionApi,
}

impl From<MiDireccion> for MiDireccionApi {
    fn from(d: MiDireccion) -> Self {
        Self {
            id: d.id.to_string(),
            predeterminada: d.predeterminada,
            direccion: DireccionApi {
                linea1: d.direccion.linea1,
                linea2: d.direccion.linea2,
                codigo_postal: d.direccion.codigo_postal,
                localidad: d.direccion.localidad,
                provincia: d.direccion.provincia,
                pais: Some(d.direccion.pais),
            },
        }
    }
}

/// Compra confirmada: pedido comercial y orden de envío de Logística.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct CompraConfirmadaApi {
    pub pedido_id: String,
    #[schema(example = "PED-2026-000123")]
    pub pedido_codigo: String,
    #[schema(example = "ENV-2026-000123")]
    pub orden_codigo: String,
    /// Código de la factura inmediata. Es null si el cobro queda a cuenta (PI-66).
    #[schema(example = "A2026-000123", required = true)]
    pub factura_codigo: Option<String>,
    /// Total con impuestos.
    pub total: ImporteApi,
    /// Fecha de entrega comprometida (AAAA-MM-DD) [PROVISIONAL · PI-120].
    #[schema(example = "2026-12-17")]
    pub plazo_entrega: String,
}

/// Página y tamaño de «Mis compras».
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMisCompras {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `momento`, `pedido_codigo`.
    /// Sin él, de la más reciente a la más antigua.
    pub orden: Option<String>,
}

/// Compra del cliente con el estado de su orden de envío.
#[derive(Debug, Serialize, ToSchema)]
pub struct CompraApi {
    pub pedido_id: String,
    pub pedido_codigo: String,
    /// Fecha y hora de la compra (UTC).
    pub momento: String,
    pub numero_lineas: usize,
    /// Total con impuestos.
    pub total: ImporteApi,
    pub orden_codigo: Option<String>,
    /// Estado de la orden de envío: `recibida`, `en_preparacion`, `recogida_pendiente`,
    /// `recogida`, `en_transito`, `en_reparto`, `entregada`, `incidencia` o `cancelada`.
    pub estado_envio: Option<String>,
    /// Fecha de entrega comprometida (AAAA-MM-DD).
    pub plazo_entrega: Option<String>,
    /// Devolución más reciente del pedido, si la hay [PROVISIONAL · PI-112].
    #[schema(example = "DEV-2026-000045")]
    pub devolucion_codigo: Option<String>,
    /// Estado de esa devolución: `recibida`, `recogida_pendiente`, `recogida`, `en_transito`,
    /// `en_centro`, `devuelta`, `incidencia` o `cancelada`.
    pub estado_devolucion: Option<String>,
    /// Último día para pedir la devolución (AAAA-MM-DD), si ya se entregó (RF-78, PI-55).
    pub devolver_hasta: Option<String>,
    /// Si hoy se puede pedir la devolución.
    pub puede_devolver: bool,
}

impl From<Compra> for CompraApi {
    fn from(c: Compra) -> Self {
        Self {
            pedido_id: c.pedido_id.to_string(),
            pedido_codigo: c.pedido_codigo,
            momento: instante(c.momento),
            numero_lineas: c.numero_lineas,
            total: ImporteApi {
                centimos: c.total_cent,
                moneda: c.moneda,
            },
            orden_codigo: c.orden_codigo,
            estado_envio: c.estado_envio,
            plazo_entrega: c.plazo_entrega.map(|f| f.to_string()),
            devolucion_codigo: c.devolucion_codigo,
            estado_devolucion: c.estado_devolucion,
            devolver_hasta: c.devolver_hasta.map(|f| f.to_string()),
            puede_devolver: c.puede_devolver,
        }
    }
}

/// Página de «Mis compras».
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaCompras {
    pub datos: Vec<CompraApi>,
    pub pagina: u32,
    pub tam: u32,
    /// Compras del cliente, en todas las páginas.
    pub total: u64,
}

fn pagina_escaparate(p: Pagina<ArticuloEscaparate>) -> PaginaEscaparate {
    PaginaEscaparate {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Escaparate público del Marketplace: artículos de alta con precio y disponibilidad, por
/// nombre (RF-142). No necesita sesión.
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/escaparate",
    tag = "marketplace",
    params(ConsultaEscaparate),
    responses(
        (status = 200, description = "Página del escaparate", body = PaginaEscaparate),
        (status = 403, description = "Acceso desde fuera de la red local", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Página, tamaño o búsqueda fuera de rango u orden no válido", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP (**[PROVISIONAL]** por defecto, 60 lecturas del Marketplace por minuto); `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn listar_escaparate(
    State(estado): State<EstadoApp>,
    Consulta(consulta): Consulta<ConsultaEscaparate>,
) -> Result<Json<PaginaEscaparate>, ErrorApi> {
    let pagina = servicio(&estado)
        .listar_escaparate(&FiltroEscaparate {
            q: consulta.q.as_deref(),
            orden: consulta.orden.as_deref(),
            pagina: consulta.pagina.unwrap_or(1),
            tam: consulta.tam.unwrap_or(TAM_ESCAPARATE),
        })
        .await?;
    Ok(Json(pagina_escaparate(pagina)))
}

/// Ficha pública de un artículo del escaparate (RF-142). No necesita sesión.
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/escaparate/{articulo_id}",
    tag = "marketplace",
    params(("articulo_id" = String, Path, description = "Identificador del artículo")),
    responses(
        (status = 200, description = "Artículo del escaparate", body = ArticuloEscaparateApi),
        (status = 403, description = "Acceso desde fuera de la red local", body = crate::error::Problema),
        (status = 404, description = "No existe o no está a la venta", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP (**[PROVISIONAL]** por defecto, 60 lecturas del Marketplace por minuto); `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn consultar_articulo(
    State(estado): State<EstadoApp>,
    Path(articulo_id): Path<String>,
) -> Result<Json<ArticuloEscaparateApi>, ErrorApi> {
    let id = articulo_id
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("artículo".into())))?;
    let articulo = servicio(&estado).consultar_articulo(id).await?;
    Ok(Json(articulo.into()))
}

/// Comprueba el formato de las líneas y de la dirección elegida.
pub(crate) fn leer_compra(
    peticion: &PeticionCompra,
) -> Result<(Vec<LineaCompra>, Option<u64>), ErrorApi> {
    let lineas = peticion
        .lineas
        .iter()
        .enumerate()
        .map(|(i, l)| {
            Ok(LineaCompra {
                articulo_id: l.articulo_id.parse().map_err(|_| {
                    ErrorApi(ErrorNucleo::validacion(
                        "lineas",
                        format!("línea {}: ese artículo ya no está a la venta", i + 1),
                    ))
                })?,
                cantidad: l.cantidad,
            })
        })
        .collect::<Result<Vec<_>, ErrorApi>>()?;
    let direccion_entrega_id = peticion
        .direccion_entrega_id
        .as_deref()
        .map(|t| {
            t.parse().map_err(|_| {
                ErrorApi(ErrorNucleo::validacion(
                    "direccion_entrega_id",
                    "no es una de tus direcciones",
                ))
            })
        })
        .transpose()?;
    Ok((lineas, direccion_entrega_id))
}

pub(crate) fn nueva_compra<'a>(
    peticion: &'a PeticionCompra,
    lineas: &'a [LineaCompra],
    direccion_entrega_id: Option<u64>,
) -> NuevaCompra<'a> {
    NuevaCompra {
        lineas,
        direccion_entrega_id,
        direccion_nueva: peticion.direccion_nueva.as_ref().map(|d| DireccionNueva {
            datos: d.direccion.datos(),
            predeterminada: d.predeterminada,
        }),
        punto_recogida: peticion.punto_recogida.as_deref(),
    }
}

/// Confirma la compra del carrito con pago ficticio (permiso `marketplace.comprar`; RF-142,
/// RF-143). En la misma operación registra el pedido comercial (canal `marketplace`) y la orden
/// de envío de Logística con origen, destino y plazo (RL2 §4).
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/compras",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionCompra,
    responses(
        (status = 201, description = "Compra confirmada: pedido y orden de envío creados", body = CompraConfirmadaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "La cuenta no tiene ficha de cliente o falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Carrito, existencias o dirección no válidos; `campo` dice cuál", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP (**[PROVISIONAL]** por defecto, 10 compras o devoluciones por minuto y 60 por hora); `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn comprar(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionCompra>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (lineas, direccion_entrega_id) = leer_compra(&peticion)?;
    let compra = servicio(&estado)
        .comprar(
            &actual.sesion.sujeto,
            &nueva_compra(&peticion, &lineas, direccion_entrega_id),
            &crate::docs::almacen(),
        )
        .await?;
    let cuerpo = CompraConfirmadaApi {
        pedido_id: compra.pedido_id.to_string(),
        pedido_codigo: compra.pedido_codigo,
        orden_codigo: compra.orden_codigo,
        factura_codigo: compra.factura_codigo,
        total: ImporteApi {
            centimos: compra.total_cent,
            moneda: compra.moneda,
        },
        plazo_entrega: compra.plazo_entrega.to_string(),
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Direcciones guardadas del cliente que ha iniciado sesión, la predeterminada primero, para
/// elegir dónde recibir la compra (permiso `marketplace.comprar`; RF-142).
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/mis-direcciones",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Direcciones propias (vacía si la cuenta no tiene ficha de cliente)", body = Vec<MiDireccionApi>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn listar_mis_direcciones(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<Vec<MiDireccionApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let lista = servicio(&estado)
        .mis_direcciones(&actual.sesion.sujeto)
        .await?;
    Ok(Json(lista.into_iter().map(Into::into).collect()))
}

/// Compras del cliente que ha iniciado sesión, de la más reciente a la más antigua, con el estado
/// de su orden de envío (permiso `marketplace.comprar`; RF-144, RF-26).
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/mis-compras",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaMisCompras),
    responses(
        (status = 200, description = "Página de compras propias", body = PaginaCompras),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP (**[PROVISIONAL]** por defecto, 60 lecturas del Marketplace por minuto); `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn listar_mis_compras(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaMisCompras>,
) -> Result<Json<PaginaCompras>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_mis_compras(
            &actual.sesion.sujeto,
            &FiltroMisCompras {
                orden: consulta.orden,
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaCompras {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Petición de devolución.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionDevolucion {
    /// Motivo, opcional (hasta 500 caracteres).
    pub motivo: Option<String>,
}

/// Devolución pedida: orden de vuelta creada en Logística.
#[derive(Debug, Serialize, ToSchema)]
pub struct DevolucionPedidaApi {
    pub pedido_id: String,
    #[schema(example = "PED-2026-000123")]
    pub pedido_codigo: String,
    #[schema(example = "DEV-2026-000045")]
    pub devolucion_codigo: String,
    /// Fecha comprometida para tenerla de vuelta en el centro logístico (AAAA-MM-DD).
    pub plazo_entrega: String,
    /// Pago del envío de vuelta: `simulado`, marcado como pagado sin cobro real
    /// [PROVISIONAL · PI-112].
    pub pago_vuelta: String,
}

/// Pide la devolución de una compra propia ya entregada (permiso `marketplace.comprar`; RF-73,
/// RF-75, RF-78) **[PROVISIONAL · PI-112]**. Dentro del plazo del parámetro
/// `marketplace.plazo_devolucion_dias` (14 días por defecto) contado desde la entrega. Crea la
/// orden de vuelta en Logística, con el envío de vuelta marcado como pagado sin cobro real.
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/compras/{pedido_id}/devolucion",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("pedido_id" = String, Path, description = "Pedido que se devuelve")),
    request_body = PeticionDevolucion,
    responses(
        (status = 201, description = "Devolución pedida: orden de vuelta creada", body = DevolucionPedidaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido no existe o no es tuyo", body = crate::error::Problema),
        (status = 409, description = "No entregado, fuera de plazo, ya devuelto o sin centro logístico", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde la misma IP (**[PROVISIONAL]** por defecto, 10 compras o devoluciones por minuto y 60 por hora); `Retry-After` dice cuántos segundos esperar", body = crate::error::Problema,
            headers(("Retry-After" = u64, description = "Segundos que hay que esperar antes de reintentar")))
    )
)]
pub async fn solicitar_devolucion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(pedido_id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionDevolucion>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = pedido_id
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("pedido".into())))?;
    let devolucion = servicio(&estado)
        .solicitar_devolucion(&actual.sesion.sujeto, id, peticion.motivo.as_deref())
        .await?;
    let cuerpo = DevolucionPedidaApi {
        pedido_id: devolucion.pedido_id.to_string(),
        pedido_codigo: devolucion.pedido_codigo,
        devolucion_codigo: devolucion.devolucion_codigo,
        plazo_entrega: devolucion.plazo_entrega.to_string(),
        pago_vuelta: devolucion.pago_vuelta.to_string(),
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Respuesta a un aviso de Logística.
#[derive(Debug, Serialize, ToSchema)]
pub struct AvisoAtendidoApi {
    /// `false` si ya se había atendido antes (Logística lo ha repetido).
    pub nuevo: bool,
}

/// Recibe un aviso de Logística (RF-144, RL2 §4, §7.4) **[PROVISIONAL · PI-122]**.
///
/// No pide sesión: lo autentica la firma HMAC-SHA256 del cuerpo con la clave compartida
/// (`X-Amason-Firma: sha256=…`). Esquema del cuerpo en `envios::avisos`. Si el comprador tiene
/// cuenta, recibe un aviso en la aplicación. Repetir un aviso ya atendido no hace nada (200).
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/logistica/avisos",
    tag = "marketplace",
    params(
        ("X-Amason-Aviso" = String, Header, description = "Número del aviso"),
        ("X-Amason-Firma" = String, Header, description = "`sha256=` y la firma HMAC-SHA256 del cuerpo en hexadecimal")
    ),
    request_body(content = String, content_type = "application/json", description = "Aviso de Logística, versión 1"),
    responses(
        (status = 200, description = "Aviso atendido (o ya atendido antes)", body = AvisoAtendidoApi),
        (status = 401, description = "Sin firma o firma no válida", body = crate::error::Problema),
        (status = 413, description = "Cuerpo de más de 64 KiB", body = crate::error::Problema),
        (status = 422, description = "Cuerpo que no sigue el esquema", body = crate::error::Problema),
        (status = 503, description = "El servidor no tiene clave para comprobar firmas", body = crate::error::Problema)
    )
)]
pub async fn recibir_aviso_logistica(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    cuerpo: Bytes,
) -> Result<Json<AvisoAtendidoApi>, ErrorApi> {
    let secreto = crate::avisos_logistica::secreto().ok_or_else(|| {
        ErrorApi(ErrorNucleo::NoDisponible(
            "sin clave para los avisos de Logística".into(),
        ))
    })?;
    let firma = cabeceras
        .get(crate::avisos_logistica::CABECERA_FIRMA)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !crate::avisos_logistica::firma_valida(secreto, &cuerpo, firma) {
        tracing::warn!("aviso de Logística con firma no válida");
        return Err(ErrorApi(ErrorNucleo::NoAutenticado));
    }
    let texto = std::str::from_utf8(&cuerpo)
        .map_err(|_| ErrorApi(ErrorNucleo::validacion("aviso", "no es texto UTF-8")))?;
    let aviso = AvisoLogistica::desde_json(texto)?;
    let atendido = servicio(&estado)
        .recibir_aviso_logistica(&aviso, &crate::docs::almacen())
        .await?;
    // Ya confirmado: el aviso llega al comprador al momento por `/api/v1/eventos` (RNF-12).
    notif::interfaz::anunciar(&estado.eventos, &atendido.avisados);
    Ok(Json(AvisoAtendidoApi {
        nuevo: atendido.nuevo,
    }))
}

// ---------------------------------------------------------------------------------------------
// Productos que proponen los clientes (RF-146) [PROPUESTA]
// ---------------------------------------------------------------------------------------------

/// Rutas de los productos de clientes, relativas a `/api/v1/marketplace`.
pub fn rutas_productos() -> Router<EstadoApp> {
    Router::new()
        .route(
            "/mis-productos",
            get(listar_mis_productos).post(proponer_producto),
        )
        .route("/mis-productos/{producto_id}", put(modificar_mi_producto))
        .route(
            "/mis-productos/{producto_id}/retirar",
            post(retirar_mi_producto),
        )
        .route("/productos", get(listar_productos))
        .route("/productos/{producto_id}", get(consultar_producto))
        .route("/productos/{producto_id}/publicar", post(publicar_producto))
        .route("/productos/{producto_id}/rechazar", post(rechazar_producto))
        .route("/productos/{producto_id}/retirar", post(retirar_producto))
}

/// Ficha del producto que rellena el cliente.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionProducto {
    /// Hasta 150 caracteres.
    #[schema(example = "Cuenco de cerámica pintado a mano")]
    pub nombre: String,
    /// Descripción para el comprador, hasta 5000 caracteres.
    pub descripcion: String,
    /// Marca o fabricante, hasta 100 caracteres.
    pub fabricante: Option<String>,
    /// Código de barras EAN-8 o EAN-13, si lo tiene.
    pub ean: Option<String>,
    /// Precio que propones, sin impuestos.
    pub precio_venta: ImporteApi,
    /// Peso en gramos, para calcular el envío.
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
}

impl PeticionProducto {
    fn ficha(&self) -> FichaProducto<'_> {
        FichaProducto {
            nombre: &self.nombre,
            descripcion: &self.descripcion,
            fabricante: self.fabricante.as_deref(),
            ean: self.ean.as_deref(),
            precio_venta_cent: self.precio_venta.centimos,
            moneda: Some(&self.precio_venta.moneda),
            peso_g: self.peso_g,
            largo_mm: self.largo_mm,
            ancho_mm: self.ancho_mm,
            alto_mm: self.alto_mm,
        }
    }
}

/// Producto propuesto por un cliente.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProductoApi {
    pub id: String,
    #[schema(example = "PRP-000123")]
    pub codigo: String,
    pub cliente_id: String,
    #[schema(example = "CLI-000123")]
    pub cliente_codigo: String,
    pub cliente_nombre: String,
    pub nombre: String,
    pub descripcion: String,
    pub fabricante: Option<String>,
    pub ean: Option<String>,
    /// Precio que propuso el cliente, sin impuestos.
    pub precio_venta: ImporteApi,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    /// `pendiente`, `publicado`, `rechazado` o `retirado`.
    #[schema(example = "pendiente")]
    pub estado: String,
    /// Motivo del rechazo o de la retirada.
    pub motivo: Option<String>,
    /// Artículo del catálogo, si se ha publicado.
    pub articulo_id: Option<String>,
    #[schema(example = "ART-000123")]
    pub articulo_codigo: Option<String>,
    /// Precio al que se vende en el escaparate, sin impuestos, si se ha publicado.
    pub precio_publicado: Option<ImporteApi>,
    /// Cuándo se propuso (UTC).
    pub creado_en: String,
    /// Cuándo se publicó o se rechazó por última vez (UTC).
    pub revisado_en: Option<String>,
}

impl From<Producto> for ProductoApi {
    fn from(p: Producto) -> Self {
        Self {
            id: p.id.to_string(),
            codigo: p.codigo,
            cliente_id: p.cliente_id.to_string(),
            cliente_codigo: p.cliente_codigo,
            cliente_nombre: p.cliente_nombre,
            nombre: p.nombre,
            descripcion: p.descripcion,
            fabricante: p.fabricante,
            ean: p.ean,
            precio_venta: ImporteApi {
                centimos: p.precio_venta_cent,
                moneda: p.moneda.clone(),
            },
            peso_g: p.peso_g,
            largo_mm: p.largo_mm,
            ancho_mm: p.ancho_mm,
            alto_mm: p.alto_mm,
            estado: p.estado,
            motivo: p.motivo,
            articulo_id: p.articulo_id.map(|a| a.to_string()),
            articulo_codigo: p.articulo_codigo,
            precio_publicado: p.precio_publicado_cent.map(|c| ImporteApi {
                centimos: c,
                moneda: p.moneda,
            }),
            creado_en: instante(p.creado_en),
            revisado_en: p.revisado_en.map(instante),
        }
    }
}

/// Página de productos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaProductos {
    pub datos: Vec<ProductoApi>,
    pub pagina: u32,
    pub tam: u32,
    /// Productos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

impl From<Pagina<Producto>> for PaginaProductos {
    fn from(p: Pagina<Producto>) -> Self {
        Self {
            datos: p.datos.into_iter().map(Into::into).collect(),
            pagina: p.pagina,
            tam: p.tam,
            total: p.total,
        }
    }
}

/// Filtro y página de los productos.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaProductos {
    /// `pendiente`, `publicado`, `rechazado` o `retirado`; sin él, todos.
    pub estado: Option<String>,
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `nombre`, `creado_en`, `estado`, `precio_venta`.
    /// Sin él, del más reciente al más antiguo.
    pub orden: Option<String>,
}

impl ConsultaProductos {
    fn filtro(self) -> Result<FiltroProductos, ErrorApi> {
        Ok(FiltroProductos {
            orden: self.orden,
            estado: self
                .estado
                .as_deref()
                .filter(|e| !e.trim().is_empty())
                .map(EstadoProducto::desde_texto)
                .transpose()?,
            pagina: self.pagina.unwrap_or(1),
            tam: self.tam.unwrap_or(50),
        })
    }
}

/// Lo que decide administración al publicar.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionPublicar {
    /// Código del tipo de impuesto vigente (`IVA21`), de `GET /catalogo/impuestos`.
    #[schema(example = "IVA21")]
    pub impuesto: String,
    /// Precio de venta al público sin impuestos; sin él, el que propuso el cliente. Va en la
    /// moneda del producto.
    pub precio_venta_centimos: Option<i64>,
    /// SKU propio del artículo; sin él, `ART-000123`.
    pub codigo_articulo: Option<String>,
}

/// Motivo de un rechazo o de una retirada.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionMotivo {
    /// Lo lee el cliente. Obligatorio, hasta 500 caracteres.
    pub motivo: Option<String>,
}

fn id_producto(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("producto".into())))
}

/// Productos que ha propuesto el cliente, del más reciente al más antiguo (permiso
/// `marketplace.mis_productos_proponer`; RF-146) [PROPUESTA].
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/mis-productos",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaProductos),
    responses(
        (status = 200, description = "Página de productos propios", body = PaginaProductos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Estado, página o tamaño no válidos u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_mis_productos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaProductos>,
) -> Result<Json<PaginaProductos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .mis_productos(&actual.sesion.sujeto, &consulta.filtro()?)
        .await?;
    Ok(Json(pagina.into()))
}

/// El cliente propone un producto para vender en el Marketplace (permiso
/// `marketplace.mis_productos_proponer`; RF-146) [PROPUESTA]. Queda pendiente hasta que
/// administración lo publica o lo rechaza.
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/mis-productos",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionProducto,
    responses(
        (status = 201, description = "Producto propuesto, pendiente de revisión", body = ProductoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "La cuenta no tiene ficha de cliente o está de baja", body = crate::error::Problema),
        (status = 422, description = "Ficha no válida; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn proponer_producto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionProducto>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (producto, avisados) = servicio(&estado)
        .proponer_producto(&actual.sesion.sujeto, &peticion.ficha())
        .await?;
    notif::interfaz::anunciar(&estado.eventos, &avisados);
    Ok((StatusCode::CREATED, Json(ProductoApi::from(producto))).into_response())
}

/// Corrige un producto propio pendiente o rechazado; vuelve a quedar pendiente (permiso
/// `marketplace.mis_productos_proponer`; RF-146) [PROPUESTA].
#[utoipa::path(
    put,
    path = "/api/v1/marketplace/mis-productos/{producto_id}",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("producto_id" = String, Path, description = "Producto")),
    request_body = PeticionProducto,
    responses(
        (status = 200, description = "Producto corregido y pendiente de revisión", body = ProductoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es tuyo", body = crate::error::Problema),
        (status = 409, description = "Ya está publicado o retirado", body = crate::error::Problema),
        (status = 422, description = "Ficha no válida; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn modificar_mi_producto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(producto_id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionProducto>,
) -> Result<Json<ProductoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let producto = servicio(&estado)
        .modificar_mi_producto(
            &actual.sesion.sujeto,
            id_producto(&producto_id)?,
            &peticion.ficha(),
        )
        .await?;
    Ok(Json(producto.into()))
}

/// El cliente retira un producto propio pendiente o a la venta (permiso
/// `marketplace.mis_productos_proponer`; RF-146) [PROPUESTA]. Si estaba a la venta, deja de verse
/// en el escaparate.
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/mis-productos/{producto_id}/retirar",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("producto_id" = String, Path, description = "Producto")),
    responses(
        (status = 200, description = "Producto retirado", body = ProductoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es tuyo", body = crate::error::Problema),
        (status = 409, description = "Ya estaba rechazado o retirado", body = crate::error::Problema)
    )
)]
pub async fn retirar_mi_producto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(producto_id): Path<String>,
) -> Result<Json<ProductoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let producto = servicio(&estado)
        .retirar_mi_producto(&actual.sesion.sujeto, id_producto(&producto_id)?)
        .await?;
    Ok(Json(producto.into()))
}

/// Productos de todos los clientes para revisarlos, del más reciente al más antiguo (permiso
/// `marketplace.productos_publicar`; RF-146) [PROPUESTA].
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/productos",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaProductos),
    responses(
        (status = 200, description = "Página de productos", body = PaginaProductos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Estado, página o tamaño no válidos u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_productos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaProductos>,
) -> Result<Json<PaginaProductos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_productos(&actual.sesion.sujeto, &consulta.filtro()?)
        .await?;
    Ok(Json(pagina.into()))
}

/// Un producto propuesto: lo ve administración (`marketplace.productos_publicar`) y el cliente
/// que lo propuso (RF-146) [PROPUESTA].
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/productos/{producto_id}",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("producto_id" = String, Path, description = "Producto")),
    responses(
        (status = 200, description = "Producto", body = ProductoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es tuyo", body = crate::error::Problema)
    )
)]
pub async fn consultar_producto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(producto_id): Path<String>,
) -> Result<Json<ProductoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let producto = servicio(&estado)
        .consultar_producto(&actual.sesion.sujeto, id_producto(&producto_id)?)
        .await?;
    Ok(Json(producto.into()))
}

/// Publica un producto pendiente (permiso `marketplace.productos_publicar`; RF-146)
/// [PROPUESTA]: crea su artículo en el catálogo con origen `vendedor`, con el cliente como
/// proveedor preferente [PROVISIONAL · PI-119], y avisa al cliente.
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/productos/{producto_id}/publicar",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("producto_id" = String, Path, description = "Producto")),
    request_body = PeticionPublicar,
    responses(
        (status = 200, description = "Producto publicado: ya está en el escaparate", body = ProductoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No está pendiente, el cliente está de baja o sin dirección, o el código o el EAN ya existen", body = crate::error::Problema),
        (status = 422, description = "Impuesto, precio o código no válidos", body = crate::error::Problema)
    )
)]
pub async fn publicar_producto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(producto_id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionPublicar>,
) -> Result<Json<ProductoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (producto, avisado) = servicio(&estado)
        .publicar_producto(
            &actual.sesion.sujeto,
            id_producto(&producto_id)?,
            &Publicacion {
                precio_venta_cent: peticion.precio_venta_centimos,
                impuesto: &peticion.impuesto,
                codigo_articulo: peticion.codigo_articulo.as_deref(),
            },
        )
        .await?;
    notif::interfaz::anunciar(&estado.eventos, avisado.as_slice());
    Ok(Json(producto.into()))
}

/// Rechaza un producto pendiente con un motivo para el cliente (permiso
/// `marketplace.productos_publicar`; RF-146) [PROPUESTA].
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/productos/{producto_id}/rechazar",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("producto_id" = String, Path, description = "Producto")),
    request_body = PeticionMotivo,
    responses(
        (status = 200, description = "Producto rechazado", body = ProductoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No está pendiente", body = crate::error::Problema),
        (status = 422, description = "Falta el motivo o es demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn rechazar_producto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(producto_id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionMotivo>,
) -> Result<Json<ProductoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (producto, avisado) = servicio(&estado)
        .rechazar_producto(
            &actual.sesion.sujeto,
            id_producto(&producto_id)?,
            peticion.motivo.as_deref(),
        )
        .await?;
    notif::interfaz::anunciar(&estado.eventos, avisado.as_slice());
    Ok(Json(producto.into()))
}

/// Retira un producto a la venta o descarta uno pendiente, con un motivo para el cliente
/// (permiso `marketplace.productos_publicar`; RF-146) [PROPUESTA]. Su artículo se da de baja.
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/productos/{producto_id}/retirar",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("producto_id" = String, Path, description = "Producto")),
    request_body = PeticionMotivo,
    responses(
        (status = 200, description = "Producto retirado", body = ProductoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba rechazado o retirado", body = crate::error::Problema),
        (status = 422, description = "Falta el motivo o es demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn retirar_producto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(producto_id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionMotivo>,
) -> Result<Json<ProductoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (producto, avisado) = servicio(&estado)
        .retirar_producto(
            &actual.sesion.sujeto,
            id_producto(&producto_id)?,
            peticion.motivo.as_deref(),
        )
        .await?;
    notif::interfaz::anunciar(&estado.eventos, avisado.as_slice());
    Ok(Json(producto.into()))
}
