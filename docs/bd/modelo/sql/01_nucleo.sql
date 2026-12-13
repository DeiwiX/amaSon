-- Módulo nucleo: Núcleo
-- Depende de: (ninguno)
-- Servicios transversales: parámetros y auditoría. Ya existe nucleo_modulo (PR #4).

CREATE TABLE IF NOT EXISTS nucleo_parametro (
    clave                        VARCHAR(100) NOT NULL COMMENT 'Clave con prefijo de módulo: reparto.alerta_desvio_km.',
    valor                        VARCHAR(1000) NOT NULL COMMENT 'Valor en texto.',
    tipo                         ENUM('entero','decimal','texto','booleano','json') NOT NULL COMMENT 'Tipo del valor.',
    descripcion                  VARCHAR(500) NULL COMMENT 'Para qué sirve.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (clave)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Parámetros configurables sin tocar código (RN-14, RF-28, RF-41...).';

CREATE TABLE IF NOT EXISTS nucleo_auditoria (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo (UTC).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Quién; nulo en procesos automáticos. Sin FK: el registro sobrevive a cualquier borrado.',
    modulo                       VARCHAR(64) NOT NULL COMMENT 'Módulo que registra.',
    accion                       ENUM('acceso','consulta','alta','modificacion','baja','eliminacion','descarga','permiso','inicio_sesion','fallo_sesion') NOT NULL COMMENT 'Qué se hizo.',
    entidad                      VARCHAR(64) NOT NULL COMMENT 'Tabla u objeto afectado.',
    entidad_id                   VARCHAR(64) NULL COMMENT 'Identificador del registro afectado.',
    departamento_id              BIGINT UNSIGNED NULL COMMENT 'Departamento del dato afectado, si lo tiene; lo rellena el módulo que registra. Sin FK, como usuario_id (P-11).',
    valores_antes                LONGTEXT NULL COMMENT 'Estado anterior (modificaciones).' CHECK (valores_antes IS NULL OR JSON_VALID(valores_antes)),
    valores_despues              LONGTEXT NULL COMMENT 'Estado posterior.' CHECK (valores_despues IS NULL OR JSON_VALID(valores_despues)),
    ip                           VARCHAR(45) NULL COMMENT 'Dirección de origen.',
    resultado                    ENUM('ok','denegado','error') NOT NULL DEFAULT 'ok' COMMENT 'Resultado.',
    PRIMARY KEY (id),
    KEY ix_nucleo_auditoria_1 (momento),
    KEY ix_nucleo_auditoria_2 (entidad, entidad_id),
    KEY ix_nucleo_auditoria_3 (usuario_id, momento),
    KEY ix_nucleo_auditoria_4 (departamento_id, momento)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Registro de auditoría de cambios y accesos. Solo inserción; se conserva 1 año (decisión D, PI-94 pendiente).';


-- Parámetros iniciales (valores de los PI respondidos; se cambian sin tocar código, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('auditoria.retencion_dias', '365', 'entero', 'Días que se conserva la auditoría (decisión D-07).'),
 ('moneda.defecto', 'EUR', 'texto', 'Moneda por defecto (ADR-0007, RNF-16).');
