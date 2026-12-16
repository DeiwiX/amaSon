-- Módulo envios: devoluciones como órdenes de vuelta (RF-73, RF-75, RF-78, RN-07, RN-08).
-- [PROPUESTA · RL2] [PROVISIONAL] PI-112, PI-122.
--
-- Una devolución es una orden aparte (RN-07) que cita la orden de entrega que deshace. Se recoge
-- en casa del comprador (origen «cliente»), pasa por el centro logístico (RN-08) y termina
-- «devuelta». El pago del envío de vuelta (RN-03, RF-57) es simulado: no hay pasarela (PI-112).

ALTER TABLE envios_orden
    ADD COLUMN tipo ENUM('entrega','devolucion') NOT NULL DEFAULT 'entrega' COMMENT 'Entrega de una compra o devolución (RN-07).' AFTER codigo,
    ADD COLUMN orden_origen_id BIGINT UNSIGNED NULL COMMENT 'En una devolución, la orden de entrega que deshace.' AFTER tipo,
    ADD COLUMN motivo VARCHAR(255) NULL COMMENT 'Motivo de la devolución que da el comprador.' AFTER orden_origen_id,
    ADD COLUMN pago_vuelta ENUM('no_aplica','pendiente','simulado') NOT NULL DEFAULT 'no_aplica' COMMENT 'Pago del envío de vuelta (RN-03, RF-57); simulado mientras no haya pasarela (PI-112).' AFTER motivo,
    MODIFY origen ENUM('almacen_propio','vendedor','cliente') NOT NULL COMMENT 'Dónde está la mercancía (RL2 §5, PI-120); cliente en una devolución.',
    MODIFY estado ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','entregada','en_centro','devuelta','incidencia','cancelada') NOT NULL DEFAULT 'recibida',
    DROP CONSTRAINT ck_envios_orden_1,
    ADD CONSTRAINT ck_envios_orden_4 CHECK (
        (tipo = 'entrega' AND origen <> 'cliente' AND orden_origen_id IS NULL
            AND (origen = 'almacen_propio') = (almacen_id IS NOT NULL))
        OR (tipo = 'devolucion' AND origen = 'cliente' AND orden_origen_id IS NOT NULL
            AND almacen_id IS NOT NULL)
    ),
    ADD KEY ix_envios_orden_4 (orden_origen_id),
    ADD CONSTRAINT fk_envios_orden_orden_origen_id FOREIGN KEY (orden_origen_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT;

ALTER TABLE envios_orden_evento
    MODIFY estado ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','entregada','en_centro','devuelta','incidencia','cancelada') NOT NULL COMMENT 'Estado al que pasa.';
