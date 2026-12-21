//! Rutas de roles, catálogo de permisos y concesiones (propuesta, ADR-0010).
//!
//! Las reglas (quién concede qué, roles de sistema, permisos sensibles) están en
//! [`ident::roles`]; aquí solo se valida el formato y se traduce el resultado.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use ident::permisos::Ambito;
use ident::roles::{
    CambiosRol, ConcesionRol, EstadoAlta, NuevaConcesion, NuevoRol, Pagina, Paginacion,
};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::gestion::{Consulta, id_de};
use super::{Cuerpo, RespuestaCreado, SesionActual, servicio};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;

/// Rutas de roles y permisos, relativas a `/api/v1/ident`.
pub(super) fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/roles", get(listar_roles).post(crear_rol))
        .route(
            "/roles/{codigo}",
            delete(dar_de_baja_rol).patch(modificar_rol),
        )
        .route("/roles/{codigo}/reactivar", post(reactivar_rol))
        .route(
            "/roles/{codigo}/permisos",
            get(listar_permisos_de_rol).post(conceder_permiso),
        )
        .route(
            "/roles/{codigo}/permisos/{concesion_id}",
            delete(retirar_permiso),
        )
        .route("/departamentos", get(listar_departamentos))
        .route("/permisos", get(listar_permisos))
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Situación de un rol.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoAltaApi {
    Alta,
    Baja,
}

impl From<EstadoAltaApi> for EstadoAlta {
    fn from(e: EstadoAltaApi) -> Self {
        match e {
            EstadoAltaApi::Alta => EstadoAlta::Alta,
            EstadoAltaApi::Baja => EstadoAlta::Baja,
        }
    }
}

/// Sobre qué datos vale un permiso concedido.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum AmbitoApi {
    /// Solo los datos del departamento en el que se tiene el rol.
    Propio,
    /// Los datos de cualquier departamento.
    Todos,
}

impl From<AmbitoApi> for Ambito {
    fn from(a: AmbitoApi) -> Self {
        match a {
            AmbitoApi::Propio => Ambito::DepartamentoPropio,
            AmbitoApi::Todos => Ambito::Todos,
        }
    }
}

impl From<Ambito> for AmbitoApi {
    fn from(a: Ambito) -> Self {
        match a {
            Ambito::DepartamentoPropio => AmbitoApi::Propio,
            Ambito::Todos => AmbitoApi::Todos,
        }
    }
}

/// Página de un catálogo.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaPagina {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `nombre`, `estado`.
    /// Sin él, por código.
    pub orden: Option<String>,
}

/// Página de permisos concedidos a un rol.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaConcesiones {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `permiso`, `ambito`, `departamento`.
    /// Sin él, por código de permiso y de departamento.
    pub orden: Option<String>,
}

/// Filtros y página del listado de roles.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaRoles {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoAltaApi>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `nombre`, `estado`.
    /// Sin él, por código.
    pub orden: Option<String>,
}

/// Filtros y página del catálogo de permisos.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaPermisos {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Código del módulo que declara los permisos.
    #[param(example = "ident")]
    pub modulo: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `modulo`.
    /// Sin él, por código.
    pub orden: Option<String>,
}

fn paginacion(pagina: Option<u32>, tam: Option<u32>) -> Paginacion {
    let defecto = Paginacion::default();
    Paginacion {
        pagina: pagina.unwrap_or(defecto.pagina),
        tam: tam.unwrap_or(defecto.tam),
    }
}

/// Rol del catálogo.
#[derive(Debug, Serialize, ToSchema)]
pub struct RolCatalogo {
    /// Código del rol. Es su identificador en las rutas.
    #[schema(example = "VENTAS")]
    pub codigo: String,
    pub nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
    /// Predefinido: no se modifica ni se da de baja.
    pub es_sistema: bool,
    /// `alta` o `baja`.
    pub estado: String,
}

/// Página del listado de roles.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaRoles {
    pub datos: Vec<RolCatalogo>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Departamento.
#[derive(Debug, Serialize, ToSchema)]
pub struct DepartamentoCatalogo {
    #[schema(example = "VENT")]
    pub codigo: String,
    pub nombre: String,
    /// `alta` o `baja`.
    pub estado: String,
}

/// Página del listado de departamentos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaDepartamentos {
    pub datos: Vec<DepartamentoCatalogo>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Permiso que declara un módulo.
#[derive(Debug, Serialize, ToSchema)]
pub struct PermisoCatalogoApi {
    #[schema(example = "ident.usuarios_ver")]
    pub codigo: String,
    pub modulo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
    /// Afecta a datos sensibles: solo se concede expresamente.
    pub sensible: bool,
}

/// Página del catálogo de permisos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaPermisos {
    pub datos: Vec<PermisoCatalogoApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Permiso concedido a un rol.
#[derive(Debug, Serialize, ToSchema)]
pub struct PermisoDeRol {
    /// Identificador de la concesión, como texto. Es el que se usa para retirarla.
    pub id: String,
    #[schema(example = "ident.usuarios_ver")]
    pub permiso: String,
    pub sensible: bool,
    /// Si se envía, solo vale para quienes tienen el rol en ese departamento.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub departamento: Option<String>,
    pub ambito: AmbitoApi,
}

impl From<ConcesionRol> for PermisoDeRol {
    fn from(c: ConcesionRol) -> Self {
        Self {
            id: c.id.to_string(),
            permiso: c.permiso,
            sensible: c.sensible,
            departamento: c.departamento,
            ambito: c.ambito.into(),
        }
    }
}

/// Página de los permisos de un rol.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaPermisosDeRol {
    pub datos: Vec<PermisoDeRol>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Rol nuevo.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoRol {
    /// Entre 2 y 40 caracteres: mayúsculas sin tilde, cifras y guion bajo, empezando por letra.
    #[schema(example = "AUDITOR")]
    pub codigo: String,
    #[schema(example = "Auditor interno")]
    pub nombre: String,
    pub descripcion: Option<String>,
}

/// Cambios sobre un rol. Lo que no se envía no se toca.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarRol {
    pub nombre: Option<String>,
    /// Una cadena vacía borra la descripción.
    pub descripcion: Option<String>,
}

/// Permiso que se concede a un rol.
#[derive(Deserialize, ToSchema)]
pub struct PeticionConcederPermiso {
    /// Código del permiso.
    #[schema(example = "ident.usuarios_ver")]
    pub permiso: String,
    /// Si se envía, solo para quienes tienen el rol en ese departamento.
    #[schema(example = "VENT")]
    pub departamento: Option<String>,
    pub ambito: AmbitoApi,
}

/// Reparte una página del dominio en los campos del contrato.
fn partes<T, U: From<T>>(p: Pagina<T>) -> (Vec<U>, u32, u32, u64) {
    (
        p.datos.into_iter().map(Into::into).collect(),
        p.pagina,
        p.tam,
        p.total,
    )
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Lista los roles (permiso `ident.permisos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/ident/roles",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaRoles),
    responses(
        (status = 200, description = "Página de roles, por defecto ordenados por código", body = PaginaRoles),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_roles(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaRoles>,
) -> Result<Json<PaginaRoles>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_roles(
            &actual.sesion.sujeto,
            consulta.estado.map(Into::into),
            paginacion(consulta.pagina, consulta.tam),
            consulta.orden.as_deref(),
        )
        .await?;
    Ok(Json(PaginaRoles {
        datos: pagina
            .datos
            .into_iter()
            .map(|r| RolCatalogo {
                codigo: r.codigo,
                nombre: r.nombre,
                descripcion: r.descripcion,
                es_sistema: r.es_sistema,
                estado: r.estado,
            })
            .collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Lista los departamentos (permiso `ident.permisos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/ident/departamentos",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaPagina),
    responses(
        (status = 200, description = "Página de departamentos, por defecto ordenados por código", body = PaginaDepartamentos),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_departamentos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaPagina>,
) -> Result<Json<PaginaDepartamentos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_departamentos(
            &actual.sesion.sujeto,
            paginacion(consulta.pagina, consulta.tam),
            consulta.orden.as_deref(),
        )
        .await?;
    Ok(Json(PaginaDepartamentos {
        datos: pagina
            .datos
            .into_iter()
            .map(|d| DepartamentoCatalogo {
                codigo: d.codigo,
                nombre: d.nombre,
                estado: d.estado,
            })
            .collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Lista el catálogo de permisos que declaran los módulos (permiso `ident.permisos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/ident/permisos",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaPermisos),
    responses(
        (status = 200, description = "Página de permisos, por defecto ordenados por código", body = PaginaPermisos),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_permisos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaPermisos>,
) -> Result<Json<PaginaPermisos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_permisos(
            &actual.sesion.sujeto,
            consulta.modulo.as_deref(),
            paginacion(consulta.pagina, consulta.tam),
            consulta.orden.as_deref(),
        )
        .await?;
    Ok(Json(PaginaPermisos {
        datos: pagina
            .datos
            .into_iter()
            .map(|p| PermisoCatalogoApi {
                codigo: p.codigo,
                modulo: p.modulo,
                descripcion: p.descripcion,
                sensible: p.sensible,
            })
            .collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Lista los permisos concedidos a un rol (permiso `ident.permisos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/ident/roles/{codigo}/permisos",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Código del rol"), ConsultaConcesiones),
    responses(
        (status = 200, description = "Página de permisos del rol, por defecto ordenados por código", body = PaginaPermisosDeRol),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El rol no existe", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_permisos_de_rol(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
    Consulta(consulta): Consulta<ConsultaConcesiones>,
) -> Result<Json<PaginaPermisosDeRol>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_concesiones(
            &actual.sesion.sujeto,
            &codigo,
            paginacion(consulta.pagina, consulta.tam),
            consulta.orden.as_deref(),
        )
        .await?;
    let (datos, pagina, tam, total) = partes(pagina);
    Ok(Json(PaginaPermisosDeRol {
        datos,
        pagina,
        tam,
        total,
    }))
}

/// Crea un rol nuevo, sin permisos (permiso `ident.roles_gestionar`).
///
/// Los permisos se le conceden después, uno a uno.
#[utoipa::path(
    post,
    path = "/api/v1/ident/roles",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoRol,
    responses(
        (status = 201, description = "Rol creado; devuelve su código, que es su identificador en las rutas", body = RespuestaCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe un rol con ese código", body = crate::error::Problema),
        (status = 422, description = "Código, nombre o descripción no válidos", body = crate::error::Problema)
    )
)]
pub async fn crear_rol(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoRol>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .crear_rol(
            &actual.sesion.sujeto,
            &NuevoRol {
                codigo: &peticion.codigo,
                nombre: &peticion.nombre,
                descripcion: peticion.descripcion.as_deref(),
            },
        )
        .await?;
    let cuerpo = RespuestaCreado {
        id: peticion.codigo,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Cambia el nombre o la descripción de un rol (permiso `ident.roles_gestionar`).
///
/// El código no cambia. Los roles de sistema no se modifican.
#[utoipa::path(
    patch,
    path = "/api/v1/ident/roles/{codigo}",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Código del rol")),
    request_body = PeticionModificarRol,
    responses(
        (status = 204, description = "Rol modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El rol no existe", body = crate::error::Problema),
        (status = 409, description = "Es un rol de sistema", body = crate::error::Problema),
        (status = 422, description = "Nombre o descripción no válidos, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_rol(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarRol>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_rol(
            &actual.sesion.sujeto,
            &codigo,
            &CambiosRol {
                nombre: peticion.nombre.as_deref(),
                descripcion: peticion.descripcion.as_deref(),
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja un rol (permiso `ident.roles_gestionar`).
///
/// El rol y sus permisos se conservan y se puede reactivar. No se da de baja un rol de sistema
/// ni uno que alguien tenga asignado.
#[utoipa::path(
    delete,
    path = "/api/v1/ident/roles/{codigo}",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Código del rol")),
    responses(
        (status = 204, description = "Rol dado de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El rol no existe", body = crate::error::Problema),
        (status = 409, description = "Es de sistema, ya estaba de baja o alguien lo tiene asignado", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_rol(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .dar_de_baja_rol(&actual.sesion.sujeto, &codigo)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva un rol dado de baja, con los permisos que tenía (permiso `ident.roles_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/ident/roles/{codigo}/reactivar",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Código del rol")),
    responses(
        (status = 204, description = "Rol reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El rol no existe", body = crate::error::Problema),
        (status = 409, description = "El rol no estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_rol(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .reactivar_rol(&actual.sesion.sujeto, &codigo)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Concede un permiso a un rol, con efecto inmediato (permiso `ident.permisos_gestionar`).
///
/// El permiso de gestionar permisos y el de cambiar los parámetros del sistema solo los concede
/// un superadministrador. Un permiso sensible no se concede a los jefes con ámbito `todos`.
#[utoipa::path(
    post,
    path = "/api/v1/ident/roles/{codigo}/permisos",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("codigo" = String, Path, description = "Código del rol")),
    request_body = PeticionConcederPermiso,
    responses(
        (status = 201, description = "Permiso concedido; devuelve el identificador de la concesión", body = RespuestaCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso para conceder ese permiso", body = crate::error::Problema),
        (status = 404, description = "El rol no existe", body = crate::error::Problema),
        (status = 409, description = "El rol ya lo tiene o está dado de baja", body = crate::error::Problema),
        (status = 422, description = "Permiso, departamento o ámbito no válidos para ese rol", body = crate::error::Problema)
    )
)]
pub async fn conceder_permiso(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(codigo): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionConcederPermiso>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let concesion = servicio(&estado)
        .conceder_permiso(
            &actual.sesion.sujeto,
            &codigo,
            &NuevaConcesion {
                permiso: &peticion.permiso,
                departamento: peticion.departamento.as_deref(),
                ambito: peticion.ambito.into(),
            },
        )
        .await?;
    let cuerpo = RespuestaCreado {
        id: concesion.to_string(),
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Retira un permiso a un rol, con efecto inmediato (permiso `ident.permisos_gestionar`).
#[utoipa::path(
    delete,
    path = "/api/v1/ident/roles/{codigo}/permisos/{concesion_id}",
    tag = "ident",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("codigo" = String, Path, description = "Código del rol"),
        ("concesion_id" = String, Path, description = "Identificador de la concesión")
    ),
    responses(
        (status = 204, description = "Permiso retirado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso para retirar ese permiso", body = crate::error::Problema),
        (status = 404, description = "El rol no existe o no tiene esa concesión", body = crate::error::Problema)
    )
)]
pub async fn retirar_permiso(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((codigo, concesion_id)): Path<(String, String)>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let concesion_id = id_de(&concesion_id, "permiso del rol")?;
    servicio(&estado)
        .retirar_permiso(&actual.sesion.sujeto, &codigo, concesion_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
