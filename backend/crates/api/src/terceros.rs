//! Rutas HTTP de `terceros` (propuesta, ADR-0010): fichas de clientes y de proveedores.
//!
//! Las reglas (quién puede, qué datos son obligatorios, duplicados) están en
//! [`terceros::clientes`] y [`terceros::proveedores`]; aquí solo se valida el formato y se traduce el resultado.

use axum::extract::{Path, State};
use axum::handler::Handler;
use axum::http::StatusCode;
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use terceros::clientes::{
    CambiosCliente, Cliente, DatosDireccion, FiltroListado, NuevoCliente, ResumenCliente,
};
use terceros::dominio::{EstadoFicha, TipoCliente};
use terceros::proveedores::{
    CambiosProveedor, FiltroListado as FiltroProveedores, NuevoProveedor, Proveedor,
    ResumenProveedor,
};
use terceros::servicio::ServicioTerceros;
use terceros::solicitudes::{
    self as solicitudes, Aprobacion, EstadoSolicitud, FiltroListado as FiltroSolicitudes,
    Solicitud, TipoSolicitud,
};
use utoipa::{IntoParams, ToSchema};

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::limite::{LimitesPeticiones, limitar};
use terceros::alta_clientes::{self, SolicitudDeAltaCliente};

/// Rutas del módulo, relativas a `/api/v1/terceros`.
/// La solicitud pública de alta como cliente lleva límite de peticiones por IP (PI-68, QA-02).
pub fn rutas(limites: &LimitesPeticiones) -> Router<EstadoApp> {
    let limite_alta = middleware::from_fn_with_state(limites.alta_cliente.clone(), limitar);
    Router::new()
        .route("/clientes", get(listar_clientes).post(crear_cliente))
        .route(
            "/clientes/{id}",
            get(consultar_cliente)
                .patch(modificar_cliente)
                .delete(dar_de_baja_cliente),
        )
        .route("/clientes/{id}/reactivar", post(reactivar_cliente))
        .route(
            "/proveedores",
            get(listar_proveedores).post(crear_proveedor),
        )
        .route(
            "/proveedores/{id}",
            get(consultar_proveedor)
                .patch(modificar_proveedor)
                .delete(dar_de_baja_proveedor),
        )
        .route("/proveedores/{id}/reactivar", post(reactivar_proveedor))
        .route("/solicitudes", get(listar_solicitudes))
        .route("/solicitudes/{id}", get(consultar_solicitud))
        .route("/solicitudes/{id}/responder", post(responder_solicitud))
        .route(
            "/solicitudes/alta-cliente",
            post(solicitar_alta_de_cliente.layer(limite_alta)),
        )
        .route("/solicitudes/{id}/aprobar", post(aprobar_solicitud))
        .route(
            "/solicitudes/{id}/aprobar-alta",
            post(aprobar_alta_de_cliente),
        )
        .route("/solicitudes/{id}/rechazar", post(rechazar_solicitud))
}

fn servicio(estado: &EstadoApp) -> ServicioTerceros {
    ServicioTerceros::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str) -> Result<u64, ErrorApi> {
    id_de_un(texto, "cliente")
}

fn id_de_un(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Clase de cliente.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoClienteApi {
    Particular,
    Empresa,
}

impl From<TipoClienteApi> for TipoCliente {
    fn from(t: TipoClienteApi) -> Self {
        match t {
            TipoClienteApi::Particular => TipoCliente::Particular,
            TipoClienteApi::Empresa => TipoCliente::Empresa,
        }
    }
}

/// Estado de una ficha.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoFichaApi {
    Alta,
    Baja,
}

impl From<EstadoFichaApi> for EstadoFicha {
    fn from(e: EstadoFichaApi) -> Self {
        match e {
            EstadoFichaApi::Alta => EstadoFicha::Alta,
            EstadoFichaApi::Baja => EstadoFicha::Baja,
        }
    }
}

/// Filtros y página del listado de clientes.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaClientes {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoFichaApi>,
    pub tipo: Option<TipoClienteApi>,
    /// Texto contenido en el nombre, los apellidos, el correo, el código o el documento fiscal.
    pub buscar: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `nombre`, `apellidos`, `email`, `estado`, `tipo`.
    /// Sin él, por nombre y apellidos.
    pub orden: Option<String>,
}

/// Motivo opcional de una baja.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaBaja {
    /// Motivo de la baja, hasta 255 caracteres.
    pub motivo: Option<String>,
}

/// Dirección postal.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DireccionApi {
    /// Calle y número.
    #[schema(example = "Calle de la Prueba 1")]
    pub linea1: String,
    /// Piso, puerta...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linea2: Option<String>,
    /// En España, 5 dígitos.
    #[schema(example = "28001")]
    pub codigo_postal: String,
    #[schema(example = "Madrid")]
    pub localidad: String,
    #[schema(example = "Madrid")]
    pub provincia: String,
    /// Código ISO de dos letras. España (`ES`) si no se envía.
    #[serde(default)]
    pub pais: Option<String>,
}

impl DireccionApi {
    pub(crate) fn datos(&self) -> DatosDireccion<'_> {
        DatosDireccion {
            linea1: &self.linea1,
            linea2: self.linea2.as_deref(),
            codigo_postal: &self.codigo_postal,
            localidad: &self.localidad,
            provincia: &self.provincia,
            pais: self.pais.as_deref(),
        }
    }
}

/// Datos para dar de alta un cliente.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoCliente {
    pub tipo: TipoClienteApi,
    /// Nombre, o razón social si es una empresa.
    pub nombre: String,
    /// Obligatorios en particulares; las empresas no los llevan.
    pub apellidos: Option<String>,
    /// DNI, NIE o CIF, con su letra o dígito de control.
    #[schema(example = "12345678Z")]
    pub documento_fiscal: String,
    #[schema(example = "ana.lopez@cliente.example")]
    pub email: String,
    /// 9 dígitos, o prefijo internacional con `+`.
    #[schema(example = "600123456")]
    pub telefono: String,
    /// Dirección de facturación.
    pub direccion: DireccionApi,
    /// Compra en la distribución. Por defecto, sí.
    pub es_comercial: Option<bool>,
    /// Contrata envíos. Por defecto, no.
    pub es_logistico: Option<bool>,
}

/// Cambios sobre un cliente. Lo que no se envía no se toca.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarCliente {
    pub nombre: Option<String>,
    pub apellidos: Option<String>,
    pub documento_fiscal: Option<String>,
    pub email: Option<String>,
    pub telefono: Option<String>,
    /// Sustituye a la dirección de facturación.
    pub direccion: Option<DireccionApi>,
    pub es_comercial: Option<bool>,
    pub es_logistico: Option<bool>,
}

/// Cliente recién creado.
#[derive(Debug, Serialize, ToSchema)]
pub struct ClienteCreado {
    /// Identificador, como texto.
    pub id: String,
    /// Código visible del cliente.
    #[schema(example = "CLI-000123")]
    pub codigo: String,
}

/// Cliente del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct ClienteListado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "CLI-000123")]
    pub codigo: String,
    /// `particular` o `empresa`.
    pub tipo: String,
    pub nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apellidos: Option<String>,
    pub email: String,
    pub telefono: String,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<ResumenCliente> for ClienteListado {
    fn from(c: ResumenCliente) -> Self {
        Self {
            id: c.id.to_string(),
            codigo: c.codigo,
            tipo: c.tipo,
            nombre: c.nombre,
            apellidos: c.apellidos,
            email: c.email,
            telefono: c.telefono,
            estado: c.estado,
        }
    }
}

/// Página del listado de clientes.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaClientes {
    pub datos: Vec<ClienteListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Clientes que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Ficha completa de un cliente.
#[derive(Debug, Serialize, ToSchema)]
pub struct ClienteFicha {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "CLI-000123")]
    pub codigo: String,
    /// `particular` o `empresa`.
    pub tipo: String,
    pub nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apellidos: Option<String>,
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: String,
    pub es_comercial: bool,
    pub es_logistico: bool,
    /// Tiene cuenta en el portal.
    pub tiene_cuenta: bool,
    /// `alta` o `baja`.
    pub estado: String,
    /// AAAA-MM-DD.
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
    /// Dirección de facturación.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direccion: Option<DireccionApi>,
}

impl From<Cliente> for ClienteFicha {
    fn from(c: Cliente) -> Self {
        Self {
            id: c.id.to_string(),
            codigo: c.codigo,
            tipo: c.tipo,
            nombre: c.nombre,
            apellidos: c.apellidos,
            documento_fiscal: c.documento_fiscal,
            email: c.email,
            telefono: c.telefono,
            es_comercial: c.es_comercial,
            es_logistico: c.es_logistico,
            tiene_cuenta: c.tiene_cuenta,
            estado: c.estado,
            fecha_alta: c.fecha_alta.to_string(),
            fecha_baja: c.fecha_baja.map(|f| f.to_string()),
            motivo_baja: c.motivo_baja,
            direccion: c.direccion.map(|d| DireccionApi {
                linea1: d.linea1,
                linea2: d.linea2,
                codigo_postal: d.codigo_postal,
                localidad: d.localidad,
                provincia: d.provincia,
                pais: Some(d.pais),
            }),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Lista clientes (permiso `terceros.clientes_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/terceros/clientes",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaClientes),
    responses(
        (status = 200, description = "Página de clientes, por defecto ordenados por nombre", body = PaginaClientes),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_clientes(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaClientes>,
) -> Result<Json<PaginaClientes>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_clientes(
            &actual.sesion.sujeto,
            &FiltroListado {
                estado: consulta.estado.map(Into::into),
                tipo: consulta.tipo.map(Into::into),
                buscar: consulta.buscar.as_deref(),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaClientes {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Da de alta un cliente con su dirección de facturación (permiso `terceros.clientes_crear`).
///
/// El documento fiscal y el correo no pueden repetirse.
#[utoipa::path(
    post,
    path = "/api/v1/terceros/clientes",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoCliente,
    responses(
        (status = 201, description = "Cliente creado", body = ClienteCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe un cliente con ese documento fiscal o ese correo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_cliente(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoCliente>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (id, codigo) = servicio(&estado)
        .crear_cliente(
            &actual.sesion.sujeto,
            &NuevoCliente {
                tipo: peticion.tipo.into(),
                nombre: &peticion.nombre,
                apellidos: peticion.apellidos.as_deref(),
                documento_fiscal: &peticion.documento_fiscal,
                email: &peticion.email,
                telefono: &peticion.telefono,
                direccion: peticion.direccion.datos(),
                es_comercial: peticion.es_comercial,
                es_logistico: peticion.es_logistico,
            },
        )
        .await?;
    let cuerpo = ClienteCreado {
        id: id.to_string(),
        codigo,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Devuelve la ficha completa de un cliente (permiso `terceros.clientes_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/terceros/clientes/{id}",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del cliente")),
    responses(
        (status = 200, description = "Ficha del cliente", body = ClienteFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El cliente no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_cliente(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<ClienteFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let cliente = servicio(&estado)
        .consultar_cliente(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(Json(cliente.into()))
}

/// Modifica la ficha de un cliente (permiso `terceros.clientes_modificar`).
///
/// La clase de cliente y el código no cambian.
#[utoipa::path(
    patch,
    path = "/api/v1/terceros/clientes/{id}",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del cliente")),
    request_body = PeticionModificarCliente,
    responses(
        (status = 204, description = "Cliente modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El cliente no existe", body = crate::error::Problema),
        (status = 409, description = "Otro cliente tiene ese documento fiscal o ese correo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_cliente(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarCliente>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_cliente(
            &actual.sesion.sujeto,
            id_de(&id)?,
            &CambiosCliente {
                nombre: peticion.nombre.as_deref(),
                apellidos: peticion.apellidos.as_deref(),
                documento_fiscal: peticion.documento_fiscal.as_deref(),
                email: peticion.email.as_deref(),
                telefono: peticion.telefono.as_deref(),
                direccion: peticion.direccion.as_ref().map(DireccionApi::datos),
                es_comercial: peticion.es_comercial,
                es_logistico: peticion.es_logistico,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja a un cliente (permiso `terceros.clientes_dar_baja`).
///
/// La ficha se conserva y se puede reactivar. No es la eliminación definitiva.
#[utoipa::path(
    delete,
    path = "/api/v1/terceros/clientes/{id}",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del cliente"), ConsultaBaja),
    responses(
        (status = 204, description = "Cliente dado de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El cliente no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_cliente(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .dar_de_baja_cliente(
            &actual.sesion.sujeto,
            id_de(&id)?,
            consulta.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva a un cliente dado de baja (permiso `terceros.clientes_dar_baja`).
#[utoipa::path(
    post,
    path = "/api/v1/terceros/clientes/{id}/reactivar",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del cliente")),
    responses(
        (status = 204, description = "Cliente reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El cliente no existe", body = crate::error::Problema),
        (status = 409, description = "El cliente no estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_cliente(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .reactivar_cliente(&actual.sesion.sujeto, id_de(&id)?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Proveedores
// ---------------------------------------------------------------------------------------------

/// Filtros y página del listado de proveedores.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaProveedores {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoFichaApi>,
    /// Texto contenido en la razón social, el correo, el código o el documento fiscal.
    pub buscar: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `razon_social`, `email`, `estado`.
    /// Sin él, por razón social.
    pub orden: Option<String>,
}

/// Datos para dar de alta un proveedor.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoProveedor {
    pub razon_social: String,
    /// CIF, o DNI o NIE si es un autónomo, con su letra o dígito de control.
    #[schema(example = "A58818501")]
    pub documento_fiscal: String,
    #[schema(example = "pedidos@proveedor.example")]
    pub email: String,
    /// 9 dígitos, o prefijo internacional con `+`.
    pub telefono: String,
    /// Domicilio.
    pub direccion: DireccionApi,
    /// Condiciones comerciales, en texto libre (hasta 5000 caracteres).
    pub condiciones: Option<String>,
}

/// Cambios sobre un proveedor. Lo que no se envía no se toca.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarProveedor {
    pub razon_social: Option<String>,
    pub documento_fiscal: Option<String>,
    pub email: Option<String>,
    pub telefono: Option<String>,
    /// Sustituye al domicilio.
    pub direccion: Option<DireccionApi>,
    /// Una cadena vacía borra las condiciones.
    pub condiciones: Option<String>,
}

/// Proveedor recién creado.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProveedorCreado {
    /// Identificador, como texto.
    pub id: String,
    /// Código visible del proveedor.
    #[schema(example = "PRV-000045")]
    pub codigo: String,
}

/// Proveedor del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProveedorListado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "PRV-000045")]
    pub codigo: String,
    pub razon_social: String,
    pub email: String,
    pub telefono: String,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<ResumenProveedor> for ProveedorListado {
    fn from(p: ResumenProveedor) -> Self {
        Self {
            id: p.id.to_string(),
            codigo: p.codigo,
            razon_social: p.razon_social,
            email: p.email,
            telefono: p.telefono,
            estado: p.estado,
        }
    }
}

/// Página del listado de proveedores.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaProveedores {
    pub datos: Vec<ProveedorListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Proveedores que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Ficha completa de un proveedor.
#[derive(Debug, Serialize, ToSchema)]
pub struct ProveedorFicha {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "PRV-000045")]
    pub codigo: String,
    pub razon_social: String,
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub condiciones: Option<String>,
    /// `alta` o `baja`.
    pub estado: String,
    /// AAAA-MM-DD.
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
    /// Domicilio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direccion: Option<DireccionApi>,
}

impl From<Proveedor> for ProveedorFicha {
    fn from(p: Proveedor) -> Self {
        Self {
            id: p.id.to_string(),
            codigo: p.codigo,
            razon_social: p.razon_social,
            documento_fiscal: p.documento_fiscal,
            email: p.email,
            telefono: p.telefono,
            condiciones: p.condiciones,
            estado: p.estado,
            fecha_alta: p.fecha_alta.to_string(),
            fecha_baja: p.fecha_baja.map(|f| f.to_string()),
            motivo_baja: p.motivo_baja,
            direccion: p.direccion.map(|d| DireccionApi {
                linea1: d.linea1,
                linea2: d.linea2,
                codigo_postal: d.codigo_postal,
                localidad: d.localidad,
                provincia: d.provincia,
                pais: Some(d.pais),
            }),
        }
    }
}

/// Lista proveedores (permiso `terceros.proveedores_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/terceros/proveedores",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaProveedores),
    responses(
        (status = 200, description = "Página de proveedores, por defecto ordenados por razón social", body = PaginaProveedores),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_proveedores(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaProveedores>,
) -> Result<Json<PaginaProveedores>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_proveedores(
            &actual.sesion.sujeto,
            &FiltroProveedores {
                estado: consulta.estado.map(Into::into),
                buscar: consulta.buscar.as_deref(),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaProveedores {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Da de alta un proveedor con su domicilio (permiso `terceros.proveedores_crear`).
///
/// El documento fiscal y el correo no pueden repetirse.
#[utoipa::path(
    post,
    path = "/api/v1/terceros/proveedores",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoProveedor,
    responses(
        (status = 201, description = "Proveedor creado", body = ProveedorCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe un proveedor con ese documento fiscal o ese correo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_proveedor(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoProveedor>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (id, codigo) = servicio(&estado)
        .crear_proveedor(
            &actual.sesion.sujeto,
            &NuevoProveedor {
                razon_social: &peticion.razon_social,
                documento_fiscal: &peticion.documento_fiscal,
                email: &peticion.email,
                telefono: &peticion.telefono,
                direccion: peticion.direccion.datos(),
                condiciones: peticion.condiciones.as_deref(),
            },
        )
        .await?;
    let cuerpo = ProveedorCreado {
        id: id.to_string(),
        codigo,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Devuelve la ficha completa de un proveedor (permiso `terceros.proveedores_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/terceros/proveedores/{id}",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del proveedor")),
    responses(
        (status = 200, description = "Ficha del proveedor", body = ProveedorFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El proveedor no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_proveedor(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<ProveedorFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let proveedor = servicio(&estado)
        .consultar_proveedor(&actual.sesion.sujeto, id_de_un(&id, "proveedor")?)
        .await?;
    Ok(Json(proveedor.into()))
}

/// Modifica la ficha de un proveedor (permiso `terceros.proveedores_modificar`).
///
/// El código no cambia.
#[utoipa::path(
    patch,
    path = "/api/v1/terceros/proveedores/{id}",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del proveedor")),
    request_body = PeticionModificarProveedor,
    responses(
        (status = 204, description = "Proveedor modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El proveedor no existe", body = crate::error::Problema),
        (status = 409, description = "Otro proveedor tiene ese documento fiscal o ese correo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_proveedor(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarProveedor>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_proveedor(
            &actual.sesion.sujeto,
            id_de_un(&id, "proveedor")?,
            &CambiosProveedor {
                razon_social: peticion.razon_social.as_deref(),
                documento_fiscal: peticion.documento_fiscal.as_deref(),
                email: peticion.email.as_deref(),
                telefono: peticion.telefono.as_deref(),
                direccion: peticion.direccion.as_ref().map(DireccionApi::datos),
                condiciones: peticion.condiciones.as_deref(),
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja a un proveedor (permiso `terceros.proveedores_dar_baja`).
///
/// La ficha se conserva y se puede reactivar. No es la eliminación definitiva.
#[utoipa::path(
    delete,
    path = "/api/v1/terceros/proveedores/{id}",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del proveedor"), ConsultaBaja),
    responses(
        (status = 204, description = "Proveedor dado de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El proveedor no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_proveedor(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .dar_de_baja_proveedor(
            &actual.sesion.sujeto,
            id_de_un(&id, "proveedor")?,
            consulta.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva a un proveedor dado de baja (permiso `terceros.proveedores_dar_baja`).
#[utoipa::path(
    post,
    path = "/api/v1/terceros/proveedores/{id}/reactivar",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del proveedor")),
    responses(
        (status = 204, description = "Proveedor reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El proveedor no existe", body = crate::error::Problema),
        (status = 409, description = "El proveedor no estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_proveedor(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .reactivar_proveedor(&actual.sesion.sujeto, id_de_un(&id, "proveedor")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Solicitudes de colaboración
// ---------------------------------------------------------------------------------------------

/// Estado de una solicitud.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoSolicitudApi {
    Pendiente,
    Aprobada,
    Rechazada,
}

/// Qué se concede al aceptar una solicitud.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoSolicitudApi {
    /// Empresa que usa los servicios de amaSón.
    Cliente,
    /// Empresa que vende sus productos a través de amaSón.
    Proveedor,
    /// Comercio que quiere ser punto de recogida. Se acepta con `POST /api/v1/puntos/puntos`, que da de alta el punto; aquí responde 409.
    PuntoRecogida,
}

/// Filtros y página de la cola de solicitudes.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaSolicitudes {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoSolicitudApi>,
    /// Texto contenido en el nombre, el correo o el asunto.
    pub buscar: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `recibida_en`, `estado`, `tipo`, `nombre`, `email`.
    /// Sin él, de la más reciente a la más antigua.
    pub orden: Option<String>,
}

/// Mensaje de la conversación de una solicitud.
#[derive(Debug, Serialize, ToSchema)]
pub struct MensajeSolicitudApi {
    /// `solicitante` o `amason`.
    pub autor: String,
    /// Trabajador que respondió, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub autor_usuario_id: Option<String>,
    pub texto: String,
    /// En UTC (RFC 3339).
    pub momento: String,
}

/// Solicitud de colaboración.
#[derive(Debug, Serialize, ToSchema)]
pub struct SolicitudApi {
    /// Identificador, como texto.
    pub id: String,
    /// `correo` (correo de un remitente no registrado) o `alta`.
    pub origen: String,
    /// `cliente`, `proveedor` o `punto_recogida`, cuando ya se ha decidido.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tipo: Option<String>,
    pub nombre: String,
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telefono: Option<String>,
    /// Buzón del trabajador al que escribió.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destinatario_email: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asunto: Option<String>,
    /// Texto del correo recibido. En el listado no viene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texto: Option<String>,
    /// `pendiente`, `aprobada` o `rechazada`.
    pub estado: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_resolucion: Option<String>,
    /// Quién la resolvió, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revisada_por: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revisada_en: Option<String>,
    /// En UTC (RFC 3339).
    pub recibida_en: String,
    /// Conversación con el solicitante. En el listado va vacía.
    pub mensajes: Vec<MensajeSolicitudApi>,
    /// Datos de una solicitud de alta como cliente (origen `alta`, tipo `cliente`; PI-68). En el
    /// listado no vienen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alta_cliente: Option<DatosAltaClienteApi>,
}

/// Datos que trae una solicitud de alta como cliente.
#[derive(Debug, Serialize, ToSchema)]
pub struct DatosAltaClienteApi {
    /// `particular` o `empresa`.
    pub tipo_cliente: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub apellidos: Option<String>,
    pub documento_fiscal: String,
    /// Dirección de facturación y de envío.
    pub direccion: DireccionApi,
}

fn instante(t: chrono::DateTime<chrono::Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

impl From<Solicitud> for SolicitudApi {
    fn from(s: Solicitud) -> Self {
        Self {
            id: s.id.to_string(),
            origen: s.origen,
            tipo: s.tipo,
            nombre: s.nombre,
            email: s.email,
            telefono: s.telefono,
            destinatario_email: s.destinatario_email,
            asunto: s.asunto,
            texto: s.texto,
            estado: s.estado,
            motivo_resolucion: s.motivo_resolucion,
            revisada_por: s.revisada_por.map(|u| u.to_string()),
            revisada_en: s.revisada_en.map(instante),
            recibida_en: instante(s.recibida_en),
            mensajes: s
                .mensajes
                .into_iter()
                .map(|m| MensajeSolicitudApi {
                    autor: m.autor,
                    autor_usuario_id: m.autor_usuario_id.map(|u| u.to_string()),
                    texto: m.texto,
                    momento: instante(m.momento),
                })
                .collect(),
            alta_cliente: s.alta_cliente.map(|a| DatosAltaClienteApi {
                tipo_cliente: a.tipo_cliente,
                apellidos: a.apellidos,
                documento_fiscal: a.documento_fiscal,
                direccion: DireccionApi {
                    linea1: a.direccion.linea1,
                    linea2: a.direccion.linea2,
                    codigo_postal: a.direccion.codigo_postal,
                    localidad: a.direccion.localidad,
                    provincia: a.direccion.provincia,
                    pais: Some(a.direccion.pais),
                },
            }),
        }
    }
}

/// Página de la cola de solicitudes.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaSolicitudes {
    pub datos: Vec<SolicitudApi>,
    pub pagina: u32,
    pub tam: u32,
    /// Solicitudes que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Respuesta al solicitante.
#[derive(Deserialize, ToSchema)]
pub struct PeticionResponderSolicitud {
    pub texto: String,
}

/// Rechazo de una solicitud.
#[derive(Deserialize, ToSchema)]
pub struct PeticionRechazarSolicitud {
    /// Motivo, obligatorio (hasta 500 caracteres).
    pub motivo: String,
}

/// Datos con los que se acepta una solicitud y se da de alta al colaborador.
#[derive(Deserialize, ToSchema)]
pub struct PeticionAprobarSolicitud {
    pub tipo: TipoSolicitudApi,
    /// Razón social. Si no se envía, el nombre con el que escribió.
    pub nombre: Option<String>,
    /// CIF, o DNI o NIE si es un autónomo, con su letra o dígito de control.
    #[schema(example = "A58818501")]
    pub documento_fiscal: String,
    /// Si no se envía, el teléfono que dio al escribir.
    pub telefono: Option<String>,
    /// Domicilio o dirección de facturación.
    pub direccion: DireccionApi,
    /// Criterio aplicado (hasta 500 caracteres).
    pub motivo: Option<String>,
}

/// Ficha creada al aceptar una solicitud.
#[derive(Debug, Serialize, ToSchema)]
pub struct SolicitudAprobada {
    /// `cliente` o `proveedor`.
    pub tipo: String,
    /// Identificador de la ficha creada, como texto.
    pub ficha_id: String,
    /// Código de la ficha.
    #[schema(example = "PRV-000045")]
    pub codigo: String,
}

/// Lista la cola de solicitudes de colaboración, de la más reciente a la más antigua
/// (permiso `terceros.solicitudes_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/terceros/solicitudes",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaSolicitudes),
    responses(
        (status = 200, description = "Página de solicitudes, sin texto ni conversación", body = PaginaSolicitudes),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_solicitudes(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaSolicitudes>,
) -> Result<Json<PaginaSolicitudes>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_solicitudes(
            &actual.sesion.sujeto,
            &FiltroSolicitudes {
                estado: consulta.estado.map(|e| match e {
                    EstadoSolicitudApi::Pendiente => EstadoSolicitud::Pendiente,
                    EstadoSolicitudApi::Aprobada => EstadoSolicitud::Aprobada,
                    EstadoSolicitudApi::Rechazada => EstadoSolicitud::Rechazada,
                }),
                buscar: consulta.buscar.as_deref(),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaSolicitudes {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Devuelve una solicitud con el correo recibido y su conversación
/// (permiso `terceros.solicitudes_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/terceros/solicitudes/{id}",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la solicitud")),
    responses(
        (status = 200, description = "La solicitud", body = SolicitudApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La solicitud no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_solicitud(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<SolicitudApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let solicitud = servicio(&estado)
        .consultar_solicitud(&actual.sesion.sujeto, id_de_un(&id, "solicitud")?)
        .await?;
    Ok(Json(solicitud.into()))
}

/// Responde al solicitante dentro de una solicitud pendiente
/// (permiso `terceros.solicitudes_resolver`).
///
/// Si el módulo de correo está activo, la respuesta también le llega por correo, desde el buzón
/// de quien responde (con copia en «enviados»); si contesta, vuelve a esta solicitud.
#[utoipa::path(
    post,
    path = "/api/v1/terceros/solicitudes/{id}/responder",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la solicitud")),
    request_body = PeticionResponderSolicitud,
    responses(
        (status = 204, description = "Respuesta añadida a la conversación"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La solicitud no existe", body = crate::error::Problema),
        (status = 409, description = "La solicitud ya está resuelta", body = crate::error::Problema),
        (status = 422, description = "Texto vacío o demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn responder_solicitud(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionResponderSolicitud>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de_un(&id, "solicitud")?;
    servicio(&estado)
        .responder_solicitud(&actual.sesion.sujeto, id, &peticion.texto)
        .await?;
    escribir_al_solicitante(&estado, &actual, id, &peticion.texto).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Acepta una solicitud pendiente y da de alta al remitente como empresa cliente o como
/// proveedor (permiso `terceros.solicitudes_resolver`).
///
/// Desde ese momento es un colaborador validado y los trabajadores pueden escribirle (RF-95).
/// Si el módulo de correo está activo, se le avisa por correo del resultado (RF-98).
#[utoipa::path(
    post,
    path = "/api/v1/terceros/solicitudes/{id}/aprobar",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la solicitud")),
    request_body = PeticionAprobarSolicitud,
    responses(
        (status = 200, description = "Solicitud aceptada y ficha creada", body = SolicitudAprobada),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La solicitud no existe", body = crate::error::Problema),
        (status = 409, description = "Ya está resuelta, ya existe una ficha con ese documento o correo, o es un punto de recogida", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn aprobar_solicitud(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionAprobarSolicitud>,
) -> Result<Json<SolicitudAprobada>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de_un(&id, "solicitud")?;
    let alta = servicio(&estado)
        .aprobar_solicitud(
            &actual.sesion.sujeto,
            id,
            &Aprobacion {
                tipo: match peticion.tipo {
                    TipoSolicitudApi::Cliente => TipoSolicitud::Cliente,
                    TipoSolicitudApi::Proveedor => TipoSolicitud::Proveedor,
                    TipoSolicitudApi::PuntoRecogida => TipoSolicitud::PuntoRecogida,
                },
                nombre: peticion.nombre.as_deref(),
                documento_fiscal: &peticion.documento_fiscal,
                telefono: peticion.telefono.as_deref(),
                direccion: peticion.direccion.datos(),
                motivo: peticion.motivo.as_deref(),
            },
        )
        .await?;
    escribir_al_solicitante(&estado, &actual, id, solicitudes::MENSAJE_ACEPTADA).await;
    Ok(Json(SolicitudAprobada {
        tipo: alta.tipo.to_string(),
        ficha_id: alta.ficha_id.to_string(),
        codigo: alta.codigo,
    }))
}

/// Rechaza una solicitud pendiente, con su motivo (permiso `terceros.solicitudes_resolver`).
///
/// Si el módulo de correo está activo, se le avisa por correo del resultado y del motivo (RF-98).
#[utoipa::path(
    post,
    path = "/api/v1/terceros/solicitudes/{id}/rechazar",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la solicitud")),
    request_body = PeticionRechazarSolicitud,
    responses(
        (status = 204, description = "Solicitud rechazada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La solicitud no existe", body = crate::error::Problema),
        (status = 409, description = "La solicitud ya está resuelta", body = crate::error::Problema),
        (status = 422, description = "Falta el motivo", body = crate::error::Problema)
    )
)]
pub async fn rechazar_solicitud(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionRechazarSolicitud>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de_un(&id, "solicitud")?;
    servicio(&estado)
        .rechazar_solicitud(&actual.sesion.sujeto, id, &peticion.motivo)
        .await?;
    escribir_al_solicitante(
        &estado,
        &actual,
        id,
        &solicitudes::mensaje_de_rechazo(&peticion.motivo),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Formulario público «Solicitar alta como cliente».
#[derive(Deserialize, ToSchema)]
pub struct PeticionAltaCliente {
    pub tipo: TipoClienteApi,
    /// Nombre, o razón social si es una empresa.
    pub nombre: String,
    /// Obligatorios en particulares; las empresas no los llevan.
    pub apellidos: Option<String>,
    /// DNI, NIE o CIF, con su letra o dígito de control.
    #[schema(example = "12345678Z")]
    pub documento_fiscal: String,
    /// Será también el nombre con el que entre en la aplicación.
    pub email: String,
    pub telefono: String,
    /// Dirección de facturación, que también se usa para los envíos.
    pub direccion: DireccionApi,
    /// Contraseña con la que entrará cuando se acepte el alta (10 caracteres o más).
    pub contrasena: String,
    /// Lo que quiera contar a amaSón (hasta 2000 caracteres).
    pub comentario: Option<String>,
}

/// Solicitud registrada.
#[derive(Debug, Serialize, ToSchema)]
pub struct SolicitudRegistrada {
    /// Identificador de la solicitud, como texto.
    pub id: String,
}

/// Pide el alta como cliente del portal, sin sesión (PI-68, precisión del 17 dic 2026; RN-21).
///
/// No crea la cuenta: deja la solicitud en la cola, y administración, jefatura o
/// superadministración la acepta con `POST /solicitudes/{id}/aprobar-alta`. La contraseña solo se
/// guarda cifrada y se borra al resolver. Lleva límite de peticiones por IP.
#[utoipa::path(
    post,
    path = "/api/v1/terceros/solicitudes/alta-cliente",
    tag = "terceros",
    request_body = PeticionAltaCliente,
    responses(
        (status = 201, description = "Solicitud registrada; queda pendiente de revisión", body = SolicitudRegistrada),
        (status = 409, description = "Ya hay una cuenta, un cliente o una solicitud pendiente con ese correo o documento", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema),
        (status = 429, description = "Demasiadas peticiones desde esta dirección", body = crate::error::Problema)
    )
)]
pub async fn solicitar_alta_de_cliente(
    State(estado): State<EstadoApp>,
    Cuerpo(peticion): Cuerpo<PeticionAltaCliente>,
) -> Result<(StatusCode, Json<SolicitudRegistrada>), ErrorApi> {
    let id = servicio(&estado)
        .solicitar_alta_de_cliente(&SolicitudDeAltaCliente {
            tipo: peticion.tipo.into(),
            nombre: &peticion.nombre,
            apellidos: peticion.apellidos.as_deref(),
            documento_fiscal: &peticion.documento_fiscal,
            email: &peticion.email,
            telefono: &peticion.telefono,
            direccion: peticion.direccion.datos(),
            contrasena: &peticion.contrasena,
            comentario: peticion.comentario.as_deref(),
        })
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(SolicitudRegistrada { id: id.to_string() }),
    ))
}

/// Aceptación de una solicitud de alta como cliente.
#[derive(Deserialize, ToSchema, Default)]
pub struct PeticionAprobarAlta {
    /// Criterio aplicado (hasta 500 caracteres).
    pub motivo: Option<String>,
}

/// Ficha y cuenta creadas al aceptar el alta de un cliente.
#[derive(Debug, Serialize, ToSchema)]
pub struct AltaClienteAprobada {
    /// Identificador de la ficha de cliente, como texto.
    pub ficha_id: String,
    #[schema(example = "CLI-000123")]
    pub codigo: String,
    /// Identificador de la cuenta creada, como texto.
    pub usuario_id: String,
}

/// Acepta una solicitud de alta como cliente: crea su ficha y su cuenta, ya vinculadas
/// (permiso `terceros.solicitudes_resolver`; PI-68).
///
/// El cliente entra con su correo y la contraseña que eligió. Si el módulo de correo está activo,
/// se le avisa por correo (RF-98).
#[utoipa::path(
    post,
    path = "/api/v1/terceros/solicitudes/{id}/aprobar-alta",
    tag = "terceros",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la solicitud")),
    request_body = PeticionAprobarAlta,
    responses(
        (status = 200, description = "Alta aceptada: ficha y cuenta creadas y vinculadas", body = AltaClienteAprobada),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La solicitud no existe", body = crate::error::Problema),
        (status = 409, description = "Ya está resuelta, no es de alta como cliente o ya existe una ficha o cuenta con esos datos", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn aprobar_alta_de_cliente(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionAprobarAlta>,
) -> Result<Json<AltaClienteAprobada>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = id_de_un(&id, "solicitud")?;
    let alta = servicio(&estado)
        .aprobar_alta_de_cliente(&actual.sesion.sujeto, id, peticion.motivo.as_deref())
        .await?;
    escribir_al_solicitante(&estado, &actual, id, alta_clientes::MENSAJE_ALTA_ACEPTADA).await;
    Ok(Json(AltaClienteAprobada {
        ficha_id: alta.ficha_id.to_string(),
        codigo: alta.codigo,
        usuario_id: alta.usuario_id.to_string(),
    }))
}

/// Manda por correo al solicitante lo que se acaba de escribir en su solicitud (RF-98), si el
/// módulo de correo está activo. Lo escrito ya está guardado en la conversación: si el correo no
/// se puede preparar, se apunta en el registro y la petición no falla. Lo que sí se prepara queda
/// en la cola de salida y se reintenta hasta que sale (RNF-08). **[PROPUESTA]**
pub(crate) async fn escribir_al_solicitante(
    estado: &EstadoApp,
    actual: &SesionActual,
    solicitud_id: u64,
    texto: &str,
) {
    if !estado.modulo_activo(::correo::CODIGO) {
        return;
    }
    let correo = ::correo::servicio::ServicioCorreo::new(estado.pool.clone())
        .con_cuenta_publica(estado.correo_publico.clone())
        .con_entrega_interna(estado.correo_interno.clone());
    if let Err(e) = correo
        .escribir_a_solicitante(&actual.sesion.sujeto, solicitud_id, texto)
        .await
    {
        tracing::warn!(solicitud = solicitud_id, error = %e, "no se ha podido escribir al solicitante");
    }
}
