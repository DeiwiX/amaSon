//! Traducción de [`ErrorNucleo`] a respuestas RFC 9457 (`application/problem+json`).

use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use nucleo::ErrorNucleo;
use serde::Serialize;
use utoipa::ToSchema;

/// Cuerpo de error común de la API (RFC 9457).
#[derive(Debug, Serialize, ToSchema)]
pub struct Problema {
    /// URI que identifica el tipo de problema.
    #[serde(rename = "type")]
    pub tipo: String,
    /// Resumen corto del problema.
    pub title: String,
    /// Código HTTP.
    pub status: u16,
    /// Explicación para la persona usuaria.
    pub detail: String,
    /// Código estable del error (`validacion`, `prohibido`...).
    pub codigo: String,
    /// Campo afectado, en errores de validación.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub campo: Option<String>,
}

/// Envoltorio para devolver [`ErrorNucleo`] desde los manejadores.
#[derive(Debug)]
pub struct ErrorApi(pub ErrorNucleo);

impl From<ErrorNucleo> for ErrorApi {
    fn from(e: ErrorNucleo) -> Self {
        Self(e)
    }
}

/// Estado HTTP que corresponde a cada error de dominio.
pub fn estado_http(e: &ErrorNucleo) -> StatusCode {
    match e {
        ErrorNucleo::Validacion { .. } => StatusCode::UNPROCESSABLE_ENTITY,
        ErrorNucleo::NoEncontrado(_) => StatusCode::NOT_FOUND,
        ErrorNucleo::NoAutenticado => StatusCode::UNAUTHORIZED,
        ErrorNucleo::Prohibido { .. } => StatusCode::FORBIDDEN,
        ErrorNucleo::Conflicto(_) => StatusCode::CONFLICT,
        ErrorNucleo::NoDisponible(_) => StatusCode::SERVICE_UNAVAILABLE,
        ErrorNucleo::Interno(_) => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

/// Construye una respuesta `application/problem+json`.
pub fn problema(
    status: StatusCode,
    codigo: &str,
    detalle: &str,
    campo: Option<String>,
) -> Response {
    let cuerpo = Problema {
        tipo: format!("https://amason.local/problemas/{codigo}"),
        title: status.canonical_reason().unwrap_or("Error").to_string(),
        status: status.as_u16(),
        detail: detalle.to_string(),
        codigo: codigo.to_string(),
        campo,
    };
    let mut r = (status, Json(cuerpo)).into_response();
    r.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    r
}

impl IntoResponse for ErrorApi {
    fn into_response(self) -> Response {
        let e = self.0;
        if let ErrorNucleo::Interno(detalle) = &e {
            // El detalle técnico solo va al registro, nunca al cliente.
            tracing::error!(%detalle, "error interno");
        }
        let campo = match &e {
            ErrorNucleo::Validacion { campo, .. } => Some(campo.clone()),
            _ => None,
        };
        let mut respuesta = problema(estado_http(&e), e.codigo(), &e.to_string(), campo);
        if let ErrorNucleo::Prohibido { permiso } = &e {
            // Para que la capa de auditoría sepa qué permiso faltaba (crate::denegados).
            respuesta
                .extensions_mut()
                .insert(crate::denegados::PermisoDenegado(permiso.clone()));
        }
        respuesta
    }
}
