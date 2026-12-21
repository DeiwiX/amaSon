//! Rutas HTTP de la zona de documentos de cada cliente (RF-150, RN-28), dentro de
//! `/api/v1/docs`. Solo existen si están activos `docs` y `terceros`.
//!
//! - `/mi-zona…`: el cliente con cuenta del portal sube sus archivos a la parte pública de su
//!   zona, ve los suyos y los cambia o los borra durante 30 minutos (permiso
//!   `docs.mi_zona_usar`).
//! - `/clientes/{id}/zona`: la gente de amaSón abre (y crea si falta) la zona de un cliente para
//!   llegar a ella en la gestión documental (RF-149).
//!
//! La ficha del cliente es del módulo terceros, que depende de docs: aquí se busca con su
//! interfaz y se pasa a los casos de uso de [`docs::zonas`].

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::handler::Handler;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use docs::zonas::{ArchivoDeZona, ClienteDeZona, FacturaDeZona, MiZona, Zona};
use ident::permisos::Sujeto;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use terceros::interfaz::ClienteBreve;
use utoipa::{IntoParams, ToSchema};

use crate::docs::{
    Creado, Fichero, LIMITE_SUBIDA, contenido, disposicion, fecha, id_de, id_en, servicio, tipo_de,
};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};

/// Rutas de las zonas, relativas a `/api/v1/docs`.
pub fn rutas() -> Router<EstadoApp> {
    let subidas = DefaultBodyLimit::max(LIMITE_SUBIDA);
    Router::new()
        .route("/mi-zona", get(consultar_mi_zona))
        .route("/mi-zona/archivos", post(subir_a_mi_zona.layer(subidas)))
        .route(
            "/mi-zona/archivos/{id}",
            axum::routing::patch(renombrar_en_mi_zona).delete(borrar_de_mi_zona),
        )
        .route(
            "/mi-zona/archivos/{id}/contenido",
            get(descargar_de_mi_zona).put(sustituir_en_mi_zona.layer(subidas)),
        )
        .route("/clientes/{id}/zona", post(abrir_zona_de_cliente))
}

/// Ficha de cliente vinculada a la cuenta de quien llama; sin ella no tiene zona.
async fn cliente_del_actor(estado: &EstadoApp, actor: &Sujeto) -> Result<ClienteBreve, ErrorApi> {
    servicio(estado).puede_usar_mi_zona(actor).await?;
    let mut conexion = estado.pool.acquire().await.map_err(ErrorNucleo::from)?;
    terceros::interfaz::cliente_de_usuario(&mut conexion, actor.usuario_id)
        .await?
        .ok_or_else(|| {
            ErrorApi(ErrorNucleo::NoEncontrado(
                "ficha de cliente vinculada a tu cuenta".into(),
            ))
        })
}

fn de_zona(c: &ClienteBreve) -> ClienteDeZona<'_> {
    ClienteDeZona {
        id: c.id,
        codigo: &c.codigo,
        nombre: &c.nombre,
    }
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Carpeta de la parte pública a la que el cliente puede subir.
#[derive(Debug, Serialize, ToSchema)]
pub struct CarpetaDeZonaApi {
    pub id: String,
    #[schema(example = "Facturas")]
    pub nombre: String,
    /// Sin ella, es la propia parte pública.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carpeta_padre_id: Option<String>,
}

/// Archivo que el cliente ha subido a su zona.
#[derive(Debug, Serialize, ToSchema)]
pub struct ArchivoDeZonaApi {
    pub id: String,
    #[schema(example = "Factura transporte.pdf")]
    pub nombre: String,
    pub carpeta_id: String,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
    pub version_actual: u32,
    pub creado_en: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actualizado_en: Option<String>,
    /// Hasta cuándo lo puede cambiar o borrar él mismo (RN-28). Después, solo un responsable de
    /// amaSón.
    pub cambiable_hasta: String,
}

impl From<ArchivoDeZona> for ArchivoDeZonaApi {
    fn from(a: ArchivoDeZona) -> Self {
        Self {
            id: a.id.to_string(),
            nombre: a.nombre,
            carpeta_id: a.carpeta_id.to_string(),
            tipo_mime: a.tipo_mime,
            tamano_bytes: a.tamano_bytes,
            version_actual: a.version_actual,
            creado_en: fecha(a.creado_en),
            actualizado_en: a.actualizado_en.map(fecha),
            cambiable_hasta: fecha(a.cambiable_hasta),
        }
    }
}

/// Factura del cliente en su carpeta «Facturas»: solo se consulta y se descarga.
#[derive(Debug, Serialize, ToSchema)]
pub struct FacturaDeZonaApi {
    pub id: String,
    #[schema(example = "factura-A2026-000007.pdf")]
    pub nombre: String,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
    /// Cuándo se guardó.
    pub creado_en: String,
}

impl From<FacturaDeZona> for FacturaDeZonaApi {
    fn from(f: FacturaDeZona) -> Self {
        Self {
            id: f.id.to_string(),
            nombre: f.nombre,
            tipo_mime: f.tipo_mime,
            tamano_bytes: f.tamano_bytes,
            creado_en: fecha(f.creado_en),
        }
    }
}

/// Lo que el cliente ve de su zona (RF-150).
#[derive(Debug, Serialize, ToSchema)]
pub struct MiZonaApi {
    /// La parte pública, donde se sube por defecto.
    pub publica_id: String,
    /// La parte pública y sus subcarpetas, preparadas por amaSón.
    pub carpetas: Vec<CarpetaDeZonaApi>,
    /// Solo lo que ha subido él, del más reciente al más antiguo.
    pub archivos: Vec<ArchivoDeZonaApi>,
    /// Minutos que tiene para cambiar o borrar lo que sube (RN-28).
    #[schema(example = 30)]
    pub minutos_para_cambiar: i64,
    /// Su carpeta «Facturas», que se crea con su primera compra; sin ella, aún no ha comprado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub facturas_id: Option<String>,
    /// Sus facturas, de la más reciente a la más antigua. Se descargan con la misma ruta que
    /// sus archivos, pero no se cambian ni se borran.
    pub facturas: Vec<FacturaDeZonaApi>,
}

impl From<MiZona> for MiZonaApi {
    fn from(z: MiZona) -> Self {
        Self {
            publica_id: z.publica_id.to_string(),
            carpetas: z
                .carpetas
                .into_iter()
                .map(|c| CarpetaDeZonaApi {
                    id: c.id.to_string(),
                    nombre: c.nombre,
                    carpeta_padre_id: c.carpeta_padre_id.map(|i| i.to_string()),
                })
                .collect(),
            archivos: z.archivos.into_iter().map(Into::into).collect(),
            minutos_para_cambiar: z.minutos_para_cambiar,
            facturas_id: z.facturas_id.map(|i| i.to_string()),
            facturas: z.facturas.into_iter().map(Into::into).collect(),
        }
    }
}

/// Carpetas de la zona de un cliente, para abrirlas en la gestión documental.
#[derive(Debug, Serialize, ToSchema)]
pub struct ZonaApi {
    /// La del cliente, con sus dos partes dentro.
    pub carpeta_id: String,
    /// Solo para amaSón.
    pub privada_id: String,
    /// Donde sube el cliente.
    pub publica_id: String,
}

impl From<Zona> for ZonaApi {
    fn from(z: Zona) -> Self {
        Self {
            carpeta_id: z.carpeta_id.to_string(),
            privada_id: z.privada_id.to_string(),
            publica_id: z.publica_id.to_string(),
        }
    }
}

/// Datos de una subida a la zona, en la URL.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaSubidaZona {
    /// Carpeta de la parte pública; sin ella, la propia parte pública.
    pub carpeta_id: Option<String>,
    /// Nombre del fichero, con su extensión. Si ya hay uno igual, se le añade un número.
    pub nombre: String,
}

/// Cambio de nombre de un archivo de la zona.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionRenombrarZona {
    #[schema(example = "Factura noviembre.pdf")]
    pub nombre: String,
}

/// Versión nueva tras sustituir el fichero.
#[derive(Debug, Serialize, ToSchema)]
pub struct VersionZona {
    pub numero: u32,
}

// ---------------------------------------------------------------------------------------------
// Rutas del cliente
// ---------------------------------------------------------------------------------------------

/// Lo que el cliente ve de su zona: la parte pública, sus subcarpetas, lo que ha subido él y sus
/// facturas (RF-150; permiso `docs.mi_zona_usar`). La zona se crea la primera vez. Si
/// facturación está activa, antes se guardan en su carpeta «Facturas» las que falten.
#[utoipa::path(
    get,
    path = "/api/v1/docs/mi-zona",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Su zona", body = MiZonaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La cuenta no tiene ficha de cliente", body = crate::error::Problema)
    )
)]
pub async fn consultar_mi_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<MiZonaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let actor = &actual.sesion.sujeto;
    let cliente = cliente_del_actor(&estado, actor).await?;
    if estado.modulo_activo("facturacion") {
        recoger_facturas(&estado, cliente.id, actor.usuario_id).await;
    }
    let zona = servicio(&estado).mi_zona(actor, &de_zona(&cliente)).await?;
    Ok(Json(zona.into()))
}

/// Guarda en la carpeta «Facturas» del cliente las facturas emitidas que aún no estén, como las
/// de periodo vencido o las emitidas a mano (petición del 21 dic 2026). Si falla, el cliente ve
/// igualmente su zona y se vuelve a intentar la próxima vez: no se pierde nada (RNF-08).
async fn recoger_facturas(estado: &EstadoApp, cliente_id: u64, usuario: u64) {
    let resultado: Result<usize, ErrorNucleo> = async {
        let mut tx = estado.pool.begin().await?;
        let n = facturacion::interfaz::archivar_facturas_en_zona_del_cliente(
            &mut tx,
            &crate::docs::almacen(),
            cliente_id,
            usuario,
            false,
        )
        .await?;
        tx.commit().await?;
        Ok(n)
    }
    .await;
    if let Err(e) = resultado {
        tracing::warn!(cliente_id, error = %e, "no se pudieron guardar las facturas en su zona");
    }
}

/// Sube un archivo del cliente a la parte pública de su zona (RF-150; permiso
/// `docs.mi_zona_usar`). El fichero va tal cual en el cuerpo, con su tipo en `Content-Type`.
#[utoipa::path(
    post,
    path = "/api/v1/docs/mi-zona/archivos",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaSubidaZona),
    request_body(content = Fichero, description = "Contenido del fichero", content_type = "application/octet-stream"),
    responses(
        (status = 201, description = "Archivo subido", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La cuenta no tiene ficha de cliente", body = crate::error::Problema),
        (status = 413, description = "Fichero demasiado grande", body = crate::error::Problema),
        (status = 422, description = "Datos no válidos", body = crate::error::Problema)
    )
)]
pub async fn subir_a_mi_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaSubidaZona>,
    cabeceras: HeaderMap,
    cuerpo: Result<Bytes, BytesRejection>,
) -> Result<Response, Response> {
    actual
        .exigir_contrasena_cambiada()
        .map_err(IntoResponse::into_response)?;
    let datos = contenido(cuerpo)?;
    let resultado: Result<u64, ErrorApi> = async {
        let actor = &actual.sesion.sujeto;
        let carpeta_id = id_en("carpeta_id", consulta.carpeta_id.as_deref())?;
        let cliente = cliente_del_actor(&estado, actor).await?;
        Ok(servicio(&estado)
            .subir_a_mi_zona(
                actor,
                &de_zona(&cliente),
                carpeta_id,
                &consulta.nombre,
                tipo_de(&cabeceras),
                datos,
            )
            .await?)
    }
    .await;
    match resultado {
        Ok(id) => Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response()),
        Err(e) => Err(e.into_response()),
    }
}

/// Descarga un archivo que el cliente subió a su zona, o una de sus facturas (permiso
/// `docs.mi_zona_usar`).
#[utoipa::path(
    get,
    path = "/api/v1/docs/mi-zona/archivos/{id}/contenido",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del archivo")),
    responses(
        (status = 200, description = "Contenido del fichero", content_type = "application/octet-stream", body = Fichero),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no lo subió él", body = crate::error::Problema)
    )
)]
pub async fn descargar_de_mi_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let actor = &actual.sesion.sujeto;
    let id = id_de(&id, "documento")?;
    let cliente = cliente_del_actor(&estado, actor).await?;
    let d = servicio(&estado)
        .descargar_de_mi_zona(actor, &de_zona(&cliente), id)
        .await?;
    let tipo = HeaderValue::from_str(&d.tipo_mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut r = (StatusCode::OK, d.contenido).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, tipo);
    h.insert(header::CONTENT_DISPOSITION, disposicion(&d.nombre));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(r)
}

/// Cambia el nombre de un archivo del cliente durante los 30 minutos siguientes a la subida
/// (RN-28; permiso `docs.mi_zona_usar`).
#[utoipa::path(
    patch,
    path = "/api/v1/docs/mi-zona/archivos/{id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del archivo")),
    request_body = PeticionRenombrarZona,
    responses(
        (status = 204, description = "Nombre cambiado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no lo subió él", body = crate::error::Problema),
        (status = 409, description = "Ha pasado el plazo de RN-28, es una factura o el nombre está en uso", body = crate::error::Problema),
        (status = 422, description = "Nombre no válido", body = crate::error::Problema)
    )
)]
pub async fn renombrar_en_mi_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionRenombrarZona>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let actor = &actual.sesion.sujeto;
    let id = id_de(&id, "documento")?;
    let cliente = cliente_del_actor(&estado, actor).await?;
    servicio(&estado)
        .renombrar_en_mi_zona(actor, &de_zona(&cliente), id, &peticion.nombre)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sustituye el fichero de un archivo del cliente durante los 30 minutos siguientes a la subida
/// (RN-28). Se guarda como versión nueva; la anterior se conserva (RNF-08).
#[utoipa::path(
    put,
    path = "/api/v1/docs/mi-zona/archivos/{id}/contenido",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del archivo")),
    request_body(content = Fichero, description = "Contenido del fichero", content_type = "application/octet-stream"),
    responses(
        (status = 200, description = "Fichero sustituido", body = VersionZona),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no lo subió él", body = crate::error::Problema),
        (status = 409, description = "Ha pasado el plazo de RN-28 o es una factura", body = crate::error::Problema),
        (status = 413, description = "Fichero demasiado grande", body = crate::error::Problema)
    )
)]
pub async fn sustituir_en_mi_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    cabeceras: HeaderMap,
    cuerpo: Result<Bytes, BytesRejection>,
) -> Result<Response, Response> {
    actual
        .exigir_contrasena_cambiada()
        .map_err(IntoResponse::into_response)?;
    let datos = contenido(cuerpo)?;
    let resultado: Result<u32, ErrorApi> = async {
        let actor = &actual.sesion.sujeto;
        let id = id_de(&id, "documento")?;
        let cliente = cliente_del_actor(&estado, actor).await?;
        Ok(servicio(&estado)
            .sustituir_en_mi_zona(actor, &de_zona(&cliente), id, tipo_de(&cabeceras), datos)
            .await?)
    }
    .await;
    match resultado {
        Ok(numero) => Ok(Json(VersionZona { numero }).into_response()),
        Err(e) => Err(e.into_response()),
    }
}

/// Envía a la papelera un archivo del cliente durante los 30 minutos siguientes a la subida
/// (RN-28; permiso `docs.mi_zona_usar`). Después, se lo tiene que pedir a amaSón.
#[utoipa::path(
    delete,
    path = "/api/v1/docs/mi-zona/archivos/{id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del archivo")),
    responses(
        (status = 204, description = "Archivo en la papelera"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no lo subió él", body = crate::error::Problema),
        (status = 409, description = "Ha pasado el plazo de RN-28 o es una factura", body = crate::error::Problema)
    )
)]
pub async fn borrar_de_mi_zona(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let actor = &actual.sesion.sujeto;
    let id = id_de(&id, "documento")?;
    let cliente = cliente_del_actor(&estado, actor).await?;
    servicio(&estado)
        .borrar_de_mi_zona(actor, &de_zona(&cliente), id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Ruta de amaSón
// ---------------------------------------------------------------------------------------------

/// Abre la zona de documentos de un cliente y la crea si falta (RF-150). Crearla pide ser
/// administración o poder escribir en «Clientes y empresas»; si ya existe, basta con verla
/// (RF-149).
#[utoipa::path(
    post,
    path = "/api/v1/docs/clientes/{id}/zona",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ficha del cliente")),
    responses(
        (status = 200, description = "Carpetas de la zona", body = ZonaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El cliente no existe o no ve su zona", body = crate::error::Problema)
    )
)]
pub async fn abrir_zona_de_cliente(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<ZonaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "cliente")?;
    let cliente = {
        let mut conexion = estado.pool.acquire().await.map_err(ErrorNucleo::from)?;
        terceros::interfaz::cliente(&mut conexion, id)
            .await?
            .ok_or_else(|| ErrorApi(ErrorNucleo::NoEncontrado("cliente".into())))?
    };
    let zona = servicio(&estado)
        .zona_de_cliente(&actual.sesion.sujeto, &de_zona(&cliente))
        .await?;
    Ok(Json(zona.into()))
}
