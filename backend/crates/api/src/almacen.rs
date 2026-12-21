//! Rutas HTTP de `almacen` (propuesta, ADR-0010): almacenes y ubicaciones, existencias,
//! movimientos y alertas de existencias bajas.
//!
//! Las reglas (quién puede, cantidades, existencias negativas, umbral) están en
//! [`almacen::almacenes`], [`almacen::existencias`] y [`almacen::alertas`]; aquí solo se valida
//! el formato y se traduce el resultado.

use almacen::alertas::{Alerta, EstadoAlerta, FiltroListadoAlertas};
use almacen::almacenes::{
    Almacen, CambiosAlmacen, CambiosUbicacion, NuevaUbicacion, NuevoAlmacen, ResumenAlmacen,
    Ubicacion,
};
use almacen::dominio::{EstadoFicha, TipoMovimiento, TipoUbicacion};
use almacen::existencias::{
    Existencia, FiltroListadoExistencias, FiltroListadoMovimientos, Movimiento,
    MovimientoRegistrado, NuevoMovimiento,
};
use almacen::servicio::ServicioAlmacen;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post, put};
use axum::{Json, Router};
use chrono::NaiveDate;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::{ConsultaBaja, EstadoFichaApi, anulable};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, RespuestaCreado, SesionActual};
use crate::terceros::DireccionApi;

/// Rutas del módulo, relativas a `/api/v1/almacen`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/almacenes", get(listar_almacenes).post(crear_almacen))
        .route(
            "/almacenes/{id}",
            get(consultar_almacen)
                .patch(modificar_almacen)
                .delete(dar_de_baja_almacen),
        )
        .route("/almacenes/{id}/reactivar", post(reactivar_almacen))
        .route("/almacenes/{id}/ubicaciones", post(crear_ubicacion))
        .route(
            "/almacenes/{id}/ubicaciones/{ubicacion_id}",
            patch(modificar_ubicacion).delete(eliminar_ubicacion),
        )
        .route("/existencias", get(listar_existencias))
        .route(
            "/movimientos",
            get(listar_movimientos).post(registrar_movimiento),
        )
        .route("/alertas", get(listar_alertas))
        .route("/alertas/{id}/atender", post(atender_alerta))
        .route("/umbrales/{articulo_id}", put(fijar_umbral))
}

fn servicio(estado: &EstadoApp) -> ServicioAlmacen {
    ServicioAlmacen::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

/// Identificador que llega en el cuerpo: si no es un número, el dato no es válido (422).
fn id_en_cuerpo(campo: &str, texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto.parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            campo,
            format!("no existe ese {que}"),
        ))
    })
}

fn instante(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Uso de una ubicación.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoUbicacionApi {
    Articulos,
    Paquetes,
    Devoluciones,
    Cancelados,
    Muelle,
}

impl From<TipoUbicacionApi> for TipoUbicacion {
    fn from(t: TipoUbicacionApi) -> Self {
        match t {
            TipoUbicacionApi::Articulos => TipoUbicacion::Articulos,
            TipoUbicacionApi::Paquetes => TipoUbicacion::Paquetes,
            TipoUbicacionApi::Devoluciones => TipoUbicacion::Devoluciones,
            TipoUbicacionApi::Cancelados => TipoUbicacion::Cancelados,
            TipoUbicacionApi::Muelle => TipoUbicacion::Muelle,
        }
    }
}

/// Tipo de movimiento.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoMovimientoApi {
    Entrada,
    Salida,
    Ajuste,
    Devolucion,
    Inventario,
    Merma,
}

impl From<TipoMovimientoApi> for TipoMovimiento {
    fn from(t: TipoMovimientoApi) -> Self {
        match t {
            TipoMovimientoApi::Entrada => TipoMovimiento::Entrada,
            TipoMovimientoApi::Salida => TipoMovimiento::Salida,
            TipoMovimientoApi::Ajuste => TipoMovimiento::Ajuste,
            TipoMovimientoApi::Devolucion => TipoMovimiento::Devolucion,
            TipoMovimientoApi::Inventario => TipoMovimiento::Inventario,
            TipoMovimientoApi::Merma => TipoMovimiento::Merma,
        }
    }
}

/// Estado de una alerta.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoAlertaApi {
    Abierta,
    Atendida,
}

impl From<EstadoAlertaApi> for EstadoAlerta {
    fn from(e: EstadoAlertaApi) -> Self {
        match e {
            EstadoAlertaApi::Abierta => EstadoAlerta::Abierta,
            EstadoAlertaApi::Atendida => EstadoAlerta::Atendida,
        }
    }
}

fn estado_ficha(e: EstadoFichaApi) -> EstadoFicha {
    match e {
        EstadoFichaApi::Alta => EstadoFicha::Alta,
        EstadoFichaApi::Baja => EstadoFicha::Baja,
    }
}

/// Página y filtro del listado de almacenes.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaAlmacenes {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// `alta` o `baja`. Sin él, todos.
    pub estado: Option<EstadoFichaApi>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `nombre`, `estado`.
    /// Sin él, por código.
    pub orden: Option<String>,
}

/// Datos para dar de alta un almacén.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoAlmacen {
    /// Hasta 20 letras sin tilde, cifras, `-`, `.` o `_`; se guarda en mayúsculas.
    #[schema(example = "CL-MAD")]
    pub codigo: String,
    #[schema(example = "Centro logístico de Madrid")]
    pub nombre: String,
    pub direccion: DireccionApi,
}

/// Cambios sobre un almacén. Lo que no se envía no se toca; el código no cambia.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarAlmacen {
    pub nombre: Option<String>,
    pub direccion: Option<DireccionApi>,
}

/// Datos para crear una ubicación.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevaUbicacion {
    /// Pasillo-estante-hueco, hasta 30 caracteres; se guarda en mayúsculas.
    #[schema(example = "A-01-03")]
    pub codigo: String,
    pub tipo: TipoUbicacionApi,
    /// Unidades o bultos que caben.
    pub capacidad: Option<u32>,
}

/// Cambios sobre una ubicación. `capacidad: null` la borra; el código no cambia.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarUbicacion {
    pub tipo: Option<TipoUbicacionApi>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<u32>, nullable)]
    pub capacidad: Option<Option<u32>>,
}

/// Almacén del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct AlmacenListado {
    /// Identificador, como texto.
    pub id: String,
    pub codigo: String,
    pub nombre: String,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<ResumenAlmacen> for AlmacenListado {
    fn from(a: ResumenAlmacen) -> Self {
        Self {
            id: a.id.to_string(),
            codigo: a.codigo,
            nombre: a.nombre,
            estado: a.estado,
        }
    }
}

/// Página del listado de almacenes.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaAlmacenes {
    pub datos: Vec<AlmacenListado>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Ubicación de un almacén.
#[derive(Debug, Serialize, ToSchema)]
pub struct UbicacionApi {
    /// Identificador, como texto.
    pub id: String,
    pub codigo: String,
    /// `articulos`, `paquetes`, `devoluciones`, `cancelados` o `muelle`.
    pub tipo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capacidad: Option<u32>,
}

impl From<Ubicacion> for UbicacionApi {
    fn from(u: Ubicacion) -> Self {
        Self {
            id: u.id.to_string(),
            codigo: u.codigo,
            tipo: u.tipo,
            capacidad: u.capacidad,
        }
    }
}

/// Ficha completa de un almacén.
#[derive(Debug, Serialize, ToSchema)]
pub struct AlmacenFicha {
    #[serde(flatten)]
    pub resumen: AlmacenListado,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direccion: Option<DireccionApi>,
    /// AAAA-MM-DD.
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
    /// Unidades guardadas, sumando todos los artículos.
    pub unidades: u64,
    pub ubicaciones: Vec<UbicacionApi>,
}

impl From<Almacen> for AlmacenFicha {
    fn from(a: Almacen) -> Self {
        Self {
            resumen: a.resumen.into(),
            direccion: a.direccion.map(|d| DireccionApi {
                linea1: d.linea1,
                linea2: d.linea2,
                codigo_postal: d.codigo_postal,
                localidad: d.localidad,
                provincia: d.provincia,
                pais: Some(d.pais),
            }),
            fecha_alta: a.fecha_alta.to_string(),
            fecha_baja: a.fecha_baja.map(|f| f.to_string()),
            motivo_baja: a.motivo_baja,
            unidades: a.unidades,
            ubicaciones: a.ubicaciones.into_iter().map(Into::into).collect(),
        }
    }
}

/// Filtros combinables y página del listado de existencias (RF-114).
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaExistencias {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub almacen_id: Option<u64>,
    pub articulo_id: Option<u64>,
    /// Texto contenido en el nombre, el código, el EAN o el fabricante del artículo.
    pub buscar: Option<String>,
    /// Solo las que están ahora bajo su umbral (stock bajo, RF-117), con o sin alerta abierta.
    pub con_alerta: Option<bool>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `cantidad`, `cantidad_reservada`.
    /// Sin él, por identificador de artículo y de almacén.
    pub orden: Option<String>,
}

/// Existencias de un artículo en un almacén.
#[derive(Debug, Serialize, ToSchema)]
pub struct ExistenciaApi {
    /// Identificador del artículo, como texto.
    pub articulo_id: String,
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    /// Identificador del almacén, como texto.
    pub almacen_id: String,
    pub almacen_codigo: String,
    pub cantidad: u32,
    /// Comprometida en pedidos no servidos.
    pub cantidad_reservada: u32,
    pub disponible: u32,
    /// Umbral de existencias bajas que se aplica (el del artículo o el general; PI-100).
    pub umbral: u32,
    pub bajo_minimo: bool,
    /// Alerta abierta, como texto, si la hay.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alerta_id: Option<String>,
}

impl From<Existencia> for ExistenciaApi {
    fn from(e: Existencia) -> Self {
        Self {
            articulo_id: e.articulo_id.to_string(),
            articulo_codigo: e.articulo_codigo,
            articulo_nombre: e.articulo_nombre,
            almacen_id: e.almacen_id.to_string(),
            almacen_codigo: e.almacen_codigo,
            cantidad: e.cantidad,
            cantidad_reservada: e.cantidad_reservada,
            disponible: e.disponible,
            umbral: e.umbral,
            bajo_minimo: e.bajo_minimo,
            alerta_id: e.alerta_id.map(|a| a.to_string()),
        }
    }
}

/// Página del listado de existencias.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaExistencias {
    pub datos: Vec<ExistenciaApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Filtros combinables y página del listado de movimientos.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMovimientos {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub articulo_id: Option<u64>,
    pub almacen_id: Option<u64>,
    pub tipo: Option<TipoMovimientoApi>,
    /// AAAA-MM-DD (UTC).
    #[param(value_type = Option<String>)]
    pub desde: Option<NaiveDate>,
    /// AAAA-MM-DD, incluido (UTC).
    #[param(value_type = Option<String>)]
    pub hasta: Option<NaiveDate>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `momento`, `tipo`, `cantidad`.
    /// Sin él, del movimiento más reciente al más antiguo.
    pub orden: Option<String>,
}

/// Movimiento de almacén.
#[derive(Debug, Serialize, ToSchema)]
pub struct MovimientoApi {
    /// Identificador, como texto.
    pub id: String,
    pub articulo_id: String,
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    pub almacen_id: String,
    pub almacen_codigo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ubicacion_id: Option<String>,
    /// `entrada`, `salida`, `ajuste`, `devolucion`, `inventario` o `merma`.
    pub tipo: String,
    /// Con signo: lo que sumó o restó.
    pub cantidad: i32,
    /// En UTC (RFC 3339).
    pub momento: String,
    /// `compra`, `albaran`, `devolucion`, `inventario` o `manual`.
    pub origen_tipo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origen_id: Option<String>,
    /// Quién lo registró, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usuario_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observaciones: Option<String>,
}

impl From<Movimiento> for MovimientoApi {
    fn from(m: Movimiento) -> Self {
        Self {
            id: m.id.to_string(),
            articulo_id: m.articulo_id.to_string(),
            articulo_codigo: m.articulo_codigo,
            articulo_nombre: m.articulo_nombre,
            almacen_id: m.almacen_id.to_string(),
            almacen_codigo: m.almacen_codigo,
            ubicacion_id: m.ubicacion_id.map(|u| u.to_string()),
            tipo: m.tipo,
            cantidad: m.cantidad,
            momento: instante(m.momento),
            origen_tipo: m.origen_tipo,
            origen_id: m.origen_id.map(|o| o.to_string()),
            usuario_id: m.usuario_id.map(|u| u.to_string()),
            observaciones: m.observaciones,
        }
    }
}

/// Página del listado de movimientos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaMovimientos {
    pub datos: Vec<MovimientoApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Movimiento que se registra a mano.
#[derive(Deserialize, ToSchema)]
pub struct PeticionMovimiento {
    /// Identificador del artículo, como texto.
    pub articulo_id: String,
    /// Identificador del almacén, como texto.
    pub almacen_id: String,
    /// Identificador de una ubicación del almacén, como texto.
    pub ubicacion_id: Option<String>,
    pub tipo: TipoMovimientoApi,
    /// Positiva en entradas, salidas, devoluciones y mermas; con signo en ajustes; lo contado
    /// en inventarios.
    #[schema(example = 12)]
    pub cantidad: i64,
    /// Hasta 255 caracteres.
    pub observaciones: Option<String>,
}

/// Resultado de registrar un movimiento.
#[derive(Debug, Serialize, ToSchema)]
pub struct MovimientoRegistradoApi {
    /// Identificador del movimiento, como texto; no viene si el recuento coincidía.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Lo que se ha sumado o restado.
    pub variacion: i64,
    /// Existencias que quedan en el almacén.
    pub existencias: u32,
    /// Alerta de existencias bajas abierta por este movimiento, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alerta_id: Option<String>,
}

impl From<MovimientoRegistrado> for MovimientoRegistradoApi {
    fn from(m: MovimientoRegistrado) -> Self {
        Self {
            id: m.id.map(|i| i.to_string()),
            variacion: m.variacion,
            existencias: m.existencias,
            alerta_id: m.alerta_id.map(|a| a.to_string()),
        }
    }
}

/// Filtros combinables y página del listado de alertas.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaAlertas {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoAlertaApi>,
    pub almacen_id: Option<u64>,
    pub articulo_id: Option<u64>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `momento`, `estado`, `cantidad`.
    /// Sin él, de la alerta más reciente a la más antigua.
    pub orden: Option<String>,
}

/// Alerta de existencias bajas.
#[derive(Debug, Serialize, ToSchema)]
pub struct AlertaApi {
    /// Identificador, como texto.
    pub id: String,
    pub articulo_id: String,
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    pub almacen_id: String,
    pub almacen_codigo: String,
    /// Cuándo saltó, en UTC (RFC 3339).
    pub momento: String,
    /// Existencias cuando saltó.
    pub cantidad: i32,
    /// `abierta` o `atendida`.
    pub estado: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atendida_por: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub atendida_en: Option<String>,
}

impl From<Alerta> for AlertaApi {
    fn from(a: Alerta) -> Self {
        Self {
            id: a.id.to_string(),
            articulo_id: a.articulo_id.to_string(),
            articulo_codigo: a.articulo_codigo,
            articulo_nombre: a.articulo_nombre,
            almacen_id: a.almacen_id.to_string(),
            almacen_codigo: a.almacen_codigo,
            momento: instante(a.momento),
            cantidad: a.cantidad,
            estado: a.estado,
            atendida_por: a.atendida_por.map(|u| u.to_string()),
            atendida_en: a.atendida_en.map(instante),
        }
    }
}

/// Página del listado de alertas.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaAlertas {
    pub datos: Vec<AlertaApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Umbral de existencias bajas de un artículo.
#[derive(Deserialize, ToSchema)]
pub struct PeticionUmbral {
    /// Unidades; `null` quita el umbral propio y se aplica el general (`stock.minimo_defecto`).
    #[schema(nullable, example = 20)]
    pub stock_minimo: Option<u32>,
}

/// Alertas que se abren con el umbral nuevo.
#[derive(Debug, Serialize, ToSchema)]
pub struct UmbralFijado {
    /// Identificadores, como texto.
    pub alertas_abiertas: Vec<String>,
}

// ---------------------------------------------------------------------------------------------
// Almacenes y ubicaciones
// ---------------------------------------------------------------------------------------------

/// Lista los almacenes por código (permiso `almacen.existencias_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/almacen/almacenes",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaAlmacenes),
    responses(
        (status = 200, description = "Página de almacenes", body = PaginaAlmacenes),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_almacenes(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaAlmacenes>,
) -> Result<Json<PaginaAlmacenes>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_almacenes(
            &actual.sesion.sujeto,
            consulta.estado.map(estado_ficha),
            consulta.pagina.unwrap_or(1),
            consulta.tam.unwrap_or(50),
            consulta.orden.as_deref(),
        )
        .await?;
    Ok(Json(PaginaAlmacenes {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Da de alta un almacén (permiso `almacen.ubicaciones_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/almacen/almacenes",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoAlmacen,
    responses(
        (status = 201, description = "Almacén creado", body = RespuestaCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe un almacén con ese código", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_almacen(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoAlmacen>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_almacen(
            &actual.sesion.sujeto,
            &NuevoAlmacen {
                codigo: &peticion.codigo,
                nombre: &peticion.nombre,
                direccion: peticion.direccion.datos(),
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(RespuestaCreado { id: id.to_string() }),
    )
        .into_response())
}

/// Devuelve un almacén con su dirección, sus ubicaciones y las unidades que guarda (permiso
/// `almacen.existencias_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/almacen/almacenes/{id}",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del almacén")),
    responses(
        (status = 200, description = "Ficha del almacén", body = AlmacenFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El almacén no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_almacen(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<AlmacenFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let almacen = servicio(&estado)
        .consultar_almacen(&actual.sesion.sujeto, id_de(&id, "almacén")?)
        .await?;
    Ok(Json(almacen.into()))
}

/// Cambia el nombre o la dirección de un almacén (permiso `almacen.ubicaciones_gestionar`).
#[utoipa::path(
    patch,
    path = "/api/v1/almacen/almacenes/{id}",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del almacén")),
    request_body = PeticionModificarAlmacen,
    responses(
        (status = 204, description = "Almacén modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El almacén no existe", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_almacen(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarAlmacen>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_almacen(
            &actual.sesion.sujeto,
            id_de(&id, "almacén")?,
            &CambiosAlmacen {
                nombre: peticion.nombre.as_deref(),
                direccion: peticion.direccion.as_ref().map(DireccionApi::datos),
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja un almacén vacío (permiso `almacen.ubicaciones_gestionar`; PI-98).
#[utoipa::path(
    delete,
    path = "/api/v1/almacen/almacenes/{id}",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del almacén"), ConsultaBaja),
    responses(
        (status = 204, description = "Almacén dado de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El almacén no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja, o guarda existencias", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_almacen(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .dar_de_baja_almacen(
            &actual.sesion.sujeto,
            id_de(&id, "almacén")?,
            consulta.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva un almacén dado de baja (permiso `almacen.ubicaciones_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/almacen/almacenes/{id}/reactivar",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del almacén")),
    responses(
        (status = 204, description = "Almacén reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El almacén no existe", body = crate::error::Problema),
        (status = 409, description = "El almacén no estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_almacen(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .reactivar_almacen(&actual.sesion.sujeto, id_de(&id, "almacén")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Crea una ubicación en un almacén (permiso `almacen.ubicaciones_gestionar`; PI-18).
#[utoipa::path(
    post,
    path = "/api/v1/almacen/almacenes/{id}/ubicaciones",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del almacén")),
    request_body = PeticionNuevaUbicacion,
    responses(
        (status = 201, description = "Ubicación creada", body = RespuestaCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El almacén no existe", body = crate::error::Problema),
        (status = 409, description = "El almacén ya tiene esa ubicación", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido", body = crate::error::Problema)
    )
)]
pub async fn crear_ubicacion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionNuevaUbicacion>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_ubicacion(
            &actual.sesion.sujeto,
            id_de(&id, "almacén")?,
            &NuevaUbicacion {
                codigo: &peticion.codigo,
                tipo: peticion.tipo.into(),
                capacidad: peticion.capacidad,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(RespuestaCreado { id: id.to_string() }),
    )
        .into_response())
}

/// Cambia el uso o la capacidad de una ubicación (permiso `almacen.ubicaciones_gestionar`).
#[utoipa::path(
    patch,
    path = "/api/v1/almacen/almacenes/{id}/ubicaciones/{ubicacion_id}",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador del almacén"),
        ("ubicacion_id" = String, Path, description = "Identificador de la ubicación")
    ),
    request_body = PeticionModificarUbicacion,
    responses(
        (status = 204, description = "Ubicación modificada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La ubicación no existe en ese almacén", body = crate::error::Problema),
        (status = 422, description = "No se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_ubicacion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((id, ubicacion_id)): Path<(String, String)>,
    Cuerpo(peticion): Cuerpo<PeticionModificarUbicacion>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_ubicacion(
            &actual.sesion.sujeto,
            id_de(&id, "almacén")?,
            id_de(&ubicacion_id, "ubicación")?,
            &CambiosUbicacion {
                tipo: peticion.tipo.map(Into::into),
                capacidad: peticion.capacidad,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Borra una ubicación que ningún movimiento cita (permiso `almacen.ubicaciones_gestionar`).
#[utoipa::path(
    delete,
    path = "/api/v1/almacen/almacenes/{id}/ubicaciones/{ubicacion_id}",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador del almacén"),
        ("ubicacion_id" = String, Path, description = "Identificador de la ubicación")
    ),
    responses(
        (status = 204, description = "Ubicación borrada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La ubicación no existe en ese almacén", body = crate::error::Problema),
        (status = 409, description = "Algún movimiento la cita", body = crate::error::Problema)
    )
)]
pub async fn eliminar_ubicacion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((id, ubicacion_id)): Path<(String, String)>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_ubicacion(
            &actual.sesion.sujeto,
            id_de(&id, "almacén")?,
            id_de(&ubicacion_id, "ubicación")?,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Existencias y movimientos
// ---------------------------------------------------------------------------------------------

/// Lista las existencias por artículo y almacén, con su umbral (permiso
/// `almacen.existencias_ver`; RF-114, RF-117).
#[utoipa::path(
    get,
    path = "/api/v1/almacen/existencias",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaExistencias),
    responses(
        (status = 200, description = "Página de existencias", body = PaginaExistencias),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño o búsqueda fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_existencias(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaExistencias>,
) -> Result<Json<PaginaExistencias>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_existencias(
            &actual.sesion.sujeto,
            &FiltroListadoExistencias {
                almacen_id: consulta.almacen_id,
                articulo_id: consulta.articulo_id,
                buscar: consulta.buscar.as_deref(),
                con_alerta: consulta.con_alerta.unwrap_or(false),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaExistencias {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Lista los movimientos, del más reciente al más antiguo (permiso `almacen.existencias_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/almacen/movimientos",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaMovimientos),
    responses(
        (status = 200, description = "Página de movimientos", body = PaginaMovimientos),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño o fechas fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_movimientos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaMovimientos>,
) -> Result<Json<PaginaMovimientos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_movimientos(
            &actual.sesion.sujeto,
            &FiltroListadoMovimientos {
                articulo_id: consulta.articulo_id,
                almacen_id: consulta.almacen_id,
                tipo: consulta.tipo.map(Into::into),
                desde: consulta.desde,
                hasta: consulta.hasta,
                orden: consulta.orden,
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaMovimientos {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Registra a mano una entrada, salida, ajuste, devolución, recuento o merma (permiso
/// `almacen.movimientos_crear`; PI-19, PI-22).
///
/// Los movimientos no se modifican ni se borran: un error se corrige con otro (RNF-08). Un
/// recuento que coincide con lo que había no registra nada y responde 200.
#[utoipa::path(
    post,
    path = "/api/v1/almacen/movimientos",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionMovimiento,
    responses(
        (status = 201, description = "Movimiento registrado", body = MovimientoRegistradoApi),
        (status = 200, description = "Recuento que coincide: no hay nada que mover", body = MovimientoRegistradoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "No hay existencias suficientes", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn registrar_movimiento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionMovimiento>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ubicacion_id = peticion
        .ubicacion_id
        .as_deref()
        .map(|u| id_en_cuerpo("ubicacion_id", u, "ubicación"))
        .transpose()?;
    let registrado = servicio(&estado)
        .registrar_movimiento(
            &actual.sesion.sujeto,
            &NuevoMovimiento {
                articulo_id: id_en_cuerpo("articulo_id", &peticion.articulo_id, "artículo")?,
                almacen_id: id_en_cuerpo("almacen_id", &peticion.almacen_id, "almacén")?,
                ubicacion_id,
                tipo: peticion.tipo.into(),
                cantidad: peticion.cantidad,
                observaciones: peticion.observaciones.as_deref(),
            },
        )
        .await?;
    let codigo = if registrado.id.is_some() {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((codigo, Json(MovimientoRegistradoApi::from(registrado))).into_response())
}

// ---------------------------------------------------------------------------------------------
// Alertas de existencias bajas
// ---------------------------------------------------------------------------------------------

/// Lista las alertas de existencias bajas (permiso `almacen.existencias_ver`; RF-117).
#[utoipa::path(
    get,
    path = "/api/v1/almacen/alertas",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaAlertas),
    responses(
        (status = 200, description = "Página de alertas, por defecto de la más reciente a la más antigua", body = PaginaAlertas),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_alertas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaAlertas>,
) -> Result<Json<PaginaAlertas>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_alertas(
            &actual.sesion.sujeto,
            &FiltroListadoAlertas {
                estado: consulta.estado.map(Into::into),
                almacen_id: consulta.almacen_id,
                articulo_id: consulta.articulo_id,
                orden: consulta.orden,
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaAlertas {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Marca una alerta como atendida (permiso `almacen.alertas_gestionar`; RF-117).
#[utoipa::path(
    post,
    path = "/api/v1/almacen/alertas/{id}/atender",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la alerta")),
    responses(
        (status = 204, description = "Alerta atendida"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La alerta no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba atendida", body = crate::error::Problema)
    )
)]
pub async fn atender_alerta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .atender_alerta(&actual.sesion.sujeto, id_de(&id, "alerta")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Fija el umbral de existencias bajas de un artículo, o lo quita para usar el general
/// (permiso `almacen.alertas_gestionar`; PI-100).
///
/// Si con el umbral nuevo algún almacén queda por debajo, se abre su alerta.
#[utoipa::path(
    put,
    path = "/api/v1/almacen/umbrales/{articulo_id}",
    tag = "almacen",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("articulo_id" = String, Path, description = "Identificador del artículo")),
    request_body = PeticionUmbral,
    responses(
        (status = 200, description = "Umbral fijado", body = UmbralFijado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe", body = crate::error::Problema),
        (status = 422, description = "Umbral fuera de rango", body = crate::error::Problema)
    )
)]
pub async fn fijar_umbral(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(articulo_id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionUmbral>,
) -> Result<Json<UmbralFijado>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let abiertas = servicio(&estado)
        .fijar_umbral(
            &actual.sesion.sujeto,
            id_de(&articulo_id, "artículo")?,
            peticion.stock_minimo,
        )
        .await?;
    Ok(Json(UmbralFijado {
        alertas_abiertas: abiertas.into_iter().map(|a| a.to_string()).collect(),
    }))
}
