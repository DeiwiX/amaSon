-- Módulo flota: Flota
-- Depende de: rrhh, terceros, docs, ident
-- Vehículos, talleres, mantenimiento y asignación a repartidores.

CREATE TABLE IF NOT EXISTS flota_taller (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    nombre                       VARCHAR(150) NOT NULL,
    documento_fiscal             VARCHAR(15) NULL,
    telefono                     VARCHAR(20) NULL,
    email                        VARCHAR(254) NULL,
    direccion_id                 BIGINT UNSIGNED NULL,
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_flota_taller_documento_fiscal (documento_fiscal),
    CONSTRAINT fk_flota_taller_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_flota_taller_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Talleres externos (PI-26: taller asignado).';

CREATE TABLE IF NOT EXISTS flota_vehiculo (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    matricula                    VARCHAR(10) NOT NULL,
    marca                        VARCHAR(40) NULL,
    modelo                       VARCHAR(40) NULL,
    carga_max_kg                 DECIMAL(7,2) NOT NULL DEFAULT 500 COMMENT 'PI-25.',
    volumen_max_m3               DECIMAL(5,2) NULL,
    caracteristicas              SET('refrigerado','rampa','isotermo') NULL,
    tipo                         ENUM('furgoneta','monovolumen') NOT NULL DEFAULT 'furgoneta' COMMENT 'Tipo de vehículo (amplía PI-24; hoja del cliente, 21 dic 2026).',
    base                         VARCHAR(10) NOT NULL DEFAULT 'MLG' COMMENT 'Base desde la que sale: numera los servicios de reparto (PI-24, PI-34).',
    situacion                    ENUM('disponible','en_ruta','en_taller') NOT NULL DEFAULT 'disponible' COMMENT 'Estado (PI-26).',
    kilometros                   INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Km realizados (PI-26).',
    taller_id                    BIGINT UNSIGNED NULL COMMENT 'Taller asignado (PI-26).',
    proxima_revision             DATE NULL COMMENT 'Próxima revisión (RF-137).',
    proxima_itv                  DATE NULL COMMENT 'Próxima ITV (RF-137).',
    aviso_revision_para          DATE NULL COMMENT 'Fecha de revisión ya avisada a Logística, para no repetir el aviso (RF-137).',
    aviso_itv_para               DATE NULL COMMENT 'Fecha de ITV ya avisada a Logística (RF-137).',
    codigo_origen                VARCHAR(40) NULL,
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_flota_vehiculo_matricula (matricula),
    CONSTRAINT fk_flota_vehiculo_taller_id FOREIGN KEY (taller_id) REFERENCES flota_taller (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_flota_vehiculo_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL),
    CONSTRAINT ck_flota_vehiculo_1 CHECK (carga_max_kg > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Furgonetas (PI-24 a PI-26). Localización y conductor actuales se obtienen de reparto_posicion y flota_asignacion.';

CREATE TABLE IF NOT EXISTS flota_mantenimiento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    vehiculo_id                  BIGINT UNSIGNED NOT NULL,
    taller_id                    BIGINT UNSIGNED NULL,
    tipo                         ENUM('revision','averia','itv','otro') NOT NULL,
    entrada                      DATE NOT NULL,
    salida                       DATE NULL,
    kilometros                   INT UNSIGNED NULL,
    coste_cent                   BIGINT NULL,
    moneda                       CHAR(3) NOT NULL,
    descripcion                  TEXT NULL,
    documento_id                 BIGINT UNSIGNED NULL COMMENT 'Factura del taller.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_flota_mantenimiento_1 (vehiculo_id, entrada),
    CONSTRAINT fk_flota_mantenimiento_vehiculo_id FOREIGN KEY (vehiculo_id) REFERENCES flota_vehiculo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_flota_mantenimiento_taller_id FOREIGN KEY (taller_id) REFERENCES flota_taller (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_flota_mantenimiento_documento_id FOREIGN KEY (documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_flota_mantenimiento_1 CHECK (salida IS NULL OR salida >= entrada)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Revisiones, ITV, averías y otras entradas en taller (RF-137, aprobado el 16 dic 2026; PI-111: sí).';

CREATE TABLE IF NOT EXISTS flota_asignacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    vehiculo_id                  BIGINT UNSIGNED NOT NULL,
    empleado_id                  BIGINT UNSIGNED NOT NULL COMMENT 'Repartidor.',
    desde                        DATETIME(3) NOT NULL,
    hasta                        DATETIME(3) NULL,
    asignado_por                 BIGINT UNSIGNED NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_flota_asignacion_1 (vehiculo_id, desde),
    KEY ix_flota_asignacion_2 (empleado_id, desde),
    CONSTRAINT fk_flota_asignacion_vehiculo_id FOREIGN KEY (vehiculo_id) REFERENCES flota_vehiculo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_flota_asignacion_empleado_id FOREIGN KEY (empleado_id) REFERENCES rrhh_empleado (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_flota_asignacion_asignado_por FOREIGN KEY (asignado_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_flota_asignacion_1 CHECK (hasta IS NULL OR hasta > desde)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Qué repartidor lleva qué vehículo y cuándo (RF-36). Sin solapes: lo garantiza un disparador.';


-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('flota.capacidad_kg_defecto', '500', 'decimal', 'Capacidad de carga por defecto de una furgoneta (PI-25).'),
 ('flota.dias_aviso_mantenimiento', '15', 'entero', 'Días de antelación con que se avisa a Logística de la próxima revisión o ITV (RF-137).');
DELIMITER //
-- Un vehículo no puede tener dos asignaciones que se solapen (RF-36)
CREATE TRIGGER flota_asignacion_bi BEFORE INSERT ON flota_asignacion FOR EACH ROW
BEGIN
  IF EXISTS (SELECT 1 FROM flota_asignacion a WHERE a.vehiculo_id = NEW.vehiculo_id
             AND a.desde < COALESCE(NEW.hasta, '9999-12-31') AND NEW.desde < COALESCE(a.hasta, '9999-12-31')) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'flota_asignacion: el vehiculo ya esta asignado en ese periodo';
  END IF;
END//
CREATE TRIGGER flota_asignacion_bu BEFORE UPDATE ON flota_asignacion FOR EACH ROW
BEGIN
  IF EXISTS (SELECT 1 FROM flota_asignacion a WHERE a.vehiculo_id = NEW.vehiculo_id AND a.id <> NEW.id
             AND a.desde < COALESCE(NEW.hasta, '9999-12-31') AND NEW.desde < COALESCE(a.hasta, '9999-12-31')) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'flota_asignacion: el vehiculo ya esta asignado en ese periodo';
  END IF;
END//
DELIMITER ;
