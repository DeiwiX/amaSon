-- Tablas del módulo rrhh (RF-04, RF-118; PI-03, PI-97, PI-98, PI-101). [PROVISIONAL · PI-112]
-- Copia fiel del modelo de datos de referencia (docs/bd/modelo/sql/06_rrhh.sql), incluida la
-- tabla rrhh_documento, que se añadió al modelo en la misma PR para archivar contratos y nóminas
-- como documentos (PI-101).

CREATE TABLE rrhh_empleado (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'EMP-000012 (PI-97).',
    nombre                       VARCHAR(100) NOT NULL COMMENT 'Nombre.',
    apellidos                    VARCHAR(150) NOT NULL COMMENT 'Apellidos.',
    documento_identidad          VARCHAR(15) NOT NULL COMMENT 'DNI o NIE. Acceso restringido (RF-16).',
    email_corporativo            VARCHAR(254) NOT NULL COMMENT 'Cuenta corporativa.',
    telefono                     VARCHAR(20) NOT NULL COMMENT 'Contacto.',
    direccion_id                 BIGINT UNSIGNED NOT NULL COMMENT 'Domicilio.',
    foto_documento_id            BIGINT UNSIGNED NULL COMMENT 'Foto.',
    departamento_id              BIGINT UNSIGNED NOT NULL COMMENT 'Departamento.',
    sector                       VARCHAR(80) NULL COMMENT 'Sector dentro del departamento (PI-03).',
    puesto                       VARCHAR(80) NULL COMMENT 'Puesto.',
    es_repartidor                BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Puede conducir rutas.',
    permiso_conducir             VARCHAR(20) NULL COMMENT 'Para repartidores (RN-01).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Su cuenta.',
    codigo_origen                VARCHAR(40) NULL COMMENT 'Migración (RF-06).',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_rrhh_empleado_codigo (codigo),
    UNIQUE KEY uk_rrhh_empleado_documento_identidad (documento_identidad),
    UNIQUE KEY uk_rrhh_empleado_email_corporativo (email_corporativo),
    UNIQUE KEY uk_rrhh_empleado_usuario_id (usuario_id),
    CONSTRAINT fk_rrhh_empleado_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_rrhh_empleado_foto_documento_id FOREIGN KEY (foto_documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_rrhh_empleado_departamento_id FOREIGN KEY (departamento_id) REFERENCES ident_departamento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_rrhh_empleado_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_rrhh_empleado_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL),
    CONSTRAINT ck_rrhh_empleado_1 CHECK (es_repartidor = FALSE OR permiso_conducir IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Ficha del trabajador (PI-03: como la de cliente más sector y estado). Datos sensibles.';

CREATE TABLE rrhh_horario (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    empleado_id                  BIGINT UNSIGNED NOT NULL COMMENT 'Empleado.',
    dia_semana                   TINYINT UNSIGNED NOT NULL COMMENT '1 = lunes ... 7 = domingo.',
    hora_inicio                  TIME NOT NULL COMMENT 'Entrada.',
    hora_fin                     TIME NOT NULL COMMENT 'Salida.',
    vigente_desde                DATE NOT NULL COMMENT 'Desde cuándo.',
    vigente_hasta                DATE NULL COMMENT 'Hasta cuándo.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_rrhh_horario_1 (empleado_id, dia_semana, hora_inicio, vigente_desde),
    CONSTRAINT fk_rrhh_horario_empleado_id FOREIGN KEY (empleado_id) REFERENCES rrhh_empleado (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT ck_rrhh_horario_1 CHECK (dia_semana BETWEEN 1 AND 7),
    CONSTRAINT ck_rrhh_horario_2 CHECK (hora_fin > hora_inicio)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Horario semanal del empleado (calendario sencillo, PI-101).';

CREATE TABLE rrhh_ausencia (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    empleado_id                  BIGINT UNSIGNED NOT NULL COMMENT 'Empleado.',
    tipo                         ENUM('vacaciones','permiso','baja_medica','otro') NOT NULL COMMENT 'Clase.',
    desde                        DATE NOT NULL COMMENT 'Inicio.',
    hasta                        DATE NOT NULL COMMENT 'Fin.',
    estado                       ENUM('solicitada','aprobada','rechazada') NOT NULL DEFAULT 'solicitada' COMMENT 'Situación.',
    aprobada_por                 BIGINT UNSIGNED NULL COMMENT 'Responsable.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_rrhh_ausencia_1 (empleado_id, desde),
    CONSTRAINT fk_rrhh_ausencia_empleado_id FOREIGN KEY (empleado_id) REFERENCES rrhh_empleado (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_rrhh_ausencia_aprobada_por FOREIGN KEY (aprobada_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_rrhh_ausencia_1 CHECK (hasta >= desde)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Vacaciones, permisos y bajas (PI-101).';

CREATE TABLE rrhh_documento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    empleado_id                  BIGINT UNSIGNED NOT NULL COMMENT 'Empleado.',
    documento_id                 BIGINT UNSIGNED NOT NULL COMMENT 'Fichero en la gestión documental (RNF-08).',
    tipo                         ENUM('contrato','nomina','otro') NOT NULL COMMENT 'Clase de documento.',
    periodo                      CHAR(7) NULL COMMENT 'AAAA-MM de la nómina.',
    descripcion                  VARCHAR(255) NULL COMMENT 'Nota breve.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_rrhh_documento_documento_id (documento_id),
    KEY ix_rrhh_documento_1 (empleado_id, tipo),
    CONSTRAINT fk_rrhh_documento_empleado_id FOREIGN KEY (empleado_id) REFERENCES rrhh_empleado (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_rrhh_documento_documento_id FOREIGN KEY (documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_rrhh_documento_1 CHECK (periodo IS NULL OR periodo REGEXP '^[0-9]{4}-(0[1-9]|1[0-2])$')
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Contratos y nóminas del empleado archivados como documentos, sin cálculo de nóminas (PI-101). Añadida el 16 dic 2026.';
