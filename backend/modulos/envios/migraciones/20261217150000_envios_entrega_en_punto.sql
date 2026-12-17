-- Módulo envios: entrega en un punto de recogida (RF-64, RF-63, PI-45, PI-46, PI-48, P-14).
-- [PROPUESTA] [PROVISIONAL] PI-112 (datos de quien recoge).
--
-- 1. Una orden de entrega puede ir a un punto de recogida en lugar de a un domicilio. El destino
--    se sigue copiando en la orden (dirección del punto y nombre del comprador, RNF-08), para que
--    reparto y simulador planifiquen la parada igual que siempre; punto_destino_id dice a qué
--    punto va.
-- 2. Estado nuevo «en_punto»: la mercancía espera en el punto a que el cliente la recoja (como
--    mucho puntos_punto.dias_custodia días, PI-45; si no, vuelve al almacén, PI-46).
-- 3. El comercio del punto registra la llegada y la entrega desde «Mi punto»: origen
--    «punto_recogida» en el historial de la orden.
-- 4. Quién recogió el paquete: nombre, documento y firma (PI-48). Datos personales con validación
--    normativa pendiente (PI-112): solo los ve Logística y no salen en la auditoría.

ALTER TABLE envios_orden
    ADD COLUMN punto_destino_id BIGINT UNSIGNED NULL COMMENT 'Punto de recogida al que va la entrega (RF-64).' AFTER direccion_destino_id,
    ADD KEY ix_envios_orden_5 (punto_destino_id, estado),
    ADD CONSTRAINT fk_envios_orden_punto_destino_id FOREIGN KEY (punto_destino_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    MODIFY estado ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','en_punto','entregada','en_centro','devuelta','incidencia','cancelada') NOT NULL DEFAULT 'recibida';

ALTER TABLE envios_orden_evento
    MODIFY estado ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','en_punto','entregada','en_centro','devuelta','incidencia','cancelada') NOT NULL COMMENT 'Estado al que pasa.',
    MODIFY origen ENUM('panel','app_repartidor','sistema','punto_recogida') NOT NULL DEFAULT 'panel' COMMENT 'Quién provoca el cambio.';

INSERT IGNORE INTO envios_estado (codigo, nombre, orden, es_final, visible_cliente) VALUES
 ('en_punto', 'En el punto de recogida', 65, FALSE, TRUE);

CREATE TABLE IF NOT EXISTS envios_entrega_punto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden entregada.',
    punto_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Punto donde se recogió.',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Quién recoge (PI-48).',
    documento                    VARCHAR(20) NOT NULL COMMENT 'DNI o NIE de quien recoge (PI-48). [PROVISIONAL · PI-112]',
    firma                        MEDIUMTEXT NOT NULL COMMENT 'Firma como imagen PNG en data URL (PI-48). [PROVISIONAL · PI-112]',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo se entregó (UTC).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Cuenta del comercio que la registró.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_entrega_punto_orden_id (orden_id),
    KEY ix_envios_entrega_punto_1 (punto_id, momento),
    CONSTRAINT fk_envios_entrega_punto_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_entrega_punto_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_entrega_punto_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Quién recogió un paquete en un punto de recogida (PI-48). Solo inserción. [PROVISIONAL · PI-112]';
