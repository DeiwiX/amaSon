-- Módulo envios: recorrido según el origen de la mercancía (RF-143, RL2 §6.2).
-- [PROPUESTA · RL2] [PROVISIONAL] PI-120.
--
-- Si la mercancía la custodia el vendedor, Logística va a recogerla a su local antes de
-- transportarla: la orden pasa por «pendiente de recogida» y «recogida» en lugar de «en
-- preparación». Las direcciones de recogida se copian en la orden tal y como estaban (RNF-08).
-- No hay consolidación previa en almacén (cross-docking).

ALTER TABLE envios_orden
    MODIFY estado ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','entregada','incidencia','cancelada') NOT NULL DEFAULT 'recibida';

ALTER TABLE envios_orden_evento
    MODIFY estado ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','entregada','incidencia','cancelada') NOT NULL COMMENT 'Estado al que pasa.';

CREATE TABLE IF NOT EXISTS envios_orden_recogida (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden de envío.',
    proveedor_id                 BIGINT UNSIGNED NULL COMMENT 'Vendedor al que se recoge (provisional: el proveedor preferente del artículo, PI-119).',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Quién entrega la mercancía.',
    telefono                     VARCHAR(20) NULL COMMENT 'Teléfono de contacto para la recogida.',
    linea1                       VARCHAR(150) NOT NULL COMMENT 'Calle y número.',
    linea2                       VARCHAR(150) NULL COMMENT 'Piso, puerta...',
    codigo_postal                VARCHAR(10) NOT NULL,
    localidad                    VARCHAR(100) NOT NULL,
    provincia                    VARCHAR(100) NOT NULL,
    pais                         CHAR(2) NOT NULL DEFAULT 'ES' COMMENT 'ISO 3166-1.',
    unidades                     INT UNSIGNED NOT NULL COMMENT 'Unidades que se recogen allí.',
    PRIMARY KEY (id),
    KEY ix_envios_orden_recogida_1 (orden_id),
    CONSTRAINT fk_envios_orden_recogida_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_recogida_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_orden_recogida_1 CHECK (unidades > 0),
    CONSTRAINT ck_envios_orden_recogida_2 CHECK (pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$')
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Dónde recoge Logística la mercancía que custodia el vendedor (RL2 §6.2). [PROPUESTA · RL2]';
