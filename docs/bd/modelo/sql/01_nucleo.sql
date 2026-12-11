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
    valores_antes                LONGTEXT NULL COMMENT 'Estado anterior (modificaciones).' CHECK (valores_antes IS NULL OR JSON_VALID(valores_antes)),
    valores_despues              LONGTEXT NULL COMMENT 'Estado posterior.' CHECK (valores_despues IS NULL OR JSON_VALID(valores_despues)),
    ip                           VARCHAR(45) NULL COMMENT 'Dirección de origen.',
    resultado                    ENUM('ok','denegado','error') NOT NULL DEFAULT 'ok' COMMENT 'Resultado.',
    PRIMARY KEY (id),
    KEY ix_nucleo_auditoria_1 (momento),
    KEY ix_nucleo_auditoria_2 (entidad, entidad_id),
    KEY ix_nucleo_auditoria_3 (usuario_id, momento)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Registro de auditoría de cambios y accesos. Solo inserción; se conserva 1 año (decisión D, PI-94 pendiente).';


-- Parámetros iniciales (valores de los PI respondidos; se cambian sin tocar código, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('auditoria.retencion_dias', '365', 'entero', 'Días que se conserva la auditoría (decisión D-07).'),
 ('docs.papelera_dias', '7', 'entero', 'Días en la papelera antes del borrado definitivo (PI-93).'),
 ('stock.minimo_defecto', '50', 'entero', 'Umbral de stock por defecto (PI-100).'),
 ('devolucion.dias', '3', 'entero', 'Días para devolver desde la recepción (PI-55, PI-56). Provisional: PI-112 (14 días a consumidores).'),
 ('puntos.dias_custodia', '3', 'entero', 'Días que un punto de recogida guarda un paquete (PI-45).'),
 ('reparto.intentos_max', '2', 'entero', 'Intentos de entrega antes de devolver al almacén (PI-49, PI-50).'),
 ('reparto.intervalo_posicion_s', '60', 'entero', 'Cada cuántos segundos se guarda la posición (PI-35).'),
 ('reparto.alerta_desvio_km', '50', 'decimal', 'Desvío que dispara alerta (PI-36, parcial).'),
 ('reparto.fuera_ruta_pct', '15', 'decimal', 'Fuera de ruta si alarga más de este % (PI-108).'),
 ('reparto.fuera_ruta_km', '5', 'decimal', 'Fuera de ruta si alarga más de estos km (PI-108).'),
 ('reparto.cambio_estimacion_min', '30', 'entero', 'Minutos de cambio en la estimación que generan aviso.'),
 ('flota.capacidad_kg_defecto', '500', 'decimal', 'Capacidad de carga por defecto de una furgoneta (PI-25).'),
 ('moneda.defecto', 'EUR', 'texto', 'Moneda por defecto (ADR-0007, RNF-16).');
