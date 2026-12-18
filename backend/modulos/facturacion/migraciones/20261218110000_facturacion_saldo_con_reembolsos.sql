-- Saldo neto y anulación por rectificativa (PI-104, decisión del PO del 18 dic 2026).
CREATE OR REPLACE VIEW facturacion_v_saldo AS
SELECT f.id AS factura_id, f.serie, f.numero, f.cliente_id, f.moneda, f.total_cent,
       SUM(CASE
             WHEN p.estado = 'confirmado' AND p.tipo = 'cobro' THEN pa.importe_cent
             WHEN p.estado = 'confirmado' AND p.tipo = 'reembolso' THEN -pa.importe_cent
             ELSE 0
           END) AS cobrado_cent,
       CASE
         WHEN EXISTS (SELECT 1 FROM facturacion_factura r
                      WHERE r.rectifica_id = f.id AND r.estado <> 'borrador') THEN 0
         ELSE f.total_cent - SUM(CASE
                                  WHEN p.estado = 'confirmado' AND p.tipo = 'cobro' THEN pa.importe_cent
                                  WHEN p.estado = 'confirmado' AND p.tipo = 'reembolso' THEN -pa.importe_cent
                                  ELSE 0
                                END)
       END AS pendiente_cent,
       CASE
         WHEN f.estado = 'anulada' OR EXISTS (SELECT 1 FROM facturacion_factura r
                                             WHERE r.rectifica_id = f.id AND r.estado <> 'borrador') THEN 'anulada'
         WHEN SUM(CASE
                    WHEN p.estado = 'confirmado' AND p.tipo = 'cobro' THEN pa.importe_cent
                    WHEN p.estado = 'confirmado' AND p.tipo = 'reembolso' THEN -pa.importe_cent
                    ELSE 0
                  END) >= f.total_cent THEN 'pagada'
         WHEN f.fecha_vencimiento < CURRENT_DATE THEN 'vencida'
         WHEN SUM(CASE
                    WHEN p.estado = 'confirmado' AND p.tipo = 'cobro' THEN pa.importe_cent
                    WHEN p.estado = 'confirmado' AND p.tipo = 'reembolso' THEN -pa.importe_cent
                    ELSE 0
                  END) > 0 THEN 'parcial'
         ELSE 'pendiente'
       END AS estado_pago
FROM facturacion_factura f
LEFT JOIN facturacion_pago_aplicacion pa ON pa.factura_id = f.id
LEFT JOIN facturacion_pago p ON p.id = pa.pago_id
WHERE f.estado <> 'borrador'
GROUP BY f.id, f.serie, f.numero, f.cliente_id, f.moneda, f.total_cent, f.estado, f.fecha_vencimiento;
