//! Rutas de gestión de usuarios y de sus roles (propuesta, ADR-0010).
//!
//! Las reglas (quién ve a quién, quién asigna qué rol, bajas con cierre de sesiones) están en
//! [`ident::gestion`]; aquí solo se valida el formato y se traduce el resultado.

use axum::extract::rejection::QueryRejection;
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::{NaiveDate, SecondsFormat, Utc};
use ident::gestion::{
    CambiosUsuario, EstadoUsuario, FiltroUsuarios, NuevaAsignacion, ResumenUsuario,
};
use nucleo::ErrorNucleo;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::{Cuerpo, RespuestaCreado, SesionActual, servicio};
use crate::error::{ErrorApi, problema};
use crate::estado::EstadoApp;

/// Rutas de gestión, relativas a `/api/v1/ident`.
pub(super) fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/usuarios", get(listar_usuarios))
        .route(
            "/usuarios/{id}",
            delete(dar_de_baja_usuario).patch(modificar_usuario),
        )
        .route("/usuarios/{id}/eliminar", post(eliminar_usuario))
        .route("/usuarios/{id}/reactivar", post(reactivar_usuario))
        .route("/usuarios/{id}/roles", post(asignar_rol))
        .route("/usuarios/{id}/roles/{asignacion_id}", delete(retirar_rol))
}

/// Parámetros de la URL. Si no son válidos, responde con un problema RFC 9457.
pub struct Consulta<T>(pub T);

impl<S, T> FromRequestParts<S> for Consulta<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = Response;

    async fn from_request_parts(partes: &mut Parts, estado: &S) -> Result<Self, Self::Rejection> {
        match Query::<T>::from_request_parts(partes, estado).await {
            Ok(Query(valor)) => Ok(Consulta(valor)),
            Err(rechazo) => Err(consulta_no_valida(&rechazo)),
        }
    }
}

fn consulta_no_valida(rechazo: &QueryRejection) -> Response {
    let texto = rechazo.body_text();
    // Axum antepone su mensaje a la ruta del parámetro que identifica Serde.
    let campo = texto
        .strip_prefix("Failed to deserialize query string: ")
        .and_then(|error| {
            if let Some(nombre) = error
                .strip_prefix("duplicate field `")
                .or_else(|| error.strip_prefix("missing field `"))
            {
                nombre.split_once('`').map(|(campo, _)| campo)
            } else {
                error.split_once(": ").map(|(campo, _)| campo)
            }
        })
        .filter(|campo| {
            !campo.is_empty()
                && campo
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        });
    let detalle = match campo {
        Some(campo) => format!("El parámetro «{campo}» no tiene un valor válido"),
        None => "Los parámetros de la URL no son válidos".into(),
    };
    problema(
        StatusCode::UNPROCESSABLE_ENTITY,
        "consulta_no_valida",
        &detalle,
        campo.map(str::to_owned),
    )
}

/// Un identificador que no es un número no puede existir: 404, no 400.
pub(super) fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Estado de una cuenta.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoUsuarioApi {
    Activo,
    Bloqueado,
    Baja,
}

impl From<EstadoUsuarioApi> for EstadoUsuario {
    fn from(e: EstadoUsuarioApi) -> Self {
        match e {
            EstadoUsuarioApi::Activo => EstadoUsuario::Activo,
            EstadoUsuarioApi::Bloqueado => EstadoUsuario::Bloqueado,
            EstadoUsuarioApi::Baja => EstadoUsuario::Baja,
        }
    }
}

/// Filtros y página del listado de usuarios.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaUsuarios {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Código de departamento: solo usuarios con un rol vigente en él.
    #[param(example = "VENT")]
    pub departamento: Option<String>,
    pub estado: Option<EstadoUsuarioApi>,
    /// Código de rol: solo usuarios con ese rol vigente, en cualquier departamento.
    #[param(example = "VENTAS")]
    pub rol: Option<String>,
    /// Texto contenido en el nombre o en el correo.
    pub buscar: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `nombre_visible`, `correo`, `estado`, `tipo`, `ultimo_acceso`.
    /// Sin él, por nombre visible.
    pub orden: Option<String>,
}

/// Rol de un usuario.
#[derive(Debug, Serialize, ToSchema)]
pub struct RolUsuario {
    /// Identificador de la asignación, como texto. Es el que se usa para retirarla.
    pub id: String,
    #[schema(example = "VENTAS")]
    pub rol: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub departamento: Option<String>,
    /// Primer día de vigencia (AAAA-MM-DD).
    pub desde: String,
    /// Último día de vigencia (AAAA-MM-DD). No se envía si es indefinido.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hasta: Option<String>,
}

/// Usuario del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct UsuarioListado {
    /// Identificador, como texto.
    pub id: String,
    pub correo: String,
    pub nombre_visible: String,
    /// `interno`, `cliente` o `comercio`.
    pub tipo: String,
    /// `activo`, `bloqueado` o `baja`.
    pub estado: String,
    /// Último inicio de sesión en UTC (ISO 8601). No se envía si nunca ha entrado.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ultimo_acceso: Option<String>,
    /// Roles no caducados.
    pub roles: Vec<RolUsuario>,
}

impl From<ResumenUsuario> for UsuarioListado {
    fn from(u: ResumenUsuario) -> Self {
        Self {
            id: u.id.to_string(),
            correo: u.login,
            nombre_visible: u.nombre_visible,
            tipo: u.tipo,
            estado: u.estado,
            ultimo_acceso: u
                .ultimo_acceso
                .map(|t| t.to_rfc3339_opts(SecondsFormat::Millis, true)),
            roles: u
                .roles
                .into_iter()
                .map(|r| RolUsuario {
                    id: r.id.to_string(),
                    rol: r.rol,
                    departamento: r.departamento,
                    desde: r.desde.to_string(),
                    hasta: r.hasta.map(|f| f.to_string()),
                })
                .collect(),
        }
    }
}

/// Página del listado de usuarios.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaUsuarios {
    pub datos: Vec<UsuarioListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Usuarios que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Cambios sobre un usuario. Lo que no se envía no se toca.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarUsuario {
    /// Correo con el que entra.
    #[schema(example = "ana.lopez@amason.example")]
    pub correo: Option<String>,
    pub nombre_visible: Option<String>,
}

/// Rol que se asigna a un usuario.
#[derive(Deserialize, ToSchema)]
pub struct PeticionAsignarRol {
    /// Código del rol.
    #[schema(example = "VENTAS")]
    pub rol: String,
    /// Código del departamento en el que lo tendrá.
    #[schema(example = "VENT")]
    pub departamento: Option<String>,
    /// Último día de vigencia (AAAA-MM-DD). Si falta, el rol es indefinido.
    #[schema(example = "2027-01-31")]
    pub hasta: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Lista usuarios con sus roles (permiso `ident.usuarios_ver`).
///
/// Administración ve a todos. Quien tiene el permiso solo para su departamento ve únicamente a
/// quienes tienen un rol vigente en él.
#[utoipa::path(
    get,
    path = "/api/v1/ident/usuarios",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaUsuarios),
    responses(
        (status = 200, description = "Página de usuarios, por defecto ordenados por nombre", body = PaginaUsuarios),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso, o departamento fuera de su alcance", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_usuarios(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaUsuarios>,
) -> Result<Json<PaginaUsuarios>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_usuarios(
            &actual.sesion.sujeto,
            &FiltroUsuarios {
                departamento: consulta.departamento.as_deref(),
                estado: consulta.estado.map(Into::into),
                rol: consulta.rol.as_deref(),
                buscar: consulta.buscar.as_deref(),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaUsuarios {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Cambia el correo o el nombre de un usuario (permiso `ident.usuarios_modificar`).
///
/// Un jefe solo modifica a quienes trabajan únicamente en su departamento, y solo un
/// superadministrador modifica a otro. La contraseña, el estado y los roles tienen sus propias
/// rutas.
#[utoipa::path(
    patch,
    path = "/api/v1/ident/usuarios/{id}",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del usuario")),
    request_body = PeticionModificarUsuario,
    responses(
        (status = 204, description = "Usuario modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso sobre ese usuario", body = crate::error::Problema),
        (status = 404, description = "El usuario no existe", body = crate::error::Problema),
        (status = 409, description = "Ya existe otro usuario con ese correo", body = crate::error::Problema),
        (status = 422, description = "Correo o nombre no válidos, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_usuario(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarUsuario>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "usuario")?;
    servicio(&estado)
        .modificar_usuario(
            &actual.sesion.sujeto,
            id,
            &CambiosUsuario {
                login: peticion.correo.as_deref(),
                nombre_visible: peticion.nombre_visible.as_deref(),
            },
        )
        .await
        .map_err(|e| match e {
            // El dominio llama «login» a lo que el contrato llama «correo».
            ErrorNucleo::Validacion { campo, mensaje } if campo == "login" => {
                ErrorNucleo::validacion("correo", mensaje)
            }
            otro => otro,
        })?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente a un usuario (permiso `ident.usuarios_eliminar`).
///
/// No tiene vuelta atrás: el usuario debe estar ya dado de baja. Si figura en otros registros
/// que hay que conservar, no se elimina y se queda de baja.
#[utoipa::path(
    post,
    path = "/api/v1/ident/usuarios/{id}/eliminar",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del usuario")),
    responses(
        (status = 204, description = "Usuario eliminado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El usuario no existe", body = crate::error::Problema),
        (status = 409, description = "No está dado de baja, o figura en registros que hay que conservar", body = crate::error::Problema)
    )
)]
pub async fn eliminar_usuario(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "usuario")?;
    let actor = &actual.sesion.sujeto;
    match servicio(&estado).eliminar_usuario(actor, id).await {
        // El buzón vacío que se crea con la cuenta (hoja del cliente, bloque 5) no es historial:
        // si es lo único que la retiene, se quita y se vuelve a intentar. `ident` ya ha
        // comprobado el permiso y que la cuenta está de baja.
        Err(ErrorNucleo::Conflicto(motivo)) if estado.modulo_activo(::correo::CODIGO) => {
            if ::correo::servicio::ServicioCorreo::new(estado.pool.clone())
                .quitar_buzon_vacio(actor.usuario_id, id)
                .await?
            {
                servicio(&estado).eliminar_usuario(actor, id).await?;
            } else {
                return Err(ErrorNucleo::Conflicto(motivo).into());
            }
        }
        r => r?,
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja a un usuario y cierra sus sesiones (permiso `ident.usuarios_dar_baja`).
///
/// La cuenta se conserva y se puede reactivar. No es la eliminación definitiva.
#[utoipa::path(
    delete,
    path = "/api/v1/ident/usuarios/{id}",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del usuario")),
    responses(
        (status = 204, description = "Usuario dado de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El usuario no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja, es uno mismo o es el único superadministrador", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_usuario(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "usuario")?;
    servicio(&estado)
        .dar_de_baja_usuario(&actual.sesion.sujeto, id, Utc::now())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva a un usuario dado de baja (permiso `ident.usuarios_dar_baja`).
#[utoipa::path(
    post,
    path = "/api/v1/ident/usuarios/{id}/reactivar",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del usuario")),
    responses(
        (status = 204, description = "Usuario reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El usuario no existe", body = crate::error::Problema),
        (status = 409, description = "El usuario no estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_usuario(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "usuario")?;
    servicio(&estado)
        .reactivar_usuario(&actual.sesion.sujeto, id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Asigna un rol a un usuario (permiso `ident.roles_asignar`).
///
/// Un jefe solo asigna roles de empleado de su departamento. Los roles de administrador y de
/// jefe los asigna quien gestiona permisos, y el de superadministrador, otro superadministrador.
#[utoipa::path(
    post,
    path = "/api/v1/ident/usuarios/{id}/roles",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del usuario")),
    request_body = PeticionAsignarRol,
    responses(
        (status = 201, description = "Rol asignado; devuelve el identificador de la asignación", body = RespuestaCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso para asignar ese rol", body = crate::error::Problema),
        (status = 404, description = "El usuario no existe", body = crate::error::Problema),
        (status = 409, description = "Ya tiene ese rol, o el usuario está de baja", body = crate::error::Problema),
        (status = 422, description = "Rol, departamento o fecha no válidos", body = crate::error::Problema)
    )
)]
pub async fn asignar_rol(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionAsignarRol>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "usuario")?;
    let hasta = peticion
        .hasta
        .as_deref()
        .map(|t| NaiveDate::parse_from_str(t, "%Y-%m-%d"))
        .transpose()
        .map_err(|_| ErrorNucleo::validacion("hasta", "debe ser una fecha AAAA-MM-DD"))?;
    let asignacion = servicio(&estado)
        .asignar_rol(
            &actual.sesion.sujeto,
            id,
            &NuevaAsignacion {
                rol: &peticion.rol,
                departamento: peticion.departamento.as_deref(),
                hasta,
            },
            Utc::now(),
        )
        .await?;
    let cuerpo = RespuestaCreado {
        id: asignacion.to_string(),
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Retira un rol a un usuario, con efecto inmediato (permiso `ident.roles_asignar`).
#[utoipa::path(
    delete,
    path = "/api/v1/ident/usuarios/{id}/roles/{asignacion_id}",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador del usuario"),
        ("asignacion_id" = String, Path, description = "Identificador de la asignación del rol")
    ),
    responses(
        (status = 204, description = "Rol retirado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso para retirar ese rol", body = crate::error::Problema),
        (status = 404, description = "El usuario no existe o no tiene esa asignación", body = crate::error::Problema),
        (status = 409, description = "Es el único superadministrador activo", body = crate::error::Problema)
    )
)]
pub async fn retirar_rol(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((id, asignacion_id)): Path<(String, String)>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de(&id, "usuario")?;
    let asignacion_id = id_de(&asignacion_id, "rol del usuario")?;
    servicio(&estado)
        .retirar_rol(&actual.sesion.sujeto, id, asignacion_id, Utc::now())
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
