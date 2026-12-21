-- Pedido con punto de origen y punto de destino, y contadores de los puntos (hoja del cliente,
-- 21 dic 2026; RF-58, RF-64, RN-22).
--
-- 1. La orden de envío (el «pedido» que mueve Logística; el pedido comercial es otra cosa, RN-22)
--    ya tenía punto de destino. Ahora tiene también punto de origen: el punto donde se deja la
--    mercancía para que Logística la recoja. Las dos son claves ajenas a puntos_punto y no pueden
--    ser el mismo punto.
-- 2. Disparadores que mantienen los contadores de puntos_punto (migración 20261221180000):
--    - Entregados: la primera vez que una orden con destino en un punto llega a él («en_punto»).
--    - Recogidos: cuando el cliente recoge un pedido en el punto (envios_entrega_punto) y la
--      primera vez que Logística recoge una orden cuyo origen es el punto («recogida»).
--    Los eventos de las órdenes solo se insertan, así que basta con disparadores de inserción;
--    las recogidas en punto se pueden borrar al limpiar datos de prueba y por eso también restan.
-- 3. Se recuentan los contadores con lo que ya había.

ALTER TABLE envios_orden
    ADD COLUMN punto_origen_id BIGINT UNSIGNED NULL
        COMMENT 'Punto de entrega donde se recoge la mercancía (hoja del cliente).' AFTER origen,
    ADD KEY ix_envios_orden_6 (punto_origen_id, estado),
    ADD CONSTRAINT fk_envios_orden_punto_origen_id FOREIGN KEY (punto_origen_id)
        REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    ADD CONSTRAINT ck_envios_orden_puntos CHECK (
        punto_origen_id IS NULL OR punto_destino_id IS NULL OR punto_origen_id <> punto_destino_id);

CREATE TRIGGER envios_orden_evento_contadores AFTER INSERT ON envios_orden_evento FOR EACH ROW
BEGIN
  IF NEW.estado = 'en_punto' AND NOT EXISTS (
       SELECT 1 FROM envios_orden_evento e
        WHERE e.orden_id = NEW.orden_id AND e.estado = 'en_punto' AND e.id <> NEW.id) THEN
    UPDATE puntos_punto p JOIN envios_orden o ON o.punto_destino_id = p.id
       SET p.contador_entregados = p.contador_entregados + 1
     WHERE o.id = NEW.orden_id;
  END IF;
  IF NEW.estado = 'recogida' AND NOT EXISTS (
       SELECT 1 FROM envios_orden_evento e
        WHERE e.orden_id = NEW.orden_id AND e.estado = 'recogida' AND e.id <> NEW.id) THEN
    UPDATE puntos_punto p JOIN envios_orden o ON o.punto_origen_id = p.id
       SET p.contador_recogidos = p.contador_recogidos + 1
     WHERE o.id = NEW.orden_id;
  END IF;
END;

CREATE TRIGGER envios_entrega_punto_contador_ai AFTER INSERT ON envios_entrega_punto FOR EACH ROW
  UPDATE puntos_punto SET contador_recogidos = contador_recogidos + 1 WHERE id = NEW.punto_id;

CREATE TRIGGER envios_entrega_punto_contador_ad AFTER DELETE ON envios_entrega_punto FOR EACH ROW
  UPDATE puntos_punto SET contador_recogidos = IF(contador_recogidos > 0, contador_recogidos - 1, 0)
   WHERE id = OLD.punto_id;

UPDATE puntos_punto p
   SET p.contador_entregados = (
         SELECT COUNT(DISTINCT e.orden_id) FROM envios_orden_evento e
           JOIN envios_orden o ON o.id = e.orden_id
          WHERE o.punto_destino_id = p.id AND e.estado = 'en_punto'),
       p.contador_recogidos = (
         SELECT COUNT(*) FROM envios_entrega_punto r WHERE r.punto_id = p.id)
       + (SELECT COUNT(DISTINCT e.orden_id) FROM envios_orden_evento e
           JOIN envios_orden o ON o.id = e.orden_id
          WHERE o.punto_origen_id = p.id AND e.estado = 'recogida');
