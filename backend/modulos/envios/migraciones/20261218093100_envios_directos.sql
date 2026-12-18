-- Módulo envios: envíos directos que contrata un cliente (particular o empresa) sin pasar por
-- el Marketplace (RF-145 [PROPUESTA · RL2], RF-19, RF-23, RF-24, PI-124). Rescatado de la PR 100.
--
-- Un envío directo es una orden de tipo «directo»: no cita ningún pedido comercial (RF-18,
-- RN-22), la mercancía se recoge en la dirección que da el cliente (origen «cliente», como en una
-- devolución, con la dirección en envios_orden_recogida) y se entrega en la que indica. Sigue el
-- mismo recorrido que la mercancía de un vendedor (recibida → pendiente de recogida → recogida →
-- en tránsito → en reparto → entregada), así que entra solo en el reparto y el simulador.
-- Su número (ENV-…) sirve de código de seguimiento público y se copia en pedido_codigo.
--
-- El pago es simulado (**[PROVISIONAL] PI-112, RNF-18**): pago_vuelta pasa a ser el pago del
-- envío en los directos; no se recoge hasta que esté pagado (como la vuelta de una devolución).

ALTER TABLE envios_orden
    MODIFY tipo ENUM('entrega','devolucion','directo') NOT NULL DEFAULT 'entrega' COMMENT 'Entrega de una compra, devolución (RN-07) o envío directo de un cliente (RF-145).',
    MODIFY pedido_id BIGINT UNSIGNED NULL COMMENT 'Pedido comercial que la origina (RN-22); vacío en un envío directo.',
    MODIFY pago_vuelta ENUM('no_aplica','pendiente','simulado') NOT NULL DEFAULT 'no_aplica' COMMENT 'Pago del envío de vuelta (RF-57) o del envío directo (RF-145); simulado mientras no haya pasarela (PI-112).',
    DROP CONSTRAINT ck_envios_orden_4,
    ADD CONSTRAINT ck_envios_orden_5 CHECK (
        (tipo = 'entrega' AND origen <> 'cliente' AND orden_origen_id IS NULL AND pedido_id IS NOT NULL
            AND (origen = 'almacen_propio') = (almacen_id IS NOT NULL))
        OR (tipo = 'devolucion' AND origen = 'cliente' AND orden_origen_id IS NOT NULL
            AND almacen_id IS NOT NULL AND pedido_id IS NOT NULL)
        OR (tipo = 'directo' AND origen = 'cliente' AND orden_origen_id IS NULL
            AND almacen_id IS NULL AND pedido_id IS NULL)
    );

-- Contratar y pagar sus propios envíos directos (RF-145). [PROPUESTA · RL2]
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('envios.mis_envios_contratar', 'envios', 'Contratar y pagar sus propios envíos directos (RF-145)', FALSE);

INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, 'propio'
FROM ident_rol r
JOIN ident_permiso p ON p.codigo = 'envios.mis_envios_contratar'
WHERE r.codigo = 'CLIENTE';
