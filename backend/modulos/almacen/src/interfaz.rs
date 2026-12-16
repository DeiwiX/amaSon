//! Interfaz pública de «Almacén e inventario» para otros módulos (ADR-0004).
//!
//! Compras (entradas), facturación (salidas por albarán) y envíos (devoluciones) no tocan las
//! tablas del almacén: registran aquí sus movimientos, citando el documento que los origina.
//! Estas funciones no comprueban permisos ni apuntan en la auditoría: las llama el caso de uso del
//! otro módulo, que ya ha comprobado los suyos y deja su apunte, dentro de su transacción.

use nucleo::{ErrorNucleo, Resultado};
use sqlx::MySqlConnection;

use crate::dominio::{OrigenMovimiento, TipoMovimiento};
use crate::existencias::{Aplicar, aplicar_movimiento};
use crate::repositorio as repo;

pub use crate::existencias::MovimientoRegistrado;

/// Movimiento que registra otro módulo.
#[derive(Debug, Clone)]
pub struct MovimientoExterno<'a> {
    pub articulo_id: u64,
    pub almacen_id: u64,
    pub ubicacion_id: Option<u64>,
    pub tipo: TipoMovimiento,
    /// Como en [`crate::dominio::variacion`].
    pub cantidad: i64,
    /// Documento que lo origina: compra, albarán o devolución.
    pub origen: OrigenMovimiento,
    pub usuario_id: Option<u64>,
    pub observaciones: Option<&'a str>,
}

/// Registra un movimiento de otro módulo y actualiza existencias y alertas (RF-117).
///
/// Las existencias nunca quedan en negativo: si no hay bastantes, devuelve un conflicto.
pub async fn registrar_movimiento(
    conexion: &mut MySqlConnection,
    m: &MovimientoExterno<'_>,
) -> Resultado<MovimientoRegistrado> {
    if matches!(
        m.origen,
        OrigenMovimiento::Manual | OrigenMovimiento::Inventario
    ) {
        return Err(ErrorNucleo::Interno(
            "un movimiento de otro módulo cita su documento de origen".into(),
        ));
    }
    aplicar_movimiento(
        conexion,
        &Aplicar {
            articulo_id: m.articulo_id,
            almacen_id: m.almacen_id,
            ubicacion_id: m.ubicacion_id,
            tipo: m.tipo,
            cantidad: m.cantidad,
            origen: m.origen,
            usuario_id: m.usuario_id,
            observaciones: m.observaciones,
        },
    )
    .await
}

/// Existencias de un artículo en un almacén.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExistenciaBreve {
    pub almacen_id: u64,
    pub cantidad: u32,
    pub cantidad_reservada: u32,
}

/// Existencias de un artículo en cada almacén donde las ha tenido (RF-114).
pub async fn existencias_de_articulo(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<Vec<ExistenciaBreve>> {
    Ok(repo::existencias_de_articulo(conexion, articulo_id)
        .await?
        .into_iter()
        .map(|e| ExistenciaBreve {
            almacen_id: e.almacen_id,
            cantidad: e.cantidad,
            cantidad_reservada: e.cantidad_reservada,
        })
        .collect())
}

/// Identificadores de los almacenes de alta, por identificador. El Marketplace elige entre ellos
/// el de salida de una orden de envío cuando ningún almacén tiene él solo toda la mercancía
/// (**[PROVISIONAL] PI-120**, HU-19).
pub async fn almacenes_de_alta(conexion: &mut MySqlConnection) -> Resultado<Vec<u64>> {
    repo::almacenes_de_alta(conexion).await
}

/// Datos mínimos de un almacén para otros módulos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlmacenBreve {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    /// Dirección postal (en `terceros`).
    pub direccion_id: u64,
    /// `alta` o `baja`.
    pub estado: String,
}

/// Un almacén por su identificador. Lo usa el Marketplace para mandar las devoluciones al
/// centro logístico (RN-08, RF-75).
pub async fn almacen(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
) -> Resultado<Option<AlmacenBreve>> {
    Ok(repo::almacen_por_id(conexion, almacen_id, false)
        .await?
        .map(|f| AlmacenBreve {
            id: f.id,
            codigo: f.codigo,
            nombre: f.nombre,
            direccion_id: f.direccion_id,
            estado: f.estado,
        }))
}
