//! Rutas HTTP de `rrhh` (propuesta, ADR-0010): fichas de empleado, horarios, vacaciones y
//! ausencias, y contratos y nóminas archivados. **[PROVISIONAL · PI-112]**: solo con datos
//! ficticios hasta que se valide PI-112.
//!
//! Las reglas (quién puede, qué datos son obligatorios, solapes, auditoría de las consultas
//! sensibles) están en el módulo [`rrhh`]; aquí solo se valida el formato y se traduce el
//! resultado.

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use nucleo::ErrorNucleo;
use rrhh::ausencias::{Ausencia, FiltroListado as FiltroAusencias, NuevaAusencia};
use rrhh::documentos::{DocumentoEmpleado, NuevoDocumento};
use rrhh::dominio::{EstadoAusencia, EstadoEmpleado, TipoAusencia, TipoDocumento, Turno};
use rrhh::empleados::{
    CambiosEmpleado, Empleado, FiltroListado as FiltroEmpleados, NuevoEmpleado, ResumenEmpleado,
};
use rrhh::horarios::{AusenciaEnCalendario, DatosTurno, FiltroHorarios, HorarioEmpleado};
use rrhh::mi_ficha::MiFicha;
use rrhh::servicio::ServicioRrhh;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::docs::{Creado, Fichero, LIMITE_SUBIDA, contenido, disposicion, tipo_de};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};
use crate::terceros::{ConsultaBaja, DireccionApi};

/// Rutas del módulo, relativas a `/api/v1/rrhh`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/empleados", get(listar_empleados).post(crear_empleado))
        .route(
            "/empleados/{id}",
            get(consultar_empleado)
                .patch(modificar_empleado)
                .delete(dar_de_baja_empleado),
        )
        .route("/empleados/{id}/reactivar", post(reactivar_empleado))
        .route("/empleados/{id}/eliminar", post(eliminar_empleado))
        .route(
            "/empleados/{id}/horario",
            get(consultar_horario).put(cambiar_horario),
        )
        .route(
            "/empleados/{id}/documentos",
            get(listar_documentos)
                .post(archivar_documento)
                .layer(DefaultBodyLimit::max(LIMITE_SUBIDA)),
        )
        .route(
            "/empleados/{id}/documentos/{documento}/contenido",
            get(descargar_documento),
        )
        .route("/horarios", get(listar_horarios))
        .route("/calendario", get(calendario))
        .route("/ausencias", get(listar_ausencias).post(registrar_ausencia))
        .route("/ausencias/{id}", delete(anular_ausencia))
        .route("/ausencias/{id}/aprobar", post(aprobar_ausencia))
        .route("/ausencias/{id}/rechazar", post(rechazar_ausencia))
        .route("/mi-ficha", get(mi_ficha))
        .route("/mi-ficha/ausencias", post(solicitar_ausencia))
        .route("/mi-ficha/ausencias/{id}", delete(retirar_solicitud))
}

fn servicio(estado: &EstadoApp) -> ServicioRrhh {
    ServicioRrhh::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

fn fecha_de(campo: &str, texto: &str) -> Result<NaiveDate, ErrorApi> {
    rrhh::dominio::fecha(campo, texto).map_err(ErrorApi)
}

fn fecha_opcional(campo: &str, texto: Option<&str>) -> Result<Option<NaiveDate>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| fecha_de(campo, t))
        .transpose()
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

/// Estado de una ficha de empleado.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoEmpleadoApi {
    Alta,
    Baja,
}

impl From<EstadoEmpleadoApi> for EstadoEmpleado {
    fn from(e: EstadoEmpleadoApi) -> Self {
        match e {
            EstadoEmpleadoApi::Alta => EstadoEmpleado::Alta,
            EstadoEmpleadoApi::Baja => EstadoEmpleado::Baja,
        }
    }
}

/// Clase de ausencia. La baja médica solo guarda tipo y fechas (PI-112).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoAusenciaApi {
    Vacaciones,
    Permiso,
    BajaMedica,
    Otro,
}

impl From<TipoAusenciaApi> for TipoAusencia {
    fn from(t: TipoAusenciaApi) -> Self {
        match t {
            TipoAusenciaApi::Vacaciones => TipoAusencia::Vacaciones,
            TipoAusenciaApi::Permiso => TipoAusencia::Permiso,
            TipoAusenciaApi::BajaMedica => TipoAusencia::BajaMedica,
            TipoAusenciaApi::Otro => TipoAusencia::Otro,
        }
    }
}

/// Situación de una ausencia.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum EstadoAusenciaApi {
    Solicitada,
    Aprobada,
    Rechazada,
}

impl From<EstadoAusenciaApi> for EstadoAusencia {
    fn from(e: EstadoAusenciaApi) -> Self {
        match e {
            EstadoAusenciaApi::Solicitada => EstadoAusencia::Solicitada,
            EstadoAusenciaApi::Aprobada => EstadoAusencia::Aprobada,
            EstadoAusenciaApi::Rechazada => EstadoAusencia::Rechazada,
        }
    }
}

/// Clase de documento archivado (PI-101).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum TipoDocumentoApi {
    Contrato,
    Nomina,
    Otro,
}

impl From<TipoDocumentoApi> for TipoDocumento {
    fn from(t: TipoDocumentoApi) -> Self {
        match t {
            TipoDocumentoApi::Contrato => TipoDocumento::Contrato,
            TipoDocumentoApi::Nomina => TipoDocumento::Nomina,
            TipoDocumentoApi::Otro => TipoDocumento::Otro,
        }
    }
}

/// Filtros y página del listado de fichas.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaEmpleados {
    /// Página, empezando en 1. Por defecto, 1.
    pub pagina: Option<u32>,
    /// Elementos por página, entre 1 y 200. Por defecto, 50.
    pub tam: Option<u32>,
    /// Código del departamento (`ADM`, `LOG`…).
    pub departamento: Option<String>,
    pub estado: Option<EstadoEmpleadoApi>,
    /// `true` solo los repartidores.
    pub es_repartidor: Option<bool>,
    /// Solo la ficha enlazada a esta cuenta (identificador de la cuenta, como texto).
    pub usuario_id: Option<String>,
    /// Texto contenido en el código, el nombre, los apellidos, el correo o el puesto.
    pub buscar: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `nombre`, `apellidos`, `puesto`, `estado`.
    /// Sin él, por apellidos y nombre.
    pub orden: Option<String>,
}

/// Datos para dar de alta una ficha de empleado.
#[derive(Deserialize, ToSchema)]
pub struct PeticionNuevoEmpleado {
    #[schema(example = "Lucía")]
    pub nombre: String,
    #[schema(example = "Prueba Ficticia")]
    pub apellidos: String,
    /// DNI o NIE con su letra de control.
    #[schema(example = "12345678Z")]
    pub documento_identidad: String,
    #[schema(example = "lucia.prueba@amason.es")]
    pub email_corporativo: String,
    #[schema(example = "600123456")]
    pub telefono: String,
    pub direccion: DireccionApi,
    /// Código del departamento (`ADM`, `LOG`…).
    #[schema(example = "LOG")]
    pub departamento: String,
    pub sector: Option<String>,
    pub puesto: Option<String>,
    #[serde(default)]
    pub es_repartidor: bool,
    /// Clase del permiso de conducir; obligatoria si reparte (RN-01).
    #[schema(example = "B")]
    pub permiso_conducir: Option<String>,
    /// Cuenta interna con la que entra en la aplicación, como texto.
    pub usuario_id: Option<String>,
}

/// Cambios sobre una ficha. Lo que no se envía no se toca; un texto vacío en `sector`, `puesto`,
/// `permiso_conducir` o `usuario_id` lo borra (en `usuario_id`, desenlaza la cuenta).
#[derive(Deserialize, ToSchema)]
pub struct PeticionModificarEmpleado {
    pub nombre: Option<String>,
    pub apellidos: Option<String>,
    pub documento_identidad: Option<String>,
    pub email_corporativo: Option<String>,
    pub telefono: Option<String>,
    /// Sustituye a la dirección de la ficha.
    pub direccion: Option<DireccionApi>,
    pub departamento: Option<String>,
    pub sector: Option<String>,
    pub puesto: Option<String>,
    pub es_repartidor: Option<bool>,
    pub permiso_conducir: Option<String>,
    pub usuario_id: Option<String>,
}

/// Ficha recién creada.
#[derive(Debug, Serialize, ToSchema)]
pub struct EmpleadoCreado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "EMP-000012")]
    pub codigo: String,
}

/// Ficha del listado: sin documento de identidad ni dirección.
#[derive(Debug, Serialize, ToSchema)]
pub struct EmpleadoListado {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "EMP-000012")]
    pub codigo: String,
    pub nombre: String,
    pub apellidos: String,
    pub email_corporativo: String,
    pub telefono: String,
    /// Código del departamento.
    pub departamento: String,
    pub departamento_nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sector: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub puesto: Option<String>,
    pub es_repartidor: bool,
    /// Cuenta enlazada, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usuario_id: Option<String>,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<ResumenEmpleado> for EmpleadoListado {
    fn from(e: ResumenEmpleado) -> Self {
        Self {
            id: e.id.to_string(),
            codigo: e.codigo,
            nombre: e.nombre,
            apellidos: e.apellidos,
            email_corporativo: e.email_corporativo,
            telefono: e.telefono,
            departamento: e.departamento,
            departamento_nombre: e.departamento_nombre,
            sector: e.sector,
            puesto: e.puesto,
            es_repartidor: e.es_repartidor,
            usuario_id: e.usuario_id.map(|u| u.to_string()),
            estado: e.estado,
        }
    }
}

/// Página del listado de fichas.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaEmpleados {
    pub datos: Vec<EmpleadoListado>,
    pub pagina: u32,
    pub tam: u32,
    /// Fichas que cumplen el filtro, en todas las páginas.
    pub total: u64,
}

/// Ficha completa de un empleado. Datos sensibles (P-05).
#[derive(Debug, Serialize, ToSchema)]
pub struct EmpleadoFicha {
    /// Identificador, como texto.
    pub id: String,
    #[schema(example = "EMP-000012")]
    pub codigo: String,
    pub nombre: String,
    pub apellidos: String,
    pub documento_identidad: String,
    pub email_corporativo: String,
    pub telefono: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direccion: Option<DireccionApi>,
    /// Código del departamento.
    pub departamento: String,
    pub departamento_nombre: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sector: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub puesto: Option<String>,
    pub es_repartidor: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permiso_conducir: Option<String>,
    /// Cuenta enlazada, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usuario_id: Option<String>,
    /// `alta` o `baja`.
    pub estado: String,
    /// AAAA-MM-DD.
    pub fecha_alta: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha_baja: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivo_baja: Option<String>,
}

impl From<Empleado> for EmpleadoFicha {
    fn from(e: Empleado) -> Self {
        Self {
            id: e.id.to_string(),
            codigo: e.codigo,
            nombre: e.nombre,
            apellidos: e.apellidos,
            documento_identidad: e.documento_identidad,
            email_corporativo: e.email_corporativo,
            telefono: e.telefono,
            direccion: e.direccion.map(|d| DireccionApi {
                linea1: d.linea1,
                linea2: d.linea2,
                codigo_postal: d.codigo_postal,
                localidad: d.localidad,
                provincia: d.provincia,
                pais: Some(d.pais),
            }),
            departamento: e.departamento,
            departamento_nombre: e.departamento_nombre,
            sector: e.sector,
            puesto: e.puesto,
            es_repartidor: e.es_repartidor,
            permiso_conducir: e.permiso_conducir,
            usuario_id: e.usuario_id.map(|u| u.to_string()),
            estado: e.estado,
            fecha_alta: e.fecha_alta.to_string(),
            fecha_baja: e.fecha_baja.map(|f| f.to_string()),
            motivo_baja: e.motivo_baja,
        }
    }
}

/// Turno de trabajo de un día.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct TurnoApi {
    /// 1 lunes … 7 domingo.
    #[schema(example = 1, minimum = 1, maximum = 7)]
    pub dia_semana: u8,
    /// HH:MM.
    #[schema(example = "08:00")]
    pub hora_inicio: String,
    /// HH:MM, después de la entrada.
    #[schema(example = "15:00")]
    pub hora_fin: String,
}

impl From<Turno> for TurnoApi {
    fn from(t: Turno) -> Self {
        Self {
            dia_semana: t.dia_semana,
            hora_inicio: t.hora_inicio.format("%H:%M").to_string(),
            hora_fin: t.hora_fin.format("%H:%M").to_string(),
        }
    }
}

/// Horario de un empleado en una fecha.
#[derive(Debug, Serialize, ToSchema)]
pub struct HorarioApi {
    /// Identificador del empleado, como texto.
    pub empleado_id: String,
    pub codigo: String,
    pub nombre: String,
    pub apellidos: String,
    /// Código del departamento.
    pub departamento: String,
    /// AAAA-MM-DD a la que se refiere.
    pub fecha: String,
    /// Desde cuándo vale; no está si no tiene horario.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vigente_desde: Option<String>,
    pub turnos: Vec<TurnoApi>,
    /// Horas a la semana, en minutos.
    pub minutos_semanales: i64,
}

impl From<HorarioEmpleado> for HorarioApi {
    fn from(h: HorarioEmpleado) -> Self {
        Self {
            empleado_id: h.empleado_id.to_string(),
            codigo: h.codigo,
            nombre: h.nombre,
            apellidos: h.apellidos,
            departamento: h.departamento,
            fecha: h.fecha.to_string(),
            vigente_desde: h.vigente_desde.map(|d| d.to_string()),
            turnos: h.turnos.into_iter().map(Into::into).collect(),
            minutos_semanales: h.minutos_semanales,
        }
    }
}

/// Página de horarios.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaHorarios {
    pub datos: Vec<HorarioApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Fecha en la que se consulta un horario.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaFecha {
    /// AAAA-MM-DD. Hoy si no se indica.
    pub fecha: Option<String>,
}

/// Filtros del listado de horarios.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaHorarios {
    /// Código del departamento.
    pub departamento: Option<String>,
    /// AAAA-MM-DD. Hoy si no se indica.
    pub fecha: Option<String>,
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `apellidos`, `nombre`, `codigo`.
    /// Sin él, por apellidos y nombre.
    pub orden: Option<String>,
}

/// Horario nuevo de un empleado.
#[derive(Deserialize, ToSchema)]
pub struct PeticionHorario {
    /// AAAA-MM-DD, hoy o más adelante.
    #[schema(example = "2026-12-21")]
    pub vigente_desde: String,
    /// Turnos de la semana. Una lista vacía deja al empleado sin horario fijo.
    pub turnos: Vec<TurnoApi>,
}

/// Periodo del calendario.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaCalendario {
    /// Código del departamento.
    pub departamento: Option<String>,
    /// AAAA-MM-DD.
    pub desde: String,
    /// AAAA-MM-DD; como mucho 93 días después de `desde`.
    pub hasta: String,
}

/// Ausencia aprobada en el calendario: las vacaciones se llaman así y lo demás es «ausencia».
#[derive(Debug, Serialize, ToSchema)]
pub struct AusenciaCalendarioApi {
    pub empleado_id: String,
    pub codigo: String,
    pub nombre: String,
    pub apellidos: String,
    pub departamento: String,
    pub desde: String,
    pub hasta: String,
    /// `vacaciones` o `ausencia`.
    pub tipo: String,
    /// Días de lunes a viernes dentro del periodo consultado.
    pub dias_laborables: u32,
}

impl From<AusenciaEnCalendario> for AusenciaCalendarioApi {
    fn from(a: AusenciaEnCalendario) -> Self {
        Self {
            empleado_id: a.empleado_id.to_string(),
            codigo: a.codigo,
            nombre: a.nombre,
            apellidos: a.apellidos,
            departamento: a.departamento,
            desde: a.desde.to_string(),
            hasta: a.hasta.to_string(),
            tipo: a.tipo.to_string(),
            dias_laborables: a.dias_laborables,
        }
    }
}

/// Ausencias del calendario.
#[derive(Debug, Serialize, ToSchema)]
pub struct Calendario {
    pub datos: Vec<AusenciaCalendarioApi>,
}

/// Filtros y página del listado de ausencias.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaAusencias {
    /// Identificador del empleado.
    pub empleado_id: Option<String>,
    /// Código del departamento.
    pub departamento: Option<String>,
    pub estado: Option<EstadoAusenciaApi>,
    /// AAAA-MM-DD: ausencias que acaban ese día o después.
    pub desde: Option<String>,
    /// AAAA-MM-DD: ausencias que empiezan ese día o antes.
    pub hasta: Option<String>,
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `desde`, `hasta`, `estado`, `tipo`, `empleado_apellidos`, `registrada_en`.
    /// Sin él, de la más reciente a la más antigua.
    pub orden: Option<String>,
}

/// Ausencia con su tipo. Dato sensible (P-05).
#[derive(Debug, Serialize, ToSchema)]
pub struct AusenciaApi {
    pub id: String,
    pub empleado_id: String,
    pub empleado_codigo: String,
    pub empleado_nombre: String,
    pub empleado_apellidos: String,
    /// Código del departamento del empleado.
    pub departamento: String,
    /// `vacaciones`, `permiso`, `baja_medica` u `otro`.
    pub tipo: String,
    pub desde: String,
    pub hasta: String,
    /// `solicitada`, `aprobada` o `rechazada`.
    pub estado: String,
    /// Quien la aprobó o la rechazó, como texto.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resuelta_por: Option<String>,
    /// Días de lunes a viernes (orientativo: sin festivos).
    pub dias_laborables: u32,
    /// Fecha y hora UTC en que se registró.
    pub registrada_en: String,
    pub pedida_por_el_empleado: bool,
}

impl From<Ausencia> for AusenciaApi {
    fn from(a: Ausencia) -> Self {
        Self {
            id: a.id.to_string(),
            empleado_id: a.empleado_id.to_string(),
            empleado_codigo: a.empleado_codigo,
            empleado_nombre: a.empleado_nombre,
            empleado_apellidos: a.empleado_apellidos,
            departamento: a.departamento,
            tipo: a.tipo,
            desde: a.desde.to_string(),
            hasta: a.hasta.to_string(),
            estado: a.estado,
            resuelta_por: a.resuelta_por.map(|u| u.to_string()),
            dias_laborables: a.dias_laborables,
            registrada_en: a.registrada_en.and_utc().to_rfc3339(),
            pedida_por_el_empleado: a.pedida_por_el_empleado,
        }
    }
}

/// Página de ausencias.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaAusencias {
    pub datos: Vec<AusenciaApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Ausencia que registra administración, ya aprobada.
#[derive(Deserialize, ToSchema)]
pub struct PeticionAusencia {
    /// Identificador del empleado, como texto.
    pub empleado_id: String,
    pub tipo: TipoAusenciaApi,
    /// AAAA-MM-DD.
    pub desde: String,
    /// AAAA-MM-DD.
    pub hasta: String,
}

/// Vacaciones o permiso que pide el propio empleado.
#[derive(Deserialize, ToSchema)]
pub struct PeticionMiAusencia {
    pub tipo: TipoAusenciaApi,
    /// AAAA-MM-DD, hoy o más adelante.
    pub desde: String,
    /// AAAA-MM-DD.
    pub hasta: String,
}

/// Datos del documento que se archiva; el fichero va en el cuerpo.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaArchivar {
    pub tipo: TipoDocumentoApi,
    /// Nombre del fichero, con su extensión.
    pub nombre: String,
    /// Mes de la nómina, AAAA-MM. Obligatorio en las nóminas.
    pub periodo: Option<String>,
    pub descripcion: Option<String>,
}

/// Documento archivado en la ficha.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentoEmpleadoApi {
    /// Identificador del documento, como texto.
    pub documento_id: String,
    /// `contrato`, `nomina` u `otro`.
    pub tipo: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periodo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descripcion: Option<String>,
    pub nombre: String,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
    /// Fecha y hora UTC.
    pub archivado_en: String,
}

impl From<DocumentoEmpleado> for DocumentoEmpleadoApi {
    fn from(d: DocumentoEmpleado) -> Self {
        Self {
            documento_id: d.documento_id.to_string(),
            tipo: d.tipo,
            periodo: d.periodo,
            descripcion: d.descripcion,
            nombre: d.nombre,
            tipo_mime: d.tipo_mime,
            tamano_bytes: d.tamano_bytes,
            archivado_en: d.archivado_en.and_utc().to_rfc3339(),
        }
    }
}

/// Documentos archivados de un empleado.
#[derive(Debug, Serialize, ToSchema)]
pub struct DocumentosEmpleado {
    pub datos: Vec<DocumentoEmpleadoApi>,
}

/// Lo que ve un empleado de sí mismo.
#[derive(Debug, Serialize, ToSchema)]
pub struct MiFichaApi {
    pub empleado: EmpleadoFicha,
    /// Horario vigente hoy.
    pub horario: HorarioApi,
    /// Ausencias de este año y del siguiente.
    pub ausencias: Vec<AusenciaApi>,
    /// Días laborables de vacaciones aprobadas o pedidas este año (orientativo).
    pub dias_vacaciones_anio: u32,
}

impl From<MiFicha> for MiFichaApi {
    fn from(m: MiFicha) -> Self {
        Self {
            empleado: m.empleado.into(),
            horario: m.horario.into(),
            ausencias: m.ausencias.into_iter().map(Into::into).collect(),
            dias_vacaciones_anio: m.dias_vacaciones_anio,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Fichas de empleado
// ---------------------------------------------------------------------------------------------

/// Lista las fichas de empleado (permiso sensible `rrhh.empleados_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/rrhh/empleados",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaEmpleados),
    responses(
        (status = 200, description = "Página de fichas, por defecto por apellidos y nombre", body = PaginaEmpleados),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema),
        (status = 422, description = "Página, tamaño, departamento o búsqueda no válidos u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_empleados(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaEmpleados>,
) -> Result<Json<PaginaEmpleados>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let usuario_id = consulta
        .usuario_id
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(usuario_de)
        .transpose()?;
    let pagina = servicio(&estado)
        .listar_empleados(
            &actual.sesion.sujeto,
            &FiltroEmpleados {
                departamento: consulta.departamento.as_deref(),
                estado: consulta.estado.map(Into::into),
                es_repartidor: consulta.es_repartidor,
                usuario_id,
                buscar: consulta.buscar.as_deref(),
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaEmpleados {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Da de alta una ficha de empleado (permiso sensible `rrhh.empleados_crear`; RF-04).
#[utoipa::path(
    post,
    path = "/api/v1/rrhh/empleados",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionNuevoEmpleado,
    responses(
        (status = 201, description = "Ficha creada", body = EmpleadoCreado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Otra ficha tiene ese documento, ese correo o esa cuenta", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido; `campo` dice cuál", body = crate::error::Problema)
    )
)]
pub async fn crear_empleado(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionNuevoEmpleado>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let usuario_id = p
        .usuario_id
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(usuario_de)
        .transpose()?;
    let (id, codigo) = servicio(&estado)
        .crear_empleado(
            &actual.sesion.sujeto,
            &NuevoEmpleado {
                nombre: &p.nombre,
                apellidos: &p.apellidos,
                documento_identidad: &p.documento_identidad,
                email_corporativo: &p.email_corporativo,
                telefono: &p.telefono,
                direccion: p.direccion.datos(),
                departamento: &p.departamento,
                sector: p.sector.as_deref(),
                puesto: p.puesto.as_deref(),
                es_repartidor: p.es_repartidor,
                permiso_conducir: p.permiso_conducir.as_deref(),
                usuario_id,
            },
        )
        .await?;
    let cuerpo = EmpleadoCreado {
        id: id.to_string(),
        codigo,
    };
    Ok((StatusCode::CREATED, Json(cuerpo)).into_response())
}

/// Ficha completa de un empleado (permiso sensible `rrhh.empleados_ver`). La consulta queda en
/// la auditoría (P-05).
#[utoipa::path(
    get,
    path = "/api/v1/rrhh/empleados/{id}",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del empleado")),
    responses(
        (status = 200, description = "Ficha del empleado", body = EmpleadoFicha),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_empleado(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<EmpleadoFicha>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let e = servicio(&estado)
        .consultar_empleado(&actual.sesion.sujeto, id_de(&id, "empleado")?)
        .await?;
    Ok(Json(e.into()))
}

/// Modifica una ficha (permiso sensible `rrhh.empleados_modificar`). El código y el estado no
/// cambian aquí.
#[utoipa::path(
    patch,
    path = "/api/v1/rrhh/empleados/{id}",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del empleado")),
    request_body = PeticionModificarEmpleado,
    responses(
        (status = 204, description = "Ficha modificada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema),
        (status = 409, description = "Está de baja, u otra ficha tiene ese documento, ese correo o esa cuenta", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido, o no se envía ningún cambio", body = crate::error::Problema)
    )
)]
pub async fn modificar_empleado(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionModificarEmpleado>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let usuario_id = match p.usuario_id.as_deref().map(str::trim) {
        None => None,
        Some("") => Some(None),
        Some(t) => Some(Some(usuario_de(t)?)),
    };
    servicio(&estado)
        .modificar_empleado(
            &actual.sesion.sujeto,
            id_de(&id, "empleado")?,
            &CambiosEmpleado {
                nombre: p.nombre.as_deref(),
                apellidos: p.apellidos.as_deref(),
                documento_identidad: p.documento_identidad.as_deref(),
                email_corporativo: p.email_corporativo.as_deref(),
                telefono: p.telefono.as_deref(),
                direccion: p.direccion.as_ref().map(DireccionApi::datos),
                departamento: p.departamento.as_deref(),
                sector: p.sector.as_deref(),
                puesto: p.puesto.as_deref(),
                es_repartidor: p.es_repartidor,
                permiso_conducir: p.permiso_conducir.as_deref(),
                usuario_id,
            },
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Da de baja una ficha, con un motivo opcional (permiso sensible `rrhh.empleados_dar_baja`;
/// PI-98). La cuenta de acceso, si la tiene, no cambia: se da de baja aparte (RN-16).
#[utoipa::path(
    delete,
    path = "/api/v1/rrhh/empleados/{id}",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del empleado"), ConsultaBaja),
    responses(
        (status = 204, description = "Ficha dada de baja"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema),
        (status = 409, description = "Ya estaba de baja", body = crate::error::Problema),
        (status = 422, description = "Motivo demasiado largo", body = crate::error::Problema)
    )
)]
pub async fn dar_de_baja_empleado(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaBaja>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .dar_de_baja_empleado(
            &actual.sesion.sujeto,
            id_de(&id, "empleado")?,
            consulta.motivo.as_deref(),
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Reactiva una ficha dada de baja (permiso sensible `rrhh.empleados_dar_baja`; PI-98).
#[utoipa::path(
    post,
    path = "/api/v1/rrhh/empleados/{id}/reactivar",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del empleado")),
    responses(
        (status = 204, description = "Ficha reactivada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema),
        (status = 409, description = "No estaba de baja", body = crate::error::Problema)
    )
)]
pub async fn reactivar_empleado(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .reactivar_empleado(&actual.sesion.sujeto, id_de(&id, "empleado")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Elimina definitivamente una ficha dada de baja, con su horario y sus ausencias (permiso
/// sensible `rrhh.empleados_eliminar`; PI-98, P-08).
#[utoipa::path(
    post,
    path = "/api/v1/rrhh/empleados/{id}/eliminar",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del empleado")),
    responses(
        (status = 204, description = "Ficha eliminada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema),
        (status = 409, description = "No está de baja, o tiene documentos archivados o vehículos asignados", body = crate::error::Problema)
    )
)]
pub async fn eliminar_empleado(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .eliminar_empleado(&actual.sesion.sujeto, id_de(&id, "empleado")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Horarios y calendario
// ---------------------------------------------------------------------------------------------

/// Horario de un empleado en una fecha (permiso `rrhh.horarios_ver` sobre su departamento).
#[utoipa::path(
    get,
    path = "/api/v1/rrhh/empleados/{id}/horario",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del empleado"), ConsultaFecha),
    responses(
        (status = 200, description = "Horario vigente en la fecha", body = HorarioApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema),
        (status = 422, description = "Fecha no válida", body = crate::error::Problema)
    )
)]
pub async fn consultar_horario(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaFecha>,
) -> Result<Json<HorarioApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let fecha = fecha_opcional("fecha", consulta.fecha.as_deref())?;
    let h = servicio(&estado)
        .consultar_horario(&actual.sesion.sujeto, id_de(&id, "empleado")?, fecha)
        .await?;
    Ok(Json(h.into()))
}

/// Cambia el horario semanal de un empleado desde una fecha, hoy o posterior (permiso
/// `rrhh.horarios_gestionar` sobre su departamento). El anterior queda cerrado el día antes.
#[utoipa::path(
    put,
    path = "/api/v1/rrhh/empleados/{id}/horario",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del empleado")),
    request_body = PeticionHorario,
    responses(
        (status = 204, description = "Horario cambiado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema),
        (status = 409, description = "El empleado está de baja", body = crate::error::Problema),
        (status = 422, description = "Fecha pasada, o turnos que se solapan o no son válidos", body = crate::error::Problema)
    )
)]
pub async fn cambiar_horario(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionHorario>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let desde = fecha_de("vigente_desde", &p.vigente_desde)?;
    let turnos: Vec<DatosTurno<'_>> = p
        .turnos
        .iter()
        .map(|t| DatosTurno {
            dia_semana: t.dia_semana,
            hora_inicio: &t.hora_inicio,
            hora_fin: &t.hora_fin,
        })
        .collect();
    servicio(&estado)
        .cambiar_horario(
            &actual.sesion.sujeto,
            id_de(&id, "empleado")?,
            desde,
            &turnos,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Horarios vigentes de los empleados de alta que puede ver (permiso `rrhh.horarios_ver`):
/// administración, todos; un jefe, los de su departamento. Sin datos sensibles.
#[utoipa::path(
    get,
    path = "/api/v1/rrhh/horarios",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaHorarios),
    responses(
        (status = 200, description = "Página de horarios, por defecto por apellidos y nombre", body = PaginaHorarios),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Fecha, departamento, página o tamaño no válidos u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_horarios(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaHorarios>,
) -> Result<Json<PaginaHorarios>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let fecha = fecha_opcional("fecha", consulta.fecha.as_deref())?;
    let pagina = servicio(&estado)
        .listar_horarios(
            &actual.sesion.sujeto,
            &FiltroHorarios {
                departamento: consulta.departamento.as_deref(),
                fecha,
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaHorarios {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Calendario de vacaciones y ausencias aprobadas de un periodo de hasta 93 días (permiso
/// `rrhh.horarios_ver`). No enseña el tipo de las ausencias que no son vacaciones (P-05).
#[utoipa::path(
    get,
    path = "/api/v1/rrhh/calendario",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaCalendario),
    responses(
        (status = 200, description = "Ausencias aprobadas que tocan el periodo", body = Calendario),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Periodo o departamento no válidos", body = crate::error::Problema)
    )
)]
pub async fn calendario(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaCalendario>,
) -> Result<Json<Calendario>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let desde = fecha_de("desde", &consulta.desde)?;
    let hasta = fecha_de("hasta", &consulta.hasta)?;
    let datos = servicio(&estado)
        .calendario(
            &actual.sesion.sujeto,
            consulta.departamento.as_deref(),
            desde,
            hasta,
        )
        .await?;
    Ok(Json(Calendario {
        datos: datos.into_iter().map(Into::into).collect(),
    }))
}

// ---------------------------------------------------------------------------------------------
// Ausencias
// ---------------------------------------------------------------------------------------------

/// Lista las ausencias con su tipo (permiso sensible `rrhh.ausencias_ver`). La consulta queda en
/// la auditoría (P-05).
#[utoipa::path(
    get,
    path = "/api/v1/rrhh/ausencias",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaAusencias),
    responses(
        (status = 200, description = "Página de ausencias, por defecto de la más reciente a la más antigua", body = PaginaAusencias),
        (status = 400, description = "Parámetros con formato no válido", body = crate::error::Problema),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Fechas, departamento, página o tamaño no válidos u orden no válido", body = crate::error::Problema)
    )
)]
pub async fn listar_ausencias(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(consulta): Consulta<ConsultaAusencias>,
) -> Result<Json<PaginaAusencias>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let empleado_id = match consulta.empleado_id.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(t) => Some(t.parse().map_err(|_| {
            ErrorApi(ErrorNucleo::validacion(
                "empleado_id",
                "debe ser el identificador de un empleado",
            ))
        })?),
    };
    let pagina = servicio(&estado)
        .listar_ausencias(
            &actual.sesion.sujeto,
            &FiltroAusencias {
                empleado_id,
                departamento: consulta.departamento.as_deref(),
                estado: consulta.estado.map(Into::into),
                desde: fecha_opcional("desde", consulta.desde.as_deref())?,
                hasta: fecha_opcional("hasta", consulta.hasta.as_deref())?,
                orden: consulta.orden.as_deref(),
                pagina: consulta.pagina.unwrap_or(1),
                tam: consulta.tam.unwrap_or(50),
            },
        )
        .await?;
    Ok(Json(PaginaAusencias {
        datos: pagina.datos.into_iter().map(Into::into).collect(),
        pagina: pagina.pagina,
        tam: pagina.tam,
        total: pagina.total,
    }))
}

/// Registra una ausencia ya aprobada de un empleado (permiso sensible
/// `rrhh.ausencias_gestionar`). El empleado recibe un aviso.
#[utoipa::path(
    post,
    path = "/api/v1/rrhh/ausencias",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionAusencia,
    responses(
        (status = 201, description = "Ausencia registrada", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema),
        (status = 409, description = "Está de baja o ya tiene una ausencia en esas fechas", body = crate::error::Problema),
        (status = 422, description = "Fechas no válidas", body = crate::error::Problema)
    )
)]
pub async fn registrar_ausencia(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionAusencia>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let datos = NuevaAusencia {
        empleado_id: id_de(&p.empleado_id, "empleado")?,
        tipo: p.tipo.into(),
        desde: fecha_de("desde", &p.desde)?,
        hasta: fecha_de("hasta", &p.hasta)?,
    };
    let (id, avisados) = servicio(&estado)
        .registrar_ausencia(&actual.sesion.sujeto, &datos)
        .await?;
    notif::interfaz::anunciar(&estado.eventos, &avisados);
    Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response())
}

/// Anula una ausencia registrada por error (permiso sensible `rrhh.ausencias_gestionar`).
#[utoipa::path(
    delete,
    path = "/api/v1/rrhh/ausencias/{id}",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ausencia")),
    responses(
        (status = 204, description = "Ausencia anulada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La ausencia no existe", body = crate::error::Problema)
    )
)]
pub async fn anular_ausencia(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .anular_ausencia(&actual.sesion.sujeto, id_de(&id, "ausencia")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn resolver(
    estado: &EstadoApp,
    actual: &SesionActual,
    id: &str,
    aprobar: bool,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let avisados = servicio(estado)
        .resolver_ausencia(&actual.sesion.sujeto, id_de(id, "ausencia")?, aprobar)
        .await?;
    notif::interfaz::anunciar(&estado.eventos, &avisados);
    Ok(StatusCode::NO_CONTENT)
}

/// Aprueba una petición de vacaciones o permiso (permiso sensible `rrhh.ausencias_gestionar`).
/// El empleado recibe un aviso.
#[utoipa::path(
    post,
    path = "/api/v1/rrhh/ausencias/{id}/aprobar",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ausencia")),
    responses(
        (status = 204, description = "Petición aprobada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La ausencia no existe", body = crate::error::Problema),
        (status = 409, description = "La petición ya está resuelta, o es tuya: nadie resuelve sus propias peticiones", body = crate::error::Problema)
    )
)]
pub async fn aprobar_ausencia(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    resolver(&estado, &actual, &id, true).await
}

/// Rechaza una petición de vacaciones o permiso (permiso sensible `rrhh.ausencias_gestionar`).
/// El empleado recibe un aviso.
#[utoipa::path(
    post,
    path = "/api/v1/rrhh/ausencias/{id}/rechazar",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ausencia")),
    responses(
        (status = 204, description = "Petición rechazada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La ausencia no existe", body = crate::error::Problema),
        (status = 409, description = "La petición ya está resuelta, o es tuya: nadie resuelve sus propias peticiones", body = crate::error::Problema)
    )
)]
pub async fn rechazar_ausencia(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    resolver(&estado, &actual, &id, false).await
}

// ---------------------------------------------------------------------------------------------
// Documentos archivados
// ---------------------------------------------------------------------------------------------

/// Contratos, nóminas y otros documentos archivados en la ficha (permiso sensible
/// `rrhh.empleados_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/rrhh/empleados/{id}/documentos",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del empleado")),
    responses(
        (status = 200, description = "Documentos, del más reciente al más antiguo", body = DocumentosEmpleado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema)
    )
)]
pub async fn listar_documentos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<DocumentosEmpleado>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let datos = servicio(&estado)
        .documentos_de_empleado(&actual.sesion.sujeto, id_de(&id, "empleado")?)
        .await?;
    Ok(Json(DocumentosEmpleado {
        datos: datos.into_iter().map(Into::into).collect(),
    }))
}

/// Archiva un contrato, una nómina u otro documento en la ficha (permiso sensible
/// `rrhh.empleados_modificar`; PI-101). El fichero va tal cual en el cuerpo, con su tipo en
/// `Content-Type`; los datos, en la URL. No se calculan nóminas.
#[utoipa::path(
    post,
    path = "/api/v1/rrhh/empleados/{id}/documentos",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del empleado"), ConsultaArchivar),
    request_body(content = Fichero, description = "Contenido del fichero", content_type = "application/octet-stream"),
    responses(
        (status = 201, description = "Documento archivado", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado no existe", body = crate::error::Problema),
        (status = 409, description = "La ficha está de baja", body = crate::error::Problema),
        (status = 413, description = "El fichero supera el tamaño máximo", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido o el fichero está vacío", body = crate::error::Problema)
    )
)]
pub async fn archivar_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Consulta(consulta): Consulta<ConsultaArchivar>,
    cabeceras: HeaderMap,
    cuerpo: Result<Bytes, BytesRejection>,
) -> Result<Response, Response> {
    actual
        .exigir_contrasena_cambiada()
        .map_err(IntoResponse::into_response)?;
    let datos = contenido(cuerpo)?;
    let resultado: Result<u64, ErrorApi> = async {
        Ok(servicio(&estado)
            .archivar_documento(
                &actual.sesion.sujeto,
                id_de(&id, "empleado")?,
                &crate::docs::almacen(),
                &NuevoDocumento {
                    tipo: consulta.tipo.into(),
                    nombre: &consulta.nombre,
                    tipo_mime: tipo_de(&cabeceras),
                    periodo: consulta.periodo.as_deref(),
                    descripcion: consulta.descripcion.as_deref(),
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

/// Descarga un documento archivado en la ficha (permiso sensible `rrhh.empleados_ver`). La
/// descarga queda en la auditoría (P-05).
#[utoipa::path(
    get,
    path = "/api/v1/rrhh/empleados/{id}/documentos/{documento}/contenido",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(
        ("id" = String, Path, description = "Identificador del empleado"),
        ("documento" = String, Path, description = "Identificador del documento")
    ),
    responses(
        (status = 200, description = "Contenido del fichero, con su tipo en Content-Type y su nombre en Content-Disposition", content_type = "application/octet-stream", body = Fichero),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "El empleado o el documento no existen", body = crate::error::Problema)
    )
)]
pub async fn descargar_documento(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path((id, documento)): Path<(String, String)>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (ficha, datos) = servicio(&estado)
        .descargar_documento(
            &actual.sesion.sujeto,
            id_de(&id, "empleado")?,
            id_de(&documento, "documento")?,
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
// Ficha propia
// ---------------------------------------------------------------------------------------------

/// Ficha, horario y ausencias del empleado enlazado a la cuenta (permiso `rrhh.mi_ficha_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/rrhh/mi-ficha",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Su ficha, su horario y sus ausencias", body = MiFichaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La cuenta no está enlazada a ninguna ficha", body = crate::error::Problema)
    )
)]
pub async fn mi_ficha(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<MiFichaApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let m = servicio(&estado).mi_ficha(&actual.sesion.sujeto).await?;
    Ok(Json(m.into()))
}

/// El empleado pide vacaciones o un permiso para sí (permiso `rrhh.mis_ausencias_solicitar`).
/// Queda «solicitada» y avisa a quien puede aprobarla.
#[utoipa::path(
    post,
    path = "/api/v1/rrhh/mi-ficha/ausencias",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionMiAusencia,
    responses(
        (status = 201, description = "Petición registrada", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "La cuenta no está enlazada a ninguna ficha de alta", body = crate::error::Problema),
        (status = 409, description = "Ya tiene una ausencia pedida o aprobada en esas fechas", body = crate::error::Problema),
        (status = 422, description = "Fechas no válidas o pasadas", body = crate::error::Problema)
    )
)]
pub async fn solicitar_ausencia(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionMiAusencia>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (id, avisados) = servicio(&estado)
        .solicitar_ausencia(
            &actual.sesion.sujeto,
            p.tipo.into(),
            fecha_de("desde", &p.desde)?,
            fecha_de("hasta", &p.hasta)?,
        )
        .await?;
    notif::interfaz::anunciar(&estado.eventos, &avisados);
    Ok((StatusCode::CREATED, Json(Creado { id: id.to_string() })).into_response())
}

/// El empleado retira una petición suya que aún no está resuelta (permiso
/// `rrhh.mis_ausencias_solicitar`).
#[utoipa::path(
    delete,
    path = "/api/v1/rrhh/mi-ficha/ausencias/{id}",
    tag = "rrhh",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la ausencia")),
    responses(
        (status = 204, description = "Petición retirada"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es suya", body = crate::error::Problema),
        (status = 409, description = "La petición ya está resuelta", body = crate::error::Problema)
    )
)]
pub async fn retirar_solicitud(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .retirar_solicitud(&actual.sesion.sujeto, id_de(&id, "ausencia")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
