-- Módulo puntos: Puntos de recogida
-- Depende de: terceros, ident
-- Comercios colaboradores y sus horarios.

CREATE TABLE IF NOT EXISTS puntos_punto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    nombre_comercio              VARCHAR(150) NOT NULL,
    documento_fiscal             VARCHAR(15) NOT NULL COMMENT 'CIF (PI-41).',
    persona_contacto             VARCHAR(150) NULL,
    email                        VARCHAR(254) NOT NULL,
    telefono                     VARCHAR(20) NULL,
    direccion_id                 BIGINT UNSIGNED NOT NULL,
    solicitud_id                 BIGINT UNSIGNED NOT NULL COMMENT 'Solo se crea desde una solicitud aprobada (RN-13).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Cuenta del comercio.',
    capacidad_maxima             INT UNSIGNED NOT NULL COMMENT 'Paquetes a la vez (PI-43).',
    dias_custodia                TINYINT UNSIGNED NOT NULL DEFAULT 3 COMMENT 'Luego vuelve al almacén (PI-45, PI-46).',
    comision_cent                BIGINT NOT NULL DEFAULT 0 COMMENT 'Por paquete (PI-47).',
    moneda                       CHAR(3) NOT NULL,
    activo                       BOOLEAN NOT NULL DEFAULT TRUE COMMENT 'Activar y desactivar (RF-58).',
    contador_servicios           INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Servicios hechos en el punto; lo mantiene un disparador (hoja del cliente).',
    contador_entregados          INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Pedidos entregados en el punto; lo mantiene un disparador.',
    contador_recogidos           INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Pedidos recogidos en el punto; lo mantiene un disparador.',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_puntos_punto_codigo (codigo),
    UNIQUE KEY uk_puntos_punto_documento_fiscal (documento_fiscal),
    UNIQUE KEY uk_puntos_punto_solicitud_id (solicitud_id),
    UNIQUE KEY uk_puntos_punto_usuario_id (usuario_id),
    CONSTRAINT fk_puntos_punto_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_puntos_punto_solicitud_id FOREIGN KEY (solicitud_id) REFERENCES terceros_solicitud (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_puntos_punto_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_puntos_punto_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Comercio colaborador que actúa como punto de recogida (RN-13).';

CREATE TABLE IF NOT EXISTS puntos_horario (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    punto_id                     BIGINT UNSIGNED NOT NULL,
    dia_semana                   TINYINT UNSIGNED NOT NULL,
    apertura                     TIME NOT NULL,
    cierre                       TIME NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_puntos_horario_1 (punto_id, dia_semana, apertura),
    CONSTRAINT fk_puntos_horario_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT ck_puntos_horario_1 CHECK (dia_semana BETWEEN 1 AND 7),
    CONSTRAINT ck_puntos_horario_2 CHECK (cierre > apertura)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Horario de apertura de cada punto (PI-44); admite turnos partidos.';


-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('puntos.dias_custodia', '3', 'entero', 'Días que un punto de recogida guarda un paquete (PI-45).');
