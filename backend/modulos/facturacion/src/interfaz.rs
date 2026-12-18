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

/// PDF de una factura, para enviarla al cliente con el aviso de su compra (PI-65, ampliación de
/// PI-86 del 17 dic 2026): nombre del fichero y contenido. Lee dentro de la transacción del
/// llamante, así que vale para una factura recién emitida en ella. No comprueba permisos.
pub async fn pdf_factura(
    conexion: &mut MySqlConnection,
    factura_id: u64,
) -> Resultado<(String, Vec<u8>)> {
    let fila = crate::repositorio::factura_con_saldo(conexion, factura_id)
        .await?
        .ok_or_else(|| nucleo::ErrorNucleo::NoEncontrado("factura".into()))?;
    let detalle = crate::facturas::detalle(conexion, fila).await?;
    crate::pdf::documento(conexion, &detalle).await
}
