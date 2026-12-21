//! Ruta de consulta de la auditoría (propuesta, ADR-0010).
//!
//! Quién ve qué apuntes lo decide [`ident::auditoria`]; aquí solo se valida el formato de los
//! filtros y se traduce el resultado.

use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, Days, NaiveDate, NaiveTime, SecondsFormat, Utc};
use ident::auditoria::{ApunteAuditoria, FiltroConsulta};
use nucleo::ErrorNucleo;
use nucleo::auditoria::{Accion, ResultadoAccion, TipoApunte};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::gestion::Consulta;
use super::{SesionActual, servicio};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;

/// Rutas de auditoría, relativas a `/api/v1/ident`.
pub(super) fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/auditoria", get(consultar_auditoria))
        .route("/auditoria/exportar", get(exportar_auditoria))
}

/// Filtros y página de la consulta de auditoría.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaAuditoria {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Desde este instante, incluido: fecha (AAAA-MM-DD, en UTC) o fecha y hora ISO 8601.
    #[param(example = "2026-12-01")]
    pub desde: Option<String>,
    /// Hasta este instante: una fecha incluye el día entero; una fecha y hora queda excluida.
    #[param(example = "2026-12-31")]
    pub hasta: Option<String>,
    /// Identificador del usuario que hizo la operación.
    pub usuario: Option<String>,
    /// Código del módulo que registró el apunte.
    #[param(example = "ident")]
    pub modulo: Option<String>,
    /// `acceso`, `consulta`, `alta`, `modificacion`, `baja`, `eliminacion`, `descarga`,
    /// `permiso`, `inicio_sesion`, `fallo_sesion`, `cierre_sesion`, `envio` (correo enviado) o
    /// `recepcion` (correo recibido).
    pub accion: Option<String>,
    /// Grupo de apuntes: `sesion` (inicios, cierres e intentos fallidos), `correo` (enviados,
    /// recibidos y rechazados), `ftp` (lo hecho por SFTP), `documentos`, `datos` (altas, cambios,
    /// bajas y eliminaciones), `permisos` o `consultas` (consultas, accesos y descargas).
    #[param(example = "sesion")]
    pub tipo: Option<String>,
    /// Tabla u objeto afectado.
    #[param(example = "ident_usuario")]
    pub entidad: Option<String>,
    /// Identificador del registro afectado.
    pub entidad_id: Option<String>,
    /// Código del departamento del dato afectado.
    #[param(example = "VENT")]
    pub departamento: Option<String>,
    /// `ok` (éxito), `denegado`, `error` o `fallido` (denegado o error).
    pub resultado: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `momento`, `modulo`, `accion`, `resultado`.
    /// Sin él, del más reciente al más antiguo.
    pub orden: Option<String>,
}

/// Formato y filtros de la exportación de la auditoría (los de la consulta, sin página).
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaExportacion {
    /// `csv` (por defecto) o `pdf`.
    #[param(example = "csv")]
    pub formato: Option<String>,
    /// Desde este instante, incluido: fecha (AAAA-MM-DD, en UTC) o fecha y hora ISO 8601.
    pub desde: Option<String>,
    /// Hasta este instante: una fecha incluye el día entero.
    pub hasta: Option<String>,
    /// Identificador del usuario que hizo la operación.
    pub usuario: Option<String>,
    /// Código del módulo que registró el apunte.
    pub modulo: Option<String>,
    /// Acción, como en la consulta.
    pub accion: Option<String>,
    /// Grupo de apuntes, como en la consulta.
    pub tipo: Option<String>,
    /// Tabla u objeto afectado.
    pub entidad: Option<String>,
    /// Identificador del registro afectado.
    pub entidad_id: Option<String>,
    /// Código del departamento del dato afectado.
    pub departamento: Option<String>,
    /// `ok`, `denegado`, `error` o `fallido`, como en la consulta.
    pub resultado: Option<String>,
    /// Orden, como en la consulta.
    pub orden: Option<String>,
}

impl From<ConsultaExportacion> for (Option<String>, ConsultaAuditoria) {
    fn from(c: ConsultaExportacion) -> Self {
        (
            c.formato,
            ConsultaAuditoria {
                pagina: None,
                tam: None,
                desde: c.desde,
                hasta: c.hasta,
                usuario: c.usuario,
                modulo: c.modulo,
                accion: c.accion,
                tipo: c.tipo,
                entidad: c.entidad,
                entidad_id: c.entidad_id,
                departamento: c.departamento,
                resultado: c.resultado,
                orden: c.orden,
            },
        )
    }
}

/// Quién hizo la operación.
#[derive(Debug, Serialize, ToSchema)]
pub struct AutorApunte {
    /// Identificador, como texto.
    pub id: String,
    /// No se envían si la cuenta ya no existe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub correo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nombre_visible: Option<String>,
}

/// Apunte de auditoría.
#[derive(Debug, Serialize, ToSchema)]
pub struct ApunteApi {
    /// Identificador, como texto.
    pub id: String,
    /// Cuándo, en UTC (ISO 8601).
    pub momento: String,
    /// No se envía en procesos automáticos ni cuando no se conoce al autor.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usuario: Option<AutorApunte>,
    pub modulo: String,
    pub accion: String,
    pub entidad: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entidad_id: Option<String>,
    /// Código del departamento del dato afectado, si lo tiene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub departamento: Option<String>,
    /// Estado anterior y posterior. Nunca llevan contraseñas ni tokens.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub valores_antes: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(value_type = Option<Object>)]
    pub valores_despues: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ip: Option<String>,
    /// `ok`, `denegado` o `error`.
    pub resultado: String,
}

impl From<ApunteAuditoria> for ApunteApi {
    fn from(a: ApunteAuditoria) -> Self {
        Self {
            id: a.id.to_string(),
            momento: a.momento.to_rfc3339_opts(SecondsFormat::Millis, true),
            usuario: a.autor.map(|u| AutorApunte {
                id: u.id.to_string(),
                correo: u.login,
                nombre_visible: u.nombre_visible,
            }),
            modulo: a.modulo,
            accion: a.accion,
            entidad: a.entidad,
            entidad_id: a.entidad_id,
            departamento: a.departamento,
            valores_antes: a.valores_antes,
            valores_despues: a.valores_despues,
            ip: a.ip,
            resultado: a.resultado,
        }
    }
}

/// Página de la auditoría.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaAuditoria {
    pub datos: Vec<ApunteApi>,
    pub pagina: u32,
    pub tam: u32,
    /// Apuntes que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Interpreta una fecha o una fecha y hora. De una fecha sola toma el inicio del día o, si
/// `dia_entero`, el inicio del día siguiente (para que «hasta» incluya ese día).
fn instante(campo: &str, texto: &str, dia_entero: bool) -> Result<DateTime<Utc>, ErrorNucleo> {
    if let Ok(t) = DateTime::parse_from_rfc3339(texto) {
        return Ok(t.with_timezone(&Utc));
    }
    NaiveDate::parse_from_str(texto, "%Y-%m-%d")
        .ok()
        .and_then(|dia| {
            if dia_entero {
                dia.checked_add_days(Days::new(1))
            } else {
                Some(dia)
            }
        })
        .map(|dia| dia.and_time(NaiveTime::MIN).and_utc())
        .ok_or_else(|| {
            ErrorNucleo::validacion(
                campo,
                "debe ser una fecha AAAA-MM-DD o una fecha y hora ISO 8601",
            )
        })
}

/// Consulta la auditoría, del apunte más reciente al más antiguo (permiso `ident.auditoria_ver`).
///
/// Solo la administración (rol Administrador o superadministrador; hoja del cliente, 21 dic
/// 2026): cualquier otro recibe 403 aunque tenga el permiso. Los filtros se combinan (tipo,
/// usuario, fechas, resultado…). Cada consulta queda, a su vez, apuntada: para que las páginas no
/// se desplacen al avanzar, conviene fijar `hasta` en la primera petición.
#[utoipa::path(
    get,
    path = "/api/v1/ident/auditoria",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaAuditoria),
    responses(
        (status = 200, description = "Página de apuntes", body = PaginaAuditoria),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "No es administración, sin permiso, o departamento fuera de su alcance", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Filtro, página o tamaño no válidos u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn consultar_auditoria(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaAuditoria>,
) -> Result<Json<PaginaAuditoria>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let filtro = filtro_de(&consulta)?;
    let pagina = servicio(&estado)
        .consultar_auditoria(&actual.sesion.sujeto, &filtro)
        .await?;
    Ok(Json(PaginaAuditoria {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Traduce los filtros de la consulta.
fn filtro_de(consulta: &ConsultaAuditoria) -> Result<FiltroConsulta<'_>, ErrorNucleo> {
    let desde = consulta
        .desde
        .as_deref()
        .map(|t| instante("desde", t, false))
        .transpose()?;
    let hasta = consulta
        .hasta
        .as_deref()
        .map(|t| instante("hasta", t, true))
        .transpose()?;
    let usuario_id = consulta
        .usuario
        .as_deref()
        .map(|t| {
            t.parse::<u64>()
                .map_err(|_| ErrorNucleo::validacion("usuario", "debe ser un identificador"))
        })
        .transpose()?;
    let accion = consulta
        .accion
        .as_deref()
        .map(|t| {
            Accion::desde_texto(t)
                .ok_or_else(|| ErrorNucleo::validacion("accion", "no es una acción conocida"))
        })
        .transpose()?;
    let fallidos = consulta.resultado.as_deref() == Some("fallido");
    let resultado = consulta
        .resultado
        .as_deref()
        .filter(|_| !fallidos)
        .map(|t| {
            ResultadoAccion::desde_texto(t).ok_or_else(|| {
                ErrorNucleo::validacion("resultado", "debe ser ok, denegado, error o fallido")
            })
        })
        .transpose()?;
    let tipo = consulta
        .tipo
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            TipoApunte::desde_texto(t).ok_or_else(|| {
                ErrorNucleo::validacion(
                    "tipo",
                    "debe ser sesion, correo, ftp, documentos, datos, permisos o consultas",
                )
            })
        })
        .transpose()?;
    Ok(FiltroConsulta {
        desde,
        hasta,
        usuario_id,
        modulo: consulta.modulo.as_deref(),
        accion,
        entidad: consulta.entidad.as_deref(),
        entidad_id: consulta.entidad_id.as_deref(),
        departamento: consulta.departamento.as_deref(),
        resultado,
        tipo,
        fallidos,
        orden: consulta.orden.as_deref(),
        pagina: consulta.pagina.unwrap_or(1),
        tam: consulta.tam.unwrap_or(50),
    })
}

/// Descripción en una línea del filtro aplicado, para la cabecera del PDF.
fn describir_filtro(c: &ConsultaAuditoria) -> String {
    let partes: Vec<String> = [
        ("desde", &c.desde),
        ("hasta", &c.hasta),
        ("usuario", &c.usuario),
        ("módulo", &c.modulo),
        ("tipo", &c.tipo),
        ("acción", &c.accion),
        ("entidad", &c.entidad),
        ("id", &c.entidad_id),
        ("departamento", &c.departamento),
        ("resultado", &c.resultado),
    ]
    .iter()
    .filter_map(|(n, v)| {
        v.as_deref()
            .filter(|t| !t.trim().is_empty())
            .map(|t| format!("{n} {t}"))
    })
    .collect();
    if partes.is_empty() {
        "sin filtro".into()
    } else {
        partes.join(", ")
    }
}

/// Descarga en CSV o PDF los apuntes que cumplen el filtro, hasta 10 000 (permiso
/// `ident.auditoria_ver`; hoja del cliente, 21 dic 2026).
///
/// Mismos filtros y mismo alcance que la consulta; se ignoran `pagina` y `tam`. La descarga
/// queda apuntada en la propia auditoría como `descarga`. El CSV va separado por `;`, en UTF-8
/// con BOM para Excel, e incluye los valores antes y después; el PDF, no.
#[utoipa::path(
    get,
    path = "/api/v1/ident/auditoria/exportar",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaExportacion),
    responses(
        (status = 200, description = "Fichero CSV o PDF", content_type = "text/csv", body = String),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "No es administración, sin permiso, o departamento fuera de su alcance", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Formato no válido (csv o pdf) o filtro no válido", body = crate::error::Problema)
    )
)]
pub async fn exportar_auditoria(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(exportacion): Consulta<ConsultaExportacion>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (formato, consulta): (Option<String>, ConsultaAuditoria) = exportacion.into();
    let formato = formato
        .as_deref()
        .map(|f| f.trim().to_ascii_lowercase())
        .unwrap_or_else(|| "csv".into());
    if formato != "csv" && formato != "pdf" {
        return Err(ErrorNucleo::validacion("formato", "debe ser csv o pdf").into());
    }
    let filtro = filtro_de(&consulta)?;
    let ahora = Utc::now();
    let pagina = servicio(&estado)
        .exportar_auditoria(&actual.sesion.sujeto, &filtro)
        .await?;
    let sello = ahora.format("%Y%m%d-%H%M%S");
    let (tipo, nombre, datos) = if formato == "pdf" {
        (
            "application/pdf",
            format!("auditoria-{sello}.pdf"),
            ident::auditoria_exportar::pdf(
                &pagina.datos,
                pagina.total,
                &describir_filtro(&consulta),
                ahora,
            ),
        )
    } else {
        (
            "text/csv; charset=utf-8",
            format!("auditoria-{sello}.csv"),
            ident::auditoria_exportar::csv(&pagina.datos),
        )
    };
    let mut r = (StatusCode::OK, datos).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(tipo));
    h.insert(
        header::CONTENT_DISPOSITION,
        crate::docs::disposicion(&nombre),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    if let Ok(v) = HeaderValue::from_str(&pagina.total.to_string()) {
        h.insert("x-total-apuntes", v);
    }
    Ok(r)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn fechas_y_horas_de_los_filtros() {
        let t = |texto: &str, dia_entero: bool| {
            instante("desde", texto, dia_entero).map(|t| t.to_rfc3339())
        };
        assert_eq!(
            t("2026-12-13", false).ok().as_deref(),
            Some("2026-12-13T00:00:00+00:00")
        );
        // «hasta» con una fecha sola incluye el día entero.
        assert_eq!(
            t("2026-12-31", true).ok().as_deref(),
            Some("2027-01-01T00:00:00+00:00")
        );
        assert_eq!(
            t("2026-12-13T10:30:00+01:00", true).ok().as_deref(),
            Some("2026-12-13T09:30:00+00:00")
        );
        assert!(t("ayer", false).is_err());
        assert!(t("13/12/2026", false).is_err());
    }
}
