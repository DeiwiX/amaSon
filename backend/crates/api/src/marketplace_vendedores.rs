//! Rutas HTTP de los vendedores externos del Marketplace (RL2 §3, §5, §6.1, §6.5; PI-119,
//! PI-123) **[PROPUESTA · RL2]**. Se montan dentro de `/api/v1/marketplace`.
//!
//! Las reglas están en [`marketplace::vendedores`]; aquí solo se valida el formato y se traduce el
//! resultado.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router, handler::Handler, middleware};
use marketplace::servicio::ServicioMarketplace;
use marketplace::vendedores::{
    FichaVendedor, LineaOferta, Oferta, PedidoDeVendedor, Resolucion, ResumenVentas,
    SolicitudVendedor, Vendedor,
};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::ImporteApi;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};

/// Rutas de los vendedores, relativas a `/api/v1/marketplace`.
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let limite = || middleware::from_fn_with_state(limites.seguimiento.clone(), limitar);
    Router::new()
        .route(
            "/solicitudes-vendedor",
            post(solicitar_alta_vendedor.layer(limite())),
        )
        .route("/vendedores", get(listar_vendedores))
        .route("/vendedores/{id}", get(consultar_vendedor))
        .route("/vendedores/{id}/resolucion", post(resolver_vendedor))
        .route("/mis-ofertas", get(mis_ofertas).post(publicar_oferta))
        .route("/mis-ofertas/{id}", delete(retirar_oferta))
        .route("/mis-ventas", get(mis_ventas))
        .route(
            "/escaparate/{articulo_id}/ofertas",
            get(ofertas_de_articulo),
        )
        .route("/compras-ofertas", post(comprar_ofertas))
        .route("/mis-compras/{pedido_id}/valoracion", post(valorar_compra))
}

fn servicio(estado: &EstadoApp) -> ServicioMarketplace {
    ServicioMarketplace::new(estado.pool.clone())
}

fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

fn instante(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Solicitud de alta como vendedor.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionAltaVendedor {
    pub razon_social: String,
    /// CIF o NIF.
    #[schema(example = "B12345678")]
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: Option<String>,
}

/// Vendedor externo.
#[derive(Debug, Serialize, ToSchema)]
pub struct VendedorApi {
    pub id: String,
    #[schema(example = "VEN-000001")]
    pub codigo: String,
    pub razon_social: String,
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: Option<String>,
    /// Cuenta de comercio con la que entra, si está aprobado.
    pub usuario_id: Option<String>,
    /// `pendiente`, `activo`, `rechazado` o `suspendido`.
    #[schema(example = "pendiente")]
    pub estado: String,
    /// Comisión de amaSón en porcentaje (10.0 es el 10 %) [PROVISIONAL · PI-123].
    #[schema(example = 10.0)]
    pub comision_pct: f64,
    /// Motivo del rechazo o de la suspensión.
    pub motivo: Option<String>,
    pub creado_en: String,
}

impl From<Vendedor> for VendedorApi {
    fn from(v: Vendedor) -> Self {
        Self {
            id: v.id.to_string(),
            codigo: v.codigo,
            razon_social: v.razon_social,
            documento_fiscal: v.documento_fiscal,
            email: v.email,
            telefono: v.telefono,
            usuario_id: v.usuario_id.map(|u| u.to_string()),
            estado: v.estado,
            comision_pct: v.comision_pct,
            motivo: v.motivo,
            creado_en: instante(v.creado_en),
        }
    }
}

/// Totales de las ventas de un vendedor.
#[derive(Debug, Serialize, ToSchema)]
pub struct ResumenVentasApi {
    pub ventas: u64,
    /// Total vendido con impuestos, en céntimos.
    pub total_cent: i64,
    /// Comisión de amaSón, en céntimos.
    pub comision_cent: i64,
    /// Lo que falta pagar al vendedor, en céntimos [PROVISIONAL · PI-112].
    pub pendiente_liquidar_cent: i64,
    /// Media de las valoraciones (1 a 5), si tiene alguna.
    pub valoracion_media: Option<f64>,
}

impl From<ResumenVentas> for ResumenVentasApi {
    fn from(r: ResumenVentas) -> Self {
        Self {
            ventas: r.ventas,
            total_cent: r.total_cent,
            comision_cent: r.comision_cent,
            pendiente_liquidar_cent: r.pendiente_liquidar_cent,
            valoracion_media: r.valoracion_media,
        }
    }
}

/// Punto de recogida con el mismo CIF que el vendedor (Colaborador, PI-119).
#[derive(Debug, Serialize, ToSchema)]
pub struct PuntoColaboradorApi {
    pub id: String,
    pub codigo: String,
    pub nombre: String,
}

/// Ficha de un vendedor para Ventas.
#[derive(Debug, Serialize, ToSchema)]
pub struct FichaVendedorApi {
    pub vendedor: VendedorApi,
    /// Si también es punto de recogida (Colaborador, PI-119) [PROVISIONAL · PI-119].
    pub punto_recogida: Option<PuntoColaboradorApi>,
    pub ventas: ResumenVentasApi,
}

impl From<FichaVendedor> for FichaVendedorApi {
    fn from(f: FichaVendedor) -> Self {
        Self {
            vendedor: f.vendedor.into(),
            punto_recogida: f.punto.map(|p| PuntoColaboradorApi {
                id: p.id.to_string(),
                codigo: p.codigo,
                nombre: p.nombre_comercio,
            }),
            ventas: f.resumen.into(),
        }
    }
}

/// Filtro y página de vendedores.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaVendedores {
    /// `pendiente`, `activo`, `rechazado` o `suspendido`.
    pub estado: Option<String>,
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
}

/// Página de vendedores.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaVendedores {
    pub datos: Vec<VendedorApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Decisión de Ventas sobre un vendedor.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionResolucion {
    /// `aprobar`, `rechazar`, `suspender` o `reactivar`.
    #[schema(example = "aprobar")]
    pub accion: String,
    /// Al aprobar: cuenta de comercio del vendedor. Sin ella se usa la del punto de recogida con
    /// el mismo CIF, si lo hay.
    pub usuario_id: Option<String>,
    /// Al aprobar: comisión en porcentaje (0 a 100). Sin ella, la que tenga (10 %).
    pub comision_pct: Option<f64>,
    /// Obligatorio al rechazar o suspender.
    pub motivo: Option<String>,
}

/// Oferta de un vendedor.
#[derive(Debug, Serialize, ToSchema)]
pub struct OfertaApi {
    pub id: String,
    pub vendedor_codigo: String,
    pub vendedor_nombre: String,
    pub articulo_id: String,
    /// Precio sin impuestos.
    pub precio_venta: ImporteApi,
    pub existencias: u32,
    /// `alta` o `baja`.
    pub estado: String,
    /// Media de las valoraciones del vendedor (1 a 5).
    pub valoracion_media: Option<f64>,
    pub valoraciones: i64,
}

impl From<Oferta> for OfertaApi {
    fn from(o: Oferta) -> Self {
        Self {
            id: o.id.to_string(),
            vendedor_codigo: o.vendedor_codigo,
            vendedor_nombre: o.vendedor_nombre,
            articulo_id: o.articulo_id.to_string(),
            precio_venta: ImporteApi {
                centimos: o.precio_venta_cent,
                moneda: o.moneda,
            },
            existencias: o.existencias,
            estado: o.estado,
            valoracion_media: o.valoracion_media,
            valoraciones: o.valoraciones,
        }
    }
}

/// Oferta que publica o actualiza el vendedor.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionOferta {
    pub articulo_id: String,
    /// Precio sin impuestos, en céntimos.
    #[schema(example = 1990)]
    pub precio_venta_cent: i64,
    #[schema(example = 10)]
    pub existencias: u32,
}

/// Línea de una compra de ofertas.
#[derive(Debug, Deserialize, ToSchema)]
pub struct LineaOfertaApi {
    pub oferta_id: String,
    #[schema(example = 1)]
    pub cantidad: u32,
}

/// Compra de ofertas de vendedores.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCompraOfertas {
    /// Entre 1 y 50 ofertas.
    pub lineas: Vec<LineaOfertaApi>,
    /// Una de las direcciones del cliente; sin ella, la de envío predeterminada.
    pub direccion_entrega_id: Option<String>,
}

/// Pedido de un vendedor dentro de una compra dividida.
#[derive(Debug, Serialize, ToSchema)]
pub struct PedidoDeVendedorApi {
    pub vendedor_codigo: String,
    pub pedido_id: String,
    pub pedido_codigo: String,
    pub orden_codigo: String,
    /// Total con impuestos.
    pub total: ImporteApi,
    /// Comisión de amaSón, en céntimos.
    pub comision_cent: i64,
    /// Fecha de entrega comprometida (AAAA-MM-DD) [PROVISIONAL · PI-120].
    pub plazo_entrega: String,
}

impl From<PedidoDeVendedor> for PedidoDeVendedorApi {
    fn from(p: PedidoDeVendedor) -> Self {
        Self {
            vendedor_codigo: p.vendedor_codigo,
            pedido_id: p.pedido_id.to_string(),
            pedido_codigo: p.pedido_codigo,
            orden_codigo: p.orden_codigo,
            total: ImporteApi {
                centimos: p.total_cent,
                moneda: p.moneda,
            },
            comision_cent: p.comision_cent,
            plazo_entrega: p.plazo_entrega.to_string(),
        }
    }
}

/// Compra dividida: un pedido y una orden de envío por vendedor.
#[derive(Debug, Serialize, ToSchema)]
pub struct CompraOfertasApi {
    pub pedidos: Vec<PedidoDeVendedorApi>,
}

/// Valoración de una compra entregada.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionValoracion {
    /// De 1 a 5.
    #[schema(example = 5)]
    pub puntuacion: u8,
    /// Hasta 500 caracteres.
    pub comentario: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Solicitud pública de alta como vendedor del Marketplace (RL2 §3). Queda pendiente hasta que
/// Ventas la apruebe [PROVISIONAL · PI-123]. No necesita sesión.
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/solicitudes-vendedor",
    tag = "marketplace",
    request_body = PeticionAltaVendedor,
    responses(
        (status = 201, description = "Solicitud registrada, pendiente de aprobación", body = VendedorApi),
        (status = 409, description = "Ya hay una solicitud o un vendedor con ese CIF", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos; `campo` dice cuál", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn solicitar_alta_vendedor(
    State(estado): State<EstadoApp>,
    Cuerpo(p): Cuerpo<PeticionAltaVendedor>,
) -> Result<Response, ErrorApi> {
    let vendedor = servicio(&estado)
        .solicitar_alta_vendedor(&SolicitudVendedor {
            razon_social: &p.razon_social,
            documento_fiscal: &p.documento_fiscal,
            email: &p.email,
            telefono: p.telefono.as_deref(),
        })
        .await?;
    Ok((StatusCode::CREATED, Json(VendedorApi::from(vendedor))).into_response())
}

/// Vendedores externos, para Ventas (permiso `marketplace.vendedores_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/vendedores",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaVendedores),
    responses(
        (status = 200, description = "Página de vendedores", body = PaginaVendedores),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Estado, página o tamaño no válidos", body = crate::error::Problema)
    )
)]
pub async fn listar_vendedores(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaVendedores>,
) -> Result<Json<PaginaVendedores>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .listar_vendedores(
            &actual.sesion.sujeto,
            c.estado.as_deref(),
            c.pagina.unwrap_or(1),
            c.tam.unwrap_or(50),
        )
        .await?;
    Ok(Json(PaginaVendedores {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }))
}

/// Ficha de un vendedor con su punto de recogida, si lo es (PI-119), y el resumen de sus ventas
/// (permiso `marketplace.vendedores_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/vendedores/{id}",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del vendedor")),
    responses(
        (status = 200, description = "Ficha del vendedor", body = FichaVendedorApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_vendedor(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FichaVendedorApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .consultar_vendedor(&actual.sesion.sujeto, id_de(&id, "vendedor")?)
        .await?;
    Ok(Json(ficha.into()))
}

/// Aprueba, rechaza, suspende o reactiva a un vendedor (permiso
/// `marketplace.vendedores_gestionar`; RL2 §3) [PROVISIONAL · PI-123].
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/vendedores/{id}/resolucion",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del vendedor")),
    request_body = PeticionResolucion,
    responses(
        (status = 200, description = "Vendedor actualizado", body = FichaVendedorApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "El cambio de estado no está permitido o la cuenta ya es de otro vendedor", body = crate::error::Problema),
        (status = 422, description = "Acción, cuenta, comisión o motivo no válidos", body = crate::error::Problema)
    )
)]
pub async fn resolver_vendedor(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionResolucion>,
) -> Result<Json<FichaVendedorApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "vendedor")?;
    let motivo = p.motivo.as_deref().unwrap_or("");
    let resolucion = match p.accion.as_str() {
        "aprobar" => Resolucion::Aprobar {
            usuario_id: p
                .usuario_id
                .as_deref()
                .map(|u| {
                    u.parse().map_err(|_| {
                        ErrorApi(ErrorNucleo::validacion(
                            "usuario_id",
                            "debe ser una cuenta de comercio",
                        ))
                    })
                })
                .transpose()?,
            comision_pct: p.comision_pct,
        },
        "rechazar" => Resolucion::Rechazar { motivo },
        "suspender" => Resolucion::Suspender { motivo },
        "reactivar" => Resolucion::Reactivar,
        _ => {
            return Err(ErrorApi(ErrorNucleo::validacion(
                "accion",
                "debe ser aprobar, rechazar, suspender o reactivar",
            )));
        }
    };
    let ficha = servicio(&estado)
        .resolver_vendedor(&actual.sesion.sujeto, id, &resolucion)
        .await?;
    Ok(Json(ficha.into()))
}

/// Ofertas del vendedor de la cuenta (permiso `marketplace.mis_ofertas_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/mis-ofertas",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Ofertas propias (vacío si la cuenta aún no es de ningún vendedor)", body = [OfertaApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn mis_ofertas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<Vec<OfertaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ofertas = servicio(&estado).mis_ofertas(&actual.sesion.sujeto).await?;
    Ok(Json(ofertas.into_iter().map(Into::into).collect()))
}

/// Publica o actualiza una oferta propia sobre un artículo del catálogo (permiso
/// `marketplace.mis_ofertas_gestionar`; solo vendedores aprobados).
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/mis-ofertas",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionOferta,
    responses(
        (status = 201, description = "Oferta publicada", body = OfertaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La cuenta no es de ningún vendedor", body = crate::error::Problema),
        (status = 409, description = "El vendedor no está activo", body = crate::error::Problema),
        (status = 422, description = "Artículo, precio o existencias no válidos", body = crate::error::Problema)
    )
)]
pub async fn publicar_oferta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionOferta>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let articulo_id = p.articulo_id.parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            "articulo_id",
            "no es un artículo de alta del catálogo",
        ))
    })?;
    let oferta = servicio(&estado)
        .publicar_oferta(
            &actual.sesion.sujeto,
            articulo_id,
            p.precio_venta_cent,
            p.existencias,
        )
        .await?;
    Ok((StatusCode::CREATED, Json(OfertaApi::from(oferta))).into_response())
}

/// Retira una oferta propia (permiso `marketplace.mis_ofertas_gestionar`).
#[utoipa::path(
    delete,
    path = "/api/v1/marketplace/mis-ofertas/{id}",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la oferta")),
    responses(
        (status = 204, description = "Oferta retirada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es tuya", body = crate::error::Problema)
    )
)]
pub async fn retirar_oferta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .retirar_oferta(&actual.sesion.sujeto, id_de(&id, "oferta")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Totales de las ventas propias y su comisión (permiso `marketplace.mis_ofertas_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/mis-ventas",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Resumen de ventas propias (a cero si la cuenta aún no es de ningún vendedor)", body = ResumenVentasApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn mis_ventas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<ResumenVentasApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let r = servicio(&estado).mis_ventas(&actual.sesion.sujeto).await?;
    Ok(Json(r.into()))
}

/// Ofertas de vendedores para un artículo, de la más barata a la más cara, con la valoración del
/// vendedor (RL2 §6.5). No necesita sesión.
#[utoipa::path(
    get,
    path = "/api/v1/marketplace/escaparate/{articulo_id}/ofertas",
    tag = "marketplace",
    params(("articulo_id" = String, Path, description = "Identificador del artículo")),
    responses(
        (status = 200, description = "Ofertas a la venta", body = [OfertaApi])
    )
)]
pub async fn ofertas_de_articulo(
    State(estado): State<EstadoApp>,
    Path(articulo_id): Path<String>,
) -> Result<Json<Vec<OfertaApi>>, ErrorApi> {
    let Ok(id) = articulo_id.parse() else {
        return Ok(Json(Vec::new()));
    };
    let ofertas = servicio(&estado).ofertas_de_articulo(id).await?;
    Ok(Json(ofertas.into_iter().map(Into::into).collect()))
}

/// Compra ofertas de vendedores con pago ficticio (permiso `marketplace.comprar`). Crea un
/// pedido y una orden de envío por vendedor en la misma operación (RL2 §6.1) y apunta la
/// comisión de amaSón [PROVISIONAL · PI-112, PI-120].
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/compras-ofertas",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionCompraOfertas,
    responses(
        (status = 201, description = "Compra confirmada: un pedido por vendedor", body = CompraOfertasApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "La cuenta no tiene ficha de cliente", body = crate::error::Problema),
        (status = 422, description = "Ofertas, cantidades o dirección no válidas", body = crate::error::Problema)
    )
)]
pub async fn comprar_ofertas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionCompraOfertas>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let lineas = p
        .lineas
        .iter()
        .enumerate()
        .map(|(i, l)| {
            Ok(LineaOferta {
                oferta_id: l.oferta_id.parse().map_err(|_| {
                    ErrorApi(ErrorNucleo::validacion(
                        "lineas",
                        format!("línea {}: esa oferta ya no está a la venta", i + 1),
                    ))
                })?,
                cantidad: l.cantidad,
            })
        })
        .collect::<Result<Vec<_>, ErrorApi>>()?;
    let direccion = p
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
    let pedidos = servicio(&estado)
        .comprar_ofertas(&actual.sesion.sujeto, &lineas, direccion)
        .await?;
    let cuerpo = CompraOfertasApi {
        pedidos: pedidos.into_iter().map(Into::into).collect(),
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Valora de 1 a 5 una compra propia ya entregada (permiso `marketplace.comprar`; RL2 §6.5).
#[utoipa::path(
    post,
    path = "/api/v1/marketplace/mis-compras/{pedido_id}/valoracion",
    tag = "marketplace",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("pedido_id" = String, Path, description = "Identificador del pedido")),
    request_body = PeticionValoracion,
    responses(
        (status = 204, description = "Valoración registrada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No es una compra tuya", body = crate::error::Problema),
        (status = 409, description = "Aún no está entregada o ya la has valorado", body = crate::error::Problema),
        (status = 422, description = "Puntuación o comentario no válidos", body = crate::error::Problema)
    )
)]
pub async fn valorar_compra(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(pedido_id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionValoracion>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .valorar_compra(
            &actual.sesion.sujeto,
            id_de(&pedido_id, "compra")?,
            p.puntuacion,
            p.comentario.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
