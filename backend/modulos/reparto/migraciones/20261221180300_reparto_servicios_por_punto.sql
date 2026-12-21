-- Servicios por punto de entrega (hoja del cliente, 21 dic 2026; RF-44, RF-64).
--
-- Un servicio es cada paso de un vehículo por un punto de entrega para entregar o recoger
-- pedidos. Se numera de forma independiente en cada punto: el servicio 1 puede existir en el
-- punto A y en el B sin chocar, porque la clave es compuesta (punto_id, codigo). Si se inserta
-- con código 0, el disparador le da el siguiente número de su punto.
-- Sustituye a la numeración por base y tipo de vehículo de la migración 20261221130100, que se
-- queda como código del viaje del día (reparto_ruta.codigo_servicio, MLG-F-000001).
-- Los disparadores mantienen puntos_punto.contador_servicios (migración 20261221180000).

CREATE TABLE IF NOT EXISTS reparto_servicio (
    punto_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Punto de entrega donde se hace.',
    codigo                       INT UNSIGNED NOT NULL COMMENT 'Número del servicio dentro de su punto: 1, 2, 3...',
    fecha                        DATE NOT NULL COMMENT 'Día del servicio.',
    tipo                         ENUM('entrega','recogida','entrega_y_recogida') NOT NULL DEFAULT 'entrega_y_recogida',
    vehiculo_id                  BIGINT UNSIGNED NOT NULL COMMENT 'Camión que lo hace.',
    ruta_fija_id                 BIGINT UNSIGNED NULL COMMENT 'Ruta fija a la que pertenece, si la hay.',
    ruta_id                      BIGINT UNSIGNED NULL COMMENT 'Ruta del día (ADR-0023) en la que se hizo, si la hay.',
    observaciones                VARCHAR(255) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (punto_id, codigo),
    KEY ix_reparto_servicio_1 (vehiculo_id, fecha),
    KEY ix_reparto_servicio_2 (ruta_fija_id),
    KEY ix_reparto_servicio_3 (ruta_id),
    KEY ix_reparto_servicio_4 (fecha),
    CONSTRAINT fk_reparto_servicio_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_servicio_vehiculo_id FOREIGN KEY (vehiculo_id) REFERENCES flota_vehiculo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_servicio_ruta_fija_id FOREIGN KEY (ruta_fija_id) REFERENCES flota_ruta_fija (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_servicio_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_servicio_codigo CHECK (codigo > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Servicios hechos en cada punto de entrega, numerados por punto.';

CREATE TRIGGER reparto_servicio_codigo_bi BEFORE INSERT ON reparto_servicio FOR EACH ROW
BEGIN
  IF NEW.codigo = 0 THEN
    SET NEW.codigo = (SELECT COALESCE(MAX(s.codigo), 0) + 1 FROM reparto_servicio s
                       WHERE s.punto_id = NEW.punto_id);
  END IF;
END;

CREATE TRIGGER reparto_servicio_contador_ai AFTER INSERT ON reparto_servicio FOR EACH ROW
  UPDATE puntos_punto SET contador_servicios = contador_servicios + 1 WHERE id = NEW.punto_id;

CREATE TRIGGER reparto_servicio_contador_ad AFTER DELETE ON reparto_servicio FOR EACH ROW
  UPDATE puntos_punto SET contador_servicios = IF(contador_servicios > 0, contador_servicios - 1, 0)
   WHERE id = OLD.punto_id;

CREATE TRIGGER reparto_servicio_contador_au AFTER UPDATE ON reparto_servicio FOR EACH ROW
BEGIN
  IF NEW.punto_id <> OLD.punto_id THEN
    UPDATE puntos_punto SET contador_servicios = IF(contador_servicios > 0, contador_servicios - 1, 0)
     WHERE id = OLD.punto_id;
    UPDATE puntos_punto SET contador_servicios = contador_servicios + 1 WHERE id = NEW.punto_id;
  END IF;
END;
