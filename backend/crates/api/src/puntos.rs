//! Rutas HTTP de `puntos` (propuesta, ADR-0010): puntos físicos de recogida.
//!
//! Las reglas (quién puede, qué datos son obligatorios, horarios, duplicados) están en
//! [`puntos::puntos`]; aquí solo se valida el formato y se traduce el resultado.
//!
//! `GET /api/v1/puntos/disponibles` es pública (RF-63) y es una **[PROPUESTA]**: la matriz de
//! permisos no da `puntos.puntos_ver` al cliente, así que se ofrece, como el seguimiento por
//! número de pedido, una consulta sin sesión con solo el nombre, la dirección y el horario.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use nucleo::ErrorNucleo;
use puntos::dominio::{EstadoPunto, Turno};
use puntos::puntos::{
    CambiosPunto, DatosTurno, FiltroDisponibles, FiltroListado, NuevoPunto, Punto, PuntoDisponible,
    ResumenPunto,
};
use puntos::servicio::ServicioPuntos;
use serde::{Deserialize, Serialize};
use terceros::dominio::Direccion;
use utoipa::{IntoParams, ToSchema};

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::terceros::{ConsultaBaja, DireccionApi};

/// Rutas del módulo, relativas a `/api/v1/puntos`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/puntos", get(listar_puntos).post(crear_punto))
        .route(
            "/puntos/{id}",
            get(consultar_punto)
                .patch(modificar_punto)
                .delete(dar_de_baja_punto),
        )
        .route("/puntos/{id}/reactivar", post(reactivar_punto))
        .route("/puntos/{id}/activar", post(activar_punto))
        .route("/puntos/{id}/desactivar", post(desactivar_punto))
        .route(
            "/puntos/{id}/cuenta",
            post(vincular_cuenta).delete(desvincular_cuenta),
        )
        .route("/puntos/{id}/eliminar", post(eliminar_punto))
        .route("/mi-punto", get(mi_punto))
        .route("/disponibles", get(puntos_disponibles))
}

fn servicio(estado: &EstadoApp) -> ServicioPuntos {
    ServicioPuntos::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

fn usuario_de(texto: &str) -> Result<u64, ErrorApi> {
    texto.trim().parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            "usuario_id",
            "debe ser el identificador de una cuenta",
        ))
    })
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Estado de la ficha de un punto.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoPuntoApi {
    Alta,
    Baja,
}

impl From<EstadoPuntoApi> for EstadoPunto {
    fn from(e: EstadoPuntoApi) -> Self {
        match e {
            EstadoPuntoApi::Alta => EstadoPunto::Alta,
            EstadoPuntoApi::Baja => EstadoPunto::Baja,
        }
    }
}

/// Turno de apertura de un punto (PI-44). Un día puede tener varios.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TurnoApi {
    /// 1 lunes … 7 domingo.
    #[schema(example = 1, minimum = 1, maximum = 7)]
    pub dia_semana: u8,
    /// HH:MM.
    #[schema(example = "09:30")]
    pub apertura: String,
    /// HH:MM, después de la apertura.
    #[schema(example = "14:00")]
    pub cierre: String,
}

impl TurnoApi {
    fn datos(&self) -> DatosTurno<'_> {
        DatosTurno {
            dia_semana: self.dia_semana,
            apertura: &self.apertura,
            cierre: &self.cierre,
        }
    }
}

impl From<Turno> for TurnoApi {
    fn from(t: Turno) -> Self {
        Self {
            dia_semana: t.dia_semana,
            apertura: t.apertura.format("%H:%M").to_string(),
            cierre: t.cierre.format("%H:%M").to_string(),
        }
    }
}

fn direccion_api(d: Direccion) -> DireccionApi {
    DireccionApi {
        linea1: d.linea1,
        linea2: d.linea2,
        codigo_postal: d.codigo_postal,
        localidad: d.localidad,
        provincia: d.provincia,
        pais: Some(d.pais),
    }
}

/// Importe en céntimos con su moneda (ADR-0007).
#[derive(Debug, Serialize, ToSchema)]
pub struct ImporteApi {
    #[schema(example = 50)]
    pub centimos: i64,
    #[schema(example = "EUR")]
    pub moneda: String,
}

/// Importe que se envía. Si no se indica la moneda: EUR al crear, la que ya tenía al modificar.
#[derive(Debug, Deserialize, ToSchema)]
pub struct ImportePeticion {
    #[schema(example = 50)]
    pub centimos: i64,
    #[schema(example = "EUR")]
    pub moneda: Option<String>,
}

/// Filtros y página del listado de puntos.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaPuntos {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoPuntoApi>,
    /// `true` solo los activos; `false` solo los desactivados.
    pub activo: Option<bool>,
    /// Texto contenido en el código, el nombre, el correo o el documento fiscal.
    pub buscar: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `nombre_comercio`, `estado`, `capacidad_maxima`.
    /// Sin él, por nombre del comercio.
    pub orden: Option<String>,
}

/// Filtros y página de los puntos disponibles.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaDisponibles {
    /// Código postal o su comienzo (`29` para toda la provincia de Málaga).
    pub codigo_postal: Option<String>,
    /// Texto contenido en la localidad.
    pub localidad: Option<String>,
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `nombre_comercio`, `codigo`.
    /// Sin él, por nombre del comercio.
    pub orden: Option<String>,
}

/// Datos para aceptar la solicitud de un comercio y darlo de alta como punto de recogida.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoPunto {
    /// Solicitud de colaboración pendiente del comercio (RN-13).
    pub solicitud_id: String,
    /// Si no se envía, el nombre con el que escribió.
    pub nombre_comercio: Option<String>,
    /// CIF, o DNI o NIE si es un autónomo.
    #[schema(example = "B12345674")]
    pub documento_fiscal: String,
    pub persona_contacto: Option<String>,
    /// Si no se envía, el teléfono que dio al escribir.
    #[schema(example = "952123456")]
    pub telefono: Option<String>,
    pub direccion: DireccionApi,
    /// Paquetes que puede guardar a la vez (PI-43).
    #[schema(example = 40)]
    pub capacidad_maxima: u32,
    /// Días que guarda un paquete. Por defecto, el parámetro `puntos.dias_custodia` (3).
    pub dias_custodia: Option<u8>,
    /// Comisión por paquete (PI-47). Por defecto, 0 EUR.
    pub comision: Option<ImportePeticion>,
    /// Cuenta de tipo `comercio` con la que entrará a ver su punto.
    pub usuario_id: Option<String>,
    /// Horario de apertura. Puede ir vacío y completarse después.
    #[serde(default)]
    pub horarios: Vec<TurnoApi>,
    /// Criterio aplicado al aceptar la solicitud (PI-42).
    pub motivo: Option<String>,
}

/// Cambios sobre un punto. Lo que no se envía no se toca; un texto vacío en `persona_contacto`
/// o `telefono` lo borra.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarPunto {
    pub nombre_comercio: Option<String>,
    pub documento_fiscal: Option<String>,
    pub persona_contacto: Option<String>,
    pub email: Option<String>,
    pub telefono: Option<String>,
    /// Sustituye a la dirección del punto.
    pub direccion: Option<DireccionApi>,
    pub capacidad_maxima: Option<u32>,
    pub dias_custodia: Option<u8>,
    pub comision: Option<ImportePeticion>,
    /// Horario completo; sustituye al anterior. Una lista vacía lo borra.
    pub horarios: Option<Vec<TurnoApi>>,
}

/// Cuenta de comercio que se vincula a un punto.
#[derive(Deserialize, ToSchema)]
pub struct PeticionCuenta {
    /// Identificador de una cuenta de tipo `comercio`, como texto.
    pub usuario_id: String,
}

/// Punto recién creado.
#[derive(Debug, Serialize, ToSchema)]
pub struct PuntoCreado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "PUN-000012")]
    pub codigo: String,
}

/// Punto del listado.
#[derive(Debug, Serialize, ToSchema)]
pub struct PuntoListado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "PUN-000012")]
    pub codigo: String,
    pub nombre_comercio: String,
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telefono: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub localidad: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provincia: Option<String>,
    pub capacidad_maxima: u32,
    /// Se ofrece a los clientes (RF-58).
    pub activo: bool,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<ResumenPunto> for PuntoListado {
    fn from(p: ResumenPunto) -> Self {
        Self {
            id: p.id.to_string(),
            codigo: p.codigo,
            nombre_comercio: p.nombre_comercio,
            email: p.email,
            telefono: p.telefono,
            localidad: p.localidad,
            provincia: p.provincia,
            capacidad_maxima: p.capacidad_maxima,
            activo: p.activo,
            estado: p.estado,
        }
    }
}

/// Página del listado de puntos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaPuntos {
    pub datos: Vec<PuntoListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Puntos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Ficha completa de un punto.
#[derive(Debug, Serialize, ToSchema)]
pub struct PuntoFicha {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "PUN-000012")]
    pub codigo: String,
    pub nombre_comercio: String,
    pub documento_fiscal: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub persona_contacto: Option<String>,
    pub email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telefono: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direccion: Option<DireccionApi>,
    /// Solicitud de colaboración de la que salió (RN-13), como texto.
    pub solicitud_id: String,
    /// Cuenta del comercio vinculada, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usuario_id: Option<String>,
    pub capacidad_maxima: u32,
    pub dias_custodia: u8,
    pub comision: ImporteApi,
    pub activo: bool,
    /// `alta` o `baja`.
    pub estado: String,
    /// AAAA-MM-DD.
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
    pub horarios: Vec<TurnoApi>,
    /// Servicios, entregados y recogidos del punto (solo con el módulo de envíos activo).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contadores: Option<ContadoresPuntoApi>,
}

/// Contadores de la ficha del punto (hoja del cliente, 21 dic 2026; RF-64).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ContadoresPuntoApi {
    /// Órdenes de entrega que van al punto, sin las canceladas.
    pub servicios: u64,
    /// Órdenes que el repartidor ya ha dejado en el punto.
    pub entregados: u64,
    /// Paquetes que el cliente ya ha recogido en el punto.
    pub recogidos: u64,
}

/// Añade a la ficha los contadores del punto si el módulo de envíos está activo.
async fn con_contadores(
    estado: &EstadoApp,
    mut ficha: PuntoFicha,
    id: u64,
) -> Result<PuntoFicha, ErrorApi> {
    if estado.modulo_activo(::envios::CODIGO) {
        let mut conexion = estado
            .pool
            .acquire()
            .await
            .map_err(nucleo::ErrorNucleo::from)?;
        let c = ::envios::interfaz::contadores_punto(&mut conexion, id).await?;
        ficha.contadores = Some(ContadoresPuntoApi {
            servicios: c.servicios,
            entregados: c.entregados,
            recogidos: c.recogidos,
        });
    }
    Ok(ficha)
}

impl From<Punto> for PuntoFicha {
    fn from(p: Punto) -> Self {
        Self {
            id: p.id.to_string(),
            codigo: p.codigo,
            nombre_comercio: p.nombre_comercio,
            documento_fiscal: p.documento_fiscal,
            persona_contacto: p.persona_contacto,
            email: p.email,
            telefono: p.telefono,
            direccion: p.direccion.map(direccion_api),
            solicitud_id: p.solicitud_id.to_string(),
            usuario_id: p.usuario_id.map(|u| u.to_string()),
            capacidad_maxima: p.capacidad_maxima,
            dias_custodia: p.dias_custodia,
            comision: ImporteApi {
                centimos: p.comision.centimos,
                moneda: p.comision.moneda.codigo().to_string(),
            },
            activo: p.activo,
            estado: p.estado,
            fecha_alta: p.fecha_alta.to_string(),
            fecha_baja: p.fecha_baja.map(|f| f.to_string()),
            motivo_baja: p.motivo_baja,
            horarios: p.horarios.into_iter().map(Into::into).collect(),
            contadores: None,
        }
    }
}

/// Punto que puede elegir un cliente: nombre, dirección y horario.
#[derive(Debug, Serialize, ToSchema)]
pub struct PuntoDisponibleApi {
    #[schema(example = "PUN-000012")]
    pub codigo: String,
    pub nombre_comercio: String,
    pub direccion: DireccionApi,
    pub horarios: Vec<TurnoApi>,
}

impl From<PuntoDisponible> for PuntoDisponibleApi {
    fn from(p: PuntoDisponible) -> Self {
        Self {
            codigo: p.codigo,
            nombre_comercio: p.nombre_comercio,
            direccion: direccion_api(p.direccion),
            horarios: p.horarios.into_iter().map(Into::into).collect(),
        }
    }
}

/// Página de puntos disponibles.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaPuntosDisponibles {
    pub datos: Vec<PuntoDisponibleApi>,
    pub pagina: u32,
    pub tam: u32,
    /// Puntos que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

// ---------------------------------------------------------------------------------------------
// Manejadores
// ---------------------------------------------------------------------------------------------

/// Lista los puntos de recogida (permiso `puntos.puntos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/puntos/puntos",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaPuntos),
    responses(
        (status = 200, description = "Página de puntos, por defecto ordenados por nombre", body = PaginaPuntos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Página, tamaño o búsqueda fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_puntos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaPuntos>,
) -> Result<Json<PaginaPuntos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pagina = servicio(&estado)
        .listar_puntos(
            &actual.sesion.sujeto,
            &FiltroListado {
                estado: consulta.estado.map(Into::into),
                activo: consulta.activo,
                buscar: consulta.buscar.as_deref(),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaPuntos {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Acepta la solicitud pendiente de un comercio y lo da de alta como punto de recogida
/// (permiso `puntos.puntos_crear`; RN-13).
///
/// El correo con el que escribió pasa a ser el del punto, que desde ese momento es colaborador
/// validado (PI-114).
#[utoipa::path(
    post,
    path = "/api/v1/puntos/puntos",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoPunto,
    responses(
        (status = 201, description = "Punto creado y solicitud aceptada", body = PuntoCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La solicitud no existe", body = crate::error::Problema),
        (status = 409, description = "La solicitud ya está resuelta, o el documento fiscal o la cuenta ya son de otro punto", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(peticion): Cuerpo<PeticionNuevoPunto>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let solicitud_id = id_de(&peticion.solicitud_id, "solicitud")?;
    let usuario_id = peticion.usuario_id.as_deref().map(usuario_de).transpose()?;
    let horarios: Vec<DatosTurno<'_>> = peticion.horarios.iter().map(TurnoApi::datos).collect();
    let (id, codigo) = servicio(&estado)
        .crear_punto(
            &actual.sesion.sujeto,
            &NuevoPunto {
                solicitud_id,
                nombre_comercio: peticion.nombre_comercio.as_deref(),
                documento_fiscal: &peticion.documento_fiscal,
                persona_contacto: peticion.persona_contacto.as_deref(),
                telefono: peticion.telefono.as_deref(),
                direccion: peticion.direccion.datos(),
                capacidad_maxima: peticion.capacidad_maxima,
                dias_custodia: peticion.dias_custodia,
                comision_centimos: peticion.comision.as_ref().map(|c| c.centimos),
                comision_moneda: peticion.comision.as_ref().and_then(|c| c.moneda.as_deref()),
                usuario_id,
                horarios,
                motivo: peticion.motivo.as_deref(),
            },
        )
        .await?;
    crate::terceros::escribir_al_solicitante(
        &estado,
        &actual,
        solicitud_id,
        ::terceros::solicitudes::MENSAJE_ACEPTADA_PUNTO,
    )
    .await;
    let cuerpo = PuntoCreado {
        id: id.to_string(),
        codigo,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Devuelve la ficha completa de un punto, con su dirección y su horario
/// (permiso `puntos.puntos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/puntos/puntos/{id}",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del punto")),
    responses(
        (status = 200, description = "Ficha del punto", body = PuntoFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El punto no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<PuntoFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let punto = servicio(&estado)
        .consultar_punto(&actual.sesion.sujeto, id_de(&id, "punto de recogida")?)
        .await?;
    let id = punto.id;
    Ok(Json(con_contadores(&estado, punto.into(), id).await?))
}

/// Modifica los datos, la dirección o el horario de un punto
/// (permiso `puntos.puntos_modificar`).
///
/// El código, la solicitud de origen y el estado no cambian aquí.
#[utoipa::path(
    patch,
    path = "/api/v1/puntos/puntos/{id}",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del punto")),
    request_body = PeticionModificarPunto,
    responses(
        (status = 204, description = "Punto modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El punto no existe", body = crate::error::Problema),
        (status = 409, description = "Otro punto tiene ese documento fiscal", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionModificarPunto>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let horarios: Option<Vec<DatosTurno<'_>>> = peticion
        .horarios
        .as_ref()
        .map(|h| h.iter().map(TurnoApi::datos).collect());
    servicio(&estado)
        .modificar_punto(
            &actual.sesion.sujeto,
            id_de(&id, "punto de recogida")?,
            &CambiosPunto {
                nombre_comercio: peticion.nombre_comercio.as_deref(),
                documento_fiscal: peticion.documento_fiscal.as_deref(),
                persona_contacto: peticion.persona_contacto.as_deref(),
                email: peticion.email.as_deref(),
                telefono: peticion.telefono.as_deref(),
                direccion: peticion.direccion.as_ref().map(DireccionApi::datos),
                capacidad_maxima: peticion.capacidad_maxima,
                dias_custodia: peticion.dias_custodia,
                comision_centimos: peticion.comision.as_ref().map(|c| c.centimos),
                comision_moneda: peticion.comision.as_ref().and_then(|c| c.moneda.as_deref()),
                horarios,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja un punto (permiso `puntos.puntos_dar_baja`; PI-98).
///
/// La ficha se conserva y se puede reactivar. No es la eliminación definitiva.
#[utoipa::path(
    delete,
    path = "/api/v1/puntos/puntos/{id}",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del punto"), ConsultaBaja),
    responses(
        (status = 204, description = "Punto dado de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El punto no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .dar_de_baja_punto(
            &actual.sesion.sujeto,
            id_de(&id, "punto de recogida")?,
            consulta.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva un punto dado de baja (permiso `puntos.puntos_dar_baja`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/puntos/puntos/{id}/reactivar",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del punto")),
    responses(
        (status = 204, description = "Punto reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El punto no existe", body = crate::error::Problema),
        (status = 409, description = "El punto no estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .reactivar_punto(&actual.sesion.sujeto, id_de(&id, "punto de recogida")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Activa un punto desactivado (permiso `puntos.puntos_modificar`; RF-58).
#[utoipa::path(
    post,
    path = "/api/v1/puntos/puntos/{id}/activar",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del punto")),
    responses(
        (status = 204, description = "Punto activo"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El punto no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba activo o está de baja", body = crate::error::Problema)
    )
)]
pub async fn activar_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .activar_punto(&actual.sesion.sujeto, id_de(&id, "punto de recogida")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Desactiva un punto: sigue de alta, pero no se ofrece a los clientes
/// (permiso `puntos.puntos_modificar`; RF-58).
#[utoipa::path(
    post,
    path = "/api/v1/puntos/puntos/{id}/desactivar",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del punto")),
    responses(
        (status = 204, description = "Punto desactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El punto no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba desactivado", body = crate::error::Problema)
    )
)]
pub async fn desactivar_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .desactivar_punto(&actual.sesion.sujeto, id_de(&id, "punto de recogida")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Vincula la cuenta de comercio con la que el punto entra a ver lo suyo
/// (permiso `puntos.puntos_modificar`; P-14).
#[utoipa::path(
    post,
    path = "/api/v1/puntos/puntos/{id}/cuenta",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del punto")),
    request_body = PeticionCuenta,
    responses(
        (status = 204, description = "Cuenta vinculada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El punto no existe", body = crate::error::Problema),
        (status = 409, description = "La cuenta ya está vinculada a este o a otro punto", body = crate::error::Problema),
        (status = 422, description = "No es una cuenta de comercio activa", body = crate::error::Problema)
    )
)]
pub async fn vincular_cuenta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(peticion): Cuerpo<PeticionCuenta>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let punto = id_de(&id, "punto de recogida")?;
    let usuario = usuario_de(&peticion.usuario_id)?;
    servicio(&estado)
        .vincular_cuenta(&actual.sesion.sujeto, punto, Some(usuario))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Desvincula la cuenta del comercio (permiso `puntos.puntos_modificar`).
#[utoipa::path(
    delete,
    path = "/api/v1/puntos/puntos/{id}/cuenta",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del punto")),
    responses(
        (status = 204, description = "Cuenta desvinculada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El punto no existe", body = crate::error::Problema),
        (status = 409, description = "El punto no tenía cuenta vinculada", body = crate::error::Problema)
    )
)]
pub async fn desvincular_cuenta(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .vincular_cuenta(
            &actual.sesion.sujeto,
            id_de(&id, "punto de recogida")?,
            None,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente un punto dado de baja (permiso `puntos.puntos_eliminar`; P-08).
///
/// La ficha eliminada queda copiada en la auditoría.
#[utoipa::path(
    post,
    path = "/api/v1/puntos/puntos/{id}/eliminar",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del punto")),
    responses(
        (status = 204, description = "Punto eliminado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El punto no existe", body = crate::error::Problema),
        (status = 409, description = "El punto no está de baja o tiene paquetes en su historial", body = crate::error::Problema)
    )
)]
pub async fn eliminar_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_punto(&actual.sesion.sujeto, id_de(&id, "punto de recogida")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Ficha del punto del comercio que pregunta (permiso `puntos.mi_punto_gestionar`; P-14).
///
/// Los paquetes del punto llegarán con el módulo de envíos (RF-64).
#[utoipa::path(
    get,
    path = "/api/v1/puntos/mi-punto",
    tag = "puntos",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Ficha de su punto", body = PuntoFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La cuenta no está vinculada a ningún punto", body = crate::error::Problema)
    )
)]
pub async fn mi_punto(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<PuntoFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let punto = servicio(&estado).mi_punto(&actual.sesion.sujeto).await?;
    let id = punto.id;
    Ok(Json(con_contadores(&estado, punto.into(), id).await?))
}

/// Puntos de recogida disponibles para los clientes (RF-63). Ruta pública: no exige sesión.
///
/// **[PROPUESTA]**: solo puntos de alta y activos, con nombre, dirección y horario; sin datos de
/// contacto ni condiciones.
#[utoipa::path(
    get,
    path = "/api/v1/puntos/disponibles",
    tag = "puntos",
    params(ConsultaDisponibles),
    responses(
        (status = 200, description = "Página de puntos disponibles, por defecto ordenados por nombre", body = PaginaPuntosDisponibles),
        (status = 422, description = "Formato de consulta no válido. Filtro, página o tamaño fuera de rango u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn puntos_disponibles(
    State(estado): State<EstadoApp>,
    Consulta(consulta): Consulta<ConsultaDisponibles>,
) -> Result<Json<PaginaPuntosDisponibles>, ErrorApi> {
    let pagina = servicio(&estado)
        .puntos_disponibles(&FiltroDisponibles {
            codigo_postal: consulta.codigo_postal.as_deref(),
            localidad: consulta.localidad.as_deref(),
            orden: consulta.orden.as_deref(),
            pagina: consulta.pagina.unwrap_or(1),
            tam: consulta.tam.unwrap_or(50),
        })
        .await?;
    Ok(Json(PaginaPuntosDisponibles {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}
