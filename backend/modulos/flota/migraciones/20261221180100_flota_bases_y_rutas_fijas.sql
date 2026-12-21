-- Bases, rutas fijas y vínculo del camión con una base y una ruta (hoja del cliente, 21 dic 2026;
-- amplía PI-24 y PI-34).
--
-- 1. flota_base: cada base tiene un código único (MLG) y es el sitio del que salen sus vehículos.
--    El vehículo ya guardaba el código de su base (migración 20261221130000); ahora ese código es
--    clave ajena a la base, así que no puede haber vehículos de una base que no existe ni borrarse
--    una base con vehículos. Se conserva la columna con el código (y no un id) porque las
--    migraciones ya aplicadas de reparto la leen.
-- 2. flota_ruta_fija: la línea que cubre un camión, con código único y su base. No es la ruta
--    del día que planifica el sistema (reparto_ruta, ADR-0023), que no cambia.
-- 3. flota_ruta_fija_punto: puntos de entrega de cada ruta fija, en orden. Relación N:M: una ruta
--    pasa por varios puntos y un punto puede estar en varias rutas.
-- 4. El vehículo pasa a tener una ruta fija (clave ajena, opcional mientras no se le asigne) y el
--    tipo queda restringido también con un CHECK a furgoneta o monovolumen.

CREATE TABLE IF NOT EXISTS flota_base (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(10) NOT NULL COMMENT 'Código único de la base, en mayúsculas (MLG).',
    nombre                       VARCHAR(100) NOT NULL,
    direccion_id                 BIGINT UNSIGNED NULL COMMENT 'Dónde está la base.',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_flota_base_codigo (codigo),
    CONSTRAINT fk_flota_base_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_flota_base_codigo CHECK (codigo REGEXP '^[A-Z0-9]{2,10}$'),
    CONSTRAINT ck_flota_base_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Bases de la flota: de dónde salen los vehículos (PI-24, PI-34).';

INSERT IGNORE INTO flota_base (codigo, nombre) VALUES ('MLG', 'Centro logístico de Málaga');
-- Las bases que ya usaban los vehículos dados de alta antes de esta migración.
INSERT IGNORE INTO flota_base (codigo, nombre)
SELECT DISTINCT v.base, CONCAT('Base ', v.base) FROM flota_vehiculo v;

CREATE TABLE IF NOT EXISTS flota_ruta_fija (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'Código único de la ruta (MLG-R01).',
    nombre                       VARCHAR(100) NOT NULL,
    base                         VARCHAR(10) NOT NULL COMMENT 'Base de la que sale la ruta.',
    descripcion                  VARCHAR(255) NULL,
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_flota_ruta_fija_codigo (codigo),
    KEY ix_flota_ruta_fija_1 (base),
    CONSTRAINT fk_flota_ruta_fija_base FOREIGN KEY (base) REFERENCES flota_base (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_flota_ruta_fija_codigo CHECK (codigo REGEXP '^[A-Z0-9][A-Z0-9-]{1,19}$'),
    CONSTRAINT ck_flota_ruta_fija_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Rutas fijas: la línea que cubre cada camión; distinta de la ruta del día (reparto_ruta).';

CREATE TABLE IF NOT EXISTS flota_ruta_fija_punto (
    ruta_fija_id                 BIGINT UNSIGNED NOT NULL,
    punto_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Punto de entrega por el que pasa.',
    orden                        SMALLINT UNSIGNED NOT NULL COMMENT 'Posición del punto en la ruta (1, 2, 3...).',
    PRIMARY KEY (ruta_fija_id, punto_id),
    UNIQUE KEY uk_flota_ruta_fija_punto_orden (ruta_fija_id, orden),
    KEY ix_flota_ruta_fija_punto_1 (punto_id),
    CONSTRAINT fk_flota_ruta_fija_punto_ruta FOREIGN KEY (ruta_fija_id) REFERENCES flota_ruta_fija (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_flota_ruta_fija_punto_punto FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_flota_ruta_fija_punto_orden CHECK (orden > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Puntos de cada ruta fija, en orden (N:M entre rutas y puntos de entrega).';

ALTER TABLE flota_vehiculo
    ADD COLUMN ruta_fija_id BIGINT UNSIGNED NULL COMMENT 'Ruta fija que cubre (una sola).' AFTER base,
    ADD KEY ix_flota_vehiculo_base (base),
    ADD KEY ix_flota_vehiculo_ruta_fija (ruta_fija_id),
    ADD CONSTRAINT fk_flota_vehiculo_base FOREIGN KEY (base) REFERENCES flota_base (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    ADD CONSTRAINT fk_flota_vehiculo_ruta_fija FOREIGN KEY (ruta_fija_id) REFERENCES flota_ruta_fija (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    ADD CONSTRAINT ck_flota_vehiculo_tipo CHECK (tipo IN ('furgoneta', 'monovolumen'));
