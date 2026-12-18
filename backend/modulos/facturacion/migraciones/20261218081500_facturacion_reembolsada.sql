-- Estado «reembolsada» de una factura (PI-104; decisión del Product Owner del 18 dic 2026).
-- Cuando lo reembolsado de los cobros de una factura llega a su total, la factura pasa a
-- «reembolsada». Los reembolsos parciales se documentan con una rectificativa que la referencia
-- (la emite el caso de uso «reembolsar»). [PROVISIONAL · PI-112]: falta la validación legal.
-- La vista añade lo reembolsado (`reembolsado_cent`) y el estado nuevo; lo demás no cambia.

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
    SELECT pa.factura_id, SUM(d.importe_cent) AS reembolsado_cent
    FROM facturacion_pago_aplicacion pa
    JOIN facturacion_pago d ON d.pago_original_id = pa.pago_id
    WHERE d.tipo = 'reembolso' AND d.estado = 'confirmado'
    GROUP BY pa.factura_id
) r ON r.factura_id = f.id
WHERE f.estado <> 'borrador';
