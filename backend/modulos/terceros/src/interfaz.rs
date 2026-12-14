//! Lo que los demás módulos usan de terceros sin leer sus tablas (ADR-0004).
//!
//! Hoy lo usa `puntos`: un comercio colaborador se da de alta como punto de recogida a partir de
//! una solicitud de colaboración (RN-13, RF-17, RF-61) y su dirección es una dirección postal de
//! este módulo. Estas funciones no comprueban permisos: los comprueba el módulo que las llama,
//! dentro de su propia transacción, que es la que reciben.

use chrono::{DateTime, Utc};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::CODIGO;
use crate::dominio::Direccion;
use crate::repositorio as repo;
use crate::solicitudes::{EstadoSolicitud, TipoSolicitud};

/// Departamento que figura en la auditoría de las solicitudes.
const DEPARTAMENTO_SOLICITUDES: &str = "ADM";

/// Datos de una solicitud de colaboración que necesita quien la resuelve desde otro módulo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolicitudDeColaboracion {
    pub id: u64,
    /// Nombre o razón social con el que escribió.
    pub nombre: String,
    pub email: String,
    pub telefono: Option<String>,
    /// `pendiente`, `aprobada` o `rechazada`.
    pub estado: String,
    pub recibida_en: DateTime<Utc>,
}

/// Una solicitud de colaboración, bloqueada hasta el final de la transacción del llamante.
pub async fn solicitud_bloqueando(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<SolicitudDeColaboracion>> {
    Ok(repo::solicitud_por_id(conexion, id, true)
        .await?
        .map(|f| SolicitudDeColaboracion {
            id: f.id,
            nombre: f.nombre,
            email: f.email,
            telefono: f.telefono,
            estado: f.estado,
            recibida_en: f.creado_en,
        }))
}

/// Acepta una solicitud pendiente como punto de recogida (RN-13): guarda la dirección del
/// comercio, la anota en la solicitud, escribe el resultado en la conversación y lo deja en la
/// auditoría. Devuelve el identificador de la dirección, que el punto usará como suya.
///
/// No comprueba permisos: lo hace el módulo `puntos` antes de llamarla.
pub async fn aprobar_solicitud_como_punto(
    conexion: &mut MySqlConnection,
    solicitud_id: u64,
    direccion: &Direccion,
    documento_fiscal: &str,
    motivo: Option<&str>,
    revisor: u64,
) -> Resultado<u64> {
    let fila = repo::solicitud_por_id(conexion, solicitud_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("solicitud".into()))?;
    if fila.estado != EstadoSolicitud::Pendiente.como_texto() {
        return Err(ErrorNucleo::Conflicto(
            "la solicitud ya está resuelta".into(),
        ));
    }
    let direccion_id = repo::crear_direccion(conexion, direccion, revisor).await?;
    repo::anotar_datos_de_punto(conexion, solicitud_id, direccion_id, documento_fiscal).await?;
    repo::resolver_solicitud(
        conexion,
        solicitud_id,
        EstadoSolicitud::Aprobada.como_texto(),
        Some(TipoSolicitud::PuntoRecogida.como_texto()),
        motivo,
        revisor,
    )
    .await?;
    repo::crear_mensaje_de_solicitud(
        conexion,
        solicitud_id,
        Some(revisor),
        "Tu solicitud ha sido aceptada: ya eres punto de recogida de amaSón y puedes escribir a \
         nuestros trabajadores.",
    )
    .await?;
    let departamento =
        ident::interfaz::id_de_departamento(conexion, DEPARTAMENTO_SOLICITUDES).await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Modificacion, "terceros_solicitud")
            .con_usuario(revisor)
            .con_entidad_id(solicitud_id)
            .con_departamento(departamento)
            .con_antes(json!({ "estado": "pendiente" }))
            .con_despues(json!({
                "estado": "aprobada",
                "tipo": TipoSolicitud::PuntoRecogida.como_texto(),
                "motivo": motivo,
            })),
    )
    .await?;
    Ok(direccion_id)
}

/// Una dirección postal por su identificador.
pub async fn direccion(conexion: &mut MySqlConnection, id: u64) -> Resultado<Option<Direccion>> {
    Ok(repo::direccion_por_id(conexion, id)
        .await?
        .map(|d| Direccion {
            linea1: d.linea1,
            linea2: d.linea2,
            codigo_postal: d.codigo_postal,
            localidad: d.localidad,
            provincia: d.provincia,
            pais: d.pais,
        }))
}

/// Varias direcciones postales por sus identificadores, para los listados. Las que no existen
/// no aparecen.
pub async fn direcciones(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<(u64, Direccion)>> {
    Ok(repo::direcciones_por_ids(conexion, ids)
        .await?
        .into_iter()
        .map(|d| {
            (
                d.id,
                Direccion {
                    linea1: d.linea1,
                    linea2: d.linea2,
                    codigo_postal: d.codigo_postal,
                    localidad: d.localidad,
                    provincia: d.provincia,
                    pais: d.pais,
                },
            )
        })
        .collect())
}

/// Cambia una dirección postal ya comprobada con [`crate::dominio::direccion`].
pub async fn modificar_direccion(
    conexion: &mut MySqlConnection,
    id: u64,
    direccion: &Direccion,
    actualizado_por: u64,
) -> Resultado<()> {
    repo::modificar_direccion(conexion, id, direccion, actualizado_por).await
}
