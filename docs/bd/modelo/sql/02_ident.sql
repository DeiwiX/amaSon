-- Módulo ident: Identidad y permisos
-- Depende de: nucleo
-- Usuarios, departamentos, roles y permisos.

CREATE TABLE IF NOT EXISTS ident_usuario (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    login                        VARCHAR(254) NOT NULL COMMENT 'Correo corporativo o correo del cliente/comercio.',
    tipo                         ENUM('interno','cliente','comercio') NOT NULL COMMENT 'Clase de usuario.',
    nombre_visible               VARCHAR(150) NOT NULL COMMENT 'Nombre que se muestra.',
    clave_hash                   VARCHAR(255) NULL COMMENT 'Hash de la contraseña (argon2). La restablece administración (PI-69).',
    debe_cambiar_clave           BOOLEAN NOT NULL DEFAULT TRUE COMMENT 'Obliga a cambiarla en el próximo acceso.',
    estado                       ENUM('activo','bloqueado','baja') NOT NULL DEFAULT 'activo' COMMENT 'Situación de la cuenta.',
    intentos_fallidos            SMALLINT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Para bloqueo tras fallos.',
    bloqueado_hasta              DATETIME(3) NULL COMMENT 'Fin del bloqueo temporal tras 5 fallos (ADR-0009).',
    ultimo_acceso                DATETIME(3) NULL COMMENT 'Último inicio de sesión.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_ident_usuario_login (login)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cuenta de acceso: empleado (cuenta corporativa), cliente registrado o comercio. Alta solo por administración, jefatura o superadministrador (PI-68).';

CREATE TABLE IF NOT EXISTS ident_departamento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'COMP, VENT, CONT, ADM, LOG, ALM.',
    nombre                       VARCHAR(100) NOT NULL COMMENT 'Nombre visible.',
    jefe_usuario_id              BIGINT UNSIGNED NULL COMMENT 'Jefe del departamento: acceso transversal a documentos (RN-24).',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_ident_departamento_codigo (codigo),
    CONSTRAINT fk_ident_departamento_jefe_usuario_id FOREIGN KEY (jefe_usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_ident_departamento_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Departamentos: compras, ventas, contabilidad, administración, logística, almacén...';

CREATE TABLE IF NOT EXISTS ident_rol (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(40) NOT NULL COMMENT 'SUPERADMIN, ADMIN, JEFE_DEPTO, REPARTIDOR...',
    nombre                       VARCHAR(100) NOT NULL COMMENT 'Nombre visible.',
    descripcion                  VARCHAR(500) NULL COMMENT 'Responsabilidades.',
    es_sistema                   BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Predefinido; no se puede borrar.',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_ident_rol_codigo (codigo),
    CONSTRAINT ck_ident_rol_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Roles de §8 de requisitos; se pueden crear más.';

CREATE TABLE IF NOT EXISTS ident_permiso (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(100) NOT NULL COMMENT 'pedidos.consultar, docs.eliminar...',
    modulo                       VARCHAR(64) NOT NULL COMMENT 'Módulo que lo declara.',
    descripcion                  VARCHAR(255) NULL COMMENT 'Qué permite.',
    sensible                     BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Afecta a datos sensibles (RR. HH., DNI, pagos).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_ident_permiso_codigo (codigo)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Permisos con formato modulo.accion que declara cada módulo (ADR-0005).';

CREATE TABLE IF NOT EXISTS ident_rol_permiso (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    rol_id                       BIGINT UNSIGNED NOT NULL COMMENT 'Rol.',
    permiso_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Permiso.',
    departamento_id              BIGINT UNSIGNED NULL COMMENT 'A quién se concede: titulares del rol en ese departamento; nulo = cualquiera.',
    ambito                       ENUM('propio','todos') NOT NULL DEFAULT 'propio' COMMENT 'Sobre qué datos vale: los del departamento del rol o los de todos (RN-24, PI-68).',
    departamento_clave           BIGINT UNSIGNED AS (COALESCE(departamento_id,0)) PERSISTENT,
    concedido_por                BIGINT UNSIGNED NULL COMMENT 'Concesión manual (RN-17).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_ident_rol_permiso_1 (rol_id, permiso_id, departamento_clave),
    CONSTRAINT fk_ident_rol_permiso_rol_id FOREIGN KEY (rol_id) REFERENCES ident_rol (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_ident_rol_permiso_permiso_id FOREIGN KEY (permiso_id) REFERENCES ident_permiso (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_ident_rol_permiso_departamento_id FOREIGN KEY (departamento_id) REFERENCES ident_departamento (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_ident_rol_permiso_concedido_por FOREIGN KEY (concedido_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Permisos de cada rol, opcionalmente limitados a un departamento (matriz provisional §8; PI-67 parcial).';

CREATE TABLE IF NOT EXISTS ident_sesion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    usuario_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Titular.',
    tipo                         ENUM('web','aplicacion') NOT NULL COMMENT 'Origen de la sesión.',
    token_hash                   CHAR(64) NOT NULL COMMENT 'SHA-256 del token; nunca en claro.',
    token_anterior_hash          CHAR(64) NULL COMMENT 'Detecta la reutilización al rotar el token de la app.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Inicio (UTC).',
    ultimo_uso_en                DATETIME(3) NULL COMMENT 'Último uso.',
    expira_en                    DATETIME(3) NOT NULL COMMENT 'Caducidad.',
    revocada_en                  DATETIME(3) NULL COMMENT 'Cierre o revocación.',
    ip                           VARCHAR(45) NULL COMMENT 'Dirección de origen.',
    agente                       VARCHAR(255) NULL COMMENT 'Navegador o aplicación.',
    equipo_hash                  CHAR(64) NULL COMMENT 'SHA-256 del identificador al azar del equipo; nunca en claro (RF-151, RF-152).',
    PRIMARY KEY (id),
    UNIQUE KEY uk_ident_sesion_token_hash (token_hash),
    KEY ix_ident_sesion_1 (usuario_id, revocada_en),
    KEY ix_ident_sesion_2 (expira_en),
    CONSTRAINT fk_ident_sesion_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Sesiones abiertas (ADR-0009). El token es opaco y solo se guarda su huella.';

CREATE TABLE IF NOT EXISTS ident_usuario_rol (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    usuario_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Titular.',
    rol_id                       BIGINT UNSIGNED NOT NULL COMMENT 'Rol.',
    departamento_id              BIGINT UNSIGNED NULL COMMENT 'Ámbito.',
    desde                        DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Inicio de vigencia.',
    hasta                        DATE NULL COMMENT 'Fin de vigencia; nulo si vigente.',
    concedido_por                BIGINT UNSIGNED NULL COMMENT 'Quién lo concedió.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_ident_usuario_rol_1 (usuario_id, rol_id),
    CONSTRAINT fk_ident_usuario_rol_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_ident_usuario_rol_rol_id FOREIGN KEY (rol_id) REFERENCES ident_rol (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_ident_usuario_rol_departamento_id FOREIGN KEY (departamento_id) REFERENCES ident_departamento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_ident_usuario_rol_concedido_por FOREIGN KEY (concedido_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_ident_usuario_rol_1 CHECK (hasta IS NULL OR hasta >= desde)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Roles de cada usuario, por departamento y con vigencia.';


-- Roles de la sección 8 de requisitos (matriz de permisos provisional: PI-67 parcial)
INSERT INTO ident_rol (codigo, nombre, descripcion, es_sistema) VALUES
 ('SUPERADMIN', 'Superadministrador', 'Administración general del sistema.', TRUE),
 ('ADMIN', 'Administrador', 'Gestión del sistema, permisos y colaboradores.', TRUE),
 ('ADMINISTRATIVO', 'Administrativo', 'Información, documentos, clientes y facturas.', TRUE),
 ('LOGISTICA', 'Empleado de logística', 'Pedidos, paquetes y operaciones logísticas.', TRUE),
 ('ALMACEN', 'Empleado de almacén', 'Inventario, entradas y salidas.', TRUE),
 ('REPARTIDOR', 'Repartidor', 'Entregas, recogidas, rutas y confirmaciones.', TRUE),
 ('CLIENTE', 'Cliente registrado', 'Envíos, historial, facturas y devoluciones.', TRUE),
 ('COMERCIO', 'Comercio colaborador', 'Gestión de paquetes en puntos físicos de recogida.', TRUE),
 ('COMPRAS', 'Empleado de compras', 'Artículos, proveedores y compras.', TRUE),
 ('VENTAS', 'Empleado de ventas', 'Clientes y pedidos comerciales.', TRUE),
 ('CONTABILIDAD', 'Empleado de contabilidad', 'Facturación, albaranes y operaciones económicas.', TRUE),
 ('JEFE_DEPTO', 'Jefe de departamento', 'Acceso transversal a documentos de otros departamentos (RN-24).', TRUE);
-- El cliente no registrado no tiene cuenta: consulta el seguimiento con el número del pedido (envios_orden.pedido_codigo, RF-26, PI-70/71).

INSERT INTO ident_departamento (codigo, nombre) VALUES
 ('ADM', 'Administración'), ('COMP', 'Compras'), ('VENT', 'Ventas'),
 ('CONT', 'Contabilidad'), ('LOG', 'Logística'), ('ALM', 'Almacén');
-- Recursos humanos no es un departamento: queda dentro de administración (P-18, §8.1).
