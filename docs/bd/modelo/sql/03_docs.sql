-- Módulo docs: Gestión documental
-- Depende de: ident
-- Carpetas, documentos y versiones; ficheros en MinIO/S3.

CREATE TABLE IF NOT EXISTS docs_carpeta (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Nombre.',
    carpeta_padre_id             BIGINT UNSIGNED NULL COMMENT 'Nulo en la raíz.',
    padre_clave                  BIGINT UNSIGNED AS (COALESCE(carpeta_padre_id,0)) PERSISTENT,
    departamento_id              BIGINT UNSIGNED NULL COMMENT 'Departamento propietario (permisos).',
    estado                       ENUM('activa','papelera') NOT NULL DEFAULT 'activa' COMMENT 'Papelera 1 semana (PI-93).',
    en_papelera_desde            DATETIME(3) NULL COMMENT 'Para purgar al cumplir el plazo.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_docs_carpeta_1 (padre_clave, nombre),
    CONSTRAINT fk_docs_carpeta_carpeta_padre_id FOREIGN KEY (carpeta_padre_id) REFERENCES docs_carpeta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_docs_carpeta_departamento_id FOREIGN KEY (departamento_id) REFERENCES ident_departamento (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Árbol de carpetas por departamento (PI-91).';

CREATE TABLE IF NOT EXISTS docs_documento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    nombre                       VARCHAR(255) NOT NULL COMMENT 'Nombre visible.',
    carpeta_id                   BIGINT UNSIGNED NULL COMMENT 'Carpeta.',
    departamento_id              BIGINT UNSIGNED NULL COMMENT 'Departamento que lo genera (RN-24).',
    tipo_mime                    VARCHAR(127) NOT NULL COMMENT 'Todos los formatos (PI-96).',
    sensible                     BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Permisos reforzados (RF-16).',
    propiedades                  LONGTEXT NULL COMMENT 'Propiedades libres para buscar (PI-91).' CHECK (propiedades IS NULL OR JSON_VALID(propiedades)),
    version_actual               INT UNSIGNED NOT NULL DEFAULT 1 COMMENT 'Última versión.',
    estado                       ENUM('activo','papelera') NOT NULL DEFAULT 'activo' COMMENT 'Eliminar = papelera 7 días; luego se borra (PI-93).',
    en_papelera_desde            DATETIME(3) NULL COMMENT 'Inicio del plazo de recuperación.',
    eliminado_por                BIGINT UNSIGNED NULL COMMENT 'Quién lo envió a la papelera (RN-18).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_docs_documento_1 (carpeta_id, nombre),
    CONSTRAINT fk_docs_documento_carpeta_id FOREIGN KEY (carpeta_id) REFERENCES docs_carpeta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_docs_documento_departamento_id FOREIGN KEY (departamento_id) REFERENCES ident_departamento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_docs_documento_eliminado_por FOREIGN KEY (eliminado_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_docs_documento_1 CHECK (estado = 'activo' OR en_papelera_desde IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Ficha del documento; el contenido está en MinIO/S3 (decisión D-08).';

CREATE TABLE IF NOT EXISTS docs_version (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    documento_id                 BIGINT UNSIGNED NOT NULL COMMENT 'Documento.',
    numero                       INT UNSIGNED NOT NULL COMMENT '1, 2, 3...',
    clave_objeto                 VARCHAR(500) NOT NULL COMMENT 'Clave del objeto en MinIO/S3.',
    hash_sha256                  CHAR(64) NOT NULL COMMENT 'Integridad del fichero.',
    tamano_bytes                 BIGINT UNSIGNED NOT NULL COMMENT 'Tamaño.',
    subido_por                   BIGINT UNSIGNED NULL COMMENT 'Autor.',
    comentario                   VARCHAR(500) NULL COMMENT 'Nota de la versión.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_docs_version_clave_objeto (clave_objeto),
    UNIQUE KEY uk_docs_version_1 (documento_id, numero),
    CONSTRAINT fk_docs_version_documento_id FOREIGN KEY (documento_id) REFERENCES docs_documento (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_docs_version_subido_por FOREIGN KEY (subido_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Versiones de cada documento; nunca se pierden mientras exista el documento (RNF-08).';

CREATE TABLE IF NOT EXISTS docs_vinculo (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    documento_id                 BIGINT UNSIGNED NOT NULL COMMENT 'Documento.',
    entidad                      VARCHAR(64) NOT NULL COMMENT 'Tabla vinculada (terceros_cliente...).',
    entidad_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Registro vinculado. Polimórfica: sin FK (docs no depende de los módulos de negocio).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_docs_vinculo_1 (documento_id, entidad, entidad_id),
    KEY ix_docs_vinculo_1 (entidad, entidad_id),
    CONSTRAINT fk_docs_vinculo_documento_id FOREIGN KEY (documento_id) REFERENCES docs_documento (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Vincula un documento con cualquier registro de negocio (cliente, pedido, factura, empleado...).';


-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('docs.papelera_dias', '7', 'entero', 'Días en la papelera antes del borrado definitivo (PI-93).');
