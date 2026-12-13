//! Rutas de los parámetros del sistema (propuesta, ADR-0010).
//!
//! Quién puede verlos y cambiarlos lo decide [`ident::parametros`]: hoy, solo el
//! superadministrador.

use axum::extract::{Path, State};
use axum::routing::{get, patch};
use axum::{Json, Router};
use chrono::SecondsFormat;
use ident::parametros::ParametroSistema;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::{Cuerpo, SesionActual, servicio};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;

/// Rutas de parámetros, relativas a `/api/v1/ident`.
pub(super) fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/parametros", get(listar_parametros))
        .route("/parametros/{clave}", patch(cambiar_parametro))
}

/// Parámetro del sistema.
#[derive(Debug, Serialize, ToSchema)]
pub struct Parametro {
    /// Clave con el prefijo del módulo.
    #[schema(example = "auditoria.retencion_dias")]
    pub clave: String,
    /// Valor, siempre como texto.
    #[schema(example = "365")]
    pub valor: String,
    /// `entero`, `decimal`, `texto`, `booleano` o `json`.
    pub tipo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
    /// Último cambio en UTC (ISO 8601). No se envía si conserva el valor inicial.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub actualizado_en: Option<String>,
}

impl From<ParametroSistema> for Parametro {
    fn from(p: ParametroSistema) -> Self {
        Self {
            clave: p.clave,
            valor: p.valor,
            tipo: p.tipo,
            descripcion: p.descripcion,
            actualizado_en: p
                .actualizado_en
                .map(|t| t.to_rfc3339_opts(SecondsFormat::Millis, true)),
        }
    }
}

/// Lista de parámetros. No se pagina: son pocos.
#[derive(Debug, Serialize, ToSchema)]
pub struct ListaParametros {
    pub datos: Vec<Parametro>,
}

/// Nuevo valor de un parámetro.
#[derive(Deserialize, ToSchema)]
pub struct PeticionCambiarParametro {
    /// Valor como texto; debe casar con el tipo del parámetro (los decimales, con punto; los
    /// booleanos, `true` o `false`).
    #[schema(example = "365")]
    pub valor: String,
}

/// Lista los parámetros del sistema (permiso `ident.parametros_gestionar`).
///
/// Solo el superadministrador.
#[utoipa::path(
    get,
    path = "/api/v1/ident/parametros",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Parámetros, ordenados por clave", body = ListaParametros),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn listar_parametros(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<ListaParametros>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let datos = servicio(&estado)
        .listar_parametros(&actual.sesion.sujeto)
        .await?;
    Ok(Json(ListaParametros {
        datos: datos.into_iter().map(Into::into).collect(),
    }))
}

/// Cambia el valor de un parámetro (permiso `ident.parametros_gestionar`).
///
/// Solo el superadministrador. El cambio vale desde ese momento y queda en la auditoría.
#[utoipa::path(
    patch,
    path = "/api/v1/ident/parametros/{clave}",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("clave" = String, Path, description = "Clave del parámetro")),
    request_body = PeticionCambiarParametro,
    responses(
        (status = 200, description = "Parámetro como queda", body = Parametro),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El parámetro no existe", body = crate::error::Problema),
        (status = 422, description = "El valor no casa con el tipo del parámetro", body = crate::error::Problema)
    )
)]
pub async fn cambiar_parametro(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(clave): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionCambiarParametro>,
) -> Result<Json<Parametro>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let parametro = servicio(&estado)
        .cambiar_parametro(&actual.sesion.sujeto, &clave, &peticion.valor)
        .await?;
    Ok(Json(parametro.into()))
}
