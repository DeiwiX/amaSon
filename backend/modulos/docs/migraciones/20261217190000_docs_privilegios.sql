-- Privilegios por carpeta (RF-149, §8.1 punto 14, ADR-0024): sustituyen los permisos por
-- departamento de la carpeta (P-16). Decisión del Product Owner del 17 dic 2026.
-- Copia del modelo de referencia (docs/bd/modelo/sql/03_docs.sql).

CREATE TABLE docs_privilegio (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    carpeta_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Rama a la que se da el privilegio; se hereda hacia abajo (RF-149).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Usuario al que se da (o rol_id).',
    rol_id                       BIGINT UNSIGNED NULL COMMENT 'Rol al que se da (o usuario_id).',
    departamento_id              BIGINT UNSIGNED NULL COMMENT 'Con rol: solo quien tiene el rol en ese departamento; nulo, en cualquiera.',
    nivel                        ENUM('oculto','leer','escribir','gestionar') NOT NULL COMMENT 'Oculto no ve la rama; gestionar concede privilegios (RF-149).',
    destinatario_clave           VARCHAR(80) AS (IF(usuario_id IS NOT NULL, CONCAT('u:', usuario_id), CONCAT('r:', rol_id, ':', COALESCE(departamento_id, 0)))) PERSISTENT COMMENT 'Una asignación por destinatario y carpeta.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_docs_privilegio_1 (carpeta_id, destinatario_clave),
    KEY ix_docs_privilegio_1 (usuario_id),
    CONSTRAINT fk_docs_privilegio_carpeta_id FOREIGN KEY (carpeta_id) REFERENCES docs_carpeta (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_docs_privilegio_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_docs_privilegio_rol_id FOREIGN KEY (rol_id) REFERENCES ident_rol (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_docs_privilegio_departamento_id FOREIGN KEY (departamento_id) REFERENCES ident_departamento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_docs_privilegio_1 CHECK ((usuario_id IS NULL) <> (rol_id IS NULL)),
    CONSTRAINT ck_docs_privilegio_2 CHECK (usuario_id IS NULL OR departamento_id IS NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Privilegios por carpeta a usuarios y roles (RF-149, §8.1; sustituye P-16).';

-- Para que nadie pierda de golpe lo que ya usaba, cada carpeta raíz que ya existe recibe
-- asignaciones explícitas que repiten el acceso que daba su departamento: el jefe del
-- departamento la gestiona y los roles de empleado del departamento escriben en ella. Son
-- asignaciones normales: la administración las cambia o las quita cuando quiera. Las carpetas
-- nuevas no reciben ninguna (quien no tiene privilegio no ve la rama).
INSERT INTO docs_privilegio (carpeta_id, rol_id, departamento_id, nivel)
SELECT c.id, r.id, c.departamento_id,
       IF(r.codigo = 'JEFE_DEPTO', 'gestionar', 'escribir')
  FROM docs_carpeta c
  JOIN ident_rol r ON r.codigo IN ('JEFE_DEPTO', 'ADMINISTRATIVO', 'COMPRAS', 'VENTAS',
                                   'CONTABILIDAD', 'LOGISTICA', 'ALMACEN')
 WHERE c.carpeta_padre_id IS NULL
   AND c.departamento_id IS NOT NULL;
