//! Interfaz pública de facturación para otros módulos (ADR-0004).
//!
//! El Marketplace cobra aquí cada compra confirmada: el cobro y la factura se registran dentro
//! de su misma transacción (todo o nada, RNF-08). Estas funciones no comprueban permisos: las
//! llama el caso de uso del otro módulo, que ya ha comprobado los suyos.

use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::dominio::Modalidad;
use crate::emision;

pub use crate::emision::{FacturaEmitida, PedidoCobrado};

/// Cobra con tarjeta un pedido entero y emite su factura, que sale directa y queda vinculada al
/// pedido (PI-66). Sin pasarela de pago, el cobro es ficticio y la referencia la pone la
/// aplicación **[PROVISIONAL · PI-112]**. `pagado_por` es el usuario que paga.
pub async fn cobrar_pedido_con_tarjeta(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    pagado_por: u64,
) -> Resultado<PedidoCobrado> {
    emision::cobrar_pedido(
        conexion,
        pedido_id,
        Modalidad::Tarjeta,
        None,
        Some(pagado_por),
    )
    .await
}
