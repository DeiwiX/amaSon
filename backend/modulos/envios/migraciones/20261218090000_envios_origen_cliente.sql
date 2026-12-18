-- Módulo envios: el cliente cancela su propio envío (RF-74, §7.3) [PROVISIONAL · PI-112].
-- Origen nuevo «cliente» en el historial de la orden y en los eventos de los paquetes.

ALTER TABLE envios_orden_evento
    MODIFY origen ENUM('panel','app_repartidor','sistema','punto_recogida','cliente') NOT NULL DEFAULT 'panel' COMMENT 'Quién provoca el cambio.';

ALTER TABLE envios_evento
    MODIFY origen ENUM('app_repartidor','panel','punto_recogida','almacen','cinta','sistema','cliente') NOT NULL COMMENT 'Quién provoca el cambio; cinta transportadora (PI-23).';
