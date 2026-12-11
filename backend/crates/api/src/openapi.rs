//! Contrato OpenAPI generado desde el código (ADR-0003).

use utoipa::OpenApi;

use crate::error::Problema;
use crate::estado::InfoModulo;
use crate::rutas::{self, RespuestaSalud};

/// Documento OpenAPI de la API v1. Cada módulo añadirá aquí sus rutas y esquemas.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "API de amaSón",
        description = "API REST del ERP de amaSón. Errores en formato RFC 9457 (Problema).",
        version = "1.0.0"
    ),
    paths(rutas::salud, rutas::modulos),
    components(schemas(RespuestaSalud, InfoModulo, Problema)),
    tags((name = "nucleo", description = "Estado del servidor y de los módulos"))
)]
pub struct DocApi;

/// Devuelve el contrato en JSON legible, tal como se guarda en `backend/openapi/openapi.json`.
pub fn json() -> String {
    let mut texto = DocApi::openapi()
        .to_pretty_json()
        .unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"));
    texto.push('\n');
    texto
}
