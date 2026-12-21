-- Servicios numerados por base y tipo de vehículo (regla del enunciado de la hoja del cliente,
-- 21 dic 2026). Cada ruta de reparto es un servicio con un número correlativo dentro de su base y
-- del tipo de vehículo que la hace: MLG-F-000001 (furgoneta), MLG-M-000001 (monovolumen).
-- El número se reserva en reparto_contador_servicio dentro de la misma transacción que crea la
-- ruta, así dos rutas a la vez nunca se llevan el mismo.

ALTER TABLE reparto_ruta
    ADD COLUMN base VARCHAR(10) NULL COMMENT 'Base del vehículo al crear la ruta.' AFTER zona_id,
    ADD COLUMN tipo_vehiculo ENUM('furgoneta','monovolumen') NULL COMMENT 'Tipo del vehículo al crear la ruta.' AFTER base,
    ADD COLUMN numero_servicio INT UNSIGNED NULL COMMENT 'Correlativo dentro de la base y el tipo.' AFTER tipo_vehiculo,
    ADD COLUMN codigo_servicio VARCHAR(30) NULL COMMENT 'BASE-T-NNNNNN.' AFTER numero_servicio,
    ADD UNIQUE KEY uk_reparto_ruta_servicio (base, tipo_vehiculo, numero_servicio),
    ADD UNIQUE KEY uk_reparto_ruta_codigo_servicio (codigo_servicio);

CREATE TABLE IF NOT EXISTS reparto_contador_servicio (
    base                         VARCHAR(10) NOT NULL,
    tipo_vehiculo                ENUM('furgoneta','monovolumen') NOT NULL,
    ultimo                       INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Último número dado.',
    PRIMARY KEY (base, tipo_vehiculo)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Último número de servicio por base y tipo de vehículo.';

-- Numera las rutas que ya existían, por orden de creación, con la base y el tipo de su vehículo.
UPDATE reparto_ruta r
  JOIN (
    SELECT r2.id, v.base, v.tipo,
           ROW_NUMBER() OVER (PARTITION BY v.base, v.tipo ORDER BY r2.id) AS n
      FROM reparto_ruta r2 JOIN flota_vehiculo v ON v.id = r2.vehiculo_id
  ) x ON x.id = r.id
   SET r.base = x.base,
       r.tipo_vehiculo = x.tipo,
       r.numero_servicio = x.n,
       r.codigo_servicio = CONCAT(x.base, '-', IF(x.tipo = 'monovolumen', 'M', 'F'), '-', LPAD(x.n, 6, '0'));

INSERT INTO reparto_contador_servicio (base, tipo_vehiculo, ultimo)
SELECT base, tipo_vehiculo, MAX(numero_servicio) FROM reparto_ruta
 WHERE numero_servicio IS NOT NULL GROUP BY base, tipo_vehiculo;
