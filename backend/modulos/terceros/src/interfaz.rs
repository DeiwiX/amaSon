//! Interfaz pública de «Clientes, proveedores y solicitudes» para otros módulos (ADR-0004).
//!
//! Los módulos que dependen de `terceros` (puntos, catálogo, pedidos, almacén…) no leen sus
//! tablas: piden aquí lo que necesitan. `puntos` da de alta un comercio colaborador como punto de
//! recogida a partir de una solicitud de colaboración (RN-13, RF-17, RF-61). Estas funciones no
//! comprueban permisos: las llama el caso de uso del otro módulo, que ya ha comprobado los suyos,
//! y se ejecutan dentro de su transacción, que es la que reciben.

use chrono::{DateTime, Utc};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::CODIGO;
use crate::clientes::DatosDireccion;
use crate::repositorio as repo;
use crate::solicitudes::{EstadoSolicitud, TipoSolicitud};

pub use crate::dominio::Direccion;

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
    /// Asunto del correo con el que escribió, si llegó por correo.
    pub asunto: Option<String>,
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
            asunto: f.asunto,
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
        crate::solicitudes::MENSAJE_ACEPTADA_PUNTO,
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
pub async fn modificar_direccion_comprobada(
    conexion: &mut MySqlConnection,
    id: u64,
    direccion: &Direccion,
    actualizado_por: u64,
) -> Resultado<()> {
    repo::modificar_direccion(conexion, id, direccion, actualizado_por).await
}

/// Estado de una ficha dada de alta (la otra es `baja`, PI-98).
pub const ESTADO_ALTA: &str = "alta";

/// Datos mínimos de un proveedor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProveedorBreve {
    pub id: u64,
    /// `PRV-000045`.
    pub codigo: String,
    pub razon_social: String,
    /// Teléfono de contacto (lo usa Logística para la recogida en el vendedor, PI-120).
    pub telefono: String,
    /// Domicilio ([`direccion`]): de ahí se recoge la mercancía que custodia el proveedor.
    pub direccion_id: u64,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<repo::FilaProveedorBreve> for ProveedorBreve {
    fn from(f: repo::FilaProveedorBreve) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            razon_social: f.razon_social,
            telefono: f.telefono,
            direccion_id: f.direccion_id,
            estado: f.estado,
        }
    }
}

/// Un proveedor por su identificador.
pub async fn proveedor(
    conexion: &mut MySqlConnection,
    proveedor_id: u64,
) -> Resultado<Option<ProveedorBreve>> {
    Ok(repo::proveedores_breves(conexion, &[proveedor_id])
        .await?
        .into_iter()
        .next()
        .map(Into::into))
}

/// Varios proveedores por sus identificadores; los que no existen no aparecen.
pub async fn proveedores(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<ProveedorBreve>> {
    Ok(repo::proveedores_breves(conexion, ids)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Datos mínimos de un cliente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClienteBreve {
    pub id: u64,
    /// `CLI-000123`.
    pub codigo: String,
    /// Nombre y apellidos, o razón social.
    pub nombre: String,
    /// `alta` o `baja`.
    pub estado: String,
    /// Compra en la distribución.
    pub es_comercial: bool,
    /// Cuenta del portal, si está registrado.
    pub usuario_id: Option<u64>,
}

impl From<repo::FilaClienteBreve> for ClienteBreve {
    fn from(f: repo::FilaClienteBreve) -> Self {
        let nombre = match f.apellidos {
            Some(a) if !a.is_empty() => format!("{} {a}", f.nombre),
            _ => f.nombre,
        };
        Self {
            id: f.id,
            codigo: f.codigo,
            nombre,
            estado: f.estado,
            es_comercial: f.es_comercial,
            usuario_id: f.usuario_id,
        }
    }
}

/// Un cliente por su identificador.
pub async fn cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Option<ClienteBreve>> {
    Ok(repo::clientes_breves(conexion, &[cliente_id])
        .await?
        .into_iter()
        .next()
        .map(Into::into))
}

/// Varios clientes por sus identificadores; los que no existen no aparecen.
pub async fn clientes(conexion: &mut MySqlConnection, ids: &[u64]) -> Resultado<Vec<ClienteBreve>> {
    Ok(repo::clientes_breves(conexion, ids)
        .await?
        .into_iter()
        .map(Into::into)
        .collect())
}

/// Cliente vinculado a la cuenta de un usuario del portal (RF-26, RF-70), si lo hay.
pub async fn cliente_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<ClienteBreve>> {
    Ok(repo::cliente_breve_de_usuario(conexion, usuario_id)
        .await?
        .map(Into::into))
}

/// Indica si una dirección es una de las del cliente.
pub async fn direccion_es_del_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    direccion_id: u64,
) -> Resultado<bool> {
    repo::direccion_es_del_cliente(conexion, cliente_id, direccion_id).await
}

/// Dirección de entrega por defecto de un cliente: la predeterminada para envíos; si no la tiene,
/// la primera de envío; y si tampoco, la primera que tenga. `None` si no tiene ninguna. La usa el
/// Marketplace cuando el comprador no elige dirección (RF-142).
pub async fn direccion_de_envio_preferida(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Option<u64>> {
    repo::direccion_de_envio_preferida(conexion, cliente_id).await
}

/// Una dirección postal por su identificador.
pub async fn direccion(
    conexion: &mut MySqlConnection,
    direccion_id: u64,
) -> Resultado<Option<Direccion>> {
    Ok(repo::direccion_por_id(conexion, direccion_id)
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

/// Comprueba una dirección (PI-97) y la guarda suelta, por ejemplo la de un almacén. Devuelve su
/// identificador y la dirección tal como ha quedado.
pub async fn crear_direccion(
    conexion: &mut MySqlConnection,
    datos: &DatosDireccion<'_>,
    creado_por: u64,
) -> Resultado<(u64, Direccion)> {
    let direccion = datos.comprobar()?;
    let id = repo::crear_direccion(conexion, &direccion, creado_por).await?;
    Ok((id, direccion))
}

/// Comprueba una dirección (PI-97) y sustituye con ella a la guardada. Devuelve cómo ha quedado.
pub async fn modificar_direccion(
    conexion: &mut MySqlConnection,
    direccion_id: u64,
    datos: &DatosDireccion<'_>,
    actualizado_por: u64,
) -> Resultado<Direccion> {
    let direccion = datos.comprobar()?;
    repo::modificar_direccion(conexion, direccion_id, &direccion, actualizado_por).await?;
    Ok(direccion)
}
