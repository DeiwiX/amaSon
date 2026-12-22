//! Rutas HTTP de los envíos directos (RF-145 [PROPUESTA · RL2]), dentro de `/api/v1/envios`:
//! cotización pública y «Mis envíos» del cliente (contratar, consultar, pagar con el pago
//! simulado y cancelar). Logística los gestiona en su bandeja de órdenes (`tipo=directo`) y
//! cualquiera los sigue por su número en `/api/v1/envios/seguimiento/{numero}`. Las reglas están
//! en [`envios::directos`]. Rescatado de la PR 100.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, handler::Handler, middleware};
use envios::directos::{
    Cotizacion, EnvioDirecto, FichaEnvioDirecto, NuevoEnvioDirecto, PeticionCotizacion,
};
use envios::dominio::DireccionDestino;
use envios::servicio::ServicioEnvios;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::ImporteApi;
use crate::envios::{FichaOrdenApi, OrdenListado};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};

/// Rutas relativas a `/api/v1/envios`.
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    // La cotización es pública: con el mismo límite por IP que el seguimiento.
    let limite = middleware::from_fn_with_state(limites.seguimiento.clone(), limitar);
    Router::new()
        .route("/cotizacion", post(cotizar.layer(limite)))
        .route("/directos", get(listar_mis_envios).post(contratar_envio))
        .route("/directos/{id}", get(consultar_mi_envio))
        .route("/directos/{id}/pago", post(pagar_mi_envio))
        .route("/directos/{id}/cancelacion", post(cancelar_mi_envio))
}

fn servicio(estado: &EstadoApp) -> ServicioEnvios {
    ServicioEnvios::new(estado.pool.clone())
}

pub(crate) fn id_de(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("orden de envío".into())))
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Petición de cotización.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCotizacionApi {
    #[schema(example = "PAQ_PEQ")]
    pub tipo_paquete: String,
    #[schema(example = 1500)]
    pub peso_g: u32,
    /// Medidas del paquete en milímetros (RF-23): las tres o ninguna. Tiene que caber en el tipo,
    /// aunque sea girado; si no, 422 con `campo` = `medidas`.
    #[schema(example = 300)]
    pub largo_mm: Option<u32>,
    #[schema(example = 200)]
    pub ancho_mm: Option<u32>,
    #[schema(example = 100)]
    pub alto_mm: Option<u32>,
    #[schema(example = "29001")]
    pub codigo_postal_origen: String,
    #[schema(example = "28001")]
    pub codigo_postal_destino: String,
    /// ISO 3166-1 alfa-2; por defecto, `ES`.
    pub pais_destino: Option<String>,
    /// Códigos de los extras que se quieren (`GET /envios/extras`); por defecto, ninguno.
    #[serde(default)]
    #[schema(example = json!(["SEGURO"]))]
    pub extras: Vec<String>,
}

/// Extra incluido en el precio.
#[derive(Debug, Serialize, ToSchema)]
pub struct ExtraCotizadoApi {
    #[schema(example = "SEGURO")]
    pub codigo: String,
    #[schema(example = "Seguro a todo riesgo")]
    pub nombre: String,
    pub precio: ImporteApi,
}

/// Precio y fecha estimada de un envío.
#[derive(Debug, Serialize, ToSchema)]
pub struct CotizacionApi {
    pub tipo_paquete: String,
    pub peso_g: u32,
    /// Sin impuestos: el del tramo más los extras.
    pub precio: ImporteApi,
    /// Extras incluidos en el precio.
    pub extras: Vec<ExtraCotizadoApi>,
    pub dias_laborables: u32,
    /// AAAA-MM-DD **[PROVISIONAL · PI-31]**.
    pub fecha_estimada: String,
}

impl From<Cotizacion> for CotizacionApi {
    fn from(c: Cotizacion) -> Self {
        let moneda = c.moneda;
        Self {
            tipo_paquete: c.tipo_paquete,
            peso_g: c.peso_g,
            extras: c
                .extras
                .into_iter()
                .map(|x| ExtraCotizadoApi {
                    codigo: x.codigo,
                    nombre: x.nombre,
                    precio: ImporteApi {
                        centimos: x.precio_cent,
                        moneda: moneda.clone(),
                    },
                })
                .collect(),
            precio: ImporteApi {
                centimos: c.precio_cent,
                moneda,
            },
            dias_laborables: c.dias_laborables,
            fecha_estimada: c.fecha_estimada.to_string(),
        }
    }
}

/// Dirección escrita en el formulario; en `destinatario`, quién entrega o recibe el paquete.
#[derive(Debug, Deserialize, ToSchema)]
pub struct DireccionEnvioApi {
    #[schema(example = "Ana Pérez")]
    pub destinatario: String,
    #[schema(example = "Calle Larios 1")]
    pub linea1: String,
    pub linea2: Option<String>,
    #[schema(example = "29005")]
    pub codigo_postal: String,
    #[schema(example = "Málaga")]
    pub localidad: String,
    #[schema(example = "Málaga")]
    pub provincia: String,
    /// ISO 3166-1 alfa-2; por defecto, `ES`.
    pub pais: Option<String>,
}

impl DireccionEnvioApi {
    fn como_dominio(&self) -> DireccionDestino<'_> {
        DireccionDestino {
            destinatario: &self.destinatario,
            linea1: &self.linea1,
            linea2: self.linea2.as_deref(),
            codigo_postal: &self.codigo_postal,
            localidad: &self.localidad,
            provincia: &self.provincia,
            pais: self.pais.as_deref().unwrap_or("ES"),
        }
    }
}

/// Envío directo nuevo.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionEnvioDirecto {
    #[schema(example = "PAQ_PEQ")]
    pub tipo_paquete: String,
    #[schema(example = 1500)]
    pub peso_g: u32,
    /// Medidas del paquete en milímetros (RF-23): las tres o ninguna. Tiene que caber en el tipo,
    /// aunque sea girado; si no, 422 con `campo` = `medidas`.
    #[schema(example = 300)]
    pub largo_mm: Option<u32>,
    #[schema(example = 200)]
    pub ancho_mm: Option<u32>,
    #[schema(example = 100)]
    pub alto_mm: Option<u32>,
    /// Dónde recogerlo; por defecto, tu dirección de envío preferida a tu nombre.
    pub recogida: Option<DireccionEnvioApi>,
    pub recogida_telefono: Option<String>,
    /// Dónde entregarlo.
    pub destino: DireccionEnvioApi,
    pub destinatario_telefono: Option<String>,
    /// Para avisarle (no sale correo a quien no está dado de alta, RN-20).
    pub destinatario_email: Option<String>,
    /// Códigos de los extras que se contratan (`GET /envios/extras`); por defecto, ninguno.
    #[serde(default)]
    #[schema(example = json!(["SEGURO"]))]
    pub extras: Vec<String>,
}

impl PeticionEnvioDirecto {
    pub(crate) fn como_dominio(&self) -> NuevoEnvioDirecto<'_> {
        NuevoEnvioDirecto {
            tipo_paquete: &self.tipo_paquete,
            peso_g: self.peso_g,
            medidas_mm: [self.largo_mm, self.ancho_mm, self.alto_mm],
            recogida: self.recogida.as_ref().map(DireccionEnvioApi::como_dominio),
            recogida_telefono: self.recogida_telefono.as_deref(),
            destino: self.destino.como_dominio(),
            destinatario_telefono: self.destinatario_telefono.as_deref(),
            destinatario_email: self.destinatario_email.as_deref(),
            extras: &self.extras,
        }
    }
}

/// Envío directo en «Mis envíos».
#[derive(Debug, Serialize, ToSchema)]
pub struct EnvioDirectoApi {
    #[serde(flatten)]
    pub orden: OrdenListado,
    pub tipo_paquete: Option<String>,
    pub peso_g: Option<u32>,
    /// Precio sin impuestos; `null` si aún no tiene.
    pub precio: Option<ImporteApi>,
    /// Pagado con el pago simulado (**[PROVISIONAL · PI-112]**).
    pub pagado: bool,
}

impl From<EnvioDirecto> for EnvioDirectoApi {
    fn from(e: EnvioDirecto) -> Self {
        Self {
            orden: e.orden.into(),
            tipo_paquete: e.tipo_paquete,
            peso_g: e.peso_g,
            precio: e.precio_cent.map(|c| ImporteApi {
                centimos: c,
                moneda: e.moneda,
            }),
            pagado: e.pagado,
        }
    }
}

/// Ficha de un envío directo: sus datos, dónde se recoge y su historial.
#[derive(Debug, Serialize, ToSchema)]
pub struct FichaEnvioDirectoApi {
    pub tipo_paquete: Option<String>,
    pub peso_g: Option<u32>,
    /// Medidas en milímetros; `null` si no se indicaron.
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    pub precio: Option<ImporteApi>,
    pub pagado: bool,
    #[serde(flatten)]
    pub ficha: FichaOrdenApi,
}

impl From<FichaEnvioDirecto> for FichaEnvioDirectoApi {
    fn from(f: FichaEnvioDirecto) -> Self {
        let e = f.envio;
        let [largo_mm, ancho_mm, alto_mm] = e.medidas_mm;
        Self {
            tipo_paquete: e.tipo_paquete,
            peso_g: e.peso_g,
            largo_mm,
            ancho_mm,
            alto_mm,
            precio: e.precio_cent.map(|c| ImporteApi {
                centimos: c,
                moneda: e.moneda,
            }),
            pagado: e.pagado,
            ficha: f.ficha.into(),
        }
    }
}

/// Página de «Mis envíos».
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaEnviosDirectos {
    pub datos: Vec<EnvioDirectoApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Página del listado.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMisEnvios {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `creada_en`, `estado`.
    /// Sin él, por identificador descendente.
    pub orden: Option<String>,
}

/// Cancelación de un envío propio.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCancelacionEnvio {
    /// Motivo, hasta 255 caracteres.
    pub motivo: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Rutas
// ---------------------------------------------------------------------------------------------

/// Cotiza un envío directo: precio por tramo de tarifa y fecha estimada (pública, con límite de
/// peticiones; RF-24, RF-28, RF-145).
#[utoipa::path(
    post,
    path = "/api/v1/envios/cotizacion",
    tag = "envios",
    request_body = PeticionCotizacionApi,
    responses(
        (status = 200, description = "Cotización", body = CotizacionApi),
        (status = 422, description = "Datos no válidos o sin tarifa; `campo` dice cuál", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones", body = crate::error::Problema)
    )
)]
pub async fn cotizar(
    State(estado): State<EstadoApp>,
    Cuerpo(p): Cuerpo<PeticionCotizacionApi>,
) -> Result<Json<CotizacionApi>, ErrorApi> {
    let c = servicio(&estado)
        .cotizar_envio(&PeticionCotizacion {
            tipo_paquete: &p.tipo_paquete,
            peso_g: p.peso_g,
            medidas_mm: [p.largo_mm, p.ancho_mm, p.alto_mm],
            codigo_postal_origen: &p.codigo_postal_origen,
            codigo_postal_destino: &p.codigo_postal_destino,
            pais_destino: p.pais_destino.as_deref(),
            extras: &p.extras,
        })
        .await?;
    Ok(Json(c.into()))
}

/// Contrata un envío directo con tu cuenta de cliente (permiso `envios.mis_envios_contratar`;
/// RF-145). Queda pendiente de pago (simulado, **[PROVISIONAL · PI-112]**).
#[utoipa::path(
    post,
    path = "/api/v1/envios/directos",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionEnvioDirecto,
    responses(
        (status = 201, description = "Envío contratado", body = FichaEnvioDirectoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Tu cuenta no tiene ficha de cliente de alta", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos o sin tarifa; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn contratar_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionEnvioDirecto>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .contratar_envio_directo(&actual.sesion.sujeto, &p.como_dominio())
        .await?;
    Ok((StatusCode::CREATED, Json(FichaEnvioDirectoApi::from(ficha))).into_response())
}

/// Tus envíos directos, del más reciente al más antiguo (permiso `envios.mis_envios_ver`;
/// RF-26, RF-70).
#[utoipa::path(
    get,
    path = "/api/v1/envios/directos",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaMisEnvios),
    responses(
        (status = 200, description = "Página de envíos", body = PaginaEnviosDirectos),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_mis_envios(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaMisEnvios>,
) -> Result<Json<PaginaEnviosDirectos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .mis_envios_directos(
            &actual.sesion.sujeto,
            c.pagina.unwrap_or(1),
            c.tam.unwrap_or(50),
            c.orden.as_deref(),
        )
        .await?;
    Ok(Json(PaginaEnviosDirectos {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Ficha de un envío directo tuyo con su historial (permiso `envios.mis_envios_ver`). 404 si no
/// es tuyo.
#[utoipa::path(
    get,
    path = "/api/v1/envios/directos/{id}",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del envío (de su orden)")),
    responses(
        (status = 200, description = "Ficha del envío", body = FichaEnvioDirectoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es tuyo", body = crate::error::Problema)
    )
)]
pub async fn consultar_mi_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FichaEnvioDirectoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .mi_envio_directo(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(ficha.into()))
}

/// Paga un envío directo tuyo con el pago simulado, sin pasarela (permiso
/// `envios.mis_envios_contratar`; **[PROVISIONAL · PI-112, RNF-18]**). Hasta entonces no se
/// recoge.
#[utoipa::path(
    post,
    path = "/api/v1/envios/directos/{id}/pago",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del envío (de su orden)")),
    responses(
        (status = 200, description = "Envío pagado", body = FichaEnvioDirectoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es tuyo", body = crate::error::Problema),
        (status = 409, description = "Ya está pagado o cancelado", body = crate::error::Problema)
    )
)]
pub async fn pagar_mi_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FichaEnvioDirectoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .pagar_envio_directo(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(ficha.into()))
}

/// Cancela un envío directo tuyo antes de que se recoja (permiso
/// `envios.mis_envios_cancelar_devolver`; RN-10).
#[utoipa::path(
    post,
    path = "/api/v1/envios/directos/{id}/cancelacion",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del envío (de su orden)")),
    request_body = PeticionCancelacionEnvio,
    responses(
        (status = 200, description = "Envío cancelado", body = FichaEnvioDirectoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es tuyo", body = crate::error::Problema),
        (status = 409, description = "Ya se ha recogido", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn cancelar_mi_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionCancelacionEnvio>,
) -> Result<Json<FichaEnvioDirectoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .cancelar_envio_directo(&actual.sesion.sujeto, id_de(&id)?, p.motivo.as_deref())
        .await?;
    Ok(Json(ficha.into()))
}
