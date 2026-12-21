//! Rutas HTTP de `pedidos` (propuesta, ADR-0010): pedidos comerciales desde la gestión y pedidos
//! propios desde el panel del cliente.
//!
//! Las reglas (quién puede, qué líneas valen, qué estados se encadenan) están en
//! [`pedidos::gestion`] y [`pedidos::portal`]; aquí solo se valida el formato y se traduce el
//! resultado.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use nucleo::ErrorNucleo;
use pedidos::dominio::{Canal, EstadoPedido, ImportesLinea};
use pedidos::gestion::{
    CambiosPedido, FiltroListado, Linea, LineaNueva, NuevoPedido, Pedido, ResumenPedido,
};
use pedidos::portal::FiltroMisPedidos;
use pedidos::servicio::ServicioPedidos;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::{ImporteApi, anulable};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::terceros::DireccionApi;

/// Rutas del módulo, relativas a `/api/v1/pedidos`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/pedidos", get(listar_pedidos).post(crear_pedido))
        .route(
            "/pedidos/{id}",
            get(consultar_pedido).patch(modificar_pedido),
        )
        .route("/pedidos/{id}/estado", post(cambiar_estado_pedido))
        .route("/pedidos/{id}/cancelar", post(cancelar_pedido))
        .route("/pedidos/{id}/reactivar", post(reactivar_pedido))
        .route("/pedidos/{id}/eliminar", post(eliminar_pedido))
        .route("/mis-pedidos", get(listar_mis_pedidos))
        .route("/mis-pedidos/{id}", get(consultar_mi_pedido))
}

fn servicio(estado: &EstadoApp) -> ServicioPedidos {
    ServicioPedidos::new(
        estado.pool.clone(),
        estado.eventos.clone(),
        estado.modulo_activo(envios::CODIGO),
    )
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("pedido".into())))
}

fn instante(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Canal por el que llega el pedido (PI-10).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum CanalApi {
    Portal,
    Telefono,
    Correo,
    Otro,
    /// Compra confirmada en el Marketplace (RF-143) [PROPUESTA · RL2]. Solo lo pone el
    /// Marketplace; sirve para filtrar el listado.
    Marketplace,
}

impl From<CanalApi> for Canal {
    fn from(c: CanalApi) -> Self {
        match c {
            CanalApi::Portal => Canal::Portal,
            CanalApi::Telefono => Canal::Telefono,
            CanalApi::Correo => Canal::Correo,
            CanalApi::Otro => Canal::Otro,
            CanalApi::Marketplace => Canal::Marketplace,
        }
    }
}

/// Estado de un pedido (PI-12).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoPedidoApi {
    EnPreparacion,
    Preparado,
    Enviado,
    EnReparto,
    Recibido,
    Problema,
    Cancelado,
}

impl From<EstadoPedidoApi> for EstadoPedido {
    fn from(e: EstadoPedidoApi) -> Self {
        match e {
            EstadoPedidoApi::EnPreparacion => EstadoPedido::EnPreparacion,
            EstadoPedidoApi::Preparado => EstadoPedido::Preparado,
            EstadoPedidoApi::Enviado => EstadoPedido::Enviado,
            EstadoPedidoApi::EnReparto => EstadoPedido::EnReparto,
            EstadoPedidoApi::Recibido => EstadoPedido::Recibido,
            EstadoPedidoApi::Problema => EstadoPedido::Problema,
            EstadoPedidoApi::Cancelado => EstadoPedido::Cancelado,
        }
    }
}

/// Filtros combinables y página del listado de pedidos.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaPedidos {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoPedidoApi>,
    pub canal: Option<CanalApi>,
    /// Solo los pedidos de este cliente.
    pub cliente_id: Option<u64>,
    /// Texto contenido en el código del pedido.
    pub buscar: Option<String>,
    /// Pedidos de este día en adelante (AAAA-MM-DD, UTC).
    #[param(value_type = Option<String>)]
    pub desde: Option<NaiveDate>,
    /// Pedidos hasta este día incluido (AAAA-MM-DD, UTC).
    #[param(value_type = Option<String>)]
    pub hasta: Option<NaiveDate>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `momento`, `estado`, `canal`.
    /// Sin él, del más reciente al más antiguo.
    pub orden: Option<String>,
}

/// Página y filtro del listado de pedidos propios.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMisPedidos {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoPedidoApi>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `momento`, `estado`, `canal`.
    /// Sin él, del más reciente al más antiguo.
    pub orden: Option<String>,
}

/// Motivo de una cancelación.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMotivo {
    /// Motivo, hasta 255 caracteres. Queda en la auditoría.
    pub motivo: Option<String>,
}

/// Línea que se pide.
#[derive(Debug, Deserialize, ToSchema)]
pub struct LineaPeticion {
    /// Identificador del artículo, como texto.
    pub articulo_id: String,
    #[schema(example = 2)]
    pub cantidad: u32,
    /// Porcentaje de descuento, de 0 a 100 con dos decimales como mucho. Por defecto, 0.
    pub descuento_pct: Option<f64>,
}

fn lineas_de(peticion: &[LineaPeticion]) -> Result<Vec<LineaNueva>, ErrorApi> {
    peticion
        .iter()
        .enumerate()
        .map(|(i, l)| {
            Ok(LineaNueva {
                articulo_id: l.articulo_id.parse().map_err(|_| {
                    ErrorApi(ErrorNucleo::validacion(
                        "lineas",
                        format!("línea {}: no existe ese artículo", i + 1),
                    ))
                })?,
                cantidad: l.cantidad,
                descuento_pct: l.descuento_pct,
            })
        })
        .collect()
}

fn id_opcional(campo: &str, texto: Option<&str>) -> Result<Option<u64>, ErrorApi> {
    texto
        .map(|t| {
            t.parse()
                .map_err(|_| ErrorApi(ErrorNucleo::validacion(campo, "no existe")))
        })
        .transpose()
}

/// Datos para registrar un pedido.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoPedido {
    /// Identificador del cliente, como texto. Debe estar de alta y comprar en la distribución.
    pub cliente_id: String,
    /// Por dónde llegó el pedido (PI-10).
    pub canal: CanalApi,
    /// Una de las direcciones del cliente. Sin ella, la entrega se acuerda después.
    pub direccion_entrega_id: Option<String>,
    /// Hasta 1000 caracteres.
    pub observaciones: Option<String>,
    /// Entre 1 y 500 líneas, un artículo por línea.
    pub lineas: Vec<LineaPeticion>,
}

/// Cambios en un pedido en preparación. Lo que no se envía no se toca; `null` borra.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarPedido {
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub direccion_entrega_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub observaciones: Option<Option<String>>,
    /// Sustituyen a todas las líneas; los precios se vuelven a copiar del catálogo.
    pub lineas: Option<Vec<LineaPeticion>>,
}

/// Estado al que pasa un pedido.
#[derive(Deserialize, ToSchema)]
pub struct PeticionEstadoPedido {
    pub estado: EstadoPedidoApi,
}

/// Pedido recién registrado.
#[derive(Debug, Serialize, ToSchema)]
pub struct PedidoCreado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "PED-2026-000123")]
    pub codigo: String,
}

/// Importes de una línea o de un pedido, en céntimos.
#[derive(Debug, Serialize, ToSchema)]
pub struct ImportesApi {
    /// Sin impuestos, con el descuento aplicado.
    pub base: ImporteApi,
    pub impuesto: ImporteApi,
    pub total: ImporteApi,
}

fn importes(i: &ImportesLinea, moneda: &str) -> ImportesApi {
    let importe = |centimos| ImporteApi {
        centimos,
        moneda: moneda.to_string(),
    };
    ImportesApi {
        base: importe(i.base),
        impuesto: importe(i.impuesto),
        total: importe(i.total),
    }
}

/// Pedido del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct PedidoListado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "PED-2026-000123")]
    pub codigo: String,
    /// Identificador del cliente, como texto.
    pub cliente_id: String,
    #[schema(example = "CLI-000123")]
    pub cliente_codigo: String,
    pub cliente_nombre: String,
    /// Fecha y hora del pedido, en UTC (RFC 3339).
    pub momento: String,
    /// `portal`, `telefono`, `correo` u `otro`.
    pub canal: String,
    /// `en_preparacion`, `preparado`, `enviado`, `en_reparto`, `recibido`, `problema` o
    /// `cancelado` (PI-12).
    pub estado: String,
    /// `pendiente`, `parcial` o `completo` (PI-102).
    pub servicio: String,
    pub numero_lineas: usize,
    pub importes: ImportesApi,
}

impl From<ResumenPedido> for PedidoListado {
    fn from(r: ResumenPedido) -> Self {
        Self {
            id: r.id.to_string(),
            importes: importes(&r.importes, &r.moneda),
            codigo: r.codigo,
            cliente_id: r.cliente_id.to_string(),
            cliente_codigo: r.cliente_codigo,
            cliente_nombre: r.cliente_nombre,
            momento: instante(r.momento),
            canal: r.canal,
            estado: r.estado,
            servicio: r.servicio,
            numero_lineas: r.numero_lineas,
        }
    }
}

/// Página del listado de pedidos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaPedidos {
    pub datos: Vec<PedidoListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Pedidos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Línea de un pedido.
#[derive(Debug, Serialize, ToSchema)]
pub struct LineaApi {
    /// Número de línea, desde 1.
    pub linea: u16,
    /// Identificador del artículo, como texto.
    pub articulo_id: String,
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    pub cantidad: u32,
    /// Precio unitario sin impuestos, copiado del catálogo al pedir.
    pub precio_unitario: ImporteApi,
    pub descuento_pct: f64,
    /// Porcentaje del impuesto, copiado al pedir.
    pub porcentaje_impuesto: f64,
    pub importes: ImportesApi,
}

fn linea_api(l: Linea, moneda: &str) -> LineaApi {
    LineaApi {
        linea: l.linea,
        articulo_id: l.articulo_id.to_string(),
        articulo_codigo: l.articulo_codigo,
        articulo_nombre: l.articulo_nombre,
        cantidad: l.cantidad,
        precio_unitario: ImporteApi {
            centimos: l.precio_unitario_cent,
            moneda: moneda.to_string(),
        },
        descuento_pct: l.descuento_pct,
        porcentaje_impuesto: l.porcentaje_impuesto,
        importes: importes(&l.importes, moneda),
    }
}

/// Ficha completa de un pedido.
#[derive(Debug, Serialize, ToSchema)]
pub struct PedidoFicha {
    #[serde(flatten)]
    pub resumen: PedidoListado,
    /// Identificador de la dirección de entrega, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direccion_entrega_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direccion_entrega: Option<DireccionApi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observaciones: Option<String>,
    pub lineas: Vec<LineaApi>,
}

impl From<Pedido> for PedidoFicha {
    fn from(p: Pedido) -> Self {
        let moneda = p.resumen.moneda.clone();
        Self {
            resumen: p.resumen.into(),
            direccion_entrega_id: p.direccion_entrega_id.map(|d| d.to_string()),
            direccion_entrega: p.direccion_entrega.map(|d| DireccionApi {
                linea1: d.linea1,
                linea2: d.linea2,
                codigo_postal: d.codigo_postal,
                localidad: d.localidad,
                provincia: d.provincia,
                pais: Some(d.pais),
            }),
            observaciones: p.observaciones,
            lineas: p
                .lineas
                .into_iter()
                .map(|l| linea_api(l, &moneda))
                .collect(),
        }
    }
}

fn pagina_api(p: pedidos::servicio::Pagina<ResumenPedido>) -> PaginaPedidos {
    PaginaPedidos {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }
}

// ---------------------------------------------------------------------------------------------
// Gestión de pedidos
// ---------------------------------------------------------------------------------------------

/// Lista pedidos comerciales con filtros combinables (permiso `pedidos.pedidos_ver`; RF-18).
#[utoipa::path(
    get,
    path = "/api/v1/pedidos/pedidos",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaPedidos),
    responses(
        (status = 200, description = "Página de pedidos, por defecto del más reciente al más antiguo", body = PaginaPedidos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Página, tamaño o fechas fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_pedidos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaPedidos>,
) -> Result<Json<PaginaPedidos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_pedidos(
            &actual.sesion.sujeto,
            &FiltroListado {
                estado: consulta.estado.map(Into::into),
                canal: consulta.canal.map(Into::into),
                cliente_id: consulta.cliente_id,
                buscar: consulta.buscar.as_deref(),
                desde: consulta.desde,
                hasta: consulta.hasta,
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(pagina_api(pagina)))
}

/// Registra un pedido comercial (permiso `pedidos.pedidos_crear`; RF-18, PI-10).
///
/// Copia el precio y el impuesto actuales de cada artículo. Todas las líneas van en la misma
/// moneda (PI-113).
#[utoipa::path(
    post,
    path = "/api/v1/pedidos/pedidos",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoPedido,
    responses(
        (status = 201, description = "Pedido registrado en preparación", body = PedidoCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoPedido>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let cliente_id = peticion.cliente_id.parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            "cliente_id",
            "no existe ese cliente",
        ))
    })?;
    let lineas = lineas_de(&peticion.lineas)?;
    let (id, codigo) = servicio(&estado)
        .crear_pedido(
            &actual.sesion.sujeto,
            &NuevoPedido {
                cliente_id,
                canal: peticion.canal.into(),
                direccion_entrega_id: id_opcional(
                    "direccion_entrega_id",
                    peticion.direccion_entrega_id.as_deref(),
                )?,
                observaciones: peticion.observaciones.as_deref(),
                lineas: &lineas,
            },
        )
        .await?;
    let cuerpo = PedidoCreado {
        id: id.to_string(),
        codigo,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Devuelve un pedido con sus líneas y totales (permiso `pedidos.pedidos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/pedidos/pedidos/{id}",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido")),
    responses(
        (status = 200, description = "Ficha del pedido", body = PedidoFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<PedidoFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pedido = servicio(&estado)
        .consultar_pedido(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(pedido.into()))
}

/// Cambia las líneas, la dirección de entrega o las observaciones de un pedido en preparación
/// (permiso `pedidos.pedidos_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/pedidos/pedidos/{id}",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido")),
    request_body = PeticionModificarPedido,
    responses(
        (status = 204, description = "Pedido modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido no existe", body = crate::error::Problema),
        (status = 409, description = "El pedido ya no está en preparación", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarPedido>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id)?;
    let direccion = match &peticion.direccion_entrega_id {
        None => None,
        Some(d) => Some(id_opcional("direccion_entrega_id", d.as_deref())?),
    };
    let lineas = peticion.lineas.as_deref().map(lineas_de).transpose()?;
    servicio(&estado)
        .modificar_pedido(
            &actual.sesion.sujeto,
            id,
            &CambiosPedido {
                direccion_entrega_id: direccion,
                observaciones: peticion.observaciones.as_ref().map(Option::as_deref),
                lineas: lineas.as_deref(),
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Pasa un pedido a otro estado (permiso `pedidos.pedidos_modificar`; PI-12).
///
/// **[PROVISIONAL] PI-12** Mientras no lleguen `envios` y `reparto`, los estados se cambian a mano
/// (aceptado por el Product Owner el 14 dic 2026).
/// Para cancelar se usa `/cancelar`.
#[utoipa::path(
    post,
    path = "/api/v1/pedidos/pedidos/{id}/estado",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido")),
    request_body = PeticionEstadoPedido,
    responses(
        (status = 204, description = "Estado cambiado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido no existe", body = crate::error::Problema),
        (status = 409, description = "El pedido no puede pasar a ese estado", body = crate::error::Problema),
        (status = 422, description = "Estado no válido (para cancelar, `/cancelar`)", body = crate::error::Problema)
    )
)]
pub async fn cambiar_estado_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionEstadoPedido>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pedido_id = id_de(&id)?;
    let recibido = matches!(peticion.estado, EstadoPedidoApi::Recibido);
    servicio(&estado)
        .cambiar_estado_pedido(&actual.sesion.sujeto, pedido_id, peticion.estado.into())
        .await?;
    if recibido
        && estado.modulo_activo(::facturacion::CODIGO)
        && estado.modulo_activo(::notif::CODIGO)
    {
        // El cambio ya está confirmado: si el aviso falla, se apunta y el estado se queda.
        match avisar_recibido(&estado, pedido_id).await {
            Ok(avisados) => notif::interfaz::anunciar(&estado.eventos, &avisados),
            Err(error) => {
                tracing::warn!(%error, pedido = pedido_id, "no se pudo avisar al cliente del pedido recibido")
            }
        }
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Aviso y correo con la factura al cliente de un pedido recibido (21 dic 2026, RN-20, PI-65).
async fn avisar_recibido(estado: &EstadoApp, pedido_id: u64) -> nucleo::Resultado<Vec<u64>> {
    let mut tx = estado.pool.begin().await?;
    let avisado = ::facturacion::interfaz::avisar_pedido_recibido(
        &mut tx,
        &crate::docs::almacen(),
        pedido_id,
    )
    .await?;
    tx.commit().await?;
    Ok(avisado.into_iter().collect())
}

/// Cancela un pedido, también durante el reparto (permiso `pedidos.pedidos_dar_baja`; RF-74).
///
/// El pedido se puede reactivar. Con Envíos activo, una orden de entrega pendiente se cancela
/// en la misma transacción. Si Envíos rechaza el cambio, se devuelve su error y se revierte
/// la cancelación del pedido.
#[utoipa::path(
    post,
    path = "/api/v1/pedidos/pedidos/{id}/cancelar",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido"), ConsultaMotivo),
    responses(
        (status = 204, description = "Pedido cancelado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido o la orden de entrega no existe", body = crate::error::Problema),
        (status = 409, description = "El pedido ya estaba cancelado o recibido, o la orden de entrega no admite la cancelación", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn cancelar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaMotivo>,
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

/// Reactiva un pedido cancelado: vuelve a preparación (permiso `pedidos.pedidos_dar_baja`).
#[utoipa::path(
    post,
    path = "/api/v1/pedidos/pedidos/{id}/reactivar",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido")),
    responses(
        (status = 204, description = "Pedido reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido no existe", body = crate::error::Problema),
        (status = 409, description = "El pedido no estaba cancelado", body = crate::error::Problema)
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

/// Elimina definitivamente un pedido cancelado (permiso `pedidos.pedidos_eliminar`; PI-98,
/// P-08).
///
/// Si algún albarán, envío o factura lo cita, no se elimina (409).
#[utoipa::path(
    post,
    path = "/api/v1/pedidos/pedidos/{id}/eliminar",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido")),
    responses(
        (status = 204, description = "Pedido eliminado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido no existe", body = crate::error::Problema),
        (status = 409, description = "No está cancelado, o hay documentos que lo citan", body = crate::error::Problema)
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
// Panel del cliente
// ---------------------------------------------------------------------------------------------

/// Lista los pedidos del cliente que ha iniciado sesión (permiso `pedidos.mis_pedidos_ver`;
/// RF-26, RF-70).
#[utoipa::path(
    get,
    path = "/api/v1/pedidos/mis-pedidos",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaMisPedidos),
    responses(
        (status = 200, description = "Página de pedidos propios, por defecto del más reciente al más antiguo", body = PaginaPedidos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_mis_pedidos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaMisPedidos>,
) -> Result<Json<PaginaPedidos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_mis_pedidos(
            &actual.sesion.sujeto,
            &FiltroMisPedidos {
                estado: consulta.estado.map(Into::into),
                orden: consulta.orden,
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(pagina_api(pagina)))
}

/// Devuelve uno de los pedidos del cliente que ha iniciado sesión (permiso
/// `pedidos.mis_pedidos_ver`; RF-26, RF-70).
///
/// Un pedido de otro cliente se responde como inexistente (404).
#[utoipa::path(
    get,
    path = "/api/v1/pedidos/mis-pedidos/{id}",
    tag = "pedidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido")),
    responses(
        (status = 200, description = "Ficha del pedido", body = PedidoFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El pedido no existe o no es suyo", body = crate::error::Problema)
    )
)]
pub async fn consultar_mi_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<PedidoFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pedido = servicio(&estado)
        .consultar_mi_pedido(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(pedido.into()))
}
