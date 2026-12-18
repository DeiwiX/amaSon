//! Rutas HTTP de `marketplace` (propuesta, ADR-0010) **[PROPUESTA · RL2]**: escaparate público y
//! compras del cliente (RF-142, RF-143, RF-144; HU-18).
//!
//! Las reglas (qué se ve, quién compra, qué se crea al confirmar) están en
//! [`marketplace::escaparate`] y [`marketplace::compras`]; aquí solo se valida el formato y se
//! traduce el resultado.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use marketplace::compras::{Compra, DireccionNueva, FiltroMisCompras, MiDireccion, NuevaCompra};
use marketplace::dominio::{LineaCompra, TAM_ESCAPARATE};
use marketplace::escaparate::{ArticuloEscaparate, FiltroEscaparate};
use marketplace::logistica::AvisoLogistica;
use marketplace::servicio::{Pagina, ServicioMarketplace};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::ImporteApi;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::terceros::DireccionApi;

/// Rutas del módulo, relativas a `/api/v1/marketplace`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/escaparate", get(listar_escaparate))
        .route("/escaparate/{articulo_id}", get(consultar_articulo))
        .route("/compras", post(comprar))
        .route("/mis-compras", get(listar_mis_compras))
        .route("/mis-direcciones", get(listar_mis_direcciones))
        .route(
            "/compras/{pedido_id}/devolucion",
            post(solicitar_devolucion),
        )
        .route("/logistica/avisos", post(recibir_aviso_logistica))
}

fn servicio(estado: &EstadoApp) -> ServicioMarketplace {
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
#[derive(Debug, Deserialize, ToSchema)]
pub struct LineaCompraApi {
    /// Identificador del artículo, como texto.
    pub articulo_id: String,
    /// Unidades, entre 1 y 999. Si el artículo se repite, se suman.
    #[schema(example = 1)]
    pub cantidad: u32,
}

/// Datos de una compra.
#[derive(Debug, Deserialize, ToSchema)]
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
#[derive(Debug, Deserialize, ToSchema)]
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
#[derive(Debug, Serialize, ToSchema)]
pub struct CompraConfirmadaApi {
    pub pedido_id: String,
    #[schema(example = "PED-2026-000123")]
    pub pedido_codigo: String,
    #[schema(example = "ENV-2026-000123")]
    pub orden_codigo: String,
    /// Factura emitida al pagar, directa y vinculada al pedido (PI-66).
    #[schema(example = "A2026-000123")]
    pub factura_codigo: String,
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
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño o búsqueda fuera de rango", body = crate::error::Problema)
    )
)]
pub async fn listar_escaparate(
    State(estado): State<EstadoApp>,
    Consulta(consulta): Consulta<ConsultaEscaparate>,
) -> Result<Json<PaginaEscaparate>, ErrorApi> {
    let pagina = servicio(&estado)
        .listar_escaparate(&FiltroEscaparate {
            q: consulta.q.as_deref(),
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
        (status = 404, description = "No existe o no está a la venta", body = crate::error::Problema)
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
        (status = 422, description = "Carrito, existencias o dirección no válidos; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn comprar(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionCompra>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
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
    let compra = servicio(&estado)
        .comprar(
            &actual.sesion.sujeto,
            &NuevaCompra {
                lineas: &lineas,
                direccion_entrega_id,
                direccion_nueva: peticion.direccion_nueva.as_ref().map(|d| DireccionNueva {
                    datos: d.direccion.datos(),
                    predeterminada: d.predeterminada,
                }),
                punto_recogida: peticion.punto_recogida.as_deref(),
            },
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
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango", body = crate::error::Problema)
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
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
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
    let atendido = servicio(&estado).recibir_aviso_logistica(&aviso).await?;
    // Ya confirmado: el aviso llega al comprador al momento por `/api/v1/eventos` (RNF-12).
    notif::interfaz::anunciar(&estado.eventos, &atendido.avisados);
    Ok(Json(AvisoAtendidoApi {
        nuevo: atendido.nuevo,
    }))
}
