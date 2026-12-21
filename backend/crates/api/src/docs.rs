//! Rutas HTTP de `docs` (propuesta, ADR-0010): carpetas, documentos, versiones, vínculos y
//! papelera de la gestión documental.
//!
//! Las reglas (quién puede, departamento propietario, plazos de papelera) están en
//! [`docs::carpetas`] y [`docs::documentos`]; aquí solo se valida el formato y se traduce el
//! resultado.
//!
//! **Subidas.** El contenido del fichero va tal cual en el cuerpo de la petición, con su tipo en
//! `Content-Type`, y los datos de la ficha en la URL (`?carpeta_id=…&nombre=…`). Así no hace falta
//! codificarlo en JSON ni añadir dependencias (RNF-03). El tamaño máximo de una subida es
//! [`LIMITE_SUBIDA`] (**[PROVISIONAL]**, PI-96: «almacenamiento sin límite» no fija un máximo por
//! fichero; este límite técnico protege la memoria del servidor).

use std::sync::OnceLock;

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::handler::Handler;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, SecondsFormat, Utc};
use docs::almacen::Almacen;
use docs::asignaciones::{NuevoDestinatario, Privilegio, PrivilegiosDeCarpeta};
use docs::carpetas::{CambiosCarpeta, Carpeta, CarpetaConRuta, NuevaCarpeta};
use docs::documentos::{
    CambiosDocumento, Documento, FiltroListado, NuevaVersion, NuevoDocumento, Papelera,
    ResumenDocumento,
};
use docs::dominio::Estado;
use docs::privilegios::Nivel;
use docs::servicio::ServicioDocs;
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use utoipa::{IntoParams, ToSchema};

use crate::error::{ErrorApi, problema};
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};

/// Tamaño máximo de un fichero subido (100 MiB). **[PROVISIONAL]** (PI-96).
pub const LIMITE_SUBIDA: usize = 100 * 1024 * 1024;

static ALMACEN: OnceLock<Almacen> = OnceLock::new();

/// Fija el almacén de ficheros de los documentos. Lo llama el servidor al arrancar con el
/// directorio de la configuración (`AMASON_DOCS_DIRECTORIO`); las pruebas, con uno temporal.
/// Solo vale la primera llamada.
pub fn fijar_almacen(almacen: Almacen) {
    let _ = ALMACEN.set(almacen);
}

/// Almacén de ficheros de los documentos. Si nadie lo ha fijado, usa
/// [`docs::almacen::DIRECTORIO_POR_DEFECTO`]. Otros módulos de la capa API (el correo, para
/// sus adjuntos) lo pasan a sus servicios.
pub fn almacen() -> Almacen {
    ALMACEN
        .get_or_init(|| Almacen::new(docs::almacen::DIRECTORIO_POR_DEFECTO))
        .clone()
}

/// Rutas del módulo, relativas a `/api/v1/docs`.
pub fn rutas() -> Router<EstadoApp> {
    let subidas = DefaultBodyLimit::max(LIMITE_SUBIDA);
    Router::new()
        .route("/carpetas", get(listar_carpetas).post(crear_carpeta))
        .route(
            "/carpetas/{id}",
            get(consultar_carpeta)
                .patch(modificar_carpeta)
                .delete(enviar_carpeta_a_papelera),
        )
        .route("/carpetas/{id}/restaurar", post(restaurar_carpeta))
        .route("/carpetas/{id}/eliminar", post(eliminar_carpeta))
        .route(
            "/carpetas/{id}/privilegios",
            get(listar_privilegios).put(asignar_privilegio),
        )
        .route(
            "/carpetas/{id}/privilegios/{privilegio_id}",
            axum::routing::delete(retirar_privilegio),
        )
        .route("/privilegios", get(privilegios_de))
        .route(
            "/documentos",
            get(listar_documentos).post(subir_documento.layer(subidas)),
        )
        .route(
            "/documentos/{id}",
            get(consultar_documento)
                .patch(modificar_documento)
                .delete(enviar_documento_a_papelera),
        )
        .route("/documentos/{id}/contenido", get(descargar_documento))
        .route(
            "/documentos/{id}/versiones",
            post(subir_version.layer(subidas)),
        )
        .route("/documentos/{id}/restaurar", post(restaurar_documento))
        .route("/documentos/{id}/eliminar", post(eliminar_documento))
        .route("/documentos/{id}/vinculos", post(vincular_documento))
        .route(
            "/documentos/{id}/vinculos/{vinculo_id}",
            axum::routing::delete(desvincular_documento),
        )
        .route("/papelera", get(consultar_papelera))
        .route("/papelera/vaciar", post(vaciar_papelera))
}

pub(crate) fn servicio(estado: &EstadoApp) -> ServicioDocs {
    ServicioDocs::new(estado.pool.clone(), almacen())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
pub(crate) fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

/// Identificador opcional de la URL o del cuerpo: si no es un número, 422 en ese campo.
pub(crate) fn id_en(campo: &'static str, texto: Option<&str>) -> Result<Option<u64>, ErrorApi> {
    match texto.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => t
            .parse()
            .map(Some)
            .map_err(|_| ErrorApi(ErrorNucleo::validacion(campo, "debe ser un identificador"))),
    }
}

/// Cuerpo binario de una subida; si supera el límite, 413 en formato RFC 9457.
pub(crate) fn contenido(cuerpo: Result<Bytes, BytesRejection>) -> Result<Vec<u8>, Response> {
    match cuerpo {
        Ok(b) => Ok(Vec::from(b)),
        Err(rechazo) if rechazo.status() == StatusCode::PAYLOAD_TOO_LARGE => Err(problema(
            StatusCode::PAYLOAD_TOO_LARGE,
            "demasiado_grande",
            &format!(
                "El fichero supera el tamaño máximo de {} MiB",
                LIMITE_SUBIDA / (1024 * 1024)
            ),
            Some("contenido".into()),
        )),
        Err(rechazo) => Err(problema(
            rechazo.status(),
            "cuerpo_no_valido",
            &rechazo.body_text(),
            Some("contenido".into()),
        )),
    }
}

/// Fecha ISO 8601 en UTC con milisegundos (ADR-0010).
pub(crate) fn fecha(d: DateTime<Utc>) -> String {
    d.to_rfc3339_opts(SecondsFormat::Millis, true)
}

pub(crate) fn tipo_de(cabeceras: &HeaderMap) -> Option<&str> {
    cabeceras
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
}

/// `Content-Disposition` con el nombre del fichero, también con tildes (RFC 6266 y 8187).
pub(crate) fn disposicion(nombre: &str) -> HeaderValue {
    let ascii: String = nombre
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let codificado: String = nombre
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    HeaderValue::from_str(&format!(
        "attachment; filename=\"{ascii}\"; filename*=UTF-8''{codificado}"
    ))
    .unwrap_or_else(|_| HeaderValue::from_static("attachment"))
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Estado de una carpeta o de un documento.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoApi {
    Activo,
    Papelera,
}

impl From<EstadoApi> for Estado {
    fn from(e: EstadoApi) -> Self {
        match e {
            EstadoApi::Activo => Estado::Activo,
            EstadoApi::Papelera => Estado::Papelera,
        }
    }
}

/// Carpeta de documentos. En el contrato se llama `CarpetaDocsApi` para no chocar con la
/// carpeta del buzón del correo (`CarpetaApi`).
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = CarpetaDocsApi)]
pub struct CarpetaApi {
    /// Identificador, como texto.
    pub id: String,
    pub nombre: String,
    /// Carpeta que la contiene; sin ella, es raíz.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carpeta_padre_id: Option<String>,
    /// Código del departamento propietario. Ya no da acceso: lo da el privilegio (RF-149).
    #[schema(example = "VENT")]
    pub departamento: Option<String>,
    /// `activa` o `papelera`.
    pub estado: String,
    /// Nivel de privilegio de quien consulta en esta carpeta (RF-149).
    pub nivel: NivelApi,
    /// Carpeta de las zonas de clientes (RF-150): `clientes` (la raíz), `cliente`, `privada` o
    /// `publica`. Esas no se renombran, ni se mueven, ni van a la papelera.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "publica")]
    pub zona: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub en_papelera_desde: Option<String>,
    /// Hasta cuándo se puede restaurar, si está en la papelera (PI-93).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recuperable_hasta: Option<String>,
    pub creado_en: String,
}

impl From<Carpeta> for CarpetaApi {
    fn from(c: Carpeta) -> Self {
        Self {
            id: c.id.to_string(),
            nombre: c.nombre,
            carpeta_padre_id: c.carpeta_padre_id.map(|i| i.to_string()),
            departamento: c.departamento,
            estado: c.estado,
            nivel: c.nivel.into(),
            zona: c.zona,
            en_papelera_desde: c.en_papelera_desde.map(fecha),
            recuperable_hasta: c.recuperable_hasta.map(fecha),
            creado_en: fecha(c.creado_en),
        }
    }
}

/// Nivel de privilegio en una carpeta (RF-149): `oculto` no ve la rama; `leer` ve y descarga;
/// `escribir` además sube, modifica y da de baja documentos y crea subcarpetas; `gestionar`
/// además renombra, mueve y elimina carpetas y concede privilegios.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum NivelApi {
    Oculto,
    Leer,
    Escribir,
    Gestionar,
}

impl From<Nivel> for NivelApi {
    fn from(n: Nivel) -> Self {
        match n {
            Nivel::Oculto => NivelApi::Oculto,
            Nivel::Leer => NivelApi::Leer,
            Nivel::Escribir => NivelApi::Escribir,
            Nivel::Gestionar => NivelApi::Gestionar,
        }
    }
}

impl From<NivelApi> for Nivel {
    fn from(n: NivelApi) -> Self {
        match n {
            NivelApi::Oculto => Nivel::Oculto,
            NivelApi::Leer => Nivel::Leer,
            NivelApi::Escribir => Nivel::Escribir,
            NivelApi::Gestionar => Nivel::Gestionar,
        }
    }
}

/// Asignación de privilegio en una carpeta: a un usuario o a un rol.
#[derive(Debug, Serialize, ToSchema)]
pub struct PrivilegioApi {
    pub id: String,
    /// Carpeta en la que está hecha (en los heredados, una de arriba).
    pub carpeta_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usuario_id: Option<String>,
    /// Código del rol.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "VENTAS")]
    pub rol: Option<String>,
    /// Con rol: solo quien lo tiene en este departamento.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "VENT")]
    pub departamento: Option<String>,
    pub nivel: NivelApi,
    pub creado_en: String,
}

impl From<Privilegio> for PrivilegioApi {
    fn from(p: Privilegio) -> Self {
        Self {
            id: p.id.to_string(),
            carpeta_id: p.carpeta_id.to_string(),
            usuario_id: p.usuario_id.map(|u| u.to_string()),
            rol: p.rol,
            departamento: p.departamento,
            nivel: p.nivel.into(),
            creado_en: fecha(p.creado_en),
        }
    }
}

/// Privilegios de una carpeta: los suyos y los que hereda de las de arriba.
#[derive(Debug, Serialize, ToSchema)]
pub struct PrivilegiosCarpetaApi {
    pub carpeta_id: String,
    /// Asignaciones hechas en esta carpeta.
    pub propios: Vec<PrivilegioApi>,
    /// Asignaciones de las carpetas de arriba, de la más cercana a la raíz. La más cercana manda.
    pub heredados: Vec<PrivilegioApi>,
}

impl From<PrivilegiosDeCarpeta> for PrivilegiosCarpetaApi {
    fn from(p: PrivilegiosDeCarpeta) -> Self {
        Self {
            carpeta_id: p.carpeta_id.to_string(),
            propios: p.propios.into_iter().map(Into::into).collect(),
            heredados: p.heredados.into_iter().map(Into::into).collect(),
        }
    }
}

/// Privilegio que se da en una carpeta: a un usuario (`usuario_id`) o a un rol (`rol`, y si se
/// quiere, `departamento`). Si ya tenía uno en esa carpeta, se cambia.
#[derive(Deserialize, ToSchema)]
pub struct PeticionPrivilegio {
    pub usuario_id: Option<String>,
    #[schema(example = "VENTAS")]
    pub rol: Option<String>,
    #[schema(example = "VENT")]
    pub departamento: Option<String>,
    pub nivel: NivelApi,
}

/// Paso de la ruta de una carpeta.
#[derive(Debug, Serialize, ToSchema)]
pub struct PasoRutaApi {
    pub id: String,
    pub nombre: String,
}

/// Carpeta con su ruta desde la raíz y lo que contiene.
#[derive(Debug, Serialize, ToSchema)]
pub struct CarpetaFicha {
    #[serde(flatten)]
    pub carpeta: CarpetaApi,
    /// De la raíz a la carpeta, ella incluida (migas de pan).
    pub ruta: Vec<PasoRutaApi>,
    /// Subcarpetas activas.
    pub subcarpetas: u64,
    /// Documentos activos.
    pub documentos: u64,
}

impl From<CarpetaConRuta> for CarpetaFicha {
    fn from(c: CarpetaConRuta) -> Self {
        Self {
            carpeta: c.carpeta.into(),
            ruta: c
                .ruta
                .into_iter()
                .map(|p| PasoRutaApi {
                    id: p.id.to_string(),
                    nombre: p.nombre,
                })
                .collect(),
            subcarpetas: c.subcarpetas,
            documentos: c.documentos,
        }
    }
}

/// Subcarpetas de una carpeta, o carpetas raíz.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaCarpetas {
    /// Carpeta cuyas subcarpetas se quieren. Sin ella, las carpetas raíz.
    pub padre_id: Option<String>,
}

/// Datos de una carpeta nueva.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevaCarpeta {
    #[schema(example = "Contratos de clientes")]
    pub nombre: String,
    /// Carpeta que la contiene. Sin ella, es raíz.
    pub carpeta_padre_id: Option<String>,
    /// Código del departamento propietario: obligatorio en una carpeta raíz.
    #[schema(example = "VENT")]
    pub departamento: Option<String>,
}

/// Cambios en una carpeta. Lo que no se envía no se toca.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarCarpeta {
    pub nombre: Option<String>,
    /// Nueva carpeta que la contiene, del mismo departamento; `null` la lleva a la raíz.
    #[serde(default, deserialize_with = "doble_opcion")]
    #[schema(value_type = Option<String>)]
    pub carpeta_padre_id: Option<Option<String>>,
}

/// Distingue un campo ausente (`None`) de un campo a `null` (`Some(None)`).
fn doble_opcion<'de, D, T>(d: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(d).map(Some)
}

/// Contenido binario de un fichero, tal cual.
#[derive(ToSchema)]
#[schema(value_type = String, format = Binary)]
pub struct Fichero(pub Vec<u8>);

/// Elemento recién creado.
#[derive(Debug, Serialize, ToSchema)]
pub struct Creado {
    /// Identificador, como texto.
    pub id: String,
}

/// Documento del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentoListado {
    pub id: String,
    #[schema(example = "Contrato 2026.docx")]
    pub nombre: String,
    pub carpeta_id: Option<String>,
    /// Código del departamento propietario.
    pub departamento: Option<String>,
    #[schema(example = "application/vnd.openxmlformats-officedocument.wordprocessingml.document")]
    pub tipo_mime: String,
    pub sensible: bool,
    /// Propiedades libres (PI-91).
    #[schema(value_type = Option<Object>)]
    pub propiedades: Option<Value>,
    pub version_actual: u32,
    /// Tamaño de la versión actual.
    pub tamano_bytes: u64,
    /// `activo` o `papelera`.
    pub estado: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub en_papelera_desde: Option<String>,
    /// Hasta cuándo se puede restaurar, si está en la papelera (PI-93).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recuperable_hasta: Option<String>,
    pub creado_en: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creado_por: Option<String>,
    /// Propietario: renombra, mueve y borra el documento, además de quien gestiona la carpeta y la
    /// administración (hoja del cliente, bloque 3). Al principio, quien lo subió.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub propietario_id: Option<String>,
    /// Nombre visible del propietario.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub propietario_nombre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actualizado_en: Option<String>,
    /// Nivel de privilegio de quien consulta en la carpeta del documento (RF-149).
    pub nivel: NivelApi,
    /// Si quien consulta puede renombrar, mover y mandar a la papelera este documento.
    pub puede_tocar: bool,
}

impl From<ResumenDocumento> for DocumentoListado {
    fn from(d: ResumenDocumento) -> Self {
        Self {
            id: d.id.to_string(),
            nombre: d.nombre,
            carpeta_id: d.carpeta_id.map(|i| i.to_string()),
            departamento: d.departamento,
            tipo_mime: d.tipo_mime,
            sensible: d.sensible,
            propiedades: d.propiedades,
            version_actual: d.version_actual,
            tamano_bytes: d.tamano_bytes,
            estado: d.estado,
            en_papelera_desde: d.en_papelera_desde.map(fecha),
            recuperable_hasta: d.recuperable_hasta.map(fecha),
            creado_en: fecha(d.creado_en),
            creado_por: d.creado_por.map(|i| i.to_string()),
            propietario_id: d.propietario_id.map(|i| i.to_string()),
            propietario_nombre: d.propietario_nombre,
            actualizado_en: d.actualizado_en.map(fecha),
            nivel: d.nivel.into(),
            puede_tocar: d.puede_tocar,
        }
    }
}

/// Versión de un documento.
#[derive(Debug, Serialize, ToSchema)]
pub struct VersionApi {
    pub numero: u32,
    pub tamano_bytes: u64,
    /// Huella SHA-256 del fichero, en hexadecimal.
    pub hash_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subido_por: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comentario: Option<String>,
    pub creado_en: String,
}

/// Vínculo de un documento con un registro de negocio.
#[derive(Debug, Serialize, ToSchema)]
pub struct VinculoApi {
    pub id: String,
    /// Tabla del registro.
    #[schema(example = "terceros_cliente")]
    pub entidad: String,
    pub entidad_id: String,
    pub creado_en: String,
}

/// Ficha completa de un documento.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentoFicha {
    #[serde(flatten)]
    pub documento: DocumentoListado,
    /// De la más reciente a la más antigua.
    pub versiones: Vec<VersionApi>,
    pub vinculos: Vec<VinculoApi>,
}

impl From<Documento> for DocumentoFicha {
    fn from(d: Documento) -> Self {
        Self {
            documento: d.resumen.into(),
            versiones: d
                .versiones
                .into_iter()
                .map(|v| VersionApi {
                    numero: v.numero,
                    tamano_bytes: v.tamano_bytes,
                    hash_sha256: v.hash_sha256,
                    subido_por: v.subido_por.map(|i| i.to_string()),
                    comentario: v.comentario,
                    creado_en: fecha(v.creado_en),
                })
                .collect(),
            vinculos: d
                .vinculos
                .into_iter()
                .map(|v| VinculoApi {
                    id: v.id.to_string(),
                    entidad: v.entidad,
                    entidad_id: v.entidad_id.to_string(),
                    creado_en: fecha(v.creado_en),
                })
                .collect(),
        }
    }
}

/// Filtros y página de la búsqueda de documentos (RF-103). Se combinan entre sí.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaDocumentos {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Solo los de esta carpeta (sin subcarpetas).
    pub carpeta_id: Option<String>,
    /// Por defecto, `activo`.
    pub estado: Option<EstadoApi>,
    /// Código de un departamento.
    pub departamento: Option<String>,
    /// Texto contenido en el nombre.
    pub buscar: Option<String>,
    /// Tipo de contenido que empieza así (`application/pdf`, `image/`…).
    pub tipo_mime: Option<String>,
    /// Vinculados a un registro de esta tabla (va con `entidad_id`).
    pub entidad: Option<String>,
    /// Identificador del registro vinculado (va con `entidad`).
    pub entidad_id: Option<String>,
    /// Con esta propiedad libre.
    pub propiedad: Option<String>,
    /// Y con este valor de la propiedad (va con `propiedad`).
    pub valor: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `nombre`, `creado_en`, `actualizado_en`, `tamano_bytes`, `tipo_mime`, `estado`.
    /// Sin él, por nombre.
    pub orden: Option<String>,
}

/// Página de documentos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaDocumentos {
    pub datos: Vec<DocumentoListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Documentos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Datos de un documento nuevo; el fichero va en el cuerpo.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaSubida {
    /// Carpeta en la que se guarda.
    pub carpeta_id: String,
    /// Nombre del fichero, con su extensión.
    pub nombre: String,
    /// Restringe quién lo ve (RF-16). Por defecto, no.
    pub sensible: Option<bool>,
    /// Nota de la primera versión.
    pub comentario: Option<String>,
    /// Propiedades libres como objeto JSON, por ejemplo `{"anio":2026}` (PI-91).
    pub propiedades: Option<String>,
}

/// Nota de una versión nueva; el fichero va en el cuerpo.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaVersion {
    /// Nota de la versión.
    pub comentario: Option<String>,
}

/// Versión recién subida.
#[derive(Debug, Serialize, ToSchema)]
pub struct VersionCreada {
    pub numero: u32,
}

/// Versión que se descarga.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaDescarga {
    /// Número de versión. Por defecto, la actual.
    pub version: Option<u32>,
}

/// Cambios en un documento. Lo que no se envía no se toca.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarDocumento {
    pub nombre: Option<String>,
    /// Llevarlo a otra carpeta; si es de otro departamento, pasa a ser de él.
    pub carpeta_id: Option<String>,
    /// Sustituye todas las propiedades; `{}` las quita.
    #[schema(value_type = Option<Object>)]
    pub propiedades: Option<Value>,
    pub sensible: Option<bool>,
    /// Nuevo propietario (identificador de la cuenta, como texto). Solo quien gestiona la carpeta
    /// o la administración.
    pub propietario_id: Option<String>,
}

/// Registro de negocio al que se vincula un documento.
#[derive(Deserialize, ToSchema)]
pub struct PeticionVinculo {
    /// Tabla del registro.
    #[schema(example = "terceros_cliente")]
    pub entidad: String,
    /// Identificador del registro, como texto.
    #[schema(example = "12")]
    pub entidad_id: String,
}

/// Contenido de la papelera.
#[derive(Debug, Serialize, ToSchema)]
pub struct PapeleraApi {
    pub carpetas: Vec<CarpetaApi>,
    pub documentos: Vec<DocumentoListado>,
    /// Días que se conserva lo que entra en la papelera (PI-93).
    pub dias: i64,
}

impl From<Papelera> for PapeleraApi {
    fn from(p: Papelera) -> Self {
        Self {
            carpetas: p.carpetas.into_iter().map(Into::into).collect(),
            documentos: p.documentos.into_iter().map(Into::into).collect(),
            dias: p.dias,
        }
    }
}

/// Qué se vacía.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaVaciar {
    /// También lo que aún está en plazo de recuperación. Por defecto, no.
    pub todo: Option<bool>,
}

/// Lo eliminado al vaciar la papelera.
#[derive(Debug, Serialize, ToSchema)]
pub struct VaciadoApi {
    pub documentos: u64,
    pub carpetas: u64,
}

// ---------------------------------------------------------------------------------------------
// Carpetas
// ---------------------------------------------------------------------------------------------

/// Lista las subcarpetas de una carpeta, o las carpetas raíz (permiso `docs.documentos_ver`).
///
/// Solo aparecen las de departamentos que se pueden consultar.
#[utoipa::path(
    get,
    path = "/api/v1/docs/carpetas",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaCarpetas),
    responses(
        (status = 200, description = "Carpetas activas, por nombre", body = [CarpetaApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La carpeta no existe", body = crate::error::Problema),
        (status = 422, description = "`padre_id` no es un identificador", body = crate::error::Problema)
    )
)]
pub async fn listar_carpetas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaCarpetas>,
) -> Result<Json<Vec<CarpetaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let padre = id_en("padre_id", consulta.padre_id.as_deref())?;
    let carpetas = servicio(&estado)
        .listar_carpetas(&actual.sesion.sujeto, padre)
        .await?;
    Ok(Json(carpetas.into_iter().map(Into::into).collect()))
}

/// Crea una carpeta (RF-149): una subcarpeta pide escribir en la que la contiene y hereda su
/// departamento; una carpeta raíz, que necesita el departamento propietario, solo la crea la
/// administración. Una carpeta nueva no da privilegios a nadie más que los que hereda.
#[utoipa::path(
    post,
    path = "/api/v1/docs/carpetas",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevaCarpeta,
    responses(
        (status = 201, description = "Carpeta creada", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya hay una carpeta con ese nombre en ese sitio, o la carpeta que la contendría está en la papelera", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_carpeta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevaCarpeta>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let padre = id_en("carpeta_padre_id", peticion.carpeta_padre_id.as_deref())?;
    let id = servicio(&estado)
        .crear_carpeta(
            &actual.sesion.sujeto,
            &NuevaCarpeta {
                nombre: &peticion.nombre,
                carpeta_padre_id: padre,
                departamento: peticion.departamento.as_deref(),
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response())
}

/// Ficha de una carpeta con su ruta y lo que contiene (permiso `docs.documentos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/docs/carpetas/{id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la carpeta")),
    responses(
        (status = 200, description = "Ficha de la carpeta", body = CarpetaFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La carpeta no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_carpeta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<CarpetaFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let carpeta = servicio(&estado)
        .consultar_carpeta(&actual.sesion.sujeto, id_de(&id, "carpeta")?)
        .await?;
    Ok(Json(carpeta.into()))
}

/// Renombra una carpeta o la mueve dentro de su departamento (permiso
/// `docs.documentos_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/docs/carpetas/{id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la carpeta")),
    request_body = PeticionModificarCarpeta,
    responses(
        (status = 204, description = "Carpeta modificada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La carpeta no existe", body = crate::error::Problema),
        (status = 409, description = "Nombre repetido, o la carpeta o el destino están en la papelera", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, otro departamento o dentro de sí misma", body = crate::error::Problema)
    )
)]
pub async fn modificar_carpeta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarCarpeta>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "carpeta")?;
    let padre = match &peticion.carpeta_padre_id {
        None => None,
        Some(p) => Some(id_en("carpeta_padre_id", p.as_deref())?),
    };
    servicio(&estado)
        .modificar_carpeta(
            &actual.sesion.sujeto,
            id,
            &CambiosCarpeta {
                nombre: peticion.nombre.as_deref(),
                carpeta_padre_id: padre,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Envía una carpeta vacía a la papelera (permiso `docs.documentos_dar_baja`; PI-93).
#[utoipa::path(
    delete,
    path = "/api/v1/docs/carpetas/{id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la carpeta")),
    responses(
        (status = 204, description = "Carpeta en la papelera"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La carpeta no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba en la papelera o tiene contenido", body = crate::error::Problema)
    )
)]
pub async fn enviar_carpeta_a_papelera(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .enviar_carpeta_a_papelera(&actual.sesion.sujeto, id_de(&id, "carpeta")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Saca una carpeta de la papelera dentro del plazo (permiso `docs.documentos_dar_baja`).
#[utoipa::path(
    post,
    path = "/api/v1/docs/carpetas/{id}/restaurar",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la carpeta")),
    responses(
        (status = 204, description = "Carpeta restaurada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La carpeta no existe", body = crate::error::Problema),
        (status = 409, description = "No está en la papelera, ha vencido el plazo o la carpeta que la contiene está en la papelera", body = crate::error::Problema)
    )
)]
pub async fn restaurar_carpeta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .restaurar_carpeta(&actual.sesion.sujeto, id_de(&id, "carpeta")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente una carpeta vacía de la papelera (permiso
/// `docs.documentos_eliminar`; P-08).
#[utoipa::path(
    post,
    path = "/api/v1/docs/carpetas/{id}/eliminar",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la carpeta")),
    responses(
        (status = 204, description = "Carpeta eliminada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La carpeta no existe", body = crate::error::Problema),
        (status = 409, description = "No está en la papelera o aún tiene contenido", body = crate::error::Problema)
    )
)]
pub async fn eliminar_carpeta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_carpeta(&actual.sesion.sujeto, id_de(&id, "carpeta")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// A quién se buscan los privilegios: un usuario, o un rol (con departamento, si se quiere).
#[derive(Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaPrivilegiosDe {
    /// Identificador de la cuenta.
    pub usuario_id: Option<String>,
    /// Código del rol.
    pub rol: Option<String>,
    /// Con `rol`, solo las asignaciones limitadas a este departamento.
    pub departamento: Option<String>,
}

/// Una asignación con la ruta de su carpeta.
#[derive(Debug, Serialize, ToSchema)]
pub struct PrivilegioConRutaApi {
    #[serde(flatten)]
    pub privilegio: PrivilegioApi,
    /// Ruta legible de la carpeta, por ejemplo «LOG / Facturas».
    pub carpeta_ruta: String,
}

/// Carpeta con su ruta, para elegir dónde dar un privilegio.
#[derive(Debug, Serialize, ToSchema)]
pub struct CarpetaConRutaApi {
    pub id: String,
    pub ruta: String,
}

/// Privilegios de un usuario o de un rol en todo el árbol y las carpetas donde se pueden dar.
#[derive(Debug, Serialize, ToSchema)]
pub struct PrivilegiosDeApi {
    pub asignaciones: Vec<PrivilegioConRutaApi>,
    pub carpetas: Vec<CarpetaConRutaApi>,
}

/// Privilegios de documentos y FTP de un usuario o de un rol en todo el árbol (solo la
/// administración; hoja del cliente, bloque 3). Es lo que enseña el panel de administración; se
/// dan y se quitan con `PUT` y `DELETE` en `/docs/carpetas/{id}/privilegios`.
#[utoipa::path(
    get,
    path = "/api/v1/docs/privilegios",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaPrivilegiosDe),
    responses(
        (status = 200, description = "Asignaciones y carpetas", body = PrivilegiosDeApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Solo la administración", body = crate::error::Problema),
        (status = 422, description = "Falta `usuario_id` o `rol`, o vienen los dos", body = crate::error::Problema)
    )
)]
pub async fn privilegios_de(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaPrivilegiosDe>,
) -> Result<Json<PrivilegiosDeApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let usuario = id_en("usuario_id", c.usuario_id.as_deref())?;
    let rol = c.rol.as_deref().map(str::trim).filter(|r| !r.is_empty());
    let filtro = match (usuario, rol) {
        (Some(u), None) => docs::asignaciones::FiltroDestinatario::Usuario(u),
        (None, Some(r)) => docs::asignaciones::FiltroDestinatario::Rol {
            rol: r,
            departamento: c
                .departamento
                .as_deref()
                .map(str::trim)
                .filter(|d| !d.is_empty()),
        },
        _ => {
            return Err(nucleo::ErrorNucleo::validacion(
                "usuario_id",
                "indica una cuenta (usuario_id) o un rol (rol), no las dos",
            )
            .into());
        }
    };
    let r = servicio(&estado)
        .privilegios_de(&actual.sesion.sujeto, filtro)
        .await?;
    Ok(Json(PrivilegiosDeApi {
        asignaciones: r
            .asignaciones
            .into_iter()
            .map(|(p, ruta)| PrivilegioConRutaApi {
                privilegio: p.into(),
                carpeta_ruta: ruta,
            })
            .collect(),
        carpetas: r
            .carpetas
            .into_iter()
            .map(|c| CarpetaConRutaApi {
                id: c.id.to_string(),
                ruta: c.ruta,
            })
            .collect(),
    }))
}

/// Privilegios de una carpeta, propios y heredados (RF-149; nivel gestionar en la carpeta).
#[utoipa::path(
    get,
    path = "/api/v1/docs/carpetas/{id}/privilegios",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la carpeta")),
    responses(
        (status = 200, description = "Privilegios de la carpeta", body = PrivilegiosCarpetaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "No gestiona la carpeta", body = crate::error::Problema),
        (status = 404, description = "La carpeta no existe o no la ve", body = crate::error::Problema)
    )
)]
pub async fn listar_privilegios(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<PrivilegiosCarpetaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let privilegios = servicio(&estado)
        .listar_privilegios(&actual.sesion.sujeto, id_de(&id, "carpeta")?)
        .await?;
    Ok(Json(privilegios.into()))
}

/// Da o cambia el privilegio de un usuario o de un rol en una carpeta (RF-149; nivel
/// gestionar en la carpeta). Se hereda hacia abajo y surte efecto al instante.
#[utoipa::path(
    put,
    path = "/api/v1/docs/carpetas/{id}/privilegios",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la carpeta")),
    request_body = PeticionPrivilegio,
    responses(
        (status = 200, description = "Privilegio dado o cambiado", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "No gestiona la carpeta", body = crate::error::Problema),
        (status = 404, description = "La carpeta no existe o no la ve", body = crate::error::Problema),
        (status = 422, description = "Falta el usuario o el rol, o no existe; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn asignar_privilegio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionPrivilegio>,
) -> Result<Json<Creado>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let usuario = id_en("usuario_id", peticion.usuario_id.as_deref())?;
    let rol = peticion
        .rol
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty());
    let destinatario = match (usuario, rol) {
        (Some(u), None) => NuevoDestinatario::Usuario(u),
        (None, Some(r)) => NuevoDestinatario::Rol {
            rol: r,
            departamento: peticion.departamento.as_deref(),
        },
        _ => {
            return Err(ErrorApi(ErrorNucleo::validacion(
                "usuario_id",
                "indica un usuario o un rol, no los dos",
            )));
        }
    };
    let creado = servicio(&estado)
        .asignar_privilegio(
            &actual.sesion.sujeto,
            id_de(&id, "carpeta")?,
            destinatario,
            peticion.nivel.into(),
        )
        .await?;
    Ok(Json(Creado {
        id: creado.to_string(),
    }))
}

/// Quita una asignación de privilegio de una carpeta (RF-149; nivel gestionar en la carpeta).
#[utoipa::path(
    delete,
    path = "/api/v1/docs/carpetas/{id}/privilegios/{privilegio_id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador de la carpeta"),
        ("privilegio_id" = String, Path, description = "Identificador de la asignación")
    ),
    responses(
        (status = 204, description = "Privilegio quitado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "No gestiona la carpeta", body = crate::error::Problema),
        (status = 404, description = "La carpeta o la asignación no existen", body = crate::error::Problema)
    )
)]
pub async fn retirar_privilegio(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((id, privilegio_id)): Path<(String, String)>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .retirar_privilegio(
            &actual.sesion.sujeto,
            id_de(&id, "carpeta")?,
            id_de(&privilegio_id, "privilegio")?,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Documentos
// ---------------------------------------------------------------------------------------------

/// Busca documentos por carpeta, departamento, nombre, tipo, propiedades y vínculos (RF-103;
/// permiso `docs.documentos_ver`).
///
/// Solo aparecen los de departamentos que se pueden consultar, y los sensibles solo a quien
/// puede verlos.
#[utoipa::path(
    get,
    path = "/api/v1/docs/documentos",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaDocumentos),
    responses(
        (status = 200, description = "Página de documentos, por defecto por nombre", body = PaginaDocumentos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La carpeta no existe", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Filtro u orden no válidos; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn listar_documentos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaDocumentos>,
) -> Result<Json<PaginaDocumentos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let carpeta_id = id_en("carpeta_id", consulta.carpeta_id.as_deref())?;
    let vinculo = match (
        &consulta.entidad,
        id_en("entidad_id", consulta.entidad_id.as_deref())?,
    ) {
        (Some(e), Some(i)) => Some((e.as_str(), i)),
        (None, None) => None,
        (None, Some(_)) => {
            return Err(ErrorNucleo::validacion("entidad", "va junto con entidad_id").into());
        }
        (Some(_), None) => {
            return Err(ErrorNucleo::validacion("entidad_id", "va junto con entidad").into());
        }
    };
    let propiedad = match (&consulta.propiedad, &consulta.valor) {
        (Some(p), v) => Some((p.as_str(), v.as_deref())),
        (None, Some(_)) => {
            return Err(ErrorNucleo::validacion("propiedad", "va junto con valor").into());
        }
        (None, None) => None,
    };
    let pagina = servicio(&estado)
        .listar_documentos(
            &actual.sesion.sujeto,
            &FiltroListado {
                carpeta_id,
                estado: consulta.estado.map(Into::into),
                departamento: consulta.departamento.as_deref(),
                buscar: consulta.buscar.as_deref(),
                tipo_mime: consulta.tipo_mime.as_deref(),
                vinculo,
                propiedad,
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaDocumentos {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Sube un documento nuevo a una carpeta (permiso `docs.documentos_crear` sobre su
/// departamento).
///
/// El fichero va tal cual en el cuerpo, con su tipo en `Content-Type`; los datos de la ficha, en
/// la URL. Se admiten todos los formatos (PI-96).
#[utoipa::path(
    post,
    path = "/api/v1/docs/documentos",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaSubida),
    request_body(content = Fichero, description = "Contenido del fichero", content_type = "application/octet-stream"),
    responses(
        (status = 201, description = "Documento creado con su versión 1", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya hay un documento con ese nombre en la carpeta, o la carpeta está en la papelera", body = crate::error::Problema),
        (status = 413, description = "El fichero supera el tamaño máximo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido o el fichero está vacío; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn subir_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaSubida>,
    cabeceras: HeaderMap,
    cuerpo: Result<Bytes, BytesRejection>,
) -> Result<Response, Response> {
    actual
        .exigir_contrasena_cambiada()
        .map_err(IntoResponse::into_response)?;
    let datos = contenido(cuerpo)?;
    let resultado: Result<u64, ErrorApi> = async {
        let carpeta_id = id_en("carpeta_id", Some(&consulta.carpeta_id))?
            .ok_or_else(|| ErrorApi(ErrorNucleo::validacion("carpeta_id", "es obligatoria")))?;
        let propiedades = match consulta.propiedades.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(t) => Some(serde_json::from_str::<Value>(t).map_err(|_| {
                ErrorApi(ErrorNucleo::validacion(
                    "propiedades",
                    "debe ser un objeto JSON, por ejemplo {\"anio\":2026}",
                ))
            })?),
        };
        Ok(servicio(&estado)
            .subir_documento(
                &actual.sesion.sujeto,
                &NuevoDocumento {
                    nombre: &consulta.nombre,
                    carpeta_id,
                    tipo_mime: tipo_de(&cabeceras),
                    sensible: consulta.sensible.unwrap_or(false),
                    propiedades: propiedades.as_ref(),
                    comentario: consulta.comentario.as_deref(),
                },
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

/// Ficha de un documento con sus versiones y vínculos (permiso `docs.documentos_ver`).
///
/// La consulta queda en la auditoría (PI-94).
#[utoipa::path(
    get,
    path = "/api/v1/docs/documentos/{id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del documento")),
    responses(
        (status = 200, description = "Ficha del documento", body = DocumentoFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El documento no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<DocumentoFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let documento = servicio(&estado)
        .consultar_documento(&actual.sesion.sujeto, id_de(&id, "documento")?)
        .await?;
    Ok(Json(documento.into()))
}

/// Descarga la versión actual de un documento, o la indicada (permiso `docs.documentos_ver`).
///
/// Se comprueba la huella del fichero (RNF-08) y la descarga queda en la auditoría (PI-94).
#[utoipa::path(
    get,
    path = "/api/v1/docs/documentos/{id}/contenido",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del documento"), ConsultaDescarga),
    responses(
        (status = 200, description = "Contenido del fichero, con su tipo en Content-Type y su nombre en Content-Disposition", content_type = "application/octet-stream", body = Fichero),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El documento o la versión no existen", body = crate::error::Problema)
    )
)]
pub async fn descargar_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaDescarga>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let d = servicio(&estado)
        .descargar_documento(
            &actual.sesion.sujeto,
            id_de(&id, "documento")?,
            consulta.version,
        )
        .await?;
    let tipo = HeaderValue::from_str(&d.tipo_mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut r = (StatusCode::OK, d.contenido).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, tipo);
    h.insert(header::CONTENT_DISPOSITION, disposicion(&d.nombre));
    if let Ok(v) = HeaderValue::from_str(&format!("\"{}\"", d.hash_sha256)) {
        h.insert(header::ETAG, v);
    }
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(r)
}

/// Sube una versión nueva de un documento (permiso `docs.documentos_modificar`; PI-92).
///
/// Las versiones anteriores se conservan. Sin `Content-Type`, se mantiene el tipo que tenía.
#[utoipa::path(
    post,
    path = "/api/v1/docs/documentos/{id}/versiones",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del documento"), ConsultaVersion),
    request_body(content = Fichero, description = "Contenido del fichero", content_type = "application/octet-stream"),
    responses(
        (status = 201, description = "Versión creada", body = VersionCreada),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El documento no existe", body = crate::error::Problema),
        (status = 409, description = "El documento está en la papelera", body = crate::error::Problema),
        (status = 413, description = "El fichero supera el tamaño máximo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido o el fichero está vacío", body = crate::error::Problema)
    )
)]
pub async fn subir_version(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaVersion>,
    cabeceras: HeaderMap,
    cuerpo: Result<Bytes, BytesRejection>,
) -> Result<Response, Response> {
    actual
        .exigir_contrasena_cambiada()
        .map_err(IntoResponse::into_response)?;
    let id = id_de(&id, "documento").map_err(IntoResponse::into_response)?;
    let datos = contenido(cuerpo)?;
    let numero = servicio(&estado)
        .subir_version(
            &actual.sesion.sujeto,
            id,
            &NuevaVersion {
                tipo_mime: tipo_de(&cabeceras),
                comentario: consulta.comentario.as_deref(),
            },
            datos,
        )
        .await
        .map_err(|e| ErrorApi(e).into_response())?;
    Ok((StatusCode::CREATED, Json(VersionCreada { numero })).into_response())
}

/// Cambia el nombre, la carpeta, las propiedades o la marca de sensible de un documento
/// (permiso `docs.documentos_modificar`).
///
/// Llevarlo a una carpeta de otro departamento exige además `docs.documentos_crear` en el de
/// destino (P-16).
#[utoipa::path(
    patch,
    path = "/api/v1/docs/documentos/{id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del documento")),
    request_body = PeticionModificarDocumento,
    responses(
        (status = 204, description = "Documento modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso; o renombrar o mover un documento de otra persona sin ser su propietario, gestionar la carpeta ni ser administración; o cambiar el propietario sin gestionar la carpeta", body = crate::error::Problema),
        (status = 404, description = "El documento no existe", body = crate::error::Problema),
        (status = 409, description = "Nombre repetido en la carpeta, o el documento o el destino están en la papelera", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarDocumento>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "documento")?;
    let carpeta_id = id_en("carpeta_id", peticion.carpeta_id.as_deref())?;
    let propietario_id = id_en("propietario_id", peticion.propietario_id.as_deref())?;
    servicio(&estado)
        .modificar_documento(
            &actual.sesion.sujeto,
            id,
            &CambiosDocumento {
                nombre: peticion.nombre.as_deref(),
                carpeta_id,
                propiedades: peticion.propiedades.as_ref(),
                sensible: peticion.sensible,
                propietario_id,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Envía un documento a la papelera (permiso `docs.documentos_dar_baja`; PI-93).
///
/// Se puede restaurar durante el plazo del parámetro `docs.papelera_dias`.
#[utoipa::path(
    delete,
    path = "/api/v1/docs/documentos/{id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del documento")),
    responses(
        (status = 204, description = "Documento en la papelera"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El documento no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba en la papelera", body = crate::error::Problema)
    )
)]
pub async fn enviar_documento_a_papelera(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .enviar_documento_a_papelera(&actual.sesion.sujeto, id_de(&id, "documento")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Saca un documento de la papelera dentro del plazo (permiso `docs.documentos_dar_baja`).
#[utoipa::path(
    post,
    path = "/api/v1/docs/documentos/{id}/restaurar",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del documento")),
    responses(
        (status = 204, description = "Documento restaurado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El documento no existe", body = crate::error::Problema),
        (status = 409, description = "No está en la papelera, ha vencido el plazo, su carpeta está en la papelera o ya hay otro con ese nombre", body = crate::error::Problema)
    )
)]
pub async fn restaurar_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .restaurar_documento(&actual.sesion.sujeto, id_de(&id, "documento")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente un documento de la papelera con todas sus versiones (permiso
/// `docs.documentos_eliminar`; P-08). No se puede deshacer.
#[utoipa::path(
    post,
    path = "/api/v1/docs/documentos/{id}/eliminar",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del documento")),
    responses(
        (status = 204, description = "Documento eliminado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El documento no existe", body = crate::error::Problema),
        (status = 409, description = "No está en la papelera", body = crate::error::Problema)
    )
)]
pub async fn eliminar_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_documento(&actual.sesion.sujeto, id_de(&id, "documento")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Vincula un documento con un registro de negocio: cliente, pedido, empleado… (RF-102;
/// permiso `docs.documentos_modificar`).
#[utoipa::path(
    post,
    path = "/api/v1/docs/documentos/{id}/vinculos",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del documento")),
    request_body = PeticionVinculo,
    responses(
        (status = 201, description = "Vínculo creado", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El documento no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba vinculado a ese registro", body = crate::error::Problema),
        (status = 422, description = "La tabla o el identificador no son válidos", body = crate::error::Problema)
    )
)]
pub async fn vincular_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionVinculo>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "documento")?;
    let entidad_id = id_en("entidad_id", Some(&peticion.entidad_id))?
        .ok_or_else(|| ErrorApi(ErrorNucleo::validacion("entidad_id", "es obligatorio")))?;
    let vinculo = servicio(&estado)
        .vincular_documento(&actual.sesion.sujeto, id, &peticion.entidad, entidad_id)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(Creado {
            id: vinculo.to_string(),
        }),
    )
        .into_response())
}

/// Quita un vínculo de un documento (permiso `docs.documentos_modificar`).
#[utoipa::path(
    delete,
    path = "/api/v1/docs/documentos/{id}/vinculos/{vinculo_id}",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador del documento"),
        ("vinculo_id" = String, Path, description = "Identificador del vínculo")
    ),
    responses(
        (status = 204, description = "Vínculo quitado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El documento o el vínculo no existen", body = crate::error::Problema)
    )
)]
pub async fn desvincular_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((id, vinculo_id)): Path<(String, String)>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .desvincular_documento(
            &actual.sesion.sujeto,
            id_de(&id, "documento")?,
            id_de(&vinculo_id, "vínculo")?,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Papelera
// ---------------------------------------------------------------------------------------------

/// Carpetas y documentos en la papelera de los departamentos que se pueden consultar (permiso
/// `docs.documentos_ver`; PI-93).
#[utoipa::path(
    get,
    path = "/api/v1/docs/papelera",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Contenido de la papelera, de lo más antiguo a lo más reciente", body = PapeleraApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn consultar_papelera(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<PapeleraApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let papelera = servicio(&estado)
        .consultar_papelera(&actual.sesion.sujeto)
        .await?;
    Ok(Json(papelera.into()))
}

/// Vacía la papelera de los departamentos en los que se puede eliminar (permiso
/// `docs.documentos_eliminar`; P-08).
///
/// Sin `todo`, solo elimina lo que ya ha cumplido el plazo de recuperación. Nada se borra solo
/// (RN-18): la papelera se vacía a mano (decisión del 16 dic 2026, PI-93).
#[utoipa::path(
    post,
    path = "/api/v1/docs/papelera/vaciar",
    tag = "docs",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaVaciar),
    responses(
        (status = 200, description = "Cuánto se ha eliminado", body = VaciadoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn vaciar_papelera(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaVaciar>,
) -> Result<Json<VaciadoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let v = servicio(&estado)
        .vaciar_papelera(&actual.sesion.sujeto, consulta.todo.unwrap_or(false))
        .await?;
    Ok(Json(VaciadoApi {
        documentos: v.documentos,
        carpetas: v.carpetas,
    }))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nombre_va_en_la_cabecera_tambien_con_tildes() {
        let v = disposicion("Año fiscal \"2026\".xlsx");
        assert_eq!(
            v.to_str().expect("ASCII"),
            "attachment; filename=\"A_o fiscal _2026_.xlsx\"; \
             filename*=UTF-8''A%C3%B1o%20fiscal%20%222026%22.xlsx"
        );
    }
}
