-- Decisión del Product Owner (PI-66, RN-12, 17 dic 2026).
ALTER TABLE facturacion_pago
    ADD COLUMN pedido_id BIGINT UNSIGNED NULL
        COMMENT 'Pedido cobrado a cuenta para facturar sus albaranes al cierre (PI-66, RN-12).',
    ADD UNIQUE KEY uk_facturacion_pago_pedido_id (pedido_id);

-- Conserva los estados de PI-104. Un reembolso de un pago a cuenta solo cuenta en el saldo
-- por el importe que se haya imputado expresamente a la factura.
CREATE OR REPLACE VIEW facturacion_v_saldo AS
SELECT f.id AS factura_id, f.serie, f.numero, f.cliente_id, f.moneda, f.total_cent,
       COALESCE(c.cobrado_cent, 0) AS cobrado_cent,
       f.total_cent - COALESCE(c.cobrado_cent, 0) AS pendiente_cent,
       COALESCE(r.reembolsado_cent, 0) AS reembolsado_cent,
       CASE
         WHEN f.estado = 'anulada' THEN 'anulada'
         WHEN f.total_cent > 0 AND COALESCE(r.reembolsado_cent, 0) >= f.total_cent THEN 'reembolsada'
         WHEN COALESCE(c.cobrado_cent, 0) >= f.total_cent THEN 'pagada'
         WHEN f.fecha_vencimiento < CURRENT_DATE THEN 'vencida'
         WHEN COALESCE(c.cobrado_cent, 0) > 0 THEN 'parcial'
         ELSE 'pendiente'
       END AS estado_pago
FROM facturacion_factura f
LEFT JOIN (
    SELECT pa.factura_id, SUM(pa.importe_cent) AS cobrado_cent
    FROM facturacion_pago_aplicacion pa
    JOIN facturacion_pago p ON p.id = pa.pago_id
    WHERE p.tipo = 'cobro' AND p.estado = 'confirmado'
    GROUP BY pa.factura_id
) c ON c.factura_id = f.id
LEFT JOIN (
    SELECT factura_id, SUM(reembolsado_cent) AS reembolsado_cent
    FROM (
        SELECT pa.factura_id, SUM(d.importe_cent) AS reembolsado_cent
        FROM facturacion_pago_aplicacion pa
        JOIN facturacion_pago p ON p.id = pa.pago_id
        JOIN facturacion_pago d ON d.pago_original_id = p.id
        WHERE p.pedido_id IS NULL AND d.tipo = 'reembolso' AND d.estado = 'confirmado'
        GROUP BY pa.factura_id
        UNION ALL
        SELECT pa.factura_id, SUM(pa.importe_cent) AS reembolsado_cent
        FROM facturacion_pago_aplicacion pa
        JOIN facturacion_pago d ON d.id = pa.pago_id
        WHERE d.tipo = 'reembolso' AND d.estado = 'confirmado'
        GROUP BY pa.factura_id
    ) devuelto
    GROUP BY factura_id
) r ON r.factura_id = f.id
WHERE f.estado <> 'borrador';
