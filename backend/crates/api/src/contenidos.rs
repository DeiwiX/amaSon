//! Rutas de los textos e imágenes de la aplicación (RF-139, RF-140, RN-27; ADR-0012).
//!
//! **Propuesta** pendiente de acordar con frontend (ADR-0010). Dos partes:
//!
//! - **Lectura pública** (sin sesión, porque la pantalla de acceso y el seguimiento también los
//!   necesitan): `GET /contenidos` con los textos y las referencias de las imágenes de una o
//!   varias pantallas, con `ETag`; `GET /contenidos/imagenes/{clave}` con la imagen; y
//!   `POST /contenidos/fallos`, donde el cliente avisa de las claves que le faltan (RN-27).
//! - **Gestión** (sesión y permiso `ident.contenidos_gestionar`; reglas en
//!   [`ident::contenidos`]): listados para el editor, cambios con control de versión, historial
//!   y restauración. Solo existen si el módulo `ident` está activo.
//!
//! Las imágenes nuevas se suben con `PUT` y el fichero tal cual en el cuerpo, con su
//! `Content-Type` (`image/png`, `image/jpeg`, `image/webp` o `image/svg+xml`): así no hace falta
//! ninguna dependencia para formularios multiparte (RNF-03) y el navegador no puede enviarlo
//! desde otro sitio sin permiso previo (CSRF).

use std::collections::BTreeMap;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router, middleware};
use chrono::{DateTime, SecondsFormat, Utc};
use ident::contenidos::{CambioDeImagen, FichaImagen, FiltroContenidos, Historial, Texto};
use ident::roles::Paginacion;
use nucleo::ErrorNucleo;
use nucleo::contenidos::{self as cont, DatosImagen, TipoContenido};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::error::{ErrorApi, problema};
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual, servicio};
use crate::limite::{LimitesPeticiones, limitar};

/// Ruta de la API donde se sirven las imágenes.
const RUTA_IMAGENES: &str = "/api/v1/contenidos/imagenes";
/// Pantallas que se pueden pedir de una vez.
const MAX_PANTALLAS: usize = 30;
/// Claves que se pueden notificar de una vez en `POST /contenidos/fallos`.
const MAX_FALLOS: usize = 50;
/// Caracteres de la huella que van en la URL de cada imagen (`?v=`).
const LARGO_V: usize = 16;
/// Formatos que se aceptan al subir una imagen.
const TIPOS_IMAGEN: [&str; 4] = ["image/png", "image/jpeg", "image/webp", "image/svg+xml"];
/// Política de seguridad de las imágenes servidas: un SVG no puede ejecutar nada ni cargar
/// recursos aunque se abra directamente en el navegador.
const CSP_IMAGEN: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

/// Rutas de contenidos, relativas a `/api/v1/contenidos`. La gestión solo se monta si el
/// módulo de identidad está activo (necesita sesión y permisos).
pub fn rutas(con_gestion: bool, limites: &LimitesPeticiones) -> Router<EstadoApp> {
    // Los avisos de claves que faltan no piden sesión: llevan límite por IP (RN-27, QA-60).
    let limite_fallos = middleware::from_fn_with_state(limites.contenidos_fallos.clone(), limitar);
    let publicas = Router::new()
        .route("/", get(obtener_contenidos))
        .route("/fallos", post(registrar_fallos).layer(limite_fallos))
        .route("/imagenes/{clave}", get(obtener_imagen));
    if !con_gestion {
        return publicas;
    }
    publicas
        .route("/gestion/pantallas", get(listar_pantallas))
        .route("/gestion/textos", get(listar_textos))
        .route("/gestion/imagenes", get(listar_imagenes))
        .route("/textos/{clave}", put(modificar_texto))
        .route(
            "/imagenes/{clave}",
            put(sustituir_imagen).patch(cambiar_texto_alternativo),
        )
        .route("/{tipo}/{clave}/versiones", get(consultar_historial))
        .route(
            "/imagenes/{clave}/versiones/{numero}",
            get(obtener_imagen_de_version),
        )
        .route(
            "/{tipo}/{clave}/versiones/{numero}/restaurar",
            post(restaurar_version),
        )
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Idioma y pantallas que se piden.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaContenidos {
    /// Una o varias pantallas separadas por comas (`comun,acceso`). Sin ella, todas.
    pub pantalla: Option<String>,
    /// Idioma; por defecto, el del parámetro `contenidos.idioma_defecto` (`es`, PI-113).
    pub idioma: Option<String>,
}

/// Imagen dentro de [`Contenidos`].
#[derive(Debug, Serialize, ToSchema)]
pub struct ImagenPublica {
    /// Dirección de la imagen. Lleva la huella (`v=`), así que se puede guardar en caché
    /// indefinidamente: si la imagen cambia, cambia la dirección.
    #[schema(example = "/api/v1/contenidos/imagenes/comun.logotipo?idioma=es&v=20194142e2cb05d5")]
    pub url: String,
    /// SHA-256 de la imagen.
    pub huella: String,
    pub texto_alternativo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ancho: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alto: Option<u16>,
}

/// Textos e imágenes vigentes de una o varias pantallas, por clave `pantalla.elemento`.
#[derive(Debug, Serialize, ToSchema)]
pub struct Contenidos {
    #[schema(example = "es")]
    pub idioma: String,
    /// Clave → texto. Los marcadores `{nombre}` los sustituye el cliente.
    #[schema(example = json!({"acceso.titulo": "Entrar en amaSón", "acceso.boton_entrar": "Entrar"}))]
    pub textos: BTreeMap<String, String>,
    /// Clave → imagen.
    pub imagenes: BTreeMap<String, ImagenPublica>,
}

/// Idioma y huella de una imagen.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaImagen {
    pub idioma: Option<String>,
    /// Huella que trae la URL de [`Contenidos`]; si coincide, la respuesta se guarda en caché
    /// un año.
    pub v: Option<String>,
}

/// Claves que el cliente no ha podido mostrar.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionFallos {
    /// Pantalla donde ocurrió.
    #[schema(example = "acceso")]
    pub pantalla: Option<String>,
    /// Claves que faltaban (hasta 50).
    #[schema(example = json!(["acceso.boton_entrar"]))]
    pub claves: Vec<String>,
    /// `falta` (el servidor no la tiene) o `sin_conexion` (no respondió).
    #[schema(example = "falta")]
    pub motivo: Option<String>,
}

/// Idioma de un listado de gestión.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaIdioma {
    pub idioma: Option<String>,
}

/// Filtros de los listados de gestión.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaGestion {
    pub idioma: Option<String>,
    /// Una sola pantalla (`acceso`).
    pub pantalla: Option<String>,
    /// Texto que aparece en la clave o en el contenido (hasta 100 caracteres).
    pub buscar: Option<String>,
}

/// Pantalla con contenidos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PantallaContenidos {
    #[schema(example = "acceso")]
    pub pantalla: String,
    pub textos: i64,
    pub imagenes: i64,
}

/// Pantallas con contenidos.
#[derive(Debug, Serialize, ToSchema)]
pub struct ListaPantallas {
    pub idioma: String,
    pub datos: Vec<PantallaContenidos>,
}

/// Texto con todo lo que necesita el editor.
#[derive(Debug, Serialize, ToSchema)]
pub struct TextoContenido {
    #[schema(example = "acceso.boton_entrar")]
    pub clave: String,
    pub idioma: String,
    pub pantalla: String,
    pub valor: String,
    /// `plano` o `markdown`.
    pub formato: String,
    /// Caracteres que caben en la pantalla; no se envía si no hay límite.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub longitud_max: Option<u16>,
    /// Dónde aparece y para qué sirve.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
    /// Marcadores `{nombre}` que el texto debe conservar.
    pub marcadores: Vec<String>,
    /// Versión vigente: se devuelve al guardar para detectar ediciones a la vez.
    pub version: u32,
    /// Último cambio (UTC, ISO 8601); no se envía si conserva el texto inicial.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actualizado_en: Option<String>,
    /// Usuario del último cambio, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actualizado_por: Option<String>,
}

impl From<Texto> for TextoContenido {
    fn from(t: Texto) -> Self {
        Self {
            marcadores: cont::marcadores(&t.valor).into_iter().collect(),
            clave: t.clave,
            idioma: t.idioma,
            pantalla: t.pantalla,
            valor: t.valor,
            formato: t.formato,
            longitud_max: t.longitud_max,
            descripcion: t.descripcion,
            version: t.version,
            actualizado_en: t.actualizado_en.map(fecha),
            actualizado_por: t.actualizado_por.map(|u| u.to_string()),
        }
    }
}

/// Ficha de una imagen para el editor.
#[derive(Debug, Serialize, ToSchema)]
pub struct ImagenContenido {
    #[schema(example = "comun.logotipo")]
    pub clave: String,
    pub idioma: String,
    pub pantalla: String,
    /// Dirección de la imagen vigente.
    pub url: String,
    pub tipo_mime: String,
    pub tamano_bytes: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ancho: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alto: Option<u16>,
    pub huella: String,
    pub texto_alternativo: String,
    /// Dónde aparece y medidas recomendadas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
    pub version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actualizado_en: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actualizado_por: Option<String>,
}

impl From<FichaImagen> for ImagenContenido {
    fn from(i: FichaImagen) -> Self {
        Self {
            url: url_imagen(&i.clave, &i.idioma, &i.huella),
            clave: i.clave,
            idioma: i.idioma,
            pantalla: i.pantalla,
            tipo_mime: i.tipo_mime,
            tamano_bytes: i.tamano_bytes,
            ancho: i.ancho,
            alto: i.alto,
            huella: i.huella,
            texto_alternativo: i.texto_alternativo,
            descripcion: i.descripcion,
            version: i.version,
            actualizado_en: i.actualizado_en.map(fecha),
            actualizado_por: i.actualizado_por.map(|u| u.to_string()),
        }
    }
}

/// Textos para el editor.
#[derive(Debug, Serialize, ToSchema)]
pub struct ListaTextos {
    pub datos: Vec<TextoContenido>,
}

/// Imágenes para el editor.
#[derive(Debug, Serialize, ToSchema)]
pub struct ListaImagenes {
    pub datos: Vec<ImagenContenido>,
}

/// Texto nuevo.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionModificarTexto {
    /// Por defecto, el idioma por defecto.
    pub idioma: Option<String>,
    /// Debe conservar los marcadores `{nombre}` y caber en `longitud_max`.
    pub valor: String,
    /// Versión que se editó; si ya no es la vigente, 409.
    pub version: u32,
    /// Motivo del cambio (opcional, hasta 255 caracteres).
    pub motivo: Option<String>,
}

/// Datos de la imagen que acompañan al fichero en `PUT /contenidos/imagenes/{clave}`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaSustituir {
    pub idioma: Option<String>,
    /// Versión que se editó; si ya no es la vigente, 409.
    pub version: u32,
    /// Texto alternativo nuevo; si no se envía, se conserva el que tenía.
    pub texto_alternativo: Option<String>,
    pub motivo: Option<String>,
}

/// Texto alternativo nuevo de una imagen.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionTextoAlternativo {
    pub idioma: Option<String>,
    pub texto_alternativo: String,
    pub version: u32,
    pub motivo: Option<String>,
}

/// Página e idioma del historial.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaHistorial {
    pub idioma: Option<String>,
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
}

/// Versión anterior de un texto o una imagen.
#[derive(Debug, Serialize, ToSchema)]
pub struct VersionContenido {
    pub version: u32,
    /// Texto de esa versión (solo textos).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub valor: Option<String>,
    /// Dirección para ver la imagen de esa versión (solo imágenes; necesita el permiso).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tipo_mime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub huella: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tamano_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texto_alternativo: Option<String>,
    /// Cuándo dejó de estar vigente (UTC, ISO 8601).
    pub sustituida_en: String,
    /// Quién la sustituyó, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sustituida_por: Option<String>,
    /// Motivo del cambio que la sustituyó.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo: Option<String>,
}

/// Página de versiones anteriores.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaVersiones {
    pub datos: Vec<VersionContenido>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Historial de un contenido.
#[derive(Debug, Serialize, ToSchema)]
pub struct HistorialContenido {
    pub clave: String,
    pub idioma: String,
    pub version_vigente: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actualizado_en: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actualizado_por: Option<String>,
    /// De la más reciente a la más antigua.
    pub anteriores: PaginaVersiones,
}

/// Versión que se vuelve a poner.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionRestaurar {
    pub idioma: Option<String>,
    /// Versión vigente que se ve en el editor; si ya no lo es, 409.
    pub version: u32,
    /// Por defecto, «Restaurada la versión N».
    pub motivo: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Utilidades
// ---------------------------------------------------------------------------------------------

fn fecha(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn url_imagen(clave: &str, idioma: &str, huella: &str) -> String {
    let v = huella.get(..LARGO_V).unwrap_or(huella);
    format!("{RUTA_IMAGENES}/{clave}?idioma={idioma}&v={v}")
}

fn tipo_de_ruta(tipo: &str) -> Result<TipoContenido, ErrorApi> {
    match tipo {
        "textos" => Ok(TipoContenido::Texto),
        "imagenes" => Ok(TipoContenido::Imagen),
        _ => Err(ErrorApi(ErrorNucleo::NoEncontrado("ruta".into()))),
    }
}

/// Indica si el `Content-Type` de la petición es uno de los formatos de imagen admitidos.
pub(crate) fn tipo_de_imagen_admitido(cabeceras: &HeaderMap) -> bool {
    cabeceras
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|v| {
            v.split(';')
                .next()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase()
        })
        .is_some_and(|t| TIPOS_IMAGEN.contains(&t.as_str()))
}

/// Indica si `If-None-Match` contiene la etiqueta (o `*`).
fn coincide_etag(cabeceras: &HeaderMap, etiqueta: &str) -> bool {
    cabeceras
        .get_all(header::IF_NONE_MATCH)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .map(|e| e.trim().trim_start_matches("W/"))
        .any(|e| e == etiqueta || e == "*")
}

fn cabecera(valor: &str) -> HeaderValue {
    HeaderValue::from_str(valor).unwrap_or_else(|_| HeaderValue::from_static(""))
}

/// Responde con una imagen, o con 304 si el cliente ya la tiene.
pub(crate) fn responder_imagen(
    cabeceras: &HeaderMap,
    imagen: DatosImagen,
    cache: &'static str,
) -> Response {
    let etiqueta = format!("\"{}\"", imagen.huella);
    let mut respuesta = if coincide_etag(cabeceras, &etiqueta) {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        let mut r = imagen.datos.into_response();
        r.headers_mut()
            .insert(header::CONTENT_TYPE, cabecera(&imagen.tipo_mime));
        r
    };
    let h = respuesta.headers_mut();
    h.insert(header::ETAG, cabecera(&etiqueta));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP_IMAGEN),
    );
    respuesta
}

fn lista_pantallas(texto: Option<&str>) -> Result<Vec<String>, ErrorApi> {
    let pantallas: Vec<String> = texto
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect();
    if pantallas.len() > MAX_PANTALLAS {
        return Err(ErrorApi(ErrorNucleo::validacion(
            "pantalla",
            format!("se pueden pedir hasta {MAX_PANTALLAS} pantallas a la vez"),
        )));
    }
    for p in &pantallas {
        cont::validar_clave("pantalla", p, false)?;
    }
    Ok(pantallas)
}

async fn idioma_publico(
    conexion: &mut sqlx::MySqlConnection,
    idioma: Option<&str>,
) -> Result<String, ErrorApi> {
    match idioma.map(str::trim).filter(|i| !i.is_empty()) {
        Some(i) => {
            cont::validar_idioma(i)?;
            Ok(i.to_string())
        }
        None => Ok(cont::idioma_por_defecto(conexion).await?),
    }
}

fn historial_api(h: Historial, tipo: TipoContenido) -> HistorialContenido {
    let clave = h.clave.clone();
    let idioma = h.idioma.clone();
    HistorialContenido {
        anteriores: PaginaVersiones {
            datos: h
                .anteriores
                .datos
                .into_iter()
                .map(|v| VersionContenido {
                    url: (tipo == TipoContenido::Imagen).then(|| {
                        format!(
                            "{RUTA_IMAGENES}/{clave}/versiones/{}?idioma={idioma}",
                            v.version
                        )
                    }),
                    version: v.version,
                    valor: v.valor,
                    tipo_mime: v.tipo_mime,
                    huella: v.huella,
                    tamano_bytes: v.tamano_bytes,
                    texto_alternativo: v.texto_alternativo,
                    sustituida_en: fecha(v.sustituida_en),
                    sustituida_por: v.sustituida_por.map(|u| u.to_string()),
                    motivo: v.motivo,
                })
                .collect(),
            pagina: h.anteriores.pagina,
            tam: h.anteriores.tam,
            total: h.anteriores.total,
        },
        clave: h.clave,
        idioma: h.idioma,
        version_vigente: h.version_vigente,
        actualizado_en: h.actualizado_en.map(fecha),
        actualizado_por: h.actualizado_por.map(|u| u.to_string()),
    }
}

// ---------------------------------------------------------------------------------------------
// Lectura pública
// ---------------------------------------------------------------------------------------------

/// Textos e imágenes vigentes de una o varias pantallas (RF-139, RN-27).
///
/// Público (sin sesión). Responde con `ETag`: si el cliente envía `If-None-Match` con la misma
/// huella, la respuesta es 304 sin cuerpo (RNF-03). Una pantalla sin contenidos devuelve listas
/// vacías, no un error: el cliente usa su copia de respaldo y lo avisa en
/// `POST /api/v1/contenidos/fallos`.
#[utoipa::path(
    get,
    path = "/api/v1/contenidos",
    tag = "contenidos",
    params(ConsultaContenidos),
    responses(
        (status = 200, description = "Contenidos, con cabecera ETag", body = Contenidos),
        (status = 304, description = "Sin cambios desde la huella de If-None-Match"),
        (status = 422, description = "Pantalla o idioma no válidos", body = crate::error::Problema)
    )
)]
pub async fn obtener_contenidos(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    Consulta(consulta): Consulta<ConsultaContenidos>,
) -> Result<Response, ErrorApi> {
    let pantallas = lista_pantallas(consulta.pantalla.as_deref())?;
    let mut conexion = estado.pool.acquire().await.map_err(ErrorNucleo::from)?;
    let idioma = idioma_publico(&mut conexion, consulta.idioma.as_deref()).await?;
    let paquete = cont::paquete(&mut conexion, &pantallas, &idioma).await?;
    let etiqueta = format!("\"{}\"", paquete.huella);
    let mut respuesta = if coincide_etag(&cabeceras, &etiqueta) {
        StatusCode::NOT_MODIFIED.into_response()
    } else {
        Json(Contenidos {
            idioma: paquete.idioma.clone(),
            textos: paquete.textos.into_iter().collect(),
            imagenes: paquete
                .imagenes
                .into_iter()
                .map(|i| {
                    let publica = ImagenPublica {
                        url: url_imagen(&i.clave, &paquete.idioma, &i.huella),
                        huella: i.huella,
                        texto_alternativo: i.texto_alternativo,
                        ancho: i.ancho,
                        alto: i.alto,
                    };
                    (i.clave, publica)
                })
                .collect(),
        })
        .into_response()
    };
    let h = respuesta.headers_mut();
    h.insert(header::ETAG, cabecera(&etiqueta));
    // Se guarda, pero se pregunta siempre si ha cambiado: un cambio se ve al momento (PI-115).
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    Ok(respuesta)
}

/// Imagen vigente de la aplicación (RF-139).
///
/// Público. Con `v` igual al principio de la huella (como en la URL de `GET /contenidos`) se
/// guarda en caché un año; sin él, se revalida con `ETag`. Se sirve con una política de
/// seguridad que impide que un SVG ejecute nada.
#[utoipa::path(
    get,
    path = "/api/v1/contenidos/imagenes/{clave}",
    tag = "contenidos",
    params(("clave" = String, Path, description = "Clave de la imagen", example = "comun.logotipo"), ConsultaImagen),
    responses(
        (status = 200, description = "La imagen", content_type = "image/*", body = Vec<u8>),
        (status = 304, description = "Sin cambios"),
        (status = 404, description = "No hay imagen con esa clave", body = crate::error::Problema)
    )
)]
pub async fn obtener_imagen(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    Path(clave): Path<String>,
    Consulta(consulta): Consulta<ConsultaImagen>,
) -> Result<Response, ErrorApi> {
    let no_encontrada = || ErrorApi(ErrorNucleo::NoEncontrado("imagen".into()));
    if cont::validar_clave("clave", &clave, true).is_err() {
        return Err(no_encontrada());
    }
    let mut conexion = estado.pool.acquire().await.map_err(ErrorNucleo::from)?;
    let idioma = idioma_publico(&mut conexion, consulta.idioma.as_deref()).await?;
    let Some(imagen) = cont::datos_imagen(&mut conexion, &clave, &idioma).await? else {
        tracing::warn!(%clave, %idioma, "imagen de contenido pedida y no encontrada (RN-27)");
        return Err(no_encontrada());
    };
    let fija = consulta
        .v
        .as_deref()
        .is_some_and(|v| v.len() >= LARGO_V && imagen.huella.starts_with(v));
    let cache = if fija {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    Ok(responder_imagen(&cabeceras, imagen, cache))
}

/// Avisa de contenidos que el cliente no ha podido mostrar y ha sustituido por su copia de
/// respaldo (RN-27).
///
/// Público, porque puede pasar en la pantalla de acceso. Solo se apunta en el registro del
/// servidor (nivel `warn`), no en la base de datos, para que nadie pueda llenarla desde fuera.
/// Tiene límite de avisos por minuto e IP (`AMASON_LIMITE_CONTENIDOS_FALLOS_MINUTO`, QA-60)
/// [PROVISIONAL]: pasado el límite responde 429 con `Retry-After`.
#[utoipa::path(
    post,
    path = "/api/v1/contenidos/fallos",
    tag = "contenidos",
    request_body = PeticionFallos,
    responses(
        (status = 204, description = "Apuntado"),
        (status = 422, description = "Claves no válidas o demasiadas", body = crate::error::Problema),
        (status = 429, description = "Demasiados avisos seguidos desde la misma IP", body = crate::error::Problema)
    )
)]
pub async fn registrar_fallos(
    Cuerpo(peticion): Cuerpo<PeticionFallos>,
) -> Result<StatusCode, ErrorApi> {
    if peticion.claves.is_empty() || peticion.claves.len() > MAX_FALLOS {
        return Err(ErrorApi(ErrorNucleo::validacion(
            "claves",
            format!("envía entre 1 y {MAX_FALLOS} claves"),
        )));
    }
    for c in &peticion.claves {
        cont::validar_clave("claves", c, true)?;
    }
    if let Some(p) = &peticion.pantalla {
        cont::validar_clave("pantalla", p, false)?;
    }
    let motivo = match peticion.motivo.as_deref() {
        None | Some("falta") => "falta",
        Some("sin_conexion") => "sin_conexion",
        Some(_) => {
            return Err(ErrorApi(ErrorNucleo::validacion(
                "motivo",
                "debe ser «falta» o «sin_conexion»",
            )));
        }
    };
    tracing::warn!(
        pantalla = peticion.pantalla.as_deref().unwrap_or("-"),
        claves = %peticion.claves.join(","),
        motivo,
        "el cliente ha usado la copia de respaldo de contenidos (RN-27)"
    );
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Gestión
// ---------------------------------------------------------------------------------------------

/// Pantallas con contenidos y cuántos textos e imágenes tiene cada una (permiso
/// `ident.contenidos_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/contenidos/gestion/pantallas",
    tag = "contenidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaIdioma),
    responses(
        (status = 200, description = "Pantallas, por orden alfabético", body = ListaPantallas),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn listar_pantallas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaIdioma>,
) -> Result<Json<ListaPantallas>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (idioma, pantallas) = servicio(&estado)
        .listar_pantallas_de_contenidos(&actual.sesion.sujeto, consulta.idioma.as_deref())
        .await?;
    Ok(Json(ListaPantallas {
        idioma,
        datos: pantallas
            .into_iter()
            .map(|p| PantallaContenidos {
                pantalla: p.pantalla,
                textos: p.textos,
                imagenes: p.imagenes,
            })
            .collect(),
    }))
}

fn filtro(c: ConsultaGestion) -> FiltroContenidos {
    FiltroContenidos {
        idioma: c.idioma,
        pantalla: c.pantalla,
        buscar: c.buscar,
    }
}

/// Textos para el editor, con su longitud máxima, sus marcadores y su versión (permiso
/// `ident.contenidos_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/contenidos/gestion/textos",
    tag = "contenidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaGestion),
    responses(
        (status = 200, description = "Textos, por pantalla y clave", body = ListaTextos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Filtro no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_textos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaGestion>,
) -> Result<Json<ListaTextos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let textos = servicio(&estado)
        .listar_textos(&actual.sesion.sujeto, &filtro(consulta))
        .await?;
    Ok(Json(ListaTextos {
        datos: textos.into_iter().map(Into::into).collect(),
    }))
}

/// Fichas de las imágenes para el editor (permiso `ident.contenidos_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/contenidos/gestion/imagenes",
    tag = "contenidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaGestion),
    responses(
        (status = 200, description = "Imágenes, por pantalla y clave", body = ListaImagenes),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Filtro no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_imagenes(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaGestion>,
) -> Result<Json<ListaImagenes>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let imagenes = servicio(&estado)
        .listar_imagenes(&actual.sesion.sujeto, &filtro(consulta))
        .await?;
    Ok(Json(ListaImagenes {
        datos: imagenes.into_iter().map(Into::into).collect(),
    }))
}

/// Cambia un texto (RF-140; permiso `ident.contenidos_gestionar`).
///
/// Se publica al guardarlo, guarda la versión anterior y queda en la auditoría. Debe conservar
/// los marcadores `{nombre}` y caber en `longitud_max`. Si el valor no cambia, no se crea versión.
#[utoipa::path(
    put,
    path = "/api/v1/contenidos/textos/{clave}",
    tag = "contenidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("clave" = String, Path, description = "Clave del texto", example = "acceso.boton_entrar")),
    request_body = PeticionModificarTexto,
    responses(
        (status = 200, description = "Texto como queda", body = TextoContenido),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No hay texto con esa clave", body = crate::error::Problema),
        (status = 409, description = "Otra persona lo cambió antes (version ya no es la vigente)", body = crate::error::Problema),
        (status = 422, description = "Vacío, demasiado largo o sin los marcadores", body = crate::error::Problema)
    )
)]
pub async fn modificar_texto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(clave): Path<String>,
    Cuerpo(p): Cuerpo<PeticionModificarTexto>,
) -> Result<Json<TextoContenido>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let texto = servicio(&estado)
        .modificar_texto(
            &actual.sesion.sujeto,
            &clave,
            p.idioma.as_deref(),
            &p.valor,
            p.version,
            p.motivo.as_deref(),
        )
        .await?;
    Ok(Json(texto.into()))
}

/// Sustituye una imagen (RF-140; permiso `ident.contenidos_gestionar`).
///
/// El cuerpo es el fichero tal cual, con `Content-Type` `image/png`, `image/jpeg`, `image/webp`
/// o `image/svg+xml`. El formato se comprueba por el contenido; el tamaño máximo lo marca el
/// parámetro `contenidos.imagen_max_bytes` (2 MB). Los SVG con guiones o eventos se rechazan.
#[utoipa::path(
    put,
    path = "/api/v1/contenidos/imagenes/{clave}",
    tag = "contenidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("clave" = String, Path, description = "Clave de la imagen", example = "comun.logotipo"), ConsultaSustituir),
    request_body(content = Vec<u8>, content_type = "image/*", description = "El fichero de la imagen"),
    responses(
        (status = 200, description = "Ficha como queda", body = ImagenContenido),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No hay imagen con esa clave", body = crate::error::Problema),
        (status = 409, description = "Otra persona la cambió antes", body = crate::error::Problema),
        (status = 413, description = "Supera el límite de la petición (10 MB)", body = crate::error::Problema),
        (status = 415, description = "Content-Type no admitido", body = crate::error::Problema),
        (status = 422, description = "No es una imagen válida o pesa más del máximo", body = crate::error::Problema)
    )
)]
pub async fn sustituir_imagen(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(clave): Path<String>,
    Consulta(consulta): Consulta<ConsultaSustituir>,
    cabeceras: HeaderMap,
    cuerpo: Bytes,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    if !tipo_de_imagen_admitido(&cabeceras) {
        return Ok(problema(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "tipo_no_admitido",
            "Envía el fichero con Content-Type image/png, image/jpeg, image/webp o image/svg+xml",
            None,
        ));
    }
    let ficha = servicio(&estado)
        .modificar_imagen(
            &actual.sesion.sujeto,
            &clave,
            consulta.idioma.as_deref(),
            CambioDeImagen {
                datos: Some(cuerpo.to_vec()),
                texto_alternativo: consulta.texto_alternativo,
            },
            consulta.version,
            consulta.motivo.as_deref(),
        )
        .await?;
    Ok(Json(ImagenContenido::from(ficha)).into_response())
}

/// Cambia solo el texto alternativo de una imagen (RF-140; permiso
/// `ident.contenidos_gestionar`). Crea una versión nueva con el mismo fichero.
#[utoipa::path(
    patch,
    path = "/api/v1/contenidos/imagenes/{clave}",
    tag = "contenidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("clave" = String, Path, description = "Clave de la imagen")),
    request_body = PeticionTextoAlternativo,
    responses(
        (status = 200, description = "Ficha como queda", body = ImagenContenido),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No hay imagen con esa clave", body = crate::error::Problema),
        (status = 409, description = "Otra persona la cambió antes", body = crate::error::Problema),
        (status = 422, description = "Texto alternativo vacío o demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn cambiar_texto_alternativo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(clave): Path<String>,
    Cuerpo(p): Cuerpo<PeticionTextoAlternativo>,
) -> Result<Json<ImagenContenido>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let ficha = servicio(&estado)
        .modificar_imagen(
            &actual.sesion.sujeto,
            &clave,
            p.idioma.as_deref(),
            CambioDeImagen {
                datos: None,
                texto_alternativo: Some(p.texto_alternativo),
            },
            p.version,
            p.motivo.as_deref(),
        )
        .await?;
    Ok(Json(ficha.into()))
}

/// Historial de un texto o una imagen: la versión vigente y las anteriores, con fecha, autor y
/// motivo (RF-140, RNF-08; permiso `ident.contenidos_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/contenidos/{tipo}/{clave}/versiones",
    tag = "contenidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("tipo" = String, Path, description = "`textos` o `imagenes`"),
        ("clave" = String, Path, description = "Clave del contenido"),
        ConsultaHistorial
    ),
    responses(
        (status = 200, description = "Historial", body = HistorialContenido),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe el contenido", body = crate::error::Problema)
    )
)]
pub async fn consultar_historial(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((tipo, clave)): Path<(String, String)>,
    Consulta(c): Consulta<ConsultaHistorial>,
) -> Result<Json<HistorialContenido>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let tipo = tipo_de_ruta(&tipo)?;
    let defecto = Paginacion::default();
    let historial = servicio(&estado)
        .historial_de_contenido(
            &actual.sesion.sujeto,
            tipo,
            &clave,
            c.idioma.as_deref(),
            Paginacion {
                pagina: c.pagina.unwrap_or(defecto.pagina),
                tam: c.tam.unwrap_or(defecto.tam),
            },
        )
        .await?;
    Ok(Json(historial_api(historial, tipo)))
}

/// Imagen de una versión anterior, para verla antes de restaurarla (permiso
/// `ident.contenidos_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/contenidos/imagenes/{clave}/versiones/{numero}",
    tag = "contenidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("clave" = String, Path, description = "Clave de la imagen"),
        ("numero" = u32, Path, description = "Número de versión"),
        ConsultaIdioma
    ),
    responses(
        (status = 200, description = "La imagen de esa versión", content_type = "image/*", body = Vec<u8>),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe esa versión", body = crate::error::Problema)
    )
)]
pub async fn obtener_imagen_de_version(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    cabeceras: HeaderMap,
    Path((clave, numero)): Path<(String, String)>,
    Consulta(c): Consulta<ConsultaIdioma>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let numero: u32 = numero
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("versión".into())))?;
    let imagen = servicio(&estado)
        .imagen_de_version(&actual.sesion.sujeto, &clave, c.idioma.as_deref(), numero)
        .await?;
    Ok(responder_imagen(&cabeceras, imagen, "private, no-cache"))
}

/// Vuelve a poner una versión anterior de un texto o una imagen (RF-140, RNF-08; permiso
/// `ident.contenidos_gestionar`).
///
/// Es un cambio más: crea una versión nueva con el contenido de la antigua y queda en la
/// auditoría. Un texto antiguo debe cumplir las reglas de hoy (longitud y marcadores).
#[utoipa::path(
    post,
    path = "/api/v1/contenidos/{tipo}/{clave}/versiones/{numero}/restaurar",
    tag = "contenidos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("tipo" = String, Path, description = "`textos` o `imagenes`"),
        ("clave" = String, Path, description = "Clave del contenido"),
        ("numero" = u32, Path, description = "Versión que se vuelve a poner")
    ),
    request_body = PeticionRestaurar,
    responses(
        (status = 200, description = "Contenido como queda: TextoContenido o ImagenContenido según el tipo", body = TextoContenido),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe el contenido o esa versión", body = crate::error::Problema),
        (status = 409, description = "Otra persona lo cambió antes", body = crate::error::Problema),
        (status = 422, description = "La versión antigua no cumple las reglas de hoy", body = crate::error::Problema)
    )
)]
pub async fn restaurar_version(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((tipo, clave, numero)): Path<(String, String, String)>,
    Cuerpo(p): Cuerpo<PeticionRestaurar>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let tipo = tipo_de_ruta(&tipo)?;
    let numero: u32 = numero
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado("versión".into())))?;
    let s = servicio(&estado);
    let sujeto = &actual.sesion.sujeto;
    let idioma = p.idioma.as_deref();
    let motivo = p.motivo.as_deref();
    Ok(match tipo {
        TipoContenido::Texto => {
            let t = s
                .restaurar_texto(sujeto, &clave, idioma, numero, p.version, motivo)
                .await?;
            Json(TextoContenido::from(t)).into_response()
        }
        TipoContenido::Imagen => {
            let i = s
                .restaurar_imagen(sujeto, &clave, idioma, numero, p.version, motivo)
                .await?;
            Json(ImagenContenido::from(i)).into_response()
        }
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn etiquetas_y_direcciones() {
        let mut h = HeaderMap::new();
        h.insert(
            header::IF_NONE_MATCH,
            HeaderValue::from_static("W/\"abc\", \"def\""),
        );
        assert!(coincide_etag(&h, "\"abc\""));
        assert!(coincide_etag(&h, "\"def\""));
        assert!(!coincide_etag(&h, "\"xyz\""));
        assert_eq!(
            url_imagen("comun.logotipo", "es", &"a".repeat(64)),
            "/api/v1/contenidos/imagenes/comun.logotipo?idioma=es&v=aaaaaaaaaaaaaaaa"
        );
    }

    #[test]
    fn lista_de_pantallas() {
        assert_eq!(
            lista_pantallas(Some(" comun, acceso ,")).ok(),
            Some(vec!["comun".to_string(), "acceso".to_string()])
        );
        assert_eq!(lista_pantallas(None).ok(), Some(vec![]));
        assert!(lista_pantallas(Some("Acceso")).is_err());
        let muchas = vec!["a"; MAX_PANTALLAS + 1].join(",");
        assert!(lista_pantallas(Some(&muchas)).is_err());
    }
}
