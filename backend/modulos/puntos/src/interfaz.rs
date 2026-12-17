//! Lo que los demás módulos usan de «Puntos de recogida», sin leer las tablas `puntos_*`
//! (ADR-0004).
//!
//! Hoy lo usa `envios` para la entrega en un punto (RF-64): comprobar que el punto que elige el
//! comprador está de alta y activo, copiar su dirección en la orden y saber qué punto lleva la
//! cuenta de un comercio («Mi punto», P-14).
//!
//! Las funciones trabajan con la conexión o la transacción del módulo que llama y **no comprueban
//! permisos**: lo hace el caso de uso que llama.

use nucleo::Resultado;
use sqlx::MySqlConnection;
use terceros::dominio::Direccion;

use crate::dominio::EstadoPunto;
use crate::repositorio::{self as repo, FilaPunto};

/// Lo que otro módulo necesita saber de un punto para llevarle paquetes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PuntoDeEntrega {
    pub id: u64,
    /// `PUN-000001`: el código público que ve el cliente (RF-63).
    pub codigo: String,
    pub nombre_comercio: String,
    pub direccion: Direccion,
    /// Paquetes que admite a la vez.
    pub capacidad_maxima: u32,
    /// Días que guarda un paquete antes de devolverlo al almacén (PI-45, PI-46).
    pub dias_custodia: u8,
    /// De alta y activo: se le pueden mandar paquetes nuevos.
    pub admite_envios: bool,
}

async fn de_fila(
    conexion: &mut MySqlConnection,
    fila: FilaPunto,
) -> Resultado<Option<PuntoDeEntrega>> {
    let Some(direccion) = terceros::interfaz::direccion(conexion, fila.direccion_id).await? else {
        return Ok(None);
    };
    Ok(Some(PuntoDeEntrega {
        admite_envios: fila.activo && fila.estado == EstadoPunto::Alta.como_texto(),
        id: fila.id,
        codigo: fila.codigo,
        nombre_comercio: fila.nombre_comercio,
        direccion,
        capacidad_maxima: fila.capacidad_maxima,
        dias_custodia: fila.dias_custodia,
    }))
}

/// Punto por su código público (`PUN-000001`), en cualquier estado; `None` si no existe.
pub async fn punto_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<PuntoDeEntrega>> {
    match repo::punto_por_codigo(conexion, codigo.trim()).await? {
        Some(fila) => de_fila(conexion, fila).await,
        None => Ok(None),
    }
}

/// Punto por su identificador, en cualquier estado; `None` si no existe.
pub async fn punto_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<PuntoDeEntrega>> {
    match repo::punto_por_id(conexion, id, false).await? {
        Some(fila) => de_fila(conexion, fila).await,
        None => Ok(None),
    }
}

/// Punto vinculado a la cuenta de un comercio, en cualquier estado; `None` si no tiene.
pub async fn punto_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<PuntoDeEntrega>> {
    match repo::punto_de_usuario(conexion, usuario_id).await? {
        Some(fila) => de_fila(conexion, fila).await,
        None => Ok(None),
    }
}
