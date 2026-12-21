//! Rutas HTTP de `flota` (propuesta, ADR-0010): vehículos, talleres, mantenimiento (RF-137),
//! asignaciones a repartidores (RF-36) y «Mi vehículo».
//!
//! Las reglas (quién puede, situación del vehículo, solapes, avisos, auditoría) están en el
//! módulo [`flota`]; aquí solo se valida el formato y se traduce el resultado. Los
//! identificadores van como texto; las fechas, como `AAAA-MM-DD`, y los instantes de las
//! asignaciones, en RFC 3339 (UTC).

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, NaiveDateTime};
use flota::asignaciones::{
    Asignacion, FiltroListado as FiltroAsignaciones, NuevaAsignacion, Repartidor,
};
use flota::bases::{Base, DatosBaseEntrada};
use flota::dominio::{Estado, Situacion, TipoMantenimiento};
use flota::mantenimientos::{
    CambiosMantenimiento, Factura, FiltroListado as FiltroMantenimientos, Mantenimiento,
    NuevoMantenimiento,
};
use flota::mi_vehiculo::MiVehiculo;
use flota::rutas_fijas::{DatosRutaFijaEntrada, FiltroRutasFijas, RutaFija};
use flota::servicio::ServicioFlota;
use flota::talleres::{DatosTallerEntrada, Taller};
use flota::vehiculos::{
    CambiosVehiculo, Conductor, FiltroListado as FiltroVehiculos, NuevoVehiculo, Vehiculo,
};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::anulable;
use crate::docs::{Creado, Fichero, LIMITE_SUBIDA, contenido, disposicion, tipo_de};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::terceros::{ConsultaBaja, DireccionApi};

/// Rutas del módulo, relativas a `/api/v1/flota`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/vehiculos", get(listar_vehiculos).post(crear_vehiculo))
        .route(
            "/vehiculos/{id}",
            get(consultar_vehiculo)
                .patch(modificar_vehiculo)
                .delete(dar_de_baja_vehiculo),
        )
        .route("/vehiculos/{id}/reactivar", post(reactivar_vehiculo))
        .route("/vehiculos/{id}/eliminar", post(eliminar_vehiculo))
        .route("/bases", get(listar_bases).post(crear_base))
        .route(
            "/bases/{id}",
            get(consultar_base)
                .patch(modificar_base)
                .delete(dar_de_baja_base),
        )
        .route("/bases/{id}/reactivar", post(reactivar_base))
        .route("/bases/{id}/eliminar", post(eliminar_base))
        .route(
            "/rutas-fijas",
            get(listar_rutas_fijas).post(crear_ruta_fija),
        )
        .route(
            "/rutas-fijas/{id}",
            get(consultar_ruta_fija)
                .patch(modificar_ruta_fija)
                .delete(dar_de_baja_ruta_fija),
        )
        .route("/rutas-fijas/{id}/reactivar", post(reactivar_ruta_fija))
        .route("/rutas-fijas/{id}/eliminar", post(eliminar_ruta_fija))
        .route("/talleres", get(listar_talleres).post(crear_taller))
        .route(
            "/talleres/{id}",
            patch(modificar_taller).delete(dar_de_baja_taller),
        )
        .route("/talleres/{id}/reactivar", post(reactivar_taller))
        .route("/talleres/{id}/eliminar", post(eliminar_taller))
        .route(
            "/mantenimientos",
            get(listar_mantenimientos).post(registrar_mantenimiento),
        )
        .route("/mantenimientos/{id}", patch(modificar_mantenimiento))
        .route(
            "/mantenimientos/{id}/factura",
            get(descargar_factura)
                .post(adjuntar_factura)
                .layer(DefaultBodyLimit::max(LIMITE_SUBIDA)),
        )
        .route(
            "/asignaciones",
            get(listar_asignaciones).post(asignar_vehiculo),
        )
        .route("/asignaciones/{id}/terminar", post(terminar_asignacion))
        .route("/repartidores", get(repartidores))
        .route("/mi-vehiculo", get(mi_vehiculo))
}

fn servicio(estado: &EstadoApp) -> ServicioFlota {
    ServicioFlota::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

/// Identificador enviado en el cuerpo: si no es un número, es un dato no válido.
fn id_campo(campo: &str, texto: &str) -> Result<u64, ErrorApi> {
    texto.trim().parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            campo,
            "debe ser un identificador numérico",
        ))
    })
}

fn id_opcional(campo: &str, texto: Option<&str>) -> Result<Option<u64>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| id_campo(campo, t))
        .transpose()
}

fn fecha_de(campo: &str, texto: &str) -> Result<NaiveDate, ErrorApi> {
    NaiveDate::parse_from_str(texto.trim(), "%Y-%m-%d").map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            campo,
            "debe ser una fecha AAAA-MM-DD",
        ))
    })
}

fn fecha_opcional(campo: &str, texto: Option<&str>) -> Result<Option<NaiveDate>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| fecha_de(campo, t))
        .transpose()
}

/// Fecha que se puede borrar con `null`.
fn fecha_anulable(
    campo: &str,
    valor: Option<Option<String>>,
) -> Result<Option<Option<NaiveDate>>, ErrorApi> {
    match valor {
        None => Ok(None),
        Some(None) => Ok(Some(None)),
        Some(Some(t)) => Ok(Some(fecha_opcional(campo, Some(&t))?)),
    }
}

fn instante_de(campo: &str, texto: Option<&str>) -> Result<Option<NaiveDateTime>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            DateTime::parse_from_rfc3339(t)
                .map(|d| d.naive_utc())
                .map_err(|_| {
                    ErrorApi(ErrorNucleo::validacion(
                        campo,
                        "debe ser una fecha y hora RFC 3339 (2026-12-16T08:00:00Z)",
                    ))
                })
        })
        .transpose()
}

fn instante(t: NaiveDateTime) -> String {
    t.and_utc().to_rfc3339()
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Alta o baja (PI-98).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoFlotaApi {
    Alta,
    Baja,
}

impl From<EstadoFlotaApi> for Estado {
    fn from(e: EstadoFlotaApi) -> Self {
        match e {
            EstadoFlotaApi::Alta => Estado::Alta,
            EstadoFlotaApi::Baja => Estado::Baja,
        }
    }
}

/// Estado de un vehículo (PI-26). «En el taller» solo lo ponen los mantenimientos.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum SituacionApi {
    Disponible,
    EnRuta,
    EnTaller,
}

impl From<SituacionApi> for Situacion {
    fn from(s: SituacionApi) -> Self {
        match s {
            SituacionApi::Disponible => Situacion::Disponible,
            SituacionApi::EnRuta => Situacion::EnRuta,
            SituacionApi::EnTaller => Situacion::EnTaller,
        }
    }
}

/// Clase de entrada en el taller (RF-137).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoMantenimientoApi {
    Revision,
    Averia,
    Itv,
    Otro,
}

impl From<TipoMantenimientoApi> for TipoMantenimiento {
    fn from(t: TipoMantenimientoApi) -> Self {
        match t {
            TipoMantenimientoApi::Revision => TipoMantenimiento::Revision,
            TipoMantenimientoApi::Averia => TipoMantenimiento::Averia,
            TipoMantenimientoApi::Itv => TipoMantenimiento::Itv,
            TipoMantenimientoApi::Otro => TipoMantenimiento::Otro,
        }
    }
}

/// Filtros y página del listado de vehículos.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaVehiculos {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    pub estado: Option<EstadoFlotaApi>,
    pub situacion: Option<SituacionApi>,
    /// Texto contenido en la matrícula, la marca o el modelo.
    pub buscar: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `matricula`, `marca`, `modelo`, `estado`, `situacion`, `kilometros`, `proxima_itv`, `proxima_revision`, `fecha_alta`.
    /// Sin él, por matrícula.
    pub orden: Option<String>,
}

/// Repartidor que lleva un vehículo.
#[derive(Debug, Serialize, ToSchema)]
pub struct ConductorApi {
    /// Identificador de la ficha de empleado, como texto.
    pub empleado_id: String,
    #[schema(example = "EMP-000003")]
    pub codigo: String,
    pub nombre: String,
}

impl From<Conductor> for ConductorApi {
    fn from(c: Conductor) -> Self {
        Self {
            empleado_id: c.empleado_id.to_string(),
            codigo: c.codigo,
            nombre: c.nombre,
        }
    }
}

/// Vehículo de la flota (PI-26).
#[derive(Debug, Serialize, ToSchema)]
pub struct VehiculoApi {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "1234BCD")]
    pub matricula: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marca: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modelo: Option<String>,
    #[schema(example = 500.0)]
    pub carga_max_kg: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volumen_max_m3: Option<f64>,
    /// `refrigerado`, `rampa`, `isotermo`.
    pub caracteristicas: Vec<String>,
    /// `furgoneta` o `monovolumen`.
    #[schema(example = "furgoneta")]
    pub tipo: String,
    /// Código de la base del vehículo.
    #[schema(example = "MLG")]
    pub base: String,
    /// Ruta fija que cubre (una sola, de su misma base), como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruta_fija_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "MLG-R01")]
    pub ruta_fija_codigo: Option<String>,
    /// `disponible`, `en_ruta` o `en_taller`.
    pub situacion: String,
    pub kilometros: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taller_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taller_nombre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxima_revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proxima_itv: Option<String>,
    /// Quien lo lleva ahora, si tiene una asignación vigente.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conductor: Option<ConductorApi>,
    /// `alta` o `baja`.
    pub estado: String,
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
}

impl From<Vehiculo> for VehiculoApi {
    fn from(v: Vehiculo) -> Self {
        Self {
            id: v.id.to_string(),
            matricula: v.matricula,
            marca: v.marca,
            modelo: v.modelo,
            carga_max_kg: v.carga_max_kg,
            volumen_max_m3: v.volumen_max_m3,
            caracteristicas: v.caracteristicas,
            tipo: v.tipo,
            base: v.base,
            ruta_fija_id: v.ruta_fija_id.map(|r| r.to_string()),
            ruta_fija_codigo: v.ruta_fija_codigo,
            situacion: v.situacion,
            kilometros: v.kilometros,
            taller_id: v.taller_id.map(|t| t.to_string()),
            taller_nombre: v.taller_nombre,
            proxima_revision: v.proxima_revision.map(|f| f.to_string()),
            proxima_itv: v.proxima_itv.map(|f| f.to_string()),
            conductor: v.conductor.map(Into::into),
            estado: v.estado,
            fecha_alta: v.fecha_alta.to_string(),
            fecha_baja: v.fecha_baja.map(|f| f.to_string()),
            motivo_baja: v.motivo_baja,
        }
    }
}

/// Página del listado de vehículos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaVehiculos {
    pub datos: Vec<VehiculoApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Datos para dar de alta un vehículo.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoVehiculo {
    #[schema(example = "1234 BCD")]
    pub matricula: String,
    pub marca: Option<String>,
    pub modelo: Option<String>,
    /// Sin indicar, la del parámetro `flota.capacidad_kg_defecto` (PI-25: 500 kg).
    pub carga_max_kg: Option<f64>,
    pub volumen_max_m3: Option<f64>,
    #[serde(default)]
    pub caracteristicas: Vec<String>,
    /// `furgoneta` (por defecto) o `monovolumen`.
    pub tipo: Option<String>,
    /// Código de la base; por defecto `MLG`.
    pub base: Option<String>,
    /// Ruta fija que cubre, como texto; tiene que salir de la misma base.
    pub ruta_fija_id: Option<String>,
    pub kilometros: Option<u32>,
    /// Taller asignado, como texto.
    pub taller_id: Option<String>,
    /// `AAAA-MM-DD`.
    pub proxima_revision: Option<String>,
    /// `AAAA-MM-DD`.
    pub proxima_itv: Option<String>,
}

/// Cambios sobre un vehículo. Lo que no se envía no se toca; `null` borra los datos opcionales.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarVehiculo {
    pub matricula: Option<String>,
    pub marca: Option<String>,
    pub modelo: Option<String>,
    pub carga_max_kg: Option<f64>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<f64>, nullable)]
    pub volumen_max_m3: Option<Option<f64>>,
    pub caracteristicas: Option<Vec<String>>,
    /// `furgoneta` o `monovolumen`.
    pub tipo: Option<String>,
    /// Código de la base.
    pub base: Option<String>,
    /// Ruta fija que cubre; `null` se la quita.
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub ruta_fija_id: Option<Option<String>>,
    /// Solo `disponible` o `en_ruta`.
    pub situacion: Option<SituacionApi>,
    pub kilometros: Option<u32>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub taller_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub proxima_revision: Option<Option<String>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub proxima_itv: Option<Option<String>>,
}

/// Filtro del listado de talleres.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaTalleres {
    pub estado: Option<EstadoFlotaApi>,
}

/// Taller externo.
#[derive(Debug, Serialize, ToSchema)]
pub struct TallerApi {
    /// Identificador, como texto.
    pub id: String,
    pub nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documento_fiscal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telefono: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// `alta` o `baja`.
    pub estado: String,
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
}

impl From<Taller> for TallerApi {
    fn from(t: Taller) -> Self {
        Self {
            id: t.id.to_string(),
            nombre: t.nombre,
            documento_fiscal: t.documento_fiscal,
            telefono: t.telefono,
            email: t.email,
            estado: t.estado,
            fecha_alta: t.fecha_alta.to_string(),
            fecha_baja: t.fecha_baja.map(|f| f.to_string()),
            motivo_baja: t.motivo_baja,
        }
    }
}

/// Datos de un taller. En el alta, `nombre` es obligatorio. En una modificación, lo que no se
/// envía no se toca y un texto vacío borra el dato opcional.
#[derive(Deserialize, ToSchema)]
pub struct PeticionTaller {
    #[schema(example = "Talleres Ficticios del Sur")]
    pub nombre: Option<String>,
    pub documento_fiscal: Option<String>,
    pub telefono: Option<String>,
    pub email: Option<String>,
}

/// Filtros y página del listado de mantenimientos.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaMantenimientos {
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    /// Solo los de este vehículo.
    pub vehiculo_id: Option<String>,
    /// `true`: solo los que siguen en el taller.
    pub abiertos: Option<bool>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `entrada`, `salida`, `tipo`, `matricula`, `kilometros`.
    /// Sin él, por entrada, de la más reciente a la más antigua.
    pub orden: Option<String>,
}

/// Entrada en el taller (RF-137).
#[derive(Debug, Serialize, ToSchema)]
pub struct MantenimientoApi {
    pub id: String,
    pub vehiculo_id: String,
    pub matricula: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taller_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub taller_nombre: Option<String>,
    /// `revision`, `averia`, `itv` u `otro`.
    pub tipo: String,
    pub entrada: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub salida: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kilometros: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub coste_cent: Option<i64>,
    pub moneda: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
    /// Factura archivada en la gestión documental.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documento_id: Option<String>,
}

impl From<Mantenimiento> for MantenimientoApi {
    fn from(m: Mantenimiento) -> Self {
        Self {
            id: m.id.to_string(),
            vehiculo_id: m.vehiculo_id.to_string(),
            matricula: m.matricula,
            taller_id: m.taller_id.map(|t| t.to_string()),
            taller_nombre: m.taller_nombre,
            tipo: m.tipo,
            entrada: m.entrada.to_string(),
            salida: m.salida.map(|f| f.to_string()),
            kilometros: m.kilometros,
            coste_cent: m.coste_cent,
            moneda: m.moneda,
            descripcion: m.descripcion,
            documento_id: m.documento_id.map(|d| d.to_string()),
        }
    }
}

/// Página del listado de mantenimientos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaMantenimientos {
    pub datos: Vec<MantenimientoApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Entrada nueva en el taller.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoMantenimiento {
    pub vehiculo_id: String,
    pub taller_id: Option<String>,
    pub tipo: TipoMantenimientoApi,
    /// `AAAA-MM-DD`.
    pub entrada: String,
    /// Sin salida, el vehículo queda en el taller.
    pub salida: Option<String>,
    pub kilometros: Option<u32>,
    pub coste_cent: Option<i64>,
    /// Por defecto, `EUR`.
    pub moneda: Option<String>,
    pub descripcion: Option<String>,
    /// Próxima revisión del vehículo, `AAAA-MM-DD`.
    pub proxima_revision: Option<String>,
    /// Próxima ITV del vehículo, `AAAA-MM-DD`.
    pub proxima_itv: Option<String>,
}

/// Cambios sobre una entrada en el taller (por ejemplo, la salida). Lo que no se envía no se
/// toca; `null` borra los datos opcionales.
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarMantenimiento {
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub taller_id: Option<Option<String>>,
    pub tipo: Option<TipoMantenimientoApi>,
    pub entrada: Option<String>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<String>, nullable)]
    pub salida: Option<Option<String>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<u32>, nullable)]
    pub kilometros: Option<Option<u32>>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<i64>, nullable)]
    pub coste_cent: Option<Option<i64>>,
    pub moneda: Option<String>,
    pub descripcion: Option<String>,
    pub proxima_revision: Option<String>,
    pub proxima_itv: Option<String>,
}

/// Nombre del fichero de la factura.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaFactura {
    /// Nombre del fichero, con su extensión.
    pub nombre: String,
}

/// Filtros y página del listado de asignaciones.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaAsignaciones {
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    pub vehiculo_id: Option<String>,
    pub empleado_id: Option<String>,
    /// `true`: solo las vigentes y las futuras.
    pub sin_terminar: Option<bool>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `desde`, `hasta`, `matricula`.
    /// Sin él, por fecha de inicio descendente.
    pub orden: Option<String>,
}

/// Asignación de un vehículo a un repartidor (RF-36).
#[derive(Debug, Serialize, ToSchema)]
pub struct AsignacionApi {
    pub id: String,
    pub vehiculo_id: String,
    pub matricula: String,
    pub empleado: ConductorApi,
    /// RFC 3339, UTC.
    pub desde: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hasta: Option<String>,
    /// `vigente`, `futura` o `terminada`.
    pub situacion: String,
}

impl From<Asignacion> for AsignacionApi {
    fn from(a: Asignacion) -> Self {
        Self {
            id: a.id.to_string(),
            vehiculo_id: a.vehiculo_id.to_string(),
            matricula: a.matricula,
            empleado: a.empleado.into(),
            desde: instante(a.desde),
            hasta: a.hasta.map(instante),
            situacion: a.situacion.to_string(),
        }
    }
}

/// Página del listado de asignaciones.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaAsignaciones {
    pub datos: Vec<AsignacionApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Asignación nueva.
#[derive(Deserialize, ToSchema)]
pub struct PeticionAsignar {
    pub vehiculo_id: String,
    /// Ficha de empleado del repartidor.
    pub empleado_id: String,
    /// RFC 3339; sin indicar, ahora.
    pub desde: Option<String>,
    /// RFC 3339; sin indicar, hasta que se termine a mano.
    pub hasta: Option<String>,
}

/// Asignación creada.
#[derive(Debug, Serialize, ToSchema)]
pub struct Asignado {
    pub id: String,
    /// El repartidor tiene una ausencia aprobada el día que empieza: se asigna igual.
    pub repartidor_ausente: bool,
}

/// Repartidor que se puede elegir al asignar.
#[derive(Debug, Serialize, ToSchema)]
pub struct RepartidorApi {
    pub empleado_id: String,
    pub codigo: String,
    pub nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permiso_conducir: Option<String>,
    pub ausente_hoy: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vehiculo_actual: Option<String>,
}

impl From<Repartidor> for RepartidorApi {
    fn from(r: Repartidor) -> Self {
        Self {
            empleado_id: r.empleado_id.to_string(),
            codigo: r.codigo,
            nombre: r.nombre,
            permiso_conducir: r.permiso_conducir,
            ausente_hoy: r.ausente_hoy,
            vehiculo_actual: r.vehiculo_actual,
        }
    }
}

/// Lo que ve un repartidor de su vehículo.
#[derive(Debug, Serialize, ToSchema)]
pub struct MiVehiculoApi {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vehiculo: Option<VehiculoApi>,
    /// Asignación vigente y futuras.
    pub asignaciones: Vec<AsignacionApi>,
}

impl From<MiVehiculo> for MiVehiculoApi {
    fn from(m: MiVehiculo) -> Self {
        Self {
            vehiculo: m.vehiculo.map(Into::into),
            asignaciones: m.asignaciones.into_iter().map(Into::into).collect(),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Vehículos
// ---------------------------------------------------------------------------------------------

/// Lista los vehículos (permiso `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/vehiculos",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaVehiculos),
    responses(
        (status = 200, description = "Página de vehículos, por defecto por matrícula", body = PaginaVehiculos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Formato de consulta no válido. Página, tamaño o búsqueda no válidos u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_vehiculos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaVehiculos>,
) -> Result<Json<PaginaVehiculos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .listar_vehiculos(
            &actual.sesion.sujeto,
            &FiltroVehiculos {
                estado: c.estado.map(Into::into),
                situacion: c.situacion.map(Into::into),
                buscar: c.buscar.as_deref(),
                orden: c.orden.as_deref(),
                pagina: c.pagina.unwrap_or(1),
                tam: c.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaVehiculos {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }))
}

/// Da de alta un vehículo (permiso `flota.vehiculos_crear`).
#[utoipa::path(
    post,
    path = "/api/v1/flota/vehiculos",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoVehiculo,
    responses(
        (status = 201, description = "Vehículo creado", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe un vehículo con esa matrícula", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_vehiculo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionNuevoVehiculo>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_vehiculo(
            &actual.sesion.sujeto,
            &NuevoVehiculo {
                matricula: &p.matricula,
                marca: p.marca.as_deref(),
                modelo: p.modelo.as_deref(),
                carga_max_kg: p.carga_max_kg,
                volumen_max_m3: p.volumen_max_m3,
                caracteristicas: p.caracteristicas.iter().map(String::as_str).collect(),
                tipo: p.tipo.as_deref(),
                base: p.base.as_deref(),
                ruta_fija_id: id_opcional("ruta_fija_id", p.ruta_fija_id.as_deref())?,
                kilometros: p.kilometros,
                taller_id: id_opcional("taller_id", p.taller_id.as_deref())?,
                proxima_revision: fecha_opcional(
                    "proxima_revision",
                    p.proxima_revision.as_deref(),
                )?,
                proxima_itv: fecha_opcional("proxima_itv", p.proxima_itv.as_deref())?,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response())
}

/// Un vehículo (permiso `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/vehiculos/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del vehículo")),
    responses(
        (status = 200, description = "El vehículo", body = VehiculoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_vehiculo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<VehiculoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let v = servicio(&estado)
        .consultar_vehiculo(&actual.sesion.sujeto, id_de(&id, "vehículo")?)
        .await?;
    Ok(Json(v.into()))
}

/// Modifica un vehículo de alta (permiso `flota.vehiculos_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/flota/vehiculos/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del vehículo")),
    request_body = PeticionModificarVehiculo,
    responses(
        (status = 204, description = "Vehículo modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Está de baja o en el taller, o la matrícula ya existe", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_vehiculo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionModificarVehiculo>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let taller_id = match p.taller_id {
        None => None,
        Some(t) => Some(id_opcional("taller_id", t.as_deref())?),
    };
    let ruta_fija_id = match p.ruta_fija_id {
        None => None,
        Some(r) => Some(id_opcional("ruta_fija_id", r.as_deref())?),
    };
    servicio(&estado)
        .modificar_vehiculo(
            &actual.sesion.sujeto,
            id_de(&id, "vehículo")?,
            &CambiosVehiculo {
                matricula: p.matricula.as_deref(),
                marca: p.marca.as_deref(),
                modelo: p.modelo.as_deref(),
                carga_max_kg: p.carga_max_kg,
                volumen_max_m3: p.volumen_max_m3,
                caracteristicas: p
                    .caracteristicas
                    .as_ref()
                    .map(|l| l.iter().map(String::as_str).collect()),
                tipo: p.tipo.as_deref(),
                base: p.base.as_deref(),
                ruta_fija_id,
                situacion: p.situacion.map(Into::into),
                kilometros: p.kilometros,
                taller_id,
                proxima_revision: fecha_anulable("proxima_revision", p.proxima_revision)?,
                proxima_itv: fecha_anulable("proxima_itv", p.proxima_itv)?,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja un vehículo (permiso `flota.vehiculos_dar_baja`; PI-98).
#[utoipa::path(
    delete,
    path = "/api/v1/flota/vehiculos/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del vehículo"), ConsultaBaja),
    responses(
        (status = 204, description = "Vehículo dado de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja, está en el taller o tiene asignaciones sin terminar", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_vehiculo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(c): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .dar_de_baja_vehiculo(
            &actual.sesion.sujeto,
            id_de(&id, "vehículo")?,
            c.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva un vehículo dado de baja (permiso `flota.vehiculos_dar_baja`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/flota/vehiculos/{id}/reactivar",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del vehículo")),
    responses(
        (status = 204, description = "Vehículo reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_vehiculo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .reactivar_vehiculo(&actual.sesion.sujeto, id_de(&id, "vehículo")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente un vehículo de baja y sin historial (permiso
/// `flota.vehiculos_eliminar`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/flota/vehiculos/{id}/eliminar",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del vehículo")),
    responses(
        (status = 204, description = "Vehículo eliminado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No está de baja o tiene mantenimientos o asignaciones", body = crate::error::Problema)
    )
)]
pub async fn eliminar_vehiculo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_vehiculo(&actual.sesion.sujeto, id_de(&id, "vehículo")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Talleres
// ---------------------------------------------------------------------------------------------

/// Lista los talleres (permiso `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/talleres",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaTalleres),
    responses(
        (status = 200, description = "Talleres, por nombre", body = [TallerApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn listar_talleres(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaTalleres>,
) -> Result<Json<Vec<TallerApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let lista = servicio(&estado)
        .listar_talleres(&actual.sesion.sujeto, c.estado.map(Into::into))
        .await?;
    Ok(Json(lista.into_iter().map(Into::into).collect()))
}

/// Da de alta un taller (permiso `flota.vehiculos_crear`).
#[utoipa::path(
    post,
    path = "/api/v1/flota/talleres",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionTaller,
    responses(
        (status = 201, description = "Taller creado", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe un taller con ese documento fiscal", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido", body = crate::error::Problema)
    )
)]
pub async fn crear_taller(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionTaller>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_taller(&actual.sesion.sujeto, &datos_taller(&p))
        .await?;
    Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response())
}

fn datos_taller(p: &PeticionTaller) -> DatosTallerEntrada<'_> {
    DatosTallerEntrada {
        nombre: p.nombre.as_deref(),
        documento_fiscal: p.documento_fiscal.as_deref(),
        telefono: p.telefono.as_deref(),
        email: p.email.as_deref(),
    }
}

/// Modifica un taller de alta (permiso `flota.vehiculos_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/flota/talleres/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del taller")),
    request_body = PeticionTaller,
    responses(
        (status = 204, description = "Taller modificado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Está de baja o el documento fiscal ya existe", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido", body = crate::error::Problema)
    )
)]
pub async fn modificar_taller(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionTaller>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_taller(
            &actual.sesion.sujeto,
            id_de(&id, "taller")?,
            &datos_taller(&p),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja un taller (permiso `flota.vehiculos_dar_baja`; PI-98).
#[utoipa::path(
    delete,
    path = "/api/v1/flota/talleres/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del taller"), ConsultaBaja),
    responses(
        (status = 204, description = "Taller dado de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_taller(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(c): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .cambiar_estado_taller(
            &actual.sesion.sujeto,
            id_de(&id, "taller")?,
            true,
            c.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva un taller dado de baja (permiso `flota.vehiculos_dar_baja`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/flota/talleres/{id}/reactivar",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del taller")),
    responses(
        (status = 204, description = "Taller reactivado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_taller(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .cambiar_estado_taller(&actual.sesion.sujeto, id_de(&id, "taller")?, false, None)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente un taller de baja que nadie cita (permiso
/// `flota.vehiculos_eliminar`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/flota/talleres/{id}/eliminar",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del taller")),
    responses(
        (status = 204, description = "Taller eliminado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No está de baja o lo citan vehículos o mantenimientos", body = crate::error::Problema)
    )
)]
pub async fn eliminar_taller(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_taller(&actual.sesion.sujeto, id_de(&id, "taller")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Mantenimientos
// ---------------------------------------------------------------------------------------------

/// Entradas en el taller, de la más reciente a la más antigua (permiso `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/mantenimientos",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaMantenimientos),
    responses(
        (status = 200, description = "Página de entradas en el taller", body = PaginaMantenimientos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño no válidos u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_mantenimientos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaMantenimientos>,
) -> Result<Json<PaginaMantenimientos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .listar_mantenimientos(
            &actual.sesion.sujeto,
            &FiltroMantenimientos {
                vehiculo_id: id_opcional("vehiculo_id", c.vehiculo_id.as_deref())?,
                abiertos: c.abiertos.unwrap_or(false),
                orden: c.orden,
                pagina: c.pagina.unwrap_or(1),
                tam: c.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaMantenimientos {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }))
}

/// Registra una entrada en el taller (permiso `flota.mantenimientos_gestionar`; RF-137). Sin
/// salida, el vehículo queda en el taller.
#[utoipa::path(
    post,
    path = "/api/v1/flota/mantenimientos",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoMantenimiento,
    responses(
        (status = 201, description = "Entrada registrada", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El vehículo no existe", body = crate::error::Problema),
        (status = 409, description = "El vehículo está de baja", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido", body = crate::error::Problema)
    )
)]
pub async fn registrar_mantenimiento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionNuevoMantenimiento>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .registrar_mantenimiento(
            &actual.sesion.sujeto,
            id_campo("vehiculo_id", &p.vehiculo_id)?,
            &NuevoMantenimiento {
                taller_id: id_opcional("taller_id", p.taller_id.as_deref())?,
                tipo: p.tipo.into(),
                entrada: fecha_de("entrada", &p.entrada)?,
                salida: fecha_opcional("salida", p.salida.as_deref())?,
                kilometros: p.kilometros,
                coste_cent: p.coste_cent,
                moneda: p.moneda.as_deref(),
                descripcion: p.descripcion.as_deref(),
                proxima_revision: fecha_opcional(
                    "proxima_revision",
                    p.proxima_revision.as_deref(),
                )?,
                proxima_itv: fecha_opcional("proxima_itv", p.proxima_itv.as_deref())?,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response())
}

/// Cambia una entrada en el taller, por ejemplo para registrar la salida (permiso
/// `flota.mantenimientos_gestionar`).
#[utoipa::path(
    patch,
    path = "/api/v1/flota/mantenimientos/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del mantenimiento")),
    request_body = PeticionModificarMantenimiento,
    responses(
        (status = 204, description = "Entrada modificada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "El vehículo está de baja", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_mantenimiento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionModificarMantenimiento>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let taller_id = match p.taller_id {
        None => None,
        Some(t) => Some(id_opcional("taller_id", t.as_deref())?),
    };
    let entrada = match p.entrada.as_deref() {
        Some(t) => Some(fecha_de("entrada", t)?),
        None => None,
    };
    servicio(&estado)
        .modificar_mantenimiento(
            &actual.sesion.sujeto,
            id_de(&id, "mantenimiento")?,
            &CambiosMantenimiento {
                taller_id,
                tipo: p.tipo.map(Into::into),
                entrada,
                salida: fecha_anulable("salida", p.salida)?,
                kilometros: p.kilometros,
                coste_cent: p.coste_cent,
                moneda: p.moneda.as_deref(),
                descripcion: p.descripcion.as_deref(),
                proxima_revision: fecha_opcional(
                    "proxima_revision",
                    p.proxima_revision.as_deref(),
                )?,
                proxima_itv: fecha_opcional("proxima_itv", p.proxima_itv.as_deref())?,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Adjunta la factura del taller (permiso `flota.mantenimientos_gestionar`). El fichero va tal
/// cual en el cuerpo, con su tipo en `Content-Type`, y el nombre en la URL. Se archiva en la
/// gestión documental como documento de Logística.
#[utoipa::path(
    post,
    path = "/api/v1/flota/mantenimientos/{id}/factura",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del mantenimiento"), ConsultaFactura),
    request_body(content = Fichero, description = "Contenido del fichero", content_type = "application/octet-stream"),
    responses(
        (status = 201, description = "Factura archivada", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 413, description = "El fichero supera el tamaño máximo", body = crate::error::Problema),
        (status = 422, description = "Nombre no válido o fichero vacío", body = crate::error::Problema)
    )
)]
pub async fn adjuntar_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(c): Consulta<ConsultaFactura>,
    cabeceras: HeaderMap,
    cuerpo: Result<Bytes, BytesRejection>,
) -> Result<Response, Response> {
    actual
        .exigir_contrasena_cambiada()
        .map_err(IntoResponse::into_response)?;
    let datos = contenido(cuerpo)?;
    let resultado: Result<u64, ErrorApi> = async {
        Ok(servicio(&estado)
            .adjuntar_factura(
                &actual.sesion.sujeto,
                id_de(&id, "mantenimiento")?,
                &crate::docs::almacen(),
                &Factura {
                    nombre: &c.nombre,
                    tipo_mime: tipo_de(&cabeceras),
                    contenido: &datos,
                },
            )
            .await?)
    }
    .await;
    match resultado {
        Ok(id) => Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response()),
        Err(e) => Err(e.into_response()),
    }
}

/// Descarga la factura de una entrada en el taller (permiso `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/mantenimientos/{id}/factura",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del mantenimiento")),
    responses(
        (status = 200, description = "Contenido del fichero, con su tipo en Content-Type y su nombre en Content-Disposition", content_type = "application/octet-stream", body = Fichero),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no tiene factura", body = crate::error::Problema)
    )
)]
pub async fn descargar_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (ficha, datos) = servicio(&estado)
        .descargar_factura(
            &actual.sesion.sujeto,
            id_de(&id, "mantenimiento")?,
            &crate::docs::almacen(),
        )
        .await?;
    let tipo = HeaderValue::from_str(&ficha.tipo_mime)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let mut r = (StatusCode::OK, datos).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, tipo);
    h.insert(header::CONTENT_DISPOSITION, disposicion(&ficha.nombre));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    Ok(r)
}

// ---------------------------------------------------------------------------------------------
// Asignaciones
// ---------------------------------------------------------------------------------------------

/// Asignaciones de vehículos, de la más reciente a la más antigua (permiso
/// `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/asignaciones",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaAsignaciones),
    responses(
        (status = 200, description = "Página de asignaciones", body = PaginaAsignaciones),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Página o tamaño no válidos u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_asignaciones(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaAsignaciones>,
) -> Result<Json<PaginaAsignaciones>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .listar_asignaciones(
            &actual.sesion.sujeto,
            &FiltroAsignaciones {
                vehiculo_id: id_opcional("vehiculo_id", c.vehiculo_id.as_deref())?,
                empleado_id: id_opcional("empleado_id", c.empleado_id.as_deref())?,
                sin_terminar: c.sin_terminar.unwrap_or(false),
                orden: c.orden,
                pagina: c.pagina.unwrap_or(1),
                tam: c.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaAsignaciones {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }))
}

/// Asigna un vehículo a un repartidor (permiso `flota.asignaciones_gestionar`; RF-36, RN-01).
/// El repartidor recibe un aviso.
#[utoipa::path(
    post,
    path = "/api/v1/flota/asignaciones",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionAsignar,
    responses(
        (status = 201, description = "Vehículo asignado; `repartidor_ausente` avisa de una ausencia aprobada ese día", body = Asignado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El vehículo no existe", body = crate::error::Problema),
        (status = 409, description = "El vehículo está de baja o en el taller, o hay un solape", body = crate::error::Problema),
        (status = 422, description = "El empleado no es un repartidor de alta con permiso de conducir, o las fechas no son válidas", body = crate::error::Problema)
    )
)]
pub async fn asignar_vehiculo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionAsignar>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let r = servicio(&estado)
        .asignar_vehiculo(
            &actual.sesion.sujeto,
            &NuevaAsignacion {
                vehiculo_id: id_campo("vehiculo_id", &p.vehiculo_id)?,
                empleado_id: id_campo("empleado_id", &p.empleado_id)?,
                desde: instante_de("desde", p.desde.as_deref())?,
                hasta: instante_de("hasta", p.hasta.as_deref())?,
            },
        )
        .await?;
    notif::interfaz::anunciar(&estado.eventos, &r.avisados);
    Ok((
        StatusCode::CREATED,
        Json(Asignado {
            id: r.id.to_string(),
            repartidor_ausente: r.repartidor_ausente,
        }),
    )
        .into_response())
}

/// Termina una asignación (permiso `flota.asignaciones_gestionar`). Si no ha empezado, se
/// borra; si ha empezado, se cierra ahora.
#[utoipa::path(
    post,
    path = "/api/v1/flota/asignaciones/{id}/terminar",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la asignación")),
    responses(
        (status = 204, description = "Asignación terminada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya había terminado", body = crate::error::Problema)
    )
)]
pub async fn terminar_asignacion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .terminar_asignacion(&actual.sesion.sujeto, id_de(&id, "asignación")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Repartidores de alta para elegir al asignar (permiso `flota.asignaciones_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/repartidores",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Repartidores, con su ausencia de hoy y el vehículo que llevan", body = [RepartidorApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn repartidores(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<Vec<RepartidorApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let lista = servicio(&estado)
        .repartidores(&actual.sesion.sujeto)
        .await?;
    Ok(Json(lista.into_iter().map(Into::into).collect()))
}

// ---------------------------------------------------------------------------------------------
// Mi vehículo
// ---------------------------------------------------------------------------------------------

/// Vehículo asignado al repartidor de la cuenta (permiso `flota.mi_vehiculo_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/mi-vehiculo",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Su vehículo y sus asignaciones", body = MiVehiculoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La cuenta no está enlazada a ninguna ficha de alta", body = crate::error::Problema)
    )
)]
pub async fn mi_vehiculo(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<MiVehiculoApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let m = servicio(&estado).mi_vehiculo(&actual.sesion.sujeto).await?;
    Ok(Json(m.into()))
}

// ---------------------------------------------------------------------------------------------
// Bases (hoja del cliente, 21 dic 2026; ADR-0027)
// ---------------------------------------------------------------------------------------------

/// Filtro del listado de bases.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaBases {
    pub estado: Option<EstadoFlotaApi>,
}

/// Base de la flota: de dónde salen los vehículos y sus rutas fijas.
#[derive(Debug, Serialize, ToSchema)]
pub struct BaseApi {
    /// Identificador, como texto.
    pub id: String,
    /// Código único, en mayúsculas. No cambia una vez creada.
    #[schema(example = "MLG")]
    pub codigo: String,
    #[schema(example = "Centro logístico de Málaga")]
    pub nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direccion: Option<DireccionApi>,
    /// Vehículos de alta que salen de ella.
    pub vehiculos: u64,
    /// Rutas fijas de alta que salen de ella.
    pub rutas: u64,
    /// `alta` o `baja`.
    pub estado: String,
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
}

impl From<Base> for BaseApi {
    fn from(b: Base) -> Self {
        Self {
            id: b.id.to_string(),
            codigo: b.codigo,
            nombre: b.nombre,
            direccion: b.direccion.map(|d| DireccionApi {
                linea1: d.linea1,
                linea2: d.linea2,
                codigo_postal: d.codigo_postal,
                localidad: d.localidad,
                provincia: d.provincia,
                pais: Some(d.pais),
            }),
            vehiculos: b.vehiculos,
            rutas: b.rutas,
            estado: b.estado,
            fecha_alta: b.fecha_alta.to_string(),
            fecha_baja: b.fecha_baja.map(|f| f.to_string()),
            motivo_baja: b.motivo_baja,
        }
    }
}

/// Datos de una base. En el alta, `codigo` y `nombre` son obligatorios. En una modificación, lo
/// que no se envía no se toca, `direccion: null` la quita y el código no se puede cambiar.
#[derive(Deserialize, ToSchema)]
pub struct PeticionBase {
    #[schema(example = "SEV")]
    pub codigo: Option<String>,
    #[schema(example = "Base de Sevilla")]
    pub nombre: Option<String>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<DireccionApi>, nullable)]
    pub direccion: Option<Option<DireccionApi>>,
}

fn datos_base(p: &PeticionBase) -> DatosBaseEntrada<'_> {
    DatosBaseEntrada {
        codigo: p.codigo.as_deref(),
        nombre: p.nombre.as_deref(),
        direccion: p
            .direccion
            .as_ref()
            .map(|d| d.as_ref().map(DireccionApi::datos)),
    }
}

/// Lista las bases (permiso `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/bases",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaBases),
    responses(
        (status = 200, description = "Bases, por código", body = [BaseApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn listar_bases(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaBases>,
) -> Result<Json<Vec<BaseApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let lista = servicio(&estado)
        .listar_bases(&actual.sesion.sujeto, c.estado.map(Into::into))
        .await?;
    Ok(Json(lista.into_iter().map(Into::into).collect()))
}

/// Una base (permiso `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/bases/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la base")),
    responses(
        (status = 200, description = "La base", body = BaseApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_base(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<BaseApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let b = servicio(&estado)
        .consultar_base(&actual.sesion.sujeto, id_de(&id, "base")?)
        .await?;
    Ok(Json(b.into()))
}

/// Da de alta una base (permiso `flota.vehiculos_crear`).
#[utoipa::path(
    post,
    path = "/api/v1/flota/bases",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionBase,
    responses(
        (status = 201, description = "Base creada", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe una base con ese código", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_base(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionBase>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_base(&actual.sesion.sujeto, &datos_base(&p))
        .await?;
    Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response())
}

/// Modifica el nombre o la dirección de una base de alta (permiso `flota.vehiculos_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/flota/bases/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la base")),
    request_body = PeticionBase,
    responses(
        (status = 204, description = "Base modificada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Está de baja", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, se intenta cambiar el código o no hay cambios", body = crate::error::Problema)
    )
)]
pub async fn modificar_base(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionBase>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_base(&actual.sesion.sujeto, id_de(&id, "base")?, &datos_base(&p))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja una base sin vehículos ni rutas de alta (permiso `flota.vehiculos_dar_baja`).
#[utoipa::path(
    delete,
    path = "/api/v1/flota/bases/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la base"), ConsultaBaja),
    responses(
        (status = 204, description = "Base dada de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja, es la base por defecto o tiene vehículos o rutas de alta", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_base(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(c): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .cambiar_estado_base(
            &actual.sesion.sujeto,
            id_de(&id, "base")?,
            true,
            c.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva una base de baja (permiso `flota.vehiculos_dar_baja`).
#[utoipa::path(
    post,
    path = "/api/v1/flota/bases/{id}/reactivar",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la base")),
    responses(
        (status = 204, description = "Base reactivada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_base(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .cambiar_estado_base(&actual.sesion.sujeto, id_de(&id, "base")?, false, None)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente una base de baja que ningún vehículo ni ruta cita (permiso
/// `flota.vehiculos_eliminar`; RNF-08).
#[utoipa::path(
    post,
    path = "/api/v1/flota/bases/{id}/eliminar",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la base")),
    responses(
        (status = 204, description = "Base eliminada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No está de baja o la citan vehículos o rutas", body = crate::error::Problema)
    )
)]
pub async fn eliminar_base(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_base(&actual.sesion.sujeto, id_de(&id, "base")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Rutas fijas (hoja del cliente, 21 dic 2026; ADR-0027)
// ---------------------------------------------------------------------------------------------

/// Filtro del listado de rutas fijas.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaRutasFijas {
    pub estado: Option<EstadoFlotaApi>,
    /// Código de la base.
    pub base: Option<String>,
    /// Solo las rutas que pasan por este punto de entrega (identificador).
    pub punto_id: Option<String>,
}

/// Punto de entrega de una ruta fija, en su orden.
#[derive(Debug, Serialize, ToSchema)]
pub struct PuntoDeRutaApi {
    /// 1, 2, 3...
    pub orden: u16,
    /// Identificador del punto, como texto.
    pub punto_id: String,
    #[schema(example = "PUN-000001")]
    pub codigo: String,
    pub nombre: String,
    pub localidad: String,
}

/// Vehículo que cubre una ruta fija.
#[derive(Debug, Serialize, ToSchema)]
pub struct VehiculoDeRutaApi {
    pub id: String,
    pub matricula: String,
    /// `alta` o `baja`.
    pub estado: String,
}

/// Ruta fija: la línea que cubre un camión, con sus puntos en orden. No es la ruta del día.
#[derive(Debug, Serialize, ToSchema)]
pub struct RutaFijaApi {
    pub id: String,
    /// Código único.
    #[schema(example = "MLG-R01")]
    pub codigo: String,
    pub nombre: String,
    /// Código de la base de la que sale.
    #[schema(example = "MLG")]
    pub base: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
    pub puntos: Vec<PuntoDeRutaApi>,
    pub vehiculos: Vec<VehiculoDeRutaApi>,
    /// `alta` o `baja`.
    pub estado: String,
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
}

impl From<RutaFija> for RutaFijaApi {
    fn from(r: RutaFija) -> Self {
        Self {
            id: r.id.to_string(),
            codigo: r.codigo,
            nombre: r.nombre,
            base: r.base,
            descripcion: r.descripcion,
            puntos: r
                .puntos
                .into_iter()
                .map(|p| PuntoDeRutaApi {
                    orden: p.orden,
                    punto_id: p.punto_id.to_string(),
                    codigo: p.codigo,
                    nombre: p.nombre,
                    localidad: p.localidad,
                })
                .collect(),
            vehiculos: r
                .vehiculos
                .into_iter()
                .map(|v| VehiculoDeRutaApi {
                    id: v.id.to_string(),
                    matricula: v.matricula,
                    estado: v.estado,
                })
                .collect(),
            estado: r.estado,
            fecha_alta: r.fecha_alta.to_string(),
            fecha_baja: r.fecha_baja.map(|f| f.to_string()),
            motivo_baja: r.motivo_baja,
        }
    }
}

/// Datos de una ruta fija. En el alta, `codigo` y `nombre` son obligatorios y la base es `MLG`
/// si no se indica. En una modificación, lo que no se envía no se toca; `puntos` sustituye la
/// lista entera, en ese orden.
#[derive(Deserialize, ToSchema)]
pub struct PeticionRutaFija {
    #[schema(example = "MLG-R01")]
    pub codigo: Option<String>,
    #[schema(example = "Centro y Soho")]
    pub nombre: Option<String>,
    #[schema(example = "MLG")]
    pub base: Option<String>,
    pub descripcion: Option<String>,
    /// Identificadores de los puntos de entrega, en el orden en que los recorre.
    pub puntos: Option<Vec<String>>,
}

fn datos_ruta_fija(p: &PeticionRutaFija) -> Result<DatosRutaFijaEntrada<'_>, ErrorApi> {
    let puntos = match &p.puntos {
        None => None,
        Some(lista) => Some(
            lista
                .iter()
                .map(|t| id_campo("puntos", t))
                .collect::<Result<Vec<_>, _>>()?,
        ),
    };
    Ok(DatosRutaFijaEntrada {
        codigo: p.codigo.as_deref(),
        nombre: p.nombre.as_deref(),
        base: p.base.as_deref(),
        descripcion: p.descripcion.as_deref(),
        puntos,
    })
}

/// Lista las rutas fijas con sus puntos (permiso `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/rutas-fijas",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaRutasFijas),
    responses(
        (status = 200, description = "Rutas fijas, por código", body = [RutaFijaApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Filtro no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_rutas_fijas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaRutasFijas>,
) -> Result<Json<Vec<RutaFijaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let lista = servicio(&estado)
        .listar_rutas_fijas(
            &actual.sesion.sujeto,
            &FiltroRutasFijas {
                estado: c.estado.map(Into::into),
                base: c.base.as_deref().map(str::trim).filter(|b| !b.is_empty()),
                punto_id: id_opcional("punto_id", c.punto_id.as_deref())?,
            },
        )
        .await?;
    Ok(Json(lista.into_iter().map(Into::into).collect()))
}

/// Una ruta fija con sus puntos y sus vehículos (permiso `flota.vehiculos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/flota/rutas-fijas/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta fija")),
    responses(
        (status = 200, description = "La ruta fija", body = RutaFijaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_ruta_fija(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<RutaFijaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let r = servicio(&estado)
        .consultar_ruta_fija(&actual.sesion.sujeto, id_de(&id, "ruta fija")?)
        .await?;
    Ok(Json(r.into()))
}

/// Da de alta una ruta fija con sus puntos (permiso `flota.vehiculos_crear`).
#[utoipa::path(
    post,
    path = "/api/v1/flota/rutas-fijas",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionRutaFija,
    responses(
        (status = 201, description = "Ruta fija creada", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Ya existe una ruta con ese código", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido (base, puntos repetidos o de baja...); `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_ruta_fija(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionRutaFija>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let id = servicio(&estado)
        .crear_ruta_fija(&actual.sesion.sujeto, &datos_ruta_fija(&p)?)
        .await?;
    Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response())
}

/// Modifica una ruta fija de alta (permiso `flota.vehiculos_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/flota/rutas-fijas/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta fija")),
    request_body = PeticionRutaFija,
    responses(
        (status = 204, description = "Ruta fija modificada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Está de baja, el código ya existe o la cubre un vehículo de otra base", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido o no hay cambios", body = crate::error::Problema)
    )
)]
pub async fn modificar_ruta_fija(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionRutaFija>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .modificar_ruta_fija(
            &actual.sesion.sujeto,
            id_de(&id, "ruta fija")?,
            &datos_ruta_fija(&p)?,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja una ruta fija que no cubre ningún vehículo de alta (permiso
/// `flota.vehiculos_dar_baja`).
#[utoipa::path(
    delete,
    path = "/api/v1/flota/rutas-fijas/{id}",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta fija"), ConsultaBaja),
    responses(
        (status = 204, description = "Ruta fija dada de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja o la cubre un vehículo de alta", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_ruta_fija(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(c): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .cambiar_estado_ruta_fija(
            &actual.sesion.sujeto,
            id_de(&id, "ruta fija")?,
            true,
            c.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva una ruta fija de baja (permiso `flota.vehiculos_dar_baja`).
#[utoipa::path(
    post,
    path = "/api/v1/flota/rutas-fijas/{id}/reactivar",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta fija")),
    responses(
        (status = 204, description = "Ruta fija reactivada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No estaba de baja", body = crate::error::Problema),
        (status = 422, description = "Su base está de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_ruta_fija(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .cambiar_estado_ruta_fija(&actual.sesion.sujeto, id_de(&id, "ruta fija")?, false, None)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente una ruta fija de baja que ningún vehículo ni servicio cita (permiso
/// `flota.vehiculos_eliminar`; RNF-08). Sus puntos se van con ella.
#[utoipa::path(
    post,
    path = "/api/v1/flota/rutas-fijas/{id}/eliminar",
    tag = "flota",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ruta fija")),
    responses(
        (status = 204, description = "Ruta fija eliminada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No está de baja o la citan vehículos o servicios", body = crate::error::Problema)
    )
)]
pub async fn eliminar_ruta_fija(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_ruta_fija(&actual.sesion.sujeto, id_de(&id, "ruta fija")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
