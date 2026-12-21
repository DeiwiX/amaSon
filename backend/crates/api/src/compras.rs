//! Rutas HTTP de `compras` (propuesta, ADR-0010): pedidos de compra a proveedores, su
//! recepción, las facturas de proveedor, sus pagos y el IVA soportado.
//!
//! Las reglas (quién puede, qué líneas valen, qué estados se encadenan) están en
//! [`compras::pedidos_compra`], [`compras::recepciones`] y [`compras::facturas`]; aquí solo se
//! valida el formato y se traduce el resultado.

use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use compras::dominio::{EstadoCompra, EstadoPago, Importes, TipoImpuesto};
use compras::facturas::{
    DatosFacturaProveedor, FacturaGuardada, FacturaProveedor, FiltroFacturas, IvaSoportado,
    NuevoPago, PagoProveedor, ResumenFactura,
};
use compras::informes::{Conjunto, FiltroExportacion, Margen, MargenPedido};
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
use crate::docs::{Fichero, disposicion};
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
        .route("/facturas", get(listar_facturas).post(registrar_factura))
        .route(
            "/facturas/{id}",
            get(consultar_factura).put(corregir_factura),
        )
        .route(
            "/facturas/{id}/pagos",
            get(pagos_de_factura).post(registrar_pago),
        )
        .route("/iva", get(iva_soportado))
        .route("/reposicion", post(revisar_reposicion))
        .route("/margen", get(margen))
        .route("/exportar/{conjunto}", get(exportar))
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
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `fecha`, `estado`.
    /// Sin él, del más reciente al más antiguo.
    pub orden: Option<String>,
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
        (status = 200, description = "Página de pedidos de compra, por defecto del más reciente al más antiguo", body = PaginaPedidosCompra),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño, texto o fechas fuera de rango u orden no válido", body = crate::error::Problema)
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
                orden: consulta.orden.as_deref(),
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

// ---------------------------------------------------------------------------------------------
// Facturas de proveedor, pagos e IVA soportado (PI-101)
// ---------------------------------------------------------------------------------------------

fn factura_de(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("factura de proveedor".into())))
}

fn importe_de(campo: &str, i: &ImporteApi) -> Result<Importe, ErrorApi> {
    Moneda::nueva(&i.moneda)
        .map(|m| Importe::new(i.centimos, m))
        .map_err(|_| {
            ErrorApi(ErrorNucleo::validacion(
                campo,
                "la moneda no es un código ISO 4217",
            ))
        })
}

/// Estado de pago de una factura de proveedor.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoPagoApi {
    Pendiente,
    Parcial,
    Pagada,
    Vencida,
}

impl From<EstadoPagoApi> for EstadoPago {
    fn from(e: EstadoPagoApi) -> Self {
        match e {
            EstadoPagoApi::Pendiente => EstadoPago::Pendiente,
            EstadoPagoApi::Parcial => EstadoPago::Parcial,
            EstadoPagoApi::Pagada => EstadoPago::Pagada,
            EstadoPagoApi::Vencida => EstadoPago::Vencida,
        }
    }
}

/// Filtros combinables y página del listado de facturas de proveedor (RF-114).
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaFacturasCompra {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub proveedor_id: Option<u64>,
    /// Solo las que facturan este pedido de compra.
    pub pedido_id: Option<u64>,
    pub estado_pago: Option<EstadoPagoApi>,
    /// Texto contenido en el número que pone el proveedor.
    pub numero: Option<String>,
    /// Facturas de este día en adelante (AAAA-MM-DD).
    #[param(value_type = Option<String>)]
    pub desde: Option<NaiveDate>,
    /// Facturas hasta este día incluido (AAAA-MM-DD).
    #[param(value_type = Option<String>)]
    pub hasta: Option<NaiveDate>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `fecha`, `vencimiento`, `numero_proveedor`, `total`.
    /// Sin él, por fecha, de la más reciente a la más antigua.
    pub orden: Option<String>,
}

/// Una fila del desglose de IVA.
#[derive(Debug, Serialize, Deserialize, ToSchema)]
pub struct DesgloseIvaCompraApi {
    /// Porcentaje, por ejemplo 21 o 10.
    #[schema(example = 21.0)]
    pub porcentaje: f64,
    /// Base imponible en céntimos.
    #[schema(example = 10000)]
    pub base_cent: i64,
    /// Cuota de IVA en céntimos.
    #[schema(example = 2100)]
    pub cuota_cent: i64,
}

impl From<&TipoImpuesto> for DesgloseIvaCompraApi {
    fn from(t: &TipoImpuesto) -> Self {
        Self {
            porcentaje: t.porcentaje_centesimas as f64 / 100.0,
            base_cent: t.base_cent,
            cuota_cent: t.cuota_cent,
        }
    }
}

/// Datos de una factura de proveedor, para registrarla o corregirla entera.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionFacturaCompra {
    /// Identificador del proveedor, como texto.
    pub proveedor_id: String,
    /// Número que pone el proveedor, hasta 40 caracteres; único por proveedor.
    #[schema(example = "F-2026-0815")]
    pub numero_proveedor: String,
    /// Pedido de compra que factura, como texto. Opcional.
    pub pedido_id: Option<String>,
    /// Fecha de la factura (AAAA-MM-DD).
    #[schema(value_type = String, example = "2026-12-17")]
    pub fecha: NaiveDate,
    /// Vencimiento (AAAA-MM-DD). Opcional.
    #[schema(value_type = Option<String>)]
    pub vencimiento: Option<NaiveDate>,
    /// Total con IVA. Solo en euros por ahora [PROVISIONAL · PI-113].
    pub total: ImporteApi,
    /// Desglose de IVA por tipo; bases más cuotas deben sumar el total (±1 céntimo).
    pub impuestos: Vec<DesgloseIvaCompraApi>,
    /// PDF recibido, ya subido a documentos, como texto. Opcional.
    pub documento_id: Option<String>,
}

/// Factura de proveedor registrada o corregida.
#[derive(Debug, Serialize, ToSchema)]
pub struct FacturaCompraGuardada {
    /// Identificador, como texto.
    pub id: String,
    /// Total de la factura menos lo recibido del pedido valorado a precio de compra, si cita un
    /// pedido. Distinto de cero: hay que revisarla.
    pub diferencia_cent: Option<i64>,
}

impl From<FacturaGuardada> for FacturaCompraGuardada {
    fn from(f: FacturaGuardada) -> Self {
        Self {
            id: f.id.to_string(),
            diferencia_cent: f.diferencia_cent,
        }
    }
}

/// Factura de proveedor del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct FacturaCompraListado {
    pub id: String,
    pub proveedor_id: String,
    pub proveedor_codigo: String,
    pub proveedor_nombre: String,
    pub numero_proveedor: String,
    pub pedido_id: Option<String>,
    pub pedido_codigo: Option<String>,
    #[schema(value_type = String)]
    pub fecha: NaiveDate,
    #[schema(value_type = Option<String>)]
    pub vencimiento: Option<NaiveDate>,
    pub total: ImporteApi,
    pub pagado: ImporteApi,
    /// `pendiente`, `parcial`, `pagada` o `vencida`.
    pub estado_pago: String,
    pub documento_id: Option<String>,
}

impl From<ResumenFactura> for FacturaCompraListado {
    fn from(f: ResumenFactura) -> Self {
        let importe = |centimos| ImporteApi {
            centimos,
            moneda: f.moneda.clone(),
        };
        Self {
            id: f.id.to_string(),
            proveedor_id: f.proveedor_id.to_string(),
            total: importe(f.total_cent),
            pagado: importe(f.pagado_cent),
            proveedor_codigo: f.proveedor_codigo,
            proveedor_nombre: f.proveedor_nombre,
            numero_proveedor: f.numero_proveedor,
            pedido_id: f.pedido_id.map(|i| i.to_string()),
            pedido_codigo: f.pedido_codigo,
            fecha: f.fecha,
            vencimiento: f.vencimiento,
            estado_pago: f.estado_pago.como_texto().to_string(),
            documento_id: f.documento_id.map(|i| i.to_string()),
        }
    }
}

/// Página de facturas de proveedor.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaFacturasCompra {
    pub datos: Vec<FacturaCompraListado>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Ficha de una factura de proveedor.
#[derive(Debug, Serialize, ToSchema)]
pub struct FacturaCompraFicha {
    #[serde(flatten)]
    pub resumen: FacturaCompraListado,
    pub impuestos: Vec<DesgloseIvaCompraApi>,
    /// Ver `FacturaCompraGuardada.diferencia_cent`.
    pub diferencia_cent: Option<i64>,
}

impl From<FacturaProveedor> for FacturaCompraFicha {
    fn from(f: FacturaProveedor) -> Self {
        Self {
            impuestos: f.impuestos.iter().map(Into::into).collect(),
            resumen: f.resumen.into(),
            diferencia_cent: f.diferencia_cent,
        }
    }
}

/// Método de pago a un proveedor.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MetodoPagoApi {
    Transferencia,
    Tarjeta,
    Efectivo,
    Domiciliacion,
}

impl MetodoPagoApi {
    fn como_texto(self) -> &'static str {
        match self {
            MetodoPagoApi::Transferencia => "transferencia",
            MetodoPagoApi::Tarjeta => "tarjeta",
            MetodoPagoApi::Efectivo => "efectivo",
            MetodoPagoApi::Domiciliacion => "domiciliacion",
        }
    }
}

/// Pago que se registra.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionPagoCompra {
    /// Fecha del pago (AAAA-MM-DD). Sin ella, hoy.
    #[schema(value_type = Option<String>)]
    pub fecha: Option<NaiveDate>,
    /// Importe mayor que cero; no puede superar lo que queda por pagar.
    pub importe: ImporteApi,
    pub metodo: MetodoPagoApi,
    /// Referencia de la transferencia o del cargo, hasta 80 caracteres.
    pub referencia: Option<String>,
}

/// Pago registrado.
#[derive(Debug, Serialize, ToSchema)]
pub struct PagoCompraCreado {
    /// Identificador, como texto.
    pub id: String,
}

/// Pago a un proveedor.
#[derive(Debug, Serialize, ToSchema)]
pub struct PagoCompraApi {
    pub id: String,
    pub factura_id: String,
    #[schema(value_type = String)]
    pub fecha: NaiveDate,
    pub importe: ImporteApi,
    pub metodo: String,
    pub referencia: Option<String>,
    /// Usuario que lo registró, como texto.
    pub registrado_por: Option<String>,
}

impl From<PagoProveedor> for PagoCompraApi {
    fn from(p: PagoProveedor) -> Self {
        Self {
            id: p.id.to_string(),
            factura_id: p.factura_id.to_string(),
            fecha: p.fecha,
            importe: ImporteApi {
                centimos: p.importe_cent,
                moneda: p.moneda,
            },
            metodo: p.metodo,
            referencia: p.referencia,
            registrado_por: p.registrado_por.map(|u| u.to_string()),
        }
    }
}

/// Trimestre del IVA soportado. Sin año ni trimestre, los de hoy.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaIvaCompra {
    #[param(example = 2026)]
    pub anio: Option<i32>,
    /// Del 1 al 4.
    #[param(example = 4)]
    pub trimestre: Option<u8>,
}

/// IVA soportado de un tipo.
#[derive(Debug, Serialize, ToSchema)]
pub struct IvaTipoApi {
    pub porcentaje: f64,
    pub base: ImporteApi,
    pub cuota: ImporteApi,
}

/// Resumen trimestral del IVA soportado (PI-101).
#[derive(Debug, Serialize, ToSchema)]
pub struct IvaSoportadoApi {
    pub anio: i32,
    pub trimestre: u8,
    pub tipos: Vec<IvaTipoApi>,
    /// Suma de bases en céntimos (solo euros por ahora, PI-113).
    pub base_cent: i64,
    /// Suma de cuotas en céntimos.
    pub cuota_cent: i64,
}

impl From<IvaSoportado> for IvaSoportadoApi {
    fn from(i: IvaSoportado) -> Self {
        Self {
            anio: i.anio,
            trimestre: i.trimestre,
            base_cent: i.base_cent,
            cuota_cent: i.cuota_cent,
            tipos: i
                .tipos
                .into_iter()
                .map(|t| IvaTipoApi {
                    porcentaje: t.porcentaje_centesimas as f64 / 100.0,
                    base: ImporteApi {
                        centimos: t.base_cent,
                        moneda: t.moneda.clone(),
                    },
                    cuota: ImporteApi {
                        centimos: t.cuota_cent,
                        moneda: t.moneda,
                    },
                })
                .collect(),
        }
    }
}

/// Proveedor, pedido, documento, total y desglose de una petición de factura ya traducidos.
type FacturaTraducida = (u64, Option<u64>, Option<u64>, Importe, Vec<TipoImpuesto>);

/// Traduce los identificadores, el total y el desglose de una petición de factura.
fn datos_factura(peticion: &PeticionFacturaCompra) -> Result<FacturaTraducida, ErrorApi> {
    let proveedor_id = id_campo("proveedor_id", &peticion.proveedor_id, "proveedor")?;
    let pedido_id = peticion
        .pedido_id
        .as_deref()
        .map(|t| id_campo("pedido_id", t, "pedido de compra"))
        .transpose()?;
    let documento_id = peticion
        .documento_id
        .as_deref()
        .map(|t| id_campo("documento_id", t, "documento"))
        .transpose()?;
    let total = importe_de("total", &peticion.total)?;
    let impuestos = peticion
        .impuestos
        .iter()
        .map(|t| {
            if !t.porcentaje.is_finite() {
                return Err(ErrorApi(ErrorNucleo::validacion(
                    "impuestos",
                    "el porcentaje debe ser un número",
                )));
            }
            Ok(TipoImpuesto {
                porcentaje_centesimas: (t.porcentaje * 100.0).round() as i64,
                base_cent: t.base_cent,
                cuota_cent: t.cuota_cent,
            })
        })
        .collect::<Result<Vec<_>, ErrorApi>>()?;
    Ok((proveedor_id, pedido_id, documento_id, total, impuestos))
}

/// Lista facturas de proveedor con filtros combinables (permiso `compras.facturas_ver`;
/// RF-114, PI-101).
#[utoipa::path(
    get,
    path = "/api/v1/compras/facturas",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaFacturasCompra),
    responses(
        (status = 200, description = "Página de facturas de proveedor", body = PaginaFacturasCompra),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño, texto o fechas fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_facturas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaFacturasCompra>,
) -> Result<Json<PaginaFacturasCompra>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_facturas(
            &actual.sesion.sujeto,
            &FiltroFacturas {
                proveedor_id: consulta.proveedor_id,
                pedido_id: consulta.pedido_id,
                estado_pago: consulta.estado_pago.map(Into::into),
                numero: consulta.numero.as_deref(),
                desde: consulta.desde,
                hasta: consulta.hasta,
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaFacturasCompra {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Registra una factura de proveedor con su desglose de IVA (permiso
/// `compras.facturas_gestionar`; RN-22, PI-99, PI-101).
///
/// Si cita un pedido de compra y no cuadra con lo recibido, se guarda igual y devuelve la
/// diferencia. Solo en euros [PROVISIONAL · PI-113].
#[utoipa::path(
    post,
    path = "/api/v1/compras/facturas",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionFacturaCompra,
    responses(
        (status = 201, description = "Factura registrada", body = FacturaCompraGuardada),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ese proveedor ya tiene una factura con ese número", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido o el desglose no cuadra; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn registrar_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionFacturaCompra>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (proveedor_id, pedido_id, documento_id, total, impuestos) = datos_factura(&peticion)?;
    let guardada = servicio(&estado)
        .registrar_factura(
            &actual.sesion.sujeto,
            &DatosFacturaProveedor {
                proveedor_id,
                numero_proveedor: &peticion.numero_proveedor,
                pedido_id,
                fecha: peticion.fecha,
                vencimiento: peticion.vencimiento,
                total,
                impuestos: &impuestos,
                documento_id,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(FacturaCompraGuardada::from(guardada)),
    )
        .into_response())
}

/// Devuelve una factura de proveedor con su desglose de IVA (permiso `compras.facturas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/compras/facturas/{id}",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura de proveedor")),
    responses(
        (status = 200, description = "Ficha de la factura", body = FacturaCompraFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La factura no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FacturaCompraFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let factura = servicio(&estado)
        .consultar_factura(&actual.sesion.sujeto, factura_de(&id)?)
        .await?;
    Ok(Json(factura.into()))
}

/// Corrige una factura de proveedor que aún no tiene pagos (permiso
/// `compras.facturas_gestionar`). Con pagos no se toca y nunca se borra [PROVISIONAL · PI-112].
#[utoipa::path(
    put,
    path = "/api/v1/compras/facturas/{id}",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura de proveedor")),
    request_body = PeticionFacturaCompra,
    responses(
        (status = 200, description = "Factura corregida", body = FacturaCompraGuardada),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La factura no existe", body = crate::error::Problema),
        (status = 409, description = "La factura ya tiene pagos, o el número choca con otra del proveedor", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido o el desglose no cuadra; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn corregir_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionFacturaCompra>,
) -> Result<Json<FacturaCompraGuardada>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = factura_de(&id)?;
    let (proveedor_id, pedido_id, documento_id, total, impuestos) = datos_factura(&peticion)?;
    let guardada = servicio(&estado)
        .corregir_factura(
            &actual.sesion.sujeto,
            id,
            &DatosFacturaProveedor {
                proveedor_id,
                numero_proveedor: &peticion.numero_proveedor,
                pedido_id,
                fecha: peticion.fecha,
                vencimiento: peticion.vencimiento,
                total,
                impuestos: &impuestos,
                documento_id,
            },
        )
        .await?;
    Ok(Json(guardada.into()))
}

/// Pagos de una factura de proveedor (permiso sensible `compras.pagos_ver`: la consulta queda en
/// la auditoría).
#[utoipa::path(
    get,
    path = "/api/v1/compras/facturas/{id}/pagos",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura de proveedor")),
    responses(
        (status = 200, description = "Pagos de la factura, del más antiguo al más reciente", body = Vec<PagoCompraApi>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La factura no existe", body = crate::error::Problema)
    )
)]
pub async fn pagos_de_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<Vec<PagoCompraApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagos = servicio(&estado)
        .pagos_de_factura(&actual.sesion.sujeto, factura_de(&id)?)
        .await?;
    Ok(Json(pagos.into_iter().map(Into::into).collect()))
}

/// Registra un pago a un proveedor (permiso sensible `compras.pagos_registrar`; PI-101).
#[utoipa::path(
    post,
    path = "/api/v1/compras/facturas/{id}/pagos",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura de proveedor")),
    request_body = PeticionPagoCompra,
    responses(
        (status = 201, description = "Pago registrado", body = PagoCompraCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La factura no existe", body = crate::error::Problema),
        (status = 409, description = "El pago supera lo que queda por pagar", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn registrar_pago(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionPagoCompra>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = factura_de(&id)?;
    let importe = importe_de("importe", &peticion.importe)?;
    let pago = servicio(&estado)
        .registrar_pago(
            &actual.sesion.sujeto,
            id,
            &NuevoPago {
                fecha: peticion.fecha,
                importe,
                metodo: peticion.metodo.como_texto(),
                referencia: peticion.referencia.as_deref(),
            },
        )
        .await?;
    let cuerpo = PagoCompraCreado {
        id: pago.to_string(),
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// IVA soportado de un trimestre por tipo (permiso `compras.facturas_ver`; PI-101). Es el
/// complemento del IVA repercutido de `GET /api/v1/facturacion/iva`.
#[utoipa::path(
    get,
    path = "/api/v1/compras/iva",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaIvaCompra),
    responses(
        (status = 200, description = "IVA soportado del trimestre", body = IvaSoportadoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Año o trimestre fuera de rango", body = crate::error::Problema)
    )
)]
pub async fn iva_soportado(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaIvaCompra>,
) -> Result<Json<IvaSoportadoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let hoy = chrono::Utc::now().date_naive();
    let anio = consulta
        .anio
        .unwrap_or_else(|| chrono::Datelike::year(&hoy));
    let trimestre = consulta
        .trimestre
        .unwrap_or_else(|| u8::try_from(chrono::Datelike::month0(&hoy) / 3 + 1).unwrap_or(1));
    let iva = servicio(&estado)
        .iva_soportado(&actual.sesion.sujeto, anio, trimestre)
        .await?;
    Ok(Json(iva.into()))
}

// ---------------------------------------------------------------------------------------------
// Pedido de compra automático (PI-99)
// ---------------------------------------------------------------------------------------------

/// Borrador creado por la revisión.
#[derive(Debug, Serialize, ToSchema)]
pub struct BorradorAutomaticoApi {
    /// Identificador del pedido de compra, como texto.
    pub id: String,
    #[schema(example = "COM-2026-000007")]
    pub codigo: String,
    pub pedido_venta_id: String,
    pub proveedor_id: String,
    pub lineas: usize,
}

/// Resultado de revisar los pedidos de venta sin existencias.
#[derive(Debug, Serialize, ToSchema)]
pub struct ReposicionRevisadaApi {
    /// Almacén al que manda el proveedor, como texto; vacío si no hay ninguno de alta.
    pub almacen_destino_id: Option<String>,
    /// Borradores creados (no se mandan al proveedor: los revisa Compras).
    pub creados: Vec<BorradorAutomaticoApi>,
    /// Artículos con faltas que no tienen proveedor preferente, como texto.
    pub sin_proveedor: Vec<String>,
}

/// Revisa ahora los pedidos de venta en preparación sin existencias y crea un borrador de compra
/// por pedido de venta y proveedor preferente (permiso `compras.pedidos_crear`; PI-99).
///
/// El servidor también lo hace solo cada `compras.reposicion_intervalo_min` minutos si
/// `compras.reposicion_activa = si`. Revisar dos veces no duplica. Los borradores no se mandan
/// al proveedor [PROVISIONAL · D-02]. Cálculo aproximado mientras no haya reservas de
/// existencias [PROVISIONAL].
#[utoipa::path(
    post,
    path = "/api/v1/compras/reposicion",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Revisión hecha", body = ReposicionRevisadaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn revisar_reposicion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<ReposicionRevisadaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let r = servicio(&estado)
        .revisar_reposicion(&actual.sesion.sujeto)
        .await?;
    Ok(Json(ReposicionRevisadaApi {
        almacen_destino_id: r.almacen_destino_id.map(|i| i.to_string()),
        creados: r
            .creados
            .into_iter()
            .map(|c| BorradorAutomaticoApi {
                id: c.id.to_string(),
                codigo: c.codigo,
                pedido_venta_id: c.pedido_venta_id.to_string(),
                proveedor_id: c.proveedor_id.to_string(),
                lineas: c.lineas,
            })
            .collect(),
        sin_proveedor: r.sin_proveedor.iter().map(u64::to_string).collect(),
    }))
}

// ---------------------------------------------------------------------------------------------
// Margen y exportación (PI-99, PI-101)
// ---------------------------------------------------------------------------------------------

/// Periodo del margen, por la fecha de las compras. Sin fechas, todas.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMargenCompra {
    #[param(value_type = Option<String>, format = Date, example = "2026-10-01")]
    pub desde: Option<NaiveDate>,
    #[param(value_type = Option<String>, format = Date, example = "2026-12-31")]
    pub hasta: Option<NaiveDate>,
}

/// Margen de un pedido de venta: base de la venta menos base de lo comprado para él.
#[derive(Debug, Serialize, ToSchema)]
pub struct MargenPedidoCompraApi {
    pub pedido_venta_id: String,
    /// `PED-2026-000123`; vacío si el pedido ya no existe.
    pub pedido_codigo: String,
    pub estado_venta: String,
    /// Compras no canceladas para este pedido.
    pub compras: u32,
    /// Fecha de la primera compra.
    #[schema(value_type = String, format = Date)]
    pub fecha: NaiveDate,
    pub venta: ImporteApi,
    pub compra: ImporteApi,
    pub margen: ImporteApi,
}

/// Margen venta − compra de un periodo (sin IVA) [PROVISIONAL · PI-99].
#[derive(Debug, Serialize, ToSchema)]
pub struct MargenCompraApi {
    #[schema(value_type = Option<String>, format = Date)]
    pub desde: Option<NaiveDate>,
    #[schema(value_type = Option<String>, format = Date)]
    pub hasta: Option<NaiveDate>,
    pub pedidos: Vec<MargenPedidoCompraApi>,
    pub venta: ImporteApi,
    pub compra: ImporteApi,
    pub margen: ImporteApi,
}

fn euros(centimos: i64, moneda: &str) -> ImporteApi {
    ImporteApi {
        centimos,
        moneda: moneda.to_string(),
    }
}

impl From<MargenPedido> for MargenPedidoCompraApi {
    fn from(p: MargenPedido) -> Self {
        Self {
            pedido_venta_id: p.pedido_venta_id.to_string(),
            pedido_codigo: p.pedido_codigo,
            estado_venta: p.estado_venta,
            compras: p.compras,
            fecha: p.fecha,
            venta: euros(p.venta_base_cent, &p.moneda),
            compra: euros(p.compra_base_cent, &p.moneda),
            margen: euros(p.margen_cent, &p.moneda),
        }
    }
}

impl From<Margen> for MargenCompraApi {
    fn from(m: Margen) -> Self {
        // [PROVISIONAL · PI-113] Solo euros.
        Self {
            desde: m.desde,
            hasta: m.hasta,
            venta: euros(m.venta_base_cent, "EUR"),
            compra: euros(m.compra_base_cent, "EUR"),
            margen: euros(m.margen_cent, "EUR"),
            pedidos: m.pedidos.into_iter().map(Into::into).collect(),
        }
    }
}

/// Margen venta − compra por pedido de venta, con las compras del periodo (permisos
/// `compras.pedidos_ver` y `compras.facturas_ver`; PI-99) [PROVISIONAL · PI-99].
#[utoipa::path(
    get,
    path = "/api/v1/compras/margen",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaMargenCompra),
    responses(
        (status = 200, description = "Margen por pedido de venta y total", body = MargenCompraApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Fechas no válidas", body = crate::error::Problema)
    )
)]
pub async fn margen(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaMargenCompra>,
) -> Result<Json<MargenCompraApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let m = servicio(&estado)
        .margen(&actual.sesion.sujeto, consulta.desde, consulta.hasta)
        .await?;
    Ok(Json(m.into()))
}

/// Filtro de la exportación: fechas para facturas y pagos; año para el IVA (sin él, el actual).
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaExportacionCompra {
    #[param(value_type = Option<String>, format = Date, example = "2026-10-01")]
    pub desde: Option<NaiveDate>,
    #[param(value_type = Option<String>, format = Date, example = "2026-12-31")]
    pub hasta: Option<NaiveDate>,
    #[param(example = 2026)]
    pub anio: Option<i32>,
}

/// Exporta en CSV (UTF-8 con BOM, separado por `;`, para Excel) las facturas recibidas
/// (`facturas`, permiso `compras.facturas_ver`), los pagos (`pagos`, `compras.pagos_ver`, queda
/// en la auditoría) o el IVA soportado del año (`iva`, `compras.facturas_ver`) para la gestoría
/// (PI-101) [PROVISIONAL · D-06].
#[utoipa::path(
    get,
    path = "/api/v1/compras/exportar/{conjunto}",
    tag = "compras",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("conjunto" = String, Path, description = "`facturas`, `pagos` o `iva`"),
        ConsultaExportacionCompra
    ),
    responses(
        (status = 200, description = "Fichero CSV", content_type = "text/csv", body = Fichero),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe ese conjunto", body = crate::error::Problema),
        (status = 422, description = "Fechas o año no válidos", body = crate::error::Problema)
    )
)]
pub async fn exportar(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(conjunto): Path<String>,
    Consulta(consulta): Consulta<ConsultaExportacionCompra>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let conjunto = Conjunto::desde_texto(&conjunto)
        .ok_or_else(|| ErrorApi::from(ErrorNucleo::NoEncontrado("exportación".into())))?;
    let e = servicio(&estado)
        .exportar(
            &actual.sesion.sujeto,
            conjunto,
            FiltroExportacion {
                desde: consulta.desde,
                hasta: consulta.hasta,
                anio: consulta.anio,
            },
        )
        .await?;
    let mut r = (StatusCode::OK, e.datos).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    h.insert(header::CONTENT_DISPOSITION, disposicion(&e.nombre));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(r)
}
