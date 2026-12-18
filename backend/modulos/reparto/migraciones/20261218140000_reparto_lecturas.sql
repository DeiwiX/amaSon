-- Lecturas del QR de cada bulto por el repartidor (RF-21, RF-25, RF-49): «cargar en la furgoneta»
-- y «vuelta al almacén» no cambian el estado de la orden, pero quedan en la trazabilidad. Las
-- entregas, recogidas e intentos fallidos se apuntan además en reparto_intento. Mismo cambio en
-- docs/bd/modelo (15_reparto.sql).

CREATE TABLE IF NOT EXISTS reparto_lectura (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    paquete_id                   BIGINT UNSIGNED NOT NULL,
    ruta_id                      BIGINT UNSIGNED NOT NULL,
    parada_id                    BIGINT UNSIGNED NULL,
    usuario_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Quién leyó el QR.',
    accion                       ENUM('cargar','entregar','no_entregado','recoger','devolver_almacen') NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    observaciones                VARCHAR(255) NULL,
    PRIMARY KEY (id),
    KEY ix_reparto_lectura_1 (paquete_id, ruta_id),
    KEY ix_reparto_lectura_2 (ruta_id),
    CONSTRAINT fk_reparto_lectura_paquete_id FOREIGN KEY (paquete_id) REFERENCES envios_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_lectura_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_lectura_parada_id FOREIGN KEY (parada_id) REFERENCES reparto_parada (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_lectura_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Lecturas del QR de los bultos por el repartidor (RF-21, RF-25).';
