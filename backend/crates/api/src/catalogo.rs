//! Rutas HTTP de `catalogo` (propuesta, ADR-0010): artículos, sus proveedores y tipos de impuesto.
//!
//! Las reglas (quién puede, qué datos son obligatorios, duplicados) están en
//! [`catalogo::articulos`], [`catalogo::proveedores`] y [`catalogo::impuestos`]; aquí solo se
//! valida el formato y se traduce el resultado.

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use catalogo::articulos::{
    Articulo, CambiosArticulo, FiltroExistencias, FiltroListado, NuevoArticulo, ResumenArticulo,
};
use catalogo::dominio::EstadoFicha;
use catalogo::impuestos::{CambiosTipoImpuesto, NuevoTipoImpuesto, TipoImpuesto};
use catalogo::proveedores::{
    CambiosProveedorDeArticulo, NuevoProveedorDeArticulo, ProveedorDeArticulo,
};
use catalogo::servicio::ServicioCatalogo;
use chrono::NaiveDate;
use nucleo::ErrorNucleo;
use nucleo::contenidos::DatosImagen;
use serde::{Deserialize, Deserializer, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::{ErrorApi, problema};
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, RespuestaCreado, SesionActual};

/// Rutas del módulo, relativas a `/api/v1/catalogo`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/articulos", get(listar_articulos).post(crear_articulo))
        .route(
            "/articulos/{id}",
            get(consultar_articulo)
                .patch(modificar_articulo)
                .delete(dar_de_baja_articulo),
        )
        .route(
            "/articulos/{id}/imagen",
            get(obtener_imagen_de_articulo)
                .put(poner_imagen_de_articulo)
                .delete(quitar_imagen_de_articulo),
        )
        .route("/articulos/{id}/reactivar", post(reactivar_articulo))
        .route("/articulos/{id}/eliminar", post(eliminar_articulo))
        .route(
            "/articulos/{id}/proveedores",
            post(anadir_proveedor_de_articulo),
        )
        .route(
            "/articulos/{id}/proveedores/{proveedor_id}",
            patch(modificar_proveedor_de_articulo).delete(quitar_proveedor_de_articulo),
        )
        .route("/impuestos", get(listar_impuestos).post(crear_impuesto))
        .route("/impuestos/{id}", patch(modificar_impuesto))
}

fn servicio(estado: &EstadoApp) -> ServicioCatalogo {
    ServicioCatalogo::new(estado.pool.clone())
}

/// URL de la foto de un artículo, relativa a `/api/v1`, con los 16 primeros caracteres de su
/// huella para que la aplicación no use una copia antigua [PROPUESTA · RF-142].
pub(crate) fn url_imagen(articulo_id: u64, huella: Option<&str>) -> Option<String> {
    huella.map(|v| format!("/catalogo/articulos/{articulo_id}/imagen?v={v}"))
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

/// Para los campos que se pueden borrar en un `PATCH`: ausente es `None` (no se toca), `null`
/// es `Some(None)` (se borra) y un valor es `Some(Some(valor))`.
pub(crate) fn anulable<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Importe en céntimos con su moneda ISO 4217 (ADR-0007, ADR-0010).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ImporteApi {
    #[schema(example = 1349)]
    pub centimos: i64,
    #[schema(example = "EUR")]
    pub moneda: String,
}

/// Estado de una ficha.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoFichaApi {
    Alta,
    Baja,
}

impl From<EstadoFichaApi> for EstadoFicha {
    fn from(e: EstadoFichaApi) -> Self {
        match e {
            EstadoFichaApi::Alta => EstadoFicha::Alta,
            EstadoFichaApi::Baja => EstadoFicha::Baja,
        }
    }
}

/// Filtros combinables y página del listado de artículos (RF-114).
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaArticulos {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// `alta` o `baja`. Sin él, todos.
    pub estado: Option<EstadoFichaApi>,
    /// Texto contenido en el nombre, el código, el EAN o el fabricante.
    pub buscar: Option<String>,
    /// Solo los artículos que sirve este proveedor.
    pub proveedor_id: Option<u64>,
    /// Código del tipo de impuesto, por ejemplo `IVA21`.
    pub impuesto: Option<String>,
    /// Texto contenido en el fabricante.
    pub fabricante: Option<String>,
    /// Precio de venta mínimo, en céntimos.
    pub precio_desde: Option<i64>,
    /// Precio de venta máximo, en céntimos.
    pub precio_hasta: Option<i64>,
    /// Solo los que amaSón guarda (o no) en su almacén (PI-16).
    pub gestiona_stock: Option<bool>,
    /// Solo los de este origen: `almacen_propio` o `vendedor`. [PROVISIONAL · PI-120]
    pub origen_stock: Option<String>,
    /// `true`: solo los que tienen unidades libres en algún almacén de alta; `false`: solo los
    /// que no tienen ninguna (RF-114). Las unidades las da el módulo `almacen`.
    pub con_existencias: Option<bool>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `nombre`, `fabricante`, `precio_venta`, `estado`, `impuesto`.
    /// Sin él, por nombre.
    pub orden: Option<String>,
}

/// Datos para dar de alta un artículo.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoArticulo {
    /// SKU propio (hasta 20 letras sin tilde, cifras, `-`, `.` o `_`). Sin él, `ART-000123`.
    #[schema(example = "TAZ-CER-01")]
    pub codigo: Option<String>,
    /// Código de barras de 8, 12, 13 o 14 cifras.
    #[schema(example = "4006381333931")]
    pub ean: Option<String>,
    pub nombre: String,
    /// Hasta 5000 caracteres.
    pub descripcion: Option<String>,
    pub fabricante: Option<String>,
    /// Precio de venta sin impuestos.
    pub precio_venta: ImporteApi,
    /// Código de un tipo de impuesto vigente.
    #[schema(example = "IVA21")]
    pub impuesto: String,
    /// Peso en gramos.
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    /// amaSón guarda existencias propias (PI-16). Por defecto, sí.
    pub gestiona_stock: Option<bool>,
    /// Umbral de existencias bajas; sin él, el parámetro general (PI-100).
    pub stock_minimo: Option<u32>,
    /// Dónde está la mercancía: `almacen_propio` o `vendedor`; por defecto, `almacen_propio` (HU-21, RL2 §5). [PROVISIONAL · PI-120]
    #[schema(example = "almacen_propio")]
    pub origen_stock: Option<String>,
}

/// Cambios sobre un artículo. Lo que no se envía no se toca; `null` borra los datos opcionales.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarArticulo {
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub ean: Option<Option<String>>,
    pub nombre: Option<String>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub descripcion: Option<Option<String>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub fabricante: Option<Option<String>>,
    /// Precio de venta nuevo sin impuestos (RF-05); el cambio queda en la auditoría.
    pub precio_venta: Option<ImporteApi>,
    pub impuesto: Option<String>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<u32>, nullable)]
    pub peso_g: Option<Option<u32>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<u32>, nullable)]
    pub largo_mm: Option<Option<u32>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<u32>, nullable)]
    pub ancho_mm: Option<Option<u32>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<u32>, nullable)]
    pub alto_mm: Option<Option<u32>>,
    pub gestiona_stock: Option<bool>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<u32>, nullable)]
    pub stock_minimo: Option<Option<u32>>,
    /// Dónde está la mercancía: `almacen_propio` o `vendedor` (HU-21, RL2 §5). [PROVISIONAL · PI-120]
    pub origen_stock: Option<String>,
}

/// Artículo recién creado.
#[derive(Debug, Serialize, ToSchema)]
pub struct ArticuloCreado {
    /// Identificador, como texto.
    pub id: String,
    /// Código del artículo: el SKU indicado o el que pone el sistema.
    #[schema(example = "ART-000123")]
    pub codigo: String,
}

/// Artículo del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct ArticuloListado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "ART-000123")]
    pub codigo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ean: Option<String>,
    pub nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fabricante: Option<String>,
    /// Precio de venta sin impuestos.
    pub precio_venta: ImporteApi,
    /// Código del tipo de impuesto.
    pub impuesto: String,
    /// Porcentaje del impuesto, por ejemplo 21.
    pub porcentaje_impuesto: f64,
    pub gestiona_stock: bool,
    /// Dónde está la mercancía: `almacen_propio` o `vendedor` (HU-21, RL2 §5). [PROVISIONAL · PI-120]
    pub origen_stock: String,
    /// `alta` o `baja`.
    pub estado: String,
    /// URL de su foto, relativa a `/api/v1`, si tiene; cambia cuando cambia la foto.
    /// [PROPUESTA · RF-142]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imagen: Option<String>,
}

impl From<ResumenArticulo> for ArticuloListado {
    fn from(a: ResumenArticulo) -> Self {
        Self {
            id: a.id.to_string(),
            codigo: a.codigo,
            ean: a.ean,
            nombre: a.nombre,
            fabricante: a.fabricante,
            precio_venta: ImporteApi {
                centimos: a.precio_venta_cent,
                moneda: a.moneda,
            },
            impuesto: a.impuesto,
            porcentaje_impuesto: a.porcentaje_impuesto,
            gestiona_stock: a.gestiona_stock,
            imagen: url_imagen(a.id, a.imagen_huella.as_deref()),
            origen_stock: a.origen_stock,
            estado: a.estado,
        }
    }
}

/// Página del listado de artículos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaArticulos {
    pub datos: Vec<ArticuloListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Artículos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Proveedor que sirve un artículo.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProveedorDeArticuloApi {
    /// Identificador del proveedor, como texto.
    pub proveedor_id: String,
    #[schema(example = "PRV-000045")]
    pub codigo: String,
    pub razon_social: String,
    /// Estado del proveedor: `alta` o `baja`.
    pub estado_proveedor: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referencia_proveedor: Option<String>,
    /// Precio de compra sin impuestos. Solo con `catalogo.articulos_modificar` (RNF-05); si no,
    /// no viene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub precio_compra: Option<ImporteApi>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plazo_entrega_dias: Option<u16>,
    /// Proveedor al que se compra (PI-99).
    pub preferente: bool,
}

impl From<ProveedorDeArticulo> for ProveedorDeArticuloApi {
    fn from(p: ProveedorDeArticulo) -> Self {
        Self {
            proveedor_id: p.proveedor_id.to_string(),
            codigo: p.codigo,
            razon_social: p.razon_social,
            estado_proveedor: p.estado_proveedor,
            referencia_proveedor: p.referencia_proveedor,
            precio_compra: p.precio_compra_cent.map(|centimos| ImporteApi {
                centimos,
                moneda: p.moneda,
            }),
            plazo_entrega_dias: p.plazo_entrega_dias,
            preferente: p.preferente,
        }
    }
}

/// Ficha completa de un artículo.
#[derive(Debug, Serialize, ToSchema)]
pub struct ArticuloFicha {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "ART-000123")]
    pub codigo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ean: Option<String>,
    pub nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fabricante: Option<String>,
    /// Precio de venta sin impuestos.
    pub precio_venta: ImporteApi,
    pub impuesto: String,
    pub porcentaje_impuesto: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peso_g: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub largo_mm: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ancho_mm: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alto_mm: Option<u32>,
    pub gestiona_stock: bool,
    /// Umbral propio de existencias bajas; si no lo tiene se usa el general (PI-100).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock_minimo: Option<u32>,
    /// Dónde está la mercancía: `almacen_propio` o `vendedor` (HU-21, RL2 §5). [PROVISIONAL · PI-120]
    pub origen_stock: String,
    /// `alta` o `baja`.
    pub estado: String,
    /// AAAA-MM-DD.
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
    /// Primero el preferente.
    pub proveedores: Vec<ProveedorDeArticuloApi>,
    /// URL de su foto, relativa a `/api/v1`, si tiene; cambia cuando cambia la foto.
    /// [PROPUESTA · RF-142]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imagen: Option<String>,
}

impl From<Articulo> for ArticuloFicha {
    fn from(a: Articulo) -> Self {
        Self {
            id: a.id.to_string(),
            codigo: a.codigo,
            ean: a.ean,
            nombre: a.nombre,
            descripcion: a.descripcion,
            fabricante: a.fabricante,
            precio_venta: ImporteApi {
                centimos: a.precio_venta_cent,
                moneda: a.moneda,
            },
            impuesto: a.impuesto,
            porcentaje_impuesto: a.porcentaje_impuesto,
            peso_g: a.peso_g,
            largo_mm: a.largo_mm,
            ancho_mm: a.ancho_mm,
            alto_mm: a.alto_mm,
            gestiona_stock: a.gestiona_stock,
            stock_minimo: a.stock_minimo,
            origen_stock: a.origen_stock,
            estado: a.estado,
            fecha_alta: a.fecha_alta.to_string(),
            fecha_baja: a.fecha_baja.map(|f| f.to_string()),
            motivo_baja: a.motivo_baja,
            imagen: url_imagen(a.id, a.imagen_huella.as_deref()),
            proveedores: a.proveedores.into_iter().map(Into::into).collect(),
        }
    }
}

/// Motivo de una baja.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaBaja {
    /// Motivo de la baja, hasta 255 caracteres.
    pub motivo: Option<String>,
}

/// Datos para vincular un proveedor a un artículo.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoProveedorDeArticulo {
    /// Identificador del proveedor (ficha de `terceros`), como texto.
    pub proveedor_id: String,
    /// Referencia del artículo en el catálogo del proveedor.
    pub referencia_proveedor: Option<String>,
    /// Precio de compra sin impuestos.
    pub precio_compra: ImporteApi,
    pub plazo_entrega_dias: Option<u16>,
    /// Por defecto, no; el primer proveedor de un artículo pasa a ser el preferente.
    pub preferente: Option<bool>,
}

/// Cambios sobre un proveedor de un artículo. `null` borra los datos opcionales.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarProveedorDeArticulo {
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub referencia_proveedor: Option<Option<String>>,
    pub precio_compra: Option<ImporteApi>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<u16>, nullable)]
    pub plazo_entrega_dias: Option<Option<u16>>,
    /// Marcarlo como preferente se lo quita al que lo fuera.
    pub preferente: Option<bool>,
}

/// Filtro del listado de tipos de impuesto.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaImpuestos {
    /// Solo los vigentes hoy, que son los que se pueden poner en un artículo. Por defecto, no.
    pub vigentes: Option<bool>,
}

/// Tipo de impuesto (PI-104).
#[derive(Debug, Serialize, ToSchema)]
pub struct TipoImpuestoApi {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "IVA21")]
    pub codigo: String,
    pub nombre: String,
    #[schema(example = 21.0)]
    pub porcentaje: f64,
    /// AAAA-MM-DD.
    pub vigente_desde: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vigente_hasta: Option<String>,
    /// Vigente hoy.
    pub vigente: bool,
}

impl From<TipoImpuesto> for TipoImpuestoApi {
    fn from(t: TipoImpuesto) -> Self {
        Self {
            id: t.id.to_string(),
            codigo: t.codigo,
            nombre: t.nombre,
            porcentaje: t.porcentaje,
            vigente_desde: t.vigente_desde.to_string(),
            vigente_hasta: t.vigente_hasta.map(|f| f.to_string()),
            vigente: t.vigente,
        }
    }
}

/// Datos de un tipo de impuesto nuevo.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoImpuesto {
    #[schema(example = "IVA5")]
    pub codigo: String,
    pub nombre: String,
    /// Entre 0 y 100, con dos decimales como mucho.
    #[schema(example = 5.0)]
    pub porcentaje: f64,
    /// AAAA-MM-DD.
    #[schema(value_type = String, example = "2027-01-01")]
    pub vigente_desde: NaiveDate,
    /// AAAA-MM-DD.
    #[schema(value_type = Option<String>)]
    pub vigente_hasta: Option<NaiveDate>,
}

/// Cambios sobre un tipo de impuesto: el código y el porcentaje no cambian nunca.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarImpuesto {
    pub nombre: Option<String>,
    /// AAAA-MM-DD; `null` quita el final de la vigencia.
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub vigente_hasta: Option<Option<NaiveDate>>,
}

// ---------------------------------------------------------------------------------------------
// Artículos
// ---------------------------------------------------------------------------------------------

/// Lista artículos con filtros combinables (permiso `catalogo.articulos_ver`; RF-114).
#[utoipa::path(
    get,
    path = "/api/v1/catalogo/articulos",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaArticulos),
    responses(
        (status = 200, description = "Página de artículos, por defecto ordenados por nombre", body = PaginaArticulos),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño o filtro fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_articulos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaArticulos>,
) -> Result<Json<PaginaArticulos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    // RF-114 (QA-20): las unidades las guarda `almacen`; se le piden aquí y el catálogo filtra
    // con esa lista, sin leer tablas de otro módulo.
    let con_unidades = match consulta.con_existencias {
        Some(_) => {
            let mut conexion = estado.pool.acquire().await.map_err(ErrorNucleo::from)?;
            almacen::interfaz::articulos_con_existencias(&mut conexion).await?
        }
        None => Vec::new(),
    };
    let pagina = servicio(&estado)
        .listar_articulos(
            &actual.sesion.sujeto,
            &FiltroListado {
                estado: consulta.estado.map(Into::into),
                buscar: consulta.buscar.as_deref(),
                proveedor_id: consulta.proveedor_id,
                impuesto: consulta.impuesto.as_deref(),
                fabricante: consulta.fabricante.as_deref(),
                precio_desde: consulta.precio_desde,
                precio_hasta: consulta.precio_hasta,
                gestiona_stock: consulta.gestiona_stock,
                origen_stock: consulta.origen_stock.as_deref(),
                existencias: consulta.con_existencias.map(|con| FiltroExistencias {
                    con,
                    articulos_con_unidades: &con_unidades,
                }),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaArticulos {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Da de alta un artículo (permiso `catalogo.articulos_crear`).
///
/// El código y el EAN no pueden repetirse.
#[utoipa::path(
    post,
    path = "/api/v1/catalogo/articulos",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoArticulo,
    responses(
        (status = 201, description = "Artículo creado", body = ArticuloCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe un artículo con ese código o ese EAN", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoArticulo>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (id, codigo) = servicio(&estado)
        .crear_articulo(
            &actual.sesion.sujeto,
            &NuevoArticulo {
                codigo: peticion.codigo.as_deref(),
                ean: peticion.ean.as_deref(),
                nombre: &peticion.nombre,
                descripcion: peticion.descripcion.as_deref(),
                fabricante: peticion.fabricante.as_deref(),
                precio_venta_cent: peticion.precio_venta.centimos,
                moneda: &peticion.precio_venta.moneda,
                impuesto: &peticion.impuesto,
                peso_g: peticion.peso_g,
                largo_mm: peticion.largo_mm,
                ancho_mm: peticion.ancho_mm,
                alto_mm: peticion.alto_mm,
                gestiona_stock: peticion.gestiona_stock,
                stock_minimo: peticion.stock_minimo,
                origen_stock: peticion.origen_stock.as_deref(),
            },
        )
        .await?;
    let cuerpo = ArticuloCreado {
        id: id.to_string(),
        codigo,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Devuelve la ficha completa de un artículo con sus proveedores (permiso
/// `catalogo.articulos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/catalogo/articulos/{id}",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del artículo")),
    responses(
        (status = 200, description = "Ficha del artículo", body = ArticuloFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<ArticuloFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let articulo = servicio(&estado)
        .consultar_articulo(&actual.sesion.sujeto, id_de(&id, "artículo")?)
        .await?;
    Ok(Json(articulo.into()))
}

/// Modifica la ficha de un artículo, incluido su precio (permiso `catalogo.articulos_modificar`;
/// RF-05).
///
/// El código no cambia. El precio anterior y el nuevo quedan en la auditoría.
#[utoipa::path(
    patch,
    path = "/api/v1/catalogo/articulos/{id}",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del artículo")),
    request_body = PeticionModificarArticulo,
    responses(
        (status = 204, description = "Artículo modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe", body = crate::error::Problema),
        (status = 409, description = "Otro artículo tiene ese EAN", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarArticulo>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_articulo(
            &actual.sesion.sujeto,
            id_de(&id, "artículo")?,
            &CambiosArticulo {
                ean: peticion.ean.as_ref().map(Option::as_deref),
                nombre: peticion.nombre.as_deref(),
                descripcion: peticion.descripcion.as_ref().map(Option::as_deref),
                fabricante: peticion.fabricante.as_ref().map(Option::as_deref),
                precio_venta_cent: peticion.precio_venta.as_ref().map(|p| p.centimos),
                moneda: peticion.precio_venta.as_ref().map(|p| p.moneda.as_str()),
                impuesto: peticion.impuesto.as_deref(),
                peso_g: peticion.peso_g,
                largo_mm: peticion.largo_mm,
                ancho_mm: peticion.ancho_mm,
                alto_mm: peticion.alto_mm,
                gestiona_stock: peticion.gestiona_stock,
                stock_minimo: peticion.stock_minimo,
                origen_stock: peticion.origen_stock.as_deref(),
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja un artículo (permiso `catalogo.articulos_dar_baja`).
///
/// La ficha se conserva y se puede reactivar. No es la eliminación definitiva.
#[utoipa::path(
    delete,
    path = "/api/v1/catalogo/articulos/{id}",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del artículo"), ConsultaBaja),
    responses(
        (status = 204, description = "Artículo dado de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .dar_de_baja_articulo(
            &actual.sesion.sujeto,
            id_de(&id, "artículo")?,
            consulta.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva un artículo dado de baja (permiso `catalogo.articulos_dar_baja`).
#[utoipa::path(
    post,
    path = "/api/v1/catalogo/articulos/{id}/reactivar",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del artículo")),
    responses(
        (status = 204, description = "Artículo reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe", body = crate::error::Problema),
        (status = 409, description = "El artículo no estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .reactivar_articulo(&actual.sesion.sujeto, id_de(&id, "artículo")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente un artículo dado de baja (permiso `catalogo.articulos_eliminar`;
/// PI-98, P-08).
///
/// Si algún pedido, movimiento de almacén o compra lo cita, no se elimina (409) y se queda de baja.
#[utoipa::path(
    post,
    path = "/api/v1/catalogo/articulos/{id}/eliminar",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del artículo")),
    responses(
        (status = 204, description = "Artículo eliminado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe", body = crate::error::Problema),
        (status = 409, description = "No está de baja, o hay registros que lo citan", body = crate::error::Problema)
    )
)]
pub async fn eliminar_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_articulo(&actual.sesion.sujeto, id_de(&id, "artículo")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Proveedores de cada artículo
// ---------------------------------------------------------------------------------------------

/// Vincula un proveedor a un artículo (permiso `catalogo.articulos_modificar`; PI-99).
#[utoipa::path(
    post,
    path = "/api/v1/catalogo/articulos/{id}/proveedores",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del artículo")),
    request_body = PeticionNuevoProveedorDeArticulo,
    responses(
        (status = 201, description = "Proveedor vinculado; devuelve el identificador de la relación", body = RespuestaCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe", body = crate::error::Problema),
        (status = 409, description = "Ese proveedor ya sirve el artículo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o el proveedor no existe o está de baja", body = crate::error::Problema)
    )
)]
pub async fn anadir_proveedor_de_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionNuevoProveedorDeArticulo>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let articulo_id = id_de(&id, "artículo")?;
    let proveedor_id = peticion.proveedor_id.trim().parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            "proveedor_id",
            "debe ser el identificador de un proveedor",
        ))
    })?;
    let relacion = servicio(&estado)
        .anadir_proveedor_de_articulo(
            &actual.sesion.sujeto,
            articulo_id,
            &NuevoProveedorDeArticulo {
                proveedor_id,
                referencia_proveedor: peticion.referencia_proveedor.as_deref(),
                precio_compra_cent: peticion.precio_compra.centimos,
                moneda: &peticion.precio_compra.moneda,
                plazo_entrega_dias: peticion.plazo_entrega_dias,
                preferente: peticion.preferente,
            },
        )
        .await?;
    let cuerpo = RespuestaCreado {
        id: relacion.to_string(),
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Cambia los datos de un proveedor de un artículo (permiso `catalogo.articulos_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/catalogo/articulos/{id}/proveedores/{proveedor_id}",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador del artículo"),
        ("proveedor_id" = String, Path, description = "Identificador del proveedor")
    ),
    request_body = PeticionModificarProveedorDeArticulo,
    responses(
        (status = 204, description = "Datos cambiados"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe o ese proveedor no lo sirve", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_proveedor_de_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((id, proveedor_id)): Path<(String, String)>,
    Cuerpo(peticion): Cuerpo<PeticionModificarProveedorDeArticulo>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_proveedor_de_articulo(
            &actual.sesion.sujeto,
            id_de(&id, "artículo")?,
            id_de(&proveedor_id, "proveedor del artículo")?,
            &CambiosProveedorDeArticulo {
                referencia_proveedor: peticion.referencia_proveedor.as_ref().map(Option::as_deref),
                precio_compra_cent: peticion.precio_compra.as_ref().map(|p| p.centimos),
                moneda: peticion.precio_compra.as_ref().map(|p| p.moneda.as_str()),
                plazo_entrega_dias: peticion.plazo_entrega_dias,
                preferente: peticion.preferente,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Desvincula un proveedor de un artículo (permiso `catalogo.articulos_modificar`).
#[utoipa::path(
    delete,
    path = "/api/v1/catalogo/articulos/{id}/proveedores/{proveedor_id}",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador del artículo"),
        ("proveedor_id" = String, Path, description = "Identificador del proveedor")
    ),
    responses(
        (status = 204, description = "Proveedor desvinculado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe o ese proveedor no lo sirve", body = crate::error::Problema)
    )
)]
pub async fn quitar_proveedor_de_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((id, proveedor_id)): Path<(String, String)>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .quitar_proveedor_de_articulo(
            &actual.sesion.sujeto,
            id_de(&id, "artículo")?,
            id_de(&proveedor_id, "proveedor del artículo")?,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Tipos de impuesto
// ---------------------------------------------------------------------------------------------

/// Lista los tipos de impuesto (permiso `catalogo.articulos_ver`; PI-104).
#[utoipa::path(
    get,
    path = "/api/v1/catalogo/impuestos",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaImpuestos),
    responses(
        (status = 200, description = "Tipos de impuesto, del porcentaje mayor al menor", body = [TipoImpuestoApi]),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn listar_impuestos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaImpuestos>,
) -> Result<Json<Vec<TipoImpuestoApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let impuestos = servicio(&estado)
        .listar_impuestos(&actual.sesion.sujeto, consulta.vigentes.unwrap_or(false))
        .await?;
    Ok(Json(impuestos.into_iter().map(Into::into).collect()))
}

/// Da de alta un tipo de impuesto (permiso `catalogo.impuestos_gestionar`; PI-104).
#[utoipa::path(
    post,
    path = "/api/v1/catalogo/impuestos",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoImpuesto,
    responses(
        (status = 201, description = "Tipo de impuesto creado", body = RespuestaCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe un tipo con ese código", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido", body = crate::error::Problema)
    )
)]
pub async fn crear_impuesto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoImpuesto>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_impuesto(
            &actual.sesion.sujeto,
            &NuevoTipoImpuesto {
                codigo: &peticion.codigo,
                nombre: &peticion.nombre,
                porcentaje: peticion.porcentaje,
                vigente_desde: peticion.vigente_desde,
                vigente_hasta: peticion.vigente_hasta,
            },
        )
        .await?;
    let cuerpo = RespuestaCreado { id: id.to_string() };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Cambia el nombre o el final de la vigencia de un tipo de impuesto (permiso
/// `catalogo.impuestos_gestionar`).
///
/// El código y el porcentaje no cambian: para un porcentaje nuevo se da de alta otro tipo.
#[utoipa::path(
    patch,
    path = "/api/v1/catalogo/impuestos/{id}",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del tipo de impuesto")),
    request_body = PeticionModificarImpuesto,
    responses(
        (status = 204, description = "Tipo de impuesto modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El tipo de impuesto no existe", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_impuesto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarImpuesto>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_impuesto(
            &actual.sesion.sujeto,
            id_de(&id, "tipo de impuesto")?,
            &CambiosTipoImpuesto {
                nombre: peticion.nombre.as_deref(),
                vigente_hasta: peticion.vigente_hasta,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Fotos de artículos [PROPUESTA · RF-142]
// ---------------------------------------------------------------------------------------------

/// Texto alternativo de la foto que se sube.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaImagenArticulo {
    /// Descripción para lectores de pantalla (hasta 255 caracteres). Sin ella, el nombre del
    /// artículo.
    pub texto_alternativo: Option<String>,
}

/// Foto recién puesta.
#[derive(Debug, Serialize, ToSchema)]
pub struct ImagenArticuloPuesta {
    /// URL de la foto, relativa a `/api/v1`.
    #[schema(example = "/catalogo/articulos/12/imagen?v=3f2a9c0d1b4e5f60")]
    pub imagen: String,
}

/// Foto de un artículo (pública, como el escaparate del Marketplace) [PROPUESTA · RF-142].
///
/// Responde con `ETag` y admite `If-None-Match` (304). Se puede guardar en caché un año: la URL
/// lleva `?v=` con la huella, que cambia cuando cambia la foto.
#[utoipa::path(
    get,
    path = "/api/v1/catalogo/articulos/{id}/imagen",
    tag = "catalogo",
    params(("id" = String, Path, description = "Identificador del artículo")),
    responses(
        (status = 200, description = "La foto", content_type = "image/*", body = Vec<u8>),
        (status = 304, description = "El cliente ya la tiene"),
        (status = 404, description = "El artículo no existe o no tiene foto", body = crate::error::Problema)
    )
)]
pub async fn obtener_imagen_de_articulo(
    State(estado): State<EstadoApp>,
    Path(id): Path<String>,
    cabeceras: HeaderMap,
) -> Result<Response, ErrorApi> {
    let imagen = servicio(&estado)
        .imagen_de_articulo(id_de(&id, "artículo")?)
        .await?;
    Ok(crate::contenidos::responder_imagen(
        &cabeceras,
        DatosImagen {
            tipo_mime: imagen.tipo_mime,
            huella: imagen.huella,
            datos: imagen.datos,
        },
        "public, max-age=31536000, immutable",
    ))
}

/// Pone o sustituye la foto de un artículo (permiso `catalogo.articulos_modificar`)
/// [PROPUESTA · RF-142].
///
/// El cuerpo es el fichero tal cual, con `Content-Type` `image/png`, `image/jpeg`, `image/webp`
/// o `image/svg+xml`. El formato se comprueba por el contenido; el máximo lo marca el parámetro
/// `contenidos.imagen_max_bytes` (2 MB). Los SVG con guiones o eventos se rechazan.
#[utoipa::path(
    put,
    path = "/api/v1/catalogo/articulos/{id}/imagen",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del artículo"), ConsultaImagenArticulo),
    request_body(content = Vec<u8>, content_type = "image/*", description = "El fichero de la foto"),
    responses(
        (status = 200, description = "Foto puesta", body = ImagenArticuloPuesta),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe", body = crate::error::Problema),
        (status = 413, description = "Supera el límite de la petición (10 MB)", body = crate::error::Problema),
        (status = 415, description = "Content-Type no admitido", body = crate::error::Problema),
        (status = 422, description = "No es una imagen válida o pesa más del máximo", body = crate::error::Problema)
    )
)]
pub async fn poner_imagen_de_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaImagenArticulo>,
    cabeceras: HeaderMap,
    cuerpo: Bytes,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let articulo_id = id_de(&id, "artículo")?;
    if !crate::contenidos::tipo_de_imagen_admitido(&cabeceras) {
        return Ok(problema(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "tipo_no_admitido",
            "Envía el fichero con Content-Type image/png, image/jpeg, image/webp o image/svg+xml",
            None,
        ));
    }
    let huella = servicio(&estado)
        .poner_imagen_de_articulo(
            &actual.sesion.sujeto,
            articulo_id,
            &cuerpo,
            consulta.texto_alternativo.as_deref(),
        )
        .await?;
    let imagen = url_imagen(articulo_id, Some(&huella)).unwrap_or_default();
    Ok(Json(ImagenArticuloPuesta { imagen }).into_response())
}

/// Quita la foto de un artículo (permiso `catalogo.articulos_modificar`) [PROPUESTA · RF-142].
#[utoipa::path(
    delete,
    path = "/api/v1/catalogo/articulos/{id}/imagen",
    tag = "catalogo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del artículo")),
    responses(
        (status = 204, description = "Foto quitada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El artículo no existe o no tiene foto", body = crate::error::Problema)
    )
)]
pub async fn quitar_imagen_de_articulo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .quitar_imagen_de_articulo(&actual.sesion.sujeto, id_de(&id, "artículo")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
