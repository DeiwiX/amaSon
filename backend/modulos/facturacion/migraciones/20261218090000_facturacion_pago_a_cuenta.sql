-- Decisión del Product Owner (PI-66, RN-12, 17 dic 2026).
ALTER TABLE facturacion_pago
    ADD COLUMN pedido_id BIGINT UNSIGNED NULL
        COMMENT 'Pedido cobrado a cuenta, pendiente de facturar al cierre (PI-66, RN-12).',
    ADD UNIQUE KEY uk_facturacion_pago_pedido_id (pedido_id);
