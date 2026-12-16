//! Acceso a datos de «Marketplace».
//!
//! El pedido de cada compra lo guarda `pedidos` ([`pedidos::interfaz`]), la orden de envío la
//! guarda `envios` ([`envios::interfaz`]) y los artículos del escaparate salen de `catalogo` y
//! `almacen` por sus interfaces (ADR-0004, RL2 §4 y §5). La única tabla propia es
//! `marketplace_aviso_logistica`: los avisos de Logística ya atendidos (PI-122).
//!
//! Consultas siempre con parámetros; no se leen tablas de otros módulos.

use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::logistica::AvisoLogistica;

/// Apunta un aviso de Logística. Devuelve `false` si ya estaba apuntado.
pub async fn apuntar_aviso_logistica(
    conexion: &mut MySqlConnection,
    aviso: &AvisoLogistica,
) -> Resultado<bool> {
    let r = sqlx::query(
        "INSERT IGNORE INTO marketplace_aviso_logistica \
         (aviso_id, tipo, orden_codigo, pedido_codigo, estado, recibido_en) \
         VALUES (?, ?, ?, ?, ?, UTC_TIMESTAMP(3))",
    )
    .bind(aviso.id)
    .bind(&aviso.tipo)
    .bind(&aviso.orden_codigo)
    .bind(&aviso.pedido_codigo)
    .bind(&aviso.estado)
    .execute(conexion)
    .await?;
    Ok(r.rows_affected() == 1)
}
