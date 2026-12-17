//! Rutas HTTP de `compras` (propuesta, ADR-0010): pedidos de compra a proveedores.
//!
//! Las reglas (quién puede, qué líneas valen, qué estados se encadenan) están en
//! [`compras::pedidos_compra`]; aquí solo se valida el formato y se traduce el resultado.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use compras::dominio::{EstadoCompra, Importes};
use compras::pedidos_compra::{
    CambiosPedidoCompra, EntradaRecibida, FiltroListado, LineaCompra, LineaNueva,
    NuevoPedidoCompra, PedidoCompra, ResumenPedidoCompra,
};
use compras::recepciones::{LineaRecibida, NuevaRecepcion};
use compras::servicio::ServicioCompras;
use nucleo::ErrorNucleo;
use nucleo::importe::{Importe, Moneda};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::{ImporteApi, anulable};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};

/// Rutas del módulo, relativas a `/api/v1/compras`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/pedidos", get(listar_pedidos).post(crear_pedido))
        .route(
            "/pedidos/{id}",
            get(consultar_pedido).patch(modificar_pedido),
        )
        .route("/pedidos/{id}/enviar", post(enviar_pedido))
        .route("/pedidos/{id}/confirmar", post(confirmar_pedido))
        .route("/pedidos/{id}/cancelar", post(cancelar_pedido))
        .route("/pedidos/{id}/reactivar", post(reactivar_pedido))
        .route("/pedidos/{id}/eliminar", post(eliminar_pedido))
        .route("/pedidos/{id}/recepciones", post(registrar_recepcion))
}

fn servicio(estado: &EstadoApp) -> ServicioCompras {
    ServicioCompras::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("pedido de compra".into())))
}

/// Un identificador de otra ficha que no es un número: 422 en su campo.
fn id_campo(campo: &str, texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto.parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            campo,
            format!("no existe ese {que}"),
        ))
    })
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Estado de un pedido de compra.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoCompraApi {
    Borrador,
    Enviado,
    Confirmado,
    RecibidoParcial,
    Recibido,
    Cancelado,
}

impl From<EstadoCompraApi> for EstadoCompra {
    fn from(e: EstadoCompraApi) -> Self {
        match e {
            EstadoCompraApi::Borrador => EstadoCompra::Borrador,
            EstadoCompraApi::Enviado => EstadoCompra::Enviado,
            EstadoCompraApi::Confirmado => EstadoCompra::Confirmado,
            EstadoCompraApi::RecibidoParcial => EstadoCompra::RecibidoParcial,
            EstadoCompraApi::Recibido => EstadoCompra::Recibido,
            EstadoCompraApi::Cancelado => EstadoCompra::Cancelado,
        }
    }
}

/// Filtros combinables y página del listado de pedidos de compra (RF-114).
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaPedidosCompra {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoCompraApi>,
    /// Solo los pedidos a este proveedor.
    pub proveedor_id: Option<u64>,
    /// Solo los que van a este almacén.
    pub almacen_id: Option<u64>,
    /// Solo los ligados a este pedido de venta.
    pub pedido_venta_id: Option<u64>,
    /// Texto contenido en el nombre, el código, el EAN o el fabricante de algún artículo pedido.
    pub articulo: Option<String>,
    /// Texto contenido en el código del pedido de compra.
    pub buscar: Option<String>,
    /// Pedidos de este día en adelante (AAAA-MM-DD).
    #[param(value_type = Option<String>)]
    pub desde: Option<NaiveDate>,
    /// Pedidos hasta este día incluido (AAAA-MM-DD).
    #[param(value_type = Option<String>)]
    pub hasta: Option<NaiveDate>,
}

/// Motivo de una cancelación.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMotivoCompra {
    /// Motivo, hasta 255 caracteres. Queda en la auditoría.
    pub motivo: Option<String>,
}

/// Línea que se pide al proveedor.
#[derive(Debug, Deserialize, ToSchema)]
pub struct LineaCompraPeticion {
    /// Identificador del artículo, como texto. El proveedor debe servirlo en el catálogo.
    pub articulo_id: String,
    #[schema(example = 50)]
    pub cantidad: u32,
    /// Precio unitario acordado, sin impuestos. Sin él se copia el precio de compra del
    /// catálogo. Solo en euros por ahora [PROVISIONAL · PI-113].
    pub precio_unitario: Option<ImporteApi>,
}

fn lineas_de(peticion: &[LineaCompraPeticion]) -> Result<Vec<LineaNueva>, ErrorApi> {
    peticion
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let error = |texto: &str| {
                ErrorApi(ErrorNucleo::validacion(
                    "lineas",
                    format!("línea {}: {texto}", i + 1),
                ))
            };
            let precio_unitario = l
                .precio_unitario
                .as_ref()
                .map(|p| {
                    Moneda::nueva(&p.moneda)
                        .map(|m| Importe::new(p.centimos, m))
                        .map_err(|_| error("la moneda del precio no es un código ISO 4217"))
                })
                .transpose()?;
            Ok(LineaNueva {
                articulo_id: l
                    .articulo_id
                    .parse()
                    .map_err(|_| error("no existe ese artículo"))?,
                cantidad: l.cantidad,
                precio_unitario,
            })
        })
        .collect()
}

/// Datos para registrar un pedido de compra.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoPedidoCompra {
    /// Identificador del proveedor, como texto. Debe estar de alta.
    pub proveedor_id: String,
    /// Almacén al que manda la mercancía el proveedor (PI-99), como texto. Debe estar de alta.
    pub almacen_destino_id: String,
    /// Pedido de venta que lo origina (PI-99). Sin él, es una compra de existencias (PI-16).
    pub pedido_venta_id: Option<String>,
    /// Entre 1 y 500 líneas, un artículo por línea.
    pub lineas: Vec<LineaCompraPeticion>,
}

/// Cambios en un pedido de compra en borrador. Lo que no se envía no se toca; `null` en
/// `pedido_venta_id` lo desliga del pedido de venta.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarPedidoCompra {
    /// Otro proveedor. Si no se envían líneas, las actuales se vuelven a preparar con sus
    /// condiciones del catálogo.
    pub proveedor_id: Option<String>,
    pub almacen_destino_id: Option<String>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub pedido_venta_id: Option<Option<String>>,
    /// Sustituyen a todas las líneas; los precios se vuelven a copiar del catálogo salvo los
    /// acordados que se indiquen.
    pub lineas: Option<Vec<LineaCompraPeticion>>,
}

/// Pedido de compra recién registrado.
#[derive(Debug, Serialize, ToSchema)]
pub struct PedidoCompraCreado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "COM-2026-000001")]
    pub codigo: String,
}

/// Importes de una línea o de un pedido de compra, en céntimos.
#[derive(Debug, Serialize, ToSchema)]
pub struct ImportesCompraApi {
    /// Sin impuestos.
    pub base: ImporteApi,
    /// IVA soportado.
    pub impuesto: ImporteApi,
    pub total: ImporteApi,
}

fn importes(i: &Importes, moneda: &str) -> ImportesCompraApi {
    let importe = |centimos| ImporteApi {
        centimos,
        moneda: moneda.to_string(),
    };
    ImportesCompraApi {
        base: importe(i.base),
        impuesto: importe(i.impuesto),
        total: importe(i.total),
    }
}

/// Pedido de compra del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct PedidoCompraListado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "COM-2026-000001")]
    pub codigo: String,
    /// Identificador del proveedor, como texto.
    pub proveedor_id: String,
    #[schema(example = "PRV-000045")]
    pub proveedor_codigo: String,
    pub proveedor_nombre: String,
    /// Identificador del almacén destino, como texto.
    pub almacen_destino_id: String,
    pub almacen_codigo: String,
    pub almacen_nombre: String,
    /// Pedido de venta que lo origina, como texto (PI-99).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pedido_venta_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "PED-2026-000123")]
    pub pedido_venta_codigo: Option<String>,
    /// Fecha del pedido (AAAA-MM-DD).
    pub fecha: String,
    /// `borrador`, `enviado`, `confirmado`, `recibido_parcial`, `recibido` o `cancelado`.
    pub estado: String,
    pub numero_lineas: usize,
    /// Unidades pedidas, sumando todas las líneas.
    pub unidades: u64,
    /// Unidades ya recibidas en el almacén.
    pub unidades_recibidas: u64,
    pub importes: ImportesCompraApi,
}

impl From<ResumenPedidoCompra> for PedidoCompraListado {
    fn from(r: ResumenPedidoCompra) -> Self {
        Self {
            id: r.id.to_string(),
            importes: importes(&r.importes, &r.moneda),
            codigo: r.codigo,
            proveedor_id: r.proveedor_id.to_string(),
            proveedor_codigo: r.proveedor_codigo,
            proveedor_nombre: r.proveedor_nombre,
            almacen_destino_id: r.almacen_destino_id.to_string(),
            almacen_codigo: r.almacen_codigo,
            almacen_nombre: r.almacen_nombre,
            pedido_venta_id: r.pedido_venta_id.map(|v| v.to_string()),
            pedido_venta_codigo: r.pedido_venta_codigo,
            fecha: r.fecha.to_string(),
            estado: r.estado,
            numero_lineas: r.numero_lineas,
            unidades: r.unidades,
            unidades_recibidas: r.unidades_recibidas,
        }
    }
}

/// Página del listado de pedidos de compra.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaPedidosCompra {
    pub datos: Vec<PedidoCompraListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Pedidos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Línea de un pedido de compra.
#[derive(Debug, Serialize, ToSchema)]
pub struct LineaCompraApi {
    /// Número de línea, desde 1.
    pub linea: u16,
    /// Identificador del artículo, como texto.
    pub articulo_id: String,
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    pub cantidad: u32,
    /// Unidades ya recibidas en el almacén.
    pub cantidad_recibida: u32,
    /// Precio de compra sin impuestos, copiado del catálogo al pedir o acordado.
    pub precio_unitario: ImporteApi,
    /// Porcentaje del impuesto, copiado al pedir.
    pub porcentaje_impuesto: f64,
    pub importes: ImportesCompraApi,
}

fn linea_api(l: LineaCompra, moneda: &str) -> LineaCompraApi {
    LineaCompraApi {
        linea: l.linea,
        articulo_id: l.articulo_id.to_string(),
        articulo_codigo: l.articulo_codigo,
        articulo_nombre: l.articulo_nombre,
        cantidad: l.cantidad,
        cantidad_recibida: l.cantidad_recibida,
        precio_unitario: ImporteApi {
            centimos: l.precio_unitario_cent,
            moneda: moneda.to_string(),
        },
        porcentaje_impuesto: l.porcentaje_impuesto,
        importes: importes(&l.importes, moneda),
    }
}

/// Mercancía recibida de una línea: una entrada en el almacén.
#[derive(Debug, Serialize, ToSchema)]
pub struct EntradaRecibidaApi {
    /// Movimiento de almacén que la registra, como texto.
    pub movimiento_id: String,
    /// Número de la línea del pedido de compra.
    pub linea: u16,
    /// Identificador del artículo, como texto.
    pub articulo_id: String,
    pub cantidad: u32,
    /// Ubicación donde se dejó, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ubicacion_id: Option<String>,
    /// Fecha y hora de la entrada, en UTC (RFC 3339).
    pub momento: String,
    /// Quién la registró, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usuario_id: Option<String>,
    /// Lleva el número del albarán del proveedor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observaciones: Option<String>,
}

impl From<EntradaRecibida> for EntradaRecibidaApi {
    fn from(e: EntradaRecibida) -> Self {
        Self {
            movimiento_id: e.movimiento_id.to_string(),
            linea: e.linea,
            articulo_id: e.articulo_id.to_string(),
            cantidad: e.cantidad,
            ubicacion_id: e.ubicacion_id.map(|u| u.to_string()),
            momento: e
                .momento
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            usuario_id: e.usuario_id.map(|u| u.to_string()),
            observaciones: e.observaciones,
        }
    }
}

/// Ficha completa de un pedido de compra.
#[derive(Debug, Serialize, ToSchema)]
pub struct PedidoCompraFicha {
    #[serde(flatten)]
    pub resumen: PedidoCompraListado,
    pub lineas: Vec<LineaCompraApi>,
    /// Lo recibido, de lo más antiguo a lo más reciente (entradas en el almacén).
    pub recepciones: Vec<EntradaRecibidaApi>,
}

impl From<PedidoCompra> for PedidoCompraFicha {
    fn from(p: PedidoCompra) -> Self {
        let moneda = p.resumen.moneda.clone();
        Self {
            resumen: p.resumen.into(),
            lineas: p
                .lineas
                .into_iter()
                .map(|l| linea_api(l, &moneda))
                .collect(),
            recepciones: p.recepciones.into_iter().map(Into::into).collect(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Pedidos de compra
// ---------------------------------------------------------------------------------------------

/// Lista pedidos de compra con filtros combinables (permiso `compras.pedidos_ver`; RF-113,
/// RF-114).
#[utoipa::path(
    get,
    path = "/api/v1/compras/pedidos",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaPedidosCompra),
    responses(
        (status = 200, description = "Página de pedidos de compra, del más reciente al más antiguo", body = PaginaPedidosCompra),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño, texto o fechas fuera de rango", body = crate::error::Problema)
    )
)]
pub async fn listar_pedidos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaPedidosCompra>,
) -> Result<Json<PaginaPedidosCompra>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_pedidos(
            &actual.sesion.sujeto,
            &FiltroListado {
                estado: consulta.estado.map(Into::into),
                proveedor_id: consulta.proveedor_id,
                almacen_destino_id: consulta.almacen_id,
                pedido_venta_id: consulta.pedido_venta_id,
                articulo: consulta.articulo.as_deref(),
                buscar: consulta.buscar.as_deref(),
                desde: consulta.desde,
                hasta: consulta.hasta,
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaPedidosCompra {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Registra un pedido de compra en borrador (permiso `compras.pedidos_crear`; RF-113, PI-16,
/// PI-99).
///
/// Copia el precio de compra del proveedor y el impuesto de cada artículo, salvo el precio
/// acordado que se indique. Los artículos cuya mercancía guarda el vendedor no se compran
/// [PROVISIONAL · PI-120]. Solo en euros [PROVISIONAL · PI-113].
#[utoipa::path(
    post,
    path = "/api/v1/compras/pedidos",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoPedidoCompra,
    responses(
        (status = 201, description = "Pedido de compra registrado en borrador", body = PedidoCompraCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoPedidoCompra>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let proveedor_id = id_campo("proveedor_id", &peticion.proveedor_id, "proveedor")?;
    let almacen_destino_id = id_campo(
        "almacen_destino_id",
        &peticion.almacen_destino_id,
        "almacén",
    )?;
    let pedido_venta_id = peticion
        .pedido_venta_id
        .as_deref()
        .map(|t| id_campo("pedido_venta_id", t, "pedido"))
        .transpose()?;
    let lineas = lineas_de(&peticion.lineas)?;
    let (id, codigo) = servicio(&estado)
        .crear_pedido(
            &actual.sesion.sujeto,
            &NuevoPedidoCompra {
                proveedor_id,
                almacen_destino_id,
                pedido_venta_id,
                lineas: &lineas,
            },
        )
        .await?;
    let cuerpo = PedidoCompraCreado {
        id: id.to_string(),
        codigo,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Devuelve un pedido de compra con sus líneas y totales (permiso `compras.pedidos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/compras/pedidos/{id}",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido de compra")),
    responses(
        (status = 200, description = "Ficha del pedido de compra", body = PedidoCompraFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido de compra no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<PedidoCompraFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pedido = servicio(&estado)
        .consultar_pedido(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(pedido.into()))
}

/// Cambia el proveedor, el almacén destino, el pedido de venta o las líneas de un pedido de
/// compra en borrador (permiso `compras.pedidos_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/compras/pedidos/{id}",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido de compra")),
    request_body = PeticionModificarPedidoCompra,
    responses(
        (status = 204, description = "Pedido de compra modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido de compra no existe", body = crate::error::Problema),
        (status = 409, description = "El pedido de compra ya no es un borrador", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarPedidoCompra>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id)?;
    let proveedor_id = peticion
        .proveedor_id
        .as_deref()
        .map(|t| id_campo("proveedor_id", t, "proveedor"))
        .transpose()?;
    let almacen_destino_id = peticion
        .almacen_destino_id
        .as_deref()
        .map(|t| id_campo("almacen_destino_id", t, "almacén"))
        .transpose()?;
    let pedido_venta_id = match &peticion.pedido_venta_id {
        None => None,
        Some(v) => Some(
            v.as_deref()
                .map(|t| id_campo("pedido_venta_id", t, "pedido"))
                .transpose()?,
        ),
    };
    let lineas = peticion.lineas.as_deref().map(lineas_de).transpose()?;
    servicio(&estado)
        .modificar_pedido(
            &actual.sesion.sujeto,
            id,
            &CambiosPedidoCompra {
                proveedor_id,
                almacen_destino_id,
                pedido_venta_id,
                lineas: lineas.as_deref(),
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Marca un borrador como enviado al proveedor (permiso `compras.pedidos_modificar`).
///
/// Se marca a mano; mandarlo por correo al proveedor está pendiente [PROPUESTA · D-04].
#[utoipa::path(
    post,
    path = "/api/v1/compras/pedidos/{id}/enviar",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido de compra")),
    responses(
        (status = 204, description = "Pedido de compra enviado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido de compra no existe", body = crate::error::Problema),
        (status = 409, description = "No es un borrador", body = crate::error::Problema)
    )
)]
pub async fn enviar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .enviar_pedido(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Anota que el proveedor ha confirmado un pedido enviado (permiso
/// `compras.pedidos_modificar`).
#[utoipa::path(
    post,
    path = "/api/v1/compras/pedidos/{id}/confirmar",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido de compra")),
    responses(
        (status = 204, description = "Pedido de compra confirmado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido de compra no existe", body = crate::error::Problema),
        (status = 409, description = "No está enviado", body = crate::error::Problema)
    )
)]
pub async fn confirmar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .confirmar_pedido(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Cancela un pedido de compra al que aún no ha llegado nada (permiso
/// `compras.pedidos_dar_baja`; PI-98).
///
/// La cancelación es la baja del pedido: se puede reactivar.
#[utoipa::path(
    post,
    path = "/api/v1/compras/pedidos/{id}/cancelar",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido de compra"), ConsultaMotivoCompra),
    responses(
        (status = 204, description = "Pedido de compra cancelado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido de compra no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba cancelado, o ya ha llegado mercancía", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn cancelar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaMotivoCompra>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .cancelar_pedido(
            &actual.sesion.sujeto,
            id_de(&id)?,
            consulta.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva un pedido de compra cancelado: vuelve a borrador (permiso
/// `compras.pedidos_dar_baja`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/compras/pedidos/{id}/reactivar",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido de compra")),
    responses(
        (status = 204, description = "Pedido de compra reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido de compra no existe", body = crate::error::Problema),
        (status = 409, description = "El pedido de compra no estaba cancelado", body = crate::error::Problema)
    )
)]
pub async fn reactivar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .reactivar_pedido(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente un pedido de compra en borrador o cancelado (permiso
/// `compras.pedidos_eliminar`; PI-98, P-08).
///
/// Si ha llegado mercancía o alguna factura de proveedor lo cita, no se elimina (409).
#[utoipa::path(
    post,
    path = "/api/v1/compras/pedidos/{id}/eliminar",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido de compra")),
    responses(
        (status = 204, description = "Pedido de compra eliminado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido de compra no existe", body = crate::error::Problema),
        (status = 409, description = "No es un borrador ni está cancelado, o hay documentos que lo citan", body = crate::error::Problema)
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

// ---------------------------------------------------------------------------------------------
// Recepción
// ---------------------------------------------------------------------------------------------

/// Lo que llega de una línea del pedido de compra.
#[derive(Debug, Deserialize, ToSchema)]
pub struct LineaRecibidaPeticion {
    /// Número de línea del pedido de compra, desde 1.
    #[schema(example = 1)]
    pub linea: u16,
    #[schema(example = 10)]
    pub cantidad: u32,
    /// Ubicación del almacén destino donde se deja, como texto. Opcional.
    pub ubicacion_id: Option<String>,
}

/// Una entrega del proveedor.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionRecepcion {
    /// Número del albarán del proveedor, hasta 60 caracteres.
    #[schema(example = "ALB-2026-0042")]
    pub albaran_proveedor: String,
    /// Una o más líneas del pedido, cada una una vez.
    pub lineas: Vec<LineaRecibidaPeticion>,
}

/// Recepción registrada.
#[derive(Debug, Serialize, ToSchema)]
pub struct RecepcionRegistradaApi {
    /// Estado del pedido después: `recibido_parcial` o `recibido`.
    pub estado: String,
    /// Movimientos de almacén creados, como texto.
    pub movimientos: Vec<String>,
}

/// Registra una entrega del proveedor y la mete en el almacén destino (permiso
/// `compras.pedidos_modificar` [PROVISIONAL · D-01]; RF-113, RNF-08, PI-99).
///
/// Todo o nada: suma lo recibido a cada línea, registra una entrada en el almacén por línea y
/// pasa el pedido a `recibido_parcial` o `recibido`.
#[utoipa::path(
    post,
    path = "/api/v1/compras/pedidos/{id}/recepciones",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido de compra")),
    request_body = PeticionRecepcion,
    responses(
        (status = 201, description = "Recepción registrada y mercancía en el almacén", body = RecepcionRegistradaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido de compra no existe", body = crate::error::Problema),
        (status = 409, description = "El pedido no admite recepciones, o llega más de lo que falta", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn registrar_recepcion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionRecepcion>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id)?;
    let lineas = peticion
        .lineas
        .iter()
        .map(|l| {
            Ok(LineaRecibida {
                linea: l.linea,
                cantidad: l.cantidad,
                ubicacion_id: l
                    .ubicacion_id
                    .as_deref()
                    .map(|t| id_campo("ubicacion_id", t, "ubicación"))
                    .transpose()?,
            })
        })
        .collect::<Result<Vec<_>, ErrorApi>>()?;
    let registrada = servicio(&estado)
        .registrar_recepcion(
            &actual.sesion.sujeto,
            id,
            &NuevaRecepcion {
                albaran_proveedor: &peticion.albaran_proveedor,
                lineas: &lineas,
            },
        )
        .await?;
    let cuerpo = RecepcionRegistradaApi {
        estado: registrada.estado.como_texto().to_string(),
        movimientos: registrada.movimientos.iter().map(u64::to_string).collect(),
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}
