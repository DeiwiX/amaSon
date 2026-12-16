//! Rutas HTTP de los envíos de particulares (HU-87, HU-39; RF-19, RF-23, RF-24, RF-25, RF-28,
//! RN-11; RL2 §3) **[PROPUESTA · RL2]**. Se montan dentro de `/api/v1/envios`.
//!
//! Las reglas están en [`envios::particulares`]; aquí solo se valida el formato y se traduce el
//! resultado.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router, handler::Handler, middleware};
use envios::envio::{EstadoEnvio, Etiqueta};
use envios::particulares::{
    Cotizacion, DireccionEnvio, DireccionNueva, Envio, FichaEnvio, FiltroBandeja,
    NuevoEnvioParticular, PeticionCotizacion, SeguimientoEnvio, TipoPaquete,
};
use envios::servicio::{Pagina, ServicioEnvios};
use envios::tarifas::{NuevoTramo, TramoTarifa};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::ImporteApi;
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};

/// Rutas de los envíos de particulares, relativas a `/api/v1/envios`.
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let limite = || middleware::from_fn_with_state(limites.seguimiento.clone(), limitar);
    Router::new()
        .route("/tipos-paquete", get(tipos_paquete))
        .route("/cotizacion", post(cotizar.layer(limite())))
        .route("/mis-envios", get(mis_envios).post(contratar_envio))
        .route("/mis-envios/{id}", get(mi_envio))
        .route("/mis-envios/{id}/pago", post(pagar_mi_envio))
        .route("/envios", get(listar_envios))
        .route("/envios/{id}", get(consultar_envio))
        .route("/envios/{id}/estado", post(cambiar_estado_envio))
        .route("/tarifas", get(listar_tarifas).post(crear_tarifa))
        .route("/tarifas/{id}/cierre", post(cerrar_tarifa))
        .route(
            "/seguimiento-envio/{codigo_seguimiento}",
            get(seguimiento_envio.layer(limite())),
        )
}

fn servicio(estado: &EstadoApp) -> ServicioEnvios {
    ServicioEnvios::new(estado.pool.clone())
}

fn id_de(texto: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("envío".into())))
}

fn instante(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Estado de un envío (**[PROVISIONAL] PI-122**).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoEnvioApi {
    Solicitado,
    Recogido,
    EnAlmacen,
    EnTransito,
    EnReparto,
    Entregado,
    Incidencia,
    Cancelado,
}

impl From<EstadoEnvio> for EstadoEnvioApi {
    fn from(e: EstadoEnvio) -> Self {
        match e {
            EstadoEnvio::Solicitado => Self::Solicitado,
            EstadoEnvio::Recogido => Self::Recogido,
            EstadoEnvio::EnAlmacen => Self::EnAlmacen,
            EstadoEnvio::EnTransito => Self::EnTransito,
            EstadoEnvio::EnReparto => Self::EnReparto,
            EstadoEnvio::Entregado => Self::Entregado,
            EstadoEnvio::Incidencia => Self::Incidencia,
            EstadoEnvio::Cancelado => Self::Cancelado,
        }
    }
}

impl From<EstadoEnvioApi> for EstadoEnvio {
    fn from(e: EstadoEnvioApi) -> Self {
        match e {
            EstadoEnvioApi::Solicitado => Self::Solicitado,
            EstadoEnvioApi::Recogido => Self::Recogido,
            EstadoEnvioApi::EnAlmacen => Self::EnAlmacen,
            EstadoEnvioApi::EnTransito => Self::EnTransito,
            EstadoEnvioApi::EnReparto => Self::EnReparto,
            EstadoEnvioApi::Entregado => Self::Entregado,
            EstadoEnvioApi::Incidencia => Self::Incidencia,
            EstadoEnvioApi::Cancelado => Self::Cancelado,
        }
    }
}

/// Etiqueta del envío (PI-14).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EtiquetaApi {
    Comercial,
    Particular,
    Devolucion,
}

impl From<Etiqueta> for EtiquetaApi {
    fn from(e: Etiqueta) -> Self {
        match e {
            Etiqueta::Comercial => Self::Comercial,
            Etiqueta::Particular => Self::Particular,
            Etiqueta::Devolucion => Self::Devolucion,
        }
    }
}

impl From<EtiquetaApi> for Etiqueta {
    fn from(e: EtiquetaApi) -> Self {
        match e {
            EtiquetaApi::Comercial => Self::Comercial,
            EtiquetaApi::Particular => Self::Particular,
            EtiquetaApi::Devolucion => Self::Devolucion,
        }
    }
}

/// Tipo de paquete que se puede contratar (RF-23) [PROVISIONAL · PI-15].
#[derive(Debug, Serialize, ToSchema)]
pub struct TipoPaqueteApi {
    #[schema(example = "PAQ_PEQ")]
    pub codigo: String,
    pub nombre: String,
    pub peso_max_g: Option<u32>,
    pub largo_max_mm: Option<u32>,
    pub ancho_max_mm: Option<u32>,
    pub alto_max_mm: Option<u32>,
    /// Precio más bajo de sus tramos a domicilio; vacío si no tiene tarifa.
    pub precio_desde: Option<ImporteApi>,
}

impl From<TipoPaquete> for TipoPaqueteApi {
    fn from(t: TipoPaquete) -> Self {
        Self {
            precio_desde: t.precio_desde_cent.map(|centimos| ImporteApi {
                centimos,
                moneda: t.moneda.clone().unwrap_or_else(|| "EUR".into()),
            }),
            codigo: t.codigo,
            nombre: t.nombre,
            peso_max_g: t.peso_max_g,
            largo_max_mm: t.largo_max_mm,
            ancho_max_mm: t.ancho_max_mm,
            alto_max_mm: t.alto_max_mm,
        }
    }
}

/// Lo que se pide para cotizar.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCotizacionApi {
    #[schema(example = "PAQ_PEQ")]
    pub tipo_paquete: String,
    #[schema(example = 1500)]
    pub peso_g: u32,
    #[schema(example = "29001")]
    pub codigo_postal_origen: String,
    #[schema(example = "28001")]
    pub codigo_postal_destino: String,
    /// ISO de dos letras; `ES` si no se indica.
    pub pais_destino: Option<String>,
}

/// Precio y fecha estimada (RF-24, RF-28).
#[derive(Debug, Serialize, ToSchema)]
pub struct CotizacionApi {
    pub tipo_paquete: String,
    pub peso_g: u32,
    pub precio: ImporteApi,
    pub dias_laborables: u32,
    /// AAAA-MM-DD.
    #[schema(value_type = String, example = "2026-12-18")]
    pub fecha_estimada: String,
}

impl From<Cotizacion> for CotizacionApi {
    fn from(c: Cotizacion) -> Self {
        Self {
            tipo_paquete: c.tipo_paquete,
            peso_g: c.peso_g,
            precio: ImporteApi {
                centimos: c.precio_cent,
                moneda: c.moneda,
            },
            dias_laborables: c.dias_laborables,
            fecha_estimada: c.fecha_estimada.to_string(),
        }
    }
}

/// Dirección escrita en el formulario.
#[derive(Debug, Deserialize, ToSchema)]
pub struct DireccionNuevaApi {
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    /// ISO de dos letras; `ES` si no se indica.
    pub pais: Option<String>,
}

impl DireccionNuevaApi {
    pub(crate) fn datos(&self) -> DireccionNueva<'_> {
        DireccionNueva {
            linea1: &self.linea1,
            linea2: self.linea2.as_deref(),
            codigo_postal: &self.codigo_postal,
            localidad: &self.localidad,
            provincia: &self.provincia,
            pais: self.pais.as_deref(),
        }
    }
}

/// Persona que recibe.
#[derive(Debug, Deserialize, ToSchema)]
pub struct DestinatarioApi {
    pub nombre: String,
    pub telefono: Option<String>,
    pub email: Option<String>,
}

/// Envío que contrata un particular (HU-87).
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionEnvioApi {
    #[schema(example = "PAQ_PEQ")]
    pub tipo_paquete: String,
    #[schema(example = 1500)]
    pub peso_g: u32,
    /// Dirección de recogida de su libreta, como texto. Si no se da, se usa `recogida` y, si
    /// tampoco, su dirección de envío preferida.
    pub direccion_recogida_id: Option<String>,
    pub recogida: Option<DireccionNuevaApi>,
    pub destinatario: DestinatarioApi,
    pub destino: DireccionNuevaApi,
}

/// Dirección de un envío.
#[derive(Debug, Serialize, ToSchema)]
pub struct DireccionEnvioApi {
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    pub pais: String,
}

impl From<DireccionEnvio> for DireccionEnvioApi {
    fn from(d: DireccionEnvio) -> Self {
        Self {
            linea1: d.linea1,
            linea2: d.linea2,
            codigo_postal: d.codigo_postal,
            localidad: d.localidad,
            provincia: d.provincia,
            pais: d.pais,
        }
    }
}

/// Envío (listados).
#[derive(Debug, Serialize, ToSchema)]
pub struct EnvioApi {
    pub id: String,
    /// `AMS-2026-000123` (RN-11).
    pub codigo_seguimiento: String,
    pub etiqueta: EtiquetaApi,
    pub remitente_nombre: String,
    pub recogida: Option<DireccionEnvioApi>,
    pub destinatario_nombre: String,
    pub destinatario_telefono: Option<String>,
    pub destinatario_email: Option<String>,
    pub destino: Option<DireccionEnvioApi>,
    pub tipo_paquete: Option<String>,
    pub peso_g: Option<u32>,
    /// QR del paquete (`PAQ-2026-000123`).
    pub codigo_qr: Option<String>,
    pub precio: Option<ImporteApi>,
    /// Pago simulado [PROVISIONAL · PI-112, RNF-18].
    pub pagado: bool,
    pub estado: EstadoEnvioApi,
    /// AAAA-MM-DD.
    pub fecha_estimada: Option<String>,
    pub entregado_en: Option<String>,
    pub creado_en: String,
    pub actualizado_en: String,
}

impl From<Envio> for EnvioApi {
    fn from(e: Envio) -> Self {
        Self {
            id: e.id.to_string(),
            precio: e.precio_cent.map(|centimos| ImporteApi {
                centimos,
                moneda: e.moneda.clone(),
            }),
            codigo_seguimiento: e.codigo_seguimiento,
            etiqueta: e.etiqueta.into(),
            remitente_nombre: e.remitente_nombre,
            recogida: e.recogida.map(Into::into),
            destinatario_nombre: e.destinatario_nombre,
            destinatario_telefono: e.destinatario_telefono,
            destinatario_email: e.destinatario_email,
            destino: e.destino.map(Into::into),
            tipo_paquete: e.tipo_paquete,
            peso_g: e.peso_g,
            codigo_qr: e.codigo_qr,
            pagado: e.pagado,
            estado: e.estado.into(),
            fecha_estimada: e.fecha_estimada.map(|f| f.to_string()),
            entregado_en: e.entregado_en.map(instante),
            creado_en: instante(e.creado_en),
            actualizado_en: instante(e.actualizado_en),
        }
    }
}

/// Paso de la trazabilidad (RF-25).
#[derive(Debug, Serialize, ToSchema)]
pub struct PasoEnvioApi {
    pub estado: EstadoEnvioApi,
    pub momento: String,
    pub observaciones: Option<String>,
    pub usuario_nombre: Option<String>,
}

/// Ficha de un envío con su trazabilidad.
#[derive(Debug, Serialize, ToSchema)]
pub struct FichaEnvioApi {
    #[serde(flatten)]
    pub envio: EnvioApi,
    pub pasos: Vec<PasoEnvioApi>,
}

impl From<FichaEnvio> for FichaEnvioApi {
    fn from(f: FichaEnvio) -> Self {
        Self {
            envio: f.envio.into(),
            pasos: f
                .pasos
                .into_iter()
                .map(|p| PasoEnvioApi {
                    estado: p.estado.into(),
                    momento: instante(p.momento),
                    observaciones: p.observaciones,
                    usuario_nombre: p.usuario_nombre,
                })
                .collect(),
        }
    }
}

/// Página de envíos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaEnvios {
    pub datos: Vec<EnvioApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

pub(crate) fn pagina(p: Pagina<Envio>) -> PaginaEnvios {
    PaginaEnvios {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }
}

/// Página de un listado propio.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaPagina {
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
}

/// Filtros combinables de la bandeja de envíos (RNF-01).
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaEnvios {
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    pub etiqueta: Option<EtiquetaApi>,
    pub estado: Option<EstadoEnvioApi>,
    /// Texto contenido en el código de seguimiento, el remitente o el destinatario.
    pub q: Option<String>,
}

/// Cambio de estado de un envío.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionEstadoEnvio {
    #[schema(example = "recogido")]
    pub estado: String,
    /// Hasta 255 caracteres; obligatoria al abrir una incidencia.
    pub nota: Option<String>,
}

/// Paso que ve cualquiera.
#[derive(Debug, Serialize, ToSchema)]
pub struct PasoPublicoEnvioApi {
    pub estado: EstadoEnvioApi,
    pub momento: String,
}

/// Seguimiento público de un envío (RN-11).
#[derive(Debug, Serialize, ToSchema)]
pub struct SeguimientoEnvioApi {
    pub codigo_seguimiento: String,
    pub estado: EstadoEnvioApi,
    pub codigo_postal: String,
    pub localidad: String,
    pub fecha_estimada: Option<String>,
    pub pasos: Vec<PasoPublicoEnvioApi>,
}

impl From<SeguimientoEnvio> for SeguimientoEnvioApi {
    fn from(s: SeguimientoEnvio) -> Self {
        Self {
            codigo_seguimiento: s.codigo_seguimiento,
            estado: s.estado.into(),
            codigo_postal: s.codigo_postal,
            localidad: s.localidad,
            fecha_estimada: s.fecha_estimada.map(|f| f.to_string()),
            pasos: s
                .pasos
                .into_iter()
                .map(|(estado, momento)| PasoPublicoEnvioApi {
                    estado: estado.into(),
                    momento: instante(momento),
                })
                .collect(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Tipos de paquete que se pueden contratar, con su precio desde (público; RF-23)
/// **[PROPUESTA · RL2]**.
#[utoipa::path(
    get,
    path = "/api/v1/envios/tipos-paquete",
    tag = "envios",
    responses((status = 200, description = "Tipos de paquete de alta", body = [TipoPaqueteApi]))
)]
pub async fn tipos_paquete(
    State(estado): State<EstadoApp>,
) -> Result<Json<Vec<TipoPaqueteApi>>, ErrorApi> {
    let tipos = servicio(&estado).tipos_paquete().await?;
    Ok(Json(tipos.into_iter().map(Into::into).collect()))
}

/// Cotiza un envío a domicilio sin contratarlo (público; RL2 §3, RF-24, RF-28) **[PROVISIONAL ·
/// PI-15, PI-31]**.
#[utoipa::path(
    post,
    path = "/api/v1/envios/cotizacion",
    tag = "envios",
    request_body = PeticionCotizacionApi,
    responses(
        (status = 200, description = "Precio y fecha estimada", body = CotizacionApi),
        (status = 422, description = "Tipo, peso o código postal no válidos", body = crate::error::Problema),
        (status = 429, description = "Demasiadas consultas desde la misma IP", body = crate::error::Problema)
    )
)]
pub async fn cotizar(
    State(estado): State<EstadoApp>,
    Cuerpo(p): Cuerpo<PeticionCotizacionApi>,
) -> Result<Json<CotizacionApi>, ErrorApi> {
    let c = servicio(&estado)
        .cotizar(&PeticionCotizacion {
            tipo_paquete: &p.tipo_paquete,
            peso_g: p.peso_g,
            codigo_postal_origen: &p.codigo_postal_origen,
            codigo_postal_destino: &p.codigo_postal_destino,
            pais_destino: p.pais_destino.as_deref(),
        })
        .await?;
    Ok(Json(c.into()))
}

/// Contrata un envío a domicilio (permiso `envios.mis_envios_contratar`; RF-19, HU-87)
/// **[PROPUESTA · RL2]**. Queda pendiente de pago (pago simulado, **[PROVISIONAL] PI-112**).
#[utoipa::path(
    post,
    path = "/api/v1/envios/mis-envios",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionEnvioApi,
    responses(
        (status = 201, description = "Envío contratado", body = FichaEnvioApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "La cuenta no tiene ficha de cliente", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos", body = crate::error::Problema)
    )
)]
pub async fn contratar_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionEnvioApi>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let direccion_recogida_id = p
        .direccion_recogida_id
        .as_deref()
        .map(|t| {
            t.parse().map_err(|_| {
                ErrorApi(ErrorNucleo::validacion(
                    "direccion_recogida_id",
                    "no es una de tus direcciones",
                ))
            })
        })
        .transpose()?;
    let ficha = servicio(&estado)
        .contratar_envio(
            &actual.sesion.sujeto,
            &NuevoEnvioParticular {
                tipo_paquete: &p.tipo_paquete,
                peso_g: p.peso_g,
                direccion_recogida_id,
                recogida_nueva: p.recogida.as_ref().map(DireccionNuevaApi::datos),
                destinatario_nombre: &p.destinatario.nombre,
                destinatario_telefono: p.destinatario.telefono.as_deref(),
                destinatario_email: p.destinatario.email.as_deref(),
                destino: p.destino.datos(),
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(FichaEnvioApi::from(ficha))).into_response())
}

/// Envíos del cliente que ha iniciado sesión (permiso `envios.mis_envios_ver`; RF-26, RF-70).
#[utoipa::path(
    get,
    path = "/api/v1/envios/mis-envios",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaPagina),
    responses(
        (status = 200, description = "Sus envíos, del más reciente al más antiguo", body = PaginaEnvios),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn mis_envios(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaPagina>,
) -> Result<Json<PaginaEnvios>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .mis_envios(
            &actual.sesion.sujeto,
            c.pagina.unwrap_or(1),
            c.tam.unwrap_or(50),
        )
        .await?;
    Ok(Json(pagina(p)))
}

/// Ficha de un envío propio (permiso `envios.mis_envios_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/envios/mis-envios/{id}",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del envío")),
    responses(
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 200, description = "Ficha del envío", body = FichaEnvioApi),
        (status = 404, description = "No existe o no es suyo", body = crate::error::Problema)
    )
)]
pub async fn mi_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FichaEnvioApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let f = servicio(&estado)
        .mi_envio(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(f.into()))
}

/// Paga un envío propio con el pago simulado (**[PROVISIONAL] PI-112, RNF-18**: sin pasarela).
#[utoipa::path(
    post,
    path = "/api/v1/envios/mis-envios/{id}/pago",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del envío")),
    responses(
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 200, description = "Pagado", body = FichaEnvioApi),
        (status = 404, description = "No existe o no es suyo", body = crate::error::Problema),
        (status = 409, description = "Ya estaba pagado o está cancelado", body = crate::error::Problema)
    )
)]
pub async fn pagar_mi_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FichaEnvioApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let f = servicio(&estado)
        .pagar_mi_envio(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(f.into()))
}

/// Bandeja de envíos de Logística (permiso `envios.envios_ver`; HU-39).
#[utoipa::path(
    get,
    path = "/api/v1/envios/envios",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaEnvios),
    responses(
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 200, description = "Página de envíos", body = PaginaEnvios),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño o búsqueda fuera de rango", body = crate::error::Problema)
    )
)]
pub async fn listar_envios(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaEnvios>,
) -> Result<Json<PaginaEnvios>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .listar_envios(
            &actual.sesion.sujeto,
            &FiltroBandeja {
                etiqueta: c.etiqueta.map(Into::into),
                estado: c.estado.map(Into::into),
                q: c.q.as_deref(),
                pagina: c.pagina.unwrap_or(1),
                tam: c.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(pagina(p)))
}

/// Ficha de un envío para Logística (permiso `envios.envios_ver`; RF-25).
#[utoipa::path(
    get,
    path = "/api/v1/envios/envios/{id}",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del envío")),
    responses(
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 200, description = "Ficha", body = FichaEnvioApi),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FichaEnvioApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let f = servicio(&estado)
        .consultar_envio(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(f.into()))
}

/// Cambia el estado de un envío (permiso `envios.envios_modificar`) y avisa al cliente
/// (**[PROVISIONAL] PI-122**).
#[utoipa::path(
    post,
    path = "/api/v1/envios/envios/{id}/estado",
    tag = "envios",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del envío")),
    request_body = PeticionEstadoEnvio,
    responses(
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 200, description = "Ficha actualizada", body = FichaEnvioApi),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Transición no permitida", body = crate::error::Problema),
        (status = 422, description = "Estado inexistente o falta la nota", body = crate::error::Problema)
    )
)]
pub async fn cambiar_estado_envio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionEstadoEnvio>,
) -> Result<Json<FichaEnvioApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let cambio = servicio(&estado)
        .cambiar_estado_envio(
            &actual.sesion.sujeto,
            id_de(&id)?,
            &p.estado,
            p.nota.as_deref(),
        )
        .await?;
    notif::interfaz::anunciar(&estado.eventos, &cambio.avisados);
    Ok(Json(cambio.ficha.into()))
}

/// Seguimiento público de un envío por su código, sin sesión (RN-11). Sin datos personales.
#[utoipa::path(
    get,
    path = "/api/v1/envios/seguimiento-envio/{codigo_seguimiento}",
    tag = "envios",
    params(("codigo_seguimiento" = String, Path, description = "Código de seguimiento (`AMS-2026-000123`)")),
    responses(
        (status = 200, description = "Estado del envío", body = SeguimientoEnvioApi),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 429, description = "Demasiadas consultas desde la misma IP", body = crate::error::Problema)
    )
)]
pub async fn seguimiento_envio(
    State(estado): State<EstadoApp>,
    Path(codigo): Path<String>,
) -> Result<Json<SeguimientoEnvioApi>, ErrorApi> {
    let s = servicio(&estado).seguimiento_envio(&codigo).await?;
    Ok(Json(s.into()))
}

// ---------------------------------------------------------------------------------------------
// Tarifas (RF-24) [PROVISIONAL · PI-15]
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
    /// Desde este peso (sin incluir), en gramos.
    pub peso_desde_g: u32,
    /// Hasta este peso (incluido), en gramos; `null` sin límite.
    pub peso_hasta_g: Option<u32>,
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

fn fecha(campo: &str, texto: Option<&str>) -> Result<Option<chrono::NaiveDate>, ErrorApi> {
    texto
        .map(|t| {
            chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d")
                .map_err(|_| ErrorApi(ErrorNucleo::validacion(campo, "debe ser AAAA-MM-DD")))
        })
        .transpose()
}

/// Tramos de tarifa de envío (permiso `envios.tarifas_gestionar`; RF-24) [PROVISIONAL · PI-15].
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
/// con otro vigente del mismo tipo y modalidad [PROVISIONAL · PI-15].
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
