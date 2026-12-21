//! Rutas HTTP de los tipos de paquete y las tarifas por tramos (RF-23, RF-24, PI-15), dentro de
//! `/api/v1/envios`. Las reglas están en [`envios::tarifas`]; aquí solo se valida el formato.
//! Rescatado de la PR 100.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use envios::servicio::ServicioEnvios;
use envios::tarifas::{Extra, NuevoExtra, NuevoTipoPaquete, NuevoTramo, TipoPaquete, TramoTarifa};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::ImporteApi;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};

/// Rutas relativas a `/api/v1/envios`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route(
            "/tipos-paquete",
            get(listar_tipos_paquete).post(crear_tipo_paquete),
        )
        .route("/tipos-paquete/{codigo}/baja", post(dar_baja_tipo_paquete))
        .route(
            "/tipos-paquete/{codigo}/reactivacion",
            post(reactivar_tipo_paquete),
        )
        .route("/extras", get(listar_extras).post(crear_extra))
        .route("/extras/{codigo}/baja", post(dar_baja_extra))
        .route("/extras/{codigo}/reactivacion", post(reactivar_extra))
        .route("/tarifas", get(listar_tarifas).post(crear_tarifa))
        .route("/tarifas/{id}/cierre", post(cerrar_tarifa))
}

fn servicio(estado: &EstadoApp) -> ServicioEnvios {
    ServicioEnvios::new(estado.pool.clone())
}

fn fecha(campo: &str, texto: Option<&str>) -> Result<Option<chrono::NaiveDate>, ErrorApi> {
    texto
        .map(|t| {
            chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d")
                .map_err(|_| ErrorApi(ErrorNucleo::validacion(campo, "debe ser AAAA-MM-DD")))
        })
        .transpose()
}

// ---------------------------------------------------------------------------------------------
// Tipos de paquete
// ---------------------------------------------------------------------------------------------

/// Tipo de paquete por tamaño y peso (RF-23).
#[derive(Debug, Serialize, ToSchema)]
pub struct TipoPaqueteApi {
    #[schema(example = "PAQ_PEQ")]
    pub codigo: String,
    #[schema(example = "Paquete pequeño")]
    pub nombre: String,
    /// Peso máximo en gramos; `null` sin límite.
    pub peso_max_g: Option<u32>,
    pub largo_max_mm: Option<u32>,
    pub ancho_max_mm: Option<u32>,
    pub alto_max_mm: Option<u32>,
    /// `alta` o `baja`.
    pub estado: String,
    pub motivo_baja: Option<String>,
}

impl From<TipoPaquete> for TipoPaqueteApi {
    fn from(t: TipoPaquete) -> Self {
        Self {
            codigo: t.codigo,
            nombre: t.nombre,
            peso_max_g: t.peso_max_g,
            largo_max_mm: t.largo_max_mm,
            ancho_max_mm: t.ancho_max_mm,
            alto_max_mm: t.alto_max_mm,
            estado: t.estado,
            motivo_baja: t.motivo_baja,
        }
    }
}

/// Filtro de tipos de paquete.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaTiposPaquete {
    /// Incluir también los de baja. Por defecto, `false`.
    pub con_bajas: Option<bool>,
}

/// Tipo de paquete nuevo.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionTipoPaquete {
    #[schema(example = "PAQ_XL")]
    pub codigo: String,
    #[schema(example = "Paquete extragrande")]
    pub nombre: String,
    #[schema(example = 40000)]
    pub peso_max_g: Option<u32>,
    pub largo_max_mm: Option<u32>,
    pub ancho_max_mm: Option<u32>,
    pub alto_max_mm: Option<u32>,
}

/// Baja de un tipo de paquete.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionBajaTipoPaquete {
    #[schema(example = "Ya no se ofrece")]
    pub motivo: String,
}

/// Tipos de paquete. Es pública: se usa para cotizar un envío sin sesión (RF-23).
#[utoipa::path(
    get,
    path = "/api/v1/envios/tipos-paquete",
    tag = "envios",
    params(ConsultaTiposPaquete),
    responses(
        (status = 200, description = "Tipos de paquete", body = [TipoPaqueteApi]),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_tipos_paquete(
    State(estado): State<EstadoApp>,
    Consulta(c): Consulta<ConsultaTiposPaquete>,
) -> Result<Json<Vec<TipoPaqueteApi>>, ErrorApi> {
    let tipos = servicio(&estado)
        .listar_tipos_paquete(!c.con_bajas.unwrap_or(false))
        .await?;
    Ok(Json(tipos.into_iter().map(Into::into).collect()))
}

/// Da de alta un tipo de paquete (permiso `envios.tarifas_gestionar`; RF-23, PI-15).
#[utoipa::path(
    post,
    path = "/api/v1/envios/tipos-paquete",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionTipoPaquete,
    responses(
        (status = 201, description = "Tipo creado", body = TipoPaqueteApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe ese código", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_tipo_paquete(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionTipoPaquete>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let tipo = servicio(&estado)
        .crear_tipo_paquete(
            &actual.sesion.sujeto,
            &NuevoTipoPaquete {
                codigo: &p.codigo,
                nombre: &p.nombre,
                peso_max_g: p.peso_max_g,
                largo_max_mm: p.largo_max_mm,
                ancho_max_mm: p.ancho_max_mm,
                alto_max_mm: p.alto_max_mm,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(TipoPaqueteApi::from(tipo))).into_response())
}

/// Da de baja un tipo de paquete con su motivo (permiso `envios.tarifas_gestionar`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/envios/tipos-paquete/{codigo}/baja",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Código del tipo")),
    request_body = PeticionBajaTipoPaquete,
    responses(
        (status = 200, description = "Tipo de baja", body = TipoPaqueteApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja", body = crate::error::Problema),
        (status = 422, description = "Falta el motivo", body = crate::error::Problema)
    )
)]
pub async fn dar_baja_tipo_paquete(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
    Cuerpo(p): Cuerpo<PeticionBajaTipoPaquete>,
) -> Result<Json<TipoPaqueteApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let tipo = servicio(&estado)
        .cambiar_alta_tipo_paquete(&actual.sesion.sujeto, &codigo, false, Some(&p.motivo))
        .await?;
    Ok(Json(tipo.into()))
}

/// Reactiva un tipo de paquete dado de baja (permiso `envios.tarifas_gestionar`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/envios/tipos-paquete/{codigo}/reactivacion",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Código del tipo")),
    responses(
        (status = 200, description = "Tipo de alta", body = TipoPaqueteApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de alta", body = crate::error::Problema)
    )
)]
pub async fn reactivar_tipo_paquete(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
) -> Result<Json<TipoPaqueteApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let tipo = servicio(&estado)
        .cambiar_alta_tipo_paquete(&actual.sesion.sujeto, &codigo, true, None)
        .await?;
    Ok(Json(tipo.into()))
}

// ---------------------------------------------------------------------------------------------
// Extras de la tarifa (RF-24, PI-15)
// ---------------------------------------------------------------------------------------------

/// Extra de la tarifa: seguro, entrega urgente… con su precio fijo (RF-24, PI-15).
#[derive(Debug, Serialize, ToSchema)]
pub struct ExtraApi {
    #[schema(example = "SEGURO")]
    pub codigo: String,
    #[schema(example = "Seguro a todo riesgo")]
    pub nombre: String,
    /// Sin impuestos.
    pub precio: ImporteApi,
    /// `alta` o `baja`.
    pub estado: String,
    pub motivo_baja: Option<String>,
}

impl From<Extra> for ExtraApi {
    fn from(x: Extra) -> Self {
        Self {
            codigo: x.codigo,
            nombre: x.nombre,
            precio: ImporteApi {
                centimos: x.precio_cent,
                moneda: x.moneda,
            },
            estado: x.estado,
            motivo_baja: x.motivo_baja,
        }
    }
}

/// Extra nuevo. Su precio no cambia: para otro precio, se da de baja y se crea otro.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionExtra {
    #[schema(example = "SEGURO")]
    pub codigo: String,
    #[schema(example = "Seguro a todo riesgo")]
    pub nombre: String,
    /// Sin impuestos, en céntimos de euro.
    #[schema(example = 250)]
    pub precio_cent: i64,
}

/// Extras. Es pública: se ofrecen al cotizar un envío sin sesión (RF-24, RF-145).
#[utoipa::path(
    get,
    path = "/api/v1/envios/extras",
    tag = "envios",
    params(ConsultaTiposPaquete),
    responses(
        (status = 200, description = "Extras", body = [ExtraApi]),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_extras(
    State(estado): State<EstadoApp>,
    Consulta(c): Consulta<ConsultaTiposPaquete>,
) -> Result<Json<Vec<ExtraApi>>, ErrorApi> {
    let extras = servicio(&estado)
        .listar_extras(!c.con_bajas.unwrap_or(false))
        .await?;
    Ok(Json(extras.into_iter().map(Into::into).collect()))
}

/// Da de alta un extra (permiso `envios.tarifas_gestionar`; RF-24, PI-15).
#[utoipa::path(
    post,
    path = "/api/v1/envios/extras",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionExtra,
    responses(
        (status = 201, description = "Extra creado", body = ExtraApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe ese código", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_extra(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionExtra>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let extra = servicio(&estado)
        .crear_extra(
            &actual.sesion.sujeto,
            &NuevoExtra {
                codigo: &p.codigo,
                nombre: &p.nombre,
                precio_cent: p.precio_cent,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(ExtraApi::from(extra))).into_response())
}

/// Da de baja un extra con su motivo (permiso `envios.tarifas_gestionar`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/envios/extras/{codigo}/baja",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Código del extra")),
    request_body = PeticionBajaTipoPaquete,
    responses(
        (status = 200, description = "Extra de baja", body = ExtraApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja", body = crate::error::Problema),
        (status = 422, description = "Falta el motivo", body = crate::error::Problema)
    )
)]
pub async fn dar_baja_extra(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
    Cuerpo(p): Cuerpo<PeticionBajaTipoPaquete>,
) -> Result<Json<ExtraApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let extra = servicio(&estado)
        .cambiar_alta_extra(&actual.sesion.sujeto, &codigo, false, Some(&p.motivo))
        .await?;
    Ok(Json(extra.into()))
}

/// Reactiva un extra dado de baja (permiso `envios.tarifas_gestionar`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/envios/extras/{codigo}/reactivacion",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Código del extra")),
    responses(
        (status = 200, description = "Extra de alta", body = ExtraApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de alta", body = crate::error::Problema)
    )
)]
pub async fn reactivar_extra(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
) -> Result<Json<ExtraApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let extra = servicio(&estado)
        .cambiar_alta_extra(&actual.sesion.sujeto, &codigo, true, None)
        .await?;
    Ok(Json(extra.into()))
}

// ---------------------------------------------------------------------------------------------
// Tarifas por tramos
// ---------------------------------------------------------------------------------------------

/// Tramo de tarifa de envío.
#[derive(Debug, Serialize, ToSchema)]
pub struct TramoTarifaApi {
    pub id: String,
    #[schema(example = "PAQ_PEQ")]
    pub tipo_paquete: String,
    pub tipo_paquete_nombre: String,
    /// `domicilio`, `punto_recogida` o `devolucion`.
    pub modalidad: String,
    /// Desde este peso (sin incluir, salvo el 0), en gramos.
    pub peso_desde_g: u32,
    /// Hasta este peso (incluido), en gramos; `null` sin límite.
    pub peso_hasta_g: Option<u32>,
    /// Precio sin impuestos.
    pub precio: ImporteApi,
    /// AAAA-MM-DD.
    pub vigente_desde: String,
    /// AAAA-MM-DD; `null` mientras siga vigente.
    pub vigente_hasta: Option<String>,
}

impl From<TramoTarifa> for TramoTarifaApi {
    fn from(t: TramoTarifa) -> Self {
        Self {
            id: t.id.to_string(),
            tipo_paquete: t.tipo_codigo,
            tipo_paquete_nombre: t.tipo_nombre,
            modalidad: t.modalidad,
            peso_desde_g: t.peso_desde_g,
            peso_hasta_g: t.peso_hasta_g,
            precio: ImporteApi {
                centimos: t.precio_cent,
                moneda: t.moneda,
            },
            vigente_desde: t.vigente_desde.to_string(),
            vigente_hasta: t.vigente_hasta.map(|f| f.to_string()),
        }
    }
}

/// Filtro de tarifas.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaTarifas {
    /// Solo las vigentes hoy o más adelante. Por defecto, `true`.
    pub vigentes: Option<bool>,
}

/// Tramo nuevo.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionTramo {
    #[schema(example = "PAQ_PEQ")]
    pub tipo_paquete: String,
    #[schema(example = "domicilio")]
    pub modalidad: String,
    #[schema(example = 0)]
    pub peso_desde_g: u32,
    #[schema(example = 2000)]
    pub peso_hasta_g: Option<u32>,
    /// Sin impuestos, en céntimos de euro.
    #[schema(example = 595)]
    pub precio_cent: i64,
    /// AAAA-MM-DD; por defecto, hoy. No puede ser anterior a hoy.
    pub vigente_desde: Option<String>,
}

/// Cierre de un tramo.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCierreTarifa {
    /// Último día en que vale (AAAA-MM-DD); por defecto, hoy.
    pub vigente_hasta: Option<String>,
}

/// Tramos de tarifa de envío (permiso `envios.tarifas_gestionar`; RF-24, PI-15).
#[utoipa::path(
    get,
    path = "/api/v1/envios/tarifas",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaTarifas),
    responses(
        (status = 200, description = "Tramos de tarifa", body = [TramoTarifaApi]),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn listar_tarifas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaTarifas>,
) -> Result<Json<Vec<TramoTarifaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let tramos = servicio(&estado)
        .listar_tarifas(&actual.sesion.sujeto, c.vigentes.unwrap_or(true))
        .await?;
    Ok(Json(tramos.into_iter().map(Into::into).collect()))
}

/// Da de alta un tramo de tarifa (permiso `envios.tarifas_gestionar`; RF-24). No puede solaparse
/// con otro vigente del mismo tipo y modalidad.
#[utoipa::path(
    post,
    path = "/api/v1/envios/tarifas",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionTramo,
    responses(
        (status = 201, description = "Tramo creado", body = TramoTarifaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Se solapa con un tramo vigente", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_tarifa(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionTramo>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let vigente_desde = fecha("vigente_desde", p.vigente_desde.as_deref())?;
    let tramo = servicio(&estado)
        .crear_tarifa(
            &actual.sesion.sujeto,
            &NuevoTramo {
                tipo_paquete: &p.tipo_paquete,
                modalidad: &p.modalidad,
                peso_desde_g: p.peso_desde_g,
                peso_hasta_g: p.peso_hasta_g,
                precio_cent: p.precio_cent,
                vigente_desde,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(TramoTarifaApi::from(tramo))).into_response())
}

/// Cierra un tramo de tarifa: deja de valer después de la fecha (permiso
/// `envios.tarifas_gestionar`). Los tramos no se borran (RNF-08).
#[utoipa::path(
    post,
    path = "/api/v1/envios/tarifas/{id}/cierre",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del tramo")),
    request_body = PeticionCierreTarifa,
    responses(
        (status = 200, description = "Tramo cerrado", body = TramoTarifaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya está cerrado", body = crate::error::Problema),
        (status = 422, description = "Fecha no válida", body = crate::error::Problema)
    )
)]
pub async fn cerrar_tarifa(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionCierreTarifa>,
) -> Result<Json<TramoTarifaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("tarifa".into())))?;
    let hasta = fecha("vigente_hasta", p.vigente_hasta.as_deref())?;
    let tramo = servicio(&estado)
        .cerrar_tarifa(&actual.sesion.sujeto, id, hasta)
        .await?;
    Ok(Json(tramo.into()))
}
