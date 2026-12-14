//! Interfaz pública de «Clientes, proveedores y solicitudes» para otros módulos (ADR-0004).
//!
//! Los módulos que dependen de `terceros` (catálogo, pedidos, almacén…) no leen sus tablas: piden
//! aquí lo que necesitan. Estas funciones no comprueban permisos: las llama el caso de uso del otro
//! módulo, que ya ha comprobado los suyos, y se ejecutan dentro de su transacción.

use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::clientes::DatosDireccion;
use crate::repositorio as repo;

pub use crate::dominio::Direccion;

/// Estado de una ficha dada de alta (la otra es `baja`, PI-98).
pub const ESTADO_ALTA: &str = "alta";

/// Datos mínimos de un proveedor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProveedorBreve {
    pub id: u64,
    /// `PRV-000045`.
    pub codigo: String,
    pub razon_social: String,
    /// `alta` o `baja`.
    pub estado: String,
}

impl From<repo::FilaProveedorBreve> for ProveedorBreve {
    fn from(f: repo::FilaProveedorBreve) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            razon_social: f.razon_social,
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
