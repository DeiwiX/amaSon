-- amaSón · esquema completo (borrador) · MariaDB 10.11
SET NAMES utf8mb4;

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

CREATE TABLE IF NOT EXISTS nucleo_contenido_texto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    clave                        VARCHAR(150) NOT NULL COMMENT 'Clave estable que usa el código: pantalla.elemento, p. ej. acceso.boton_entrar.',
    idioma                       VARCHAR(10) NOT NULL DEFAULT 'es' COMMENT 'Código de idioma (BCP 47). En la primera versión solo ''es'' (PI-113).',
    pantalla                     VARCHAR(100) NOT NULL COMMENT 'Pantalla o funcionalidad donde aparece (acceso, correo.bandeja...); agrupa los contenidos en el gestor y en el manual.',
    valor                        TEXT NOT NULL COMMENT 'Texto que se muestra. Puede llevar marcadores {nombre} que el código sustituye.',
    formato                      ENUM('plano','markdown') NOT NULL DEFAULT 'plano' COMMENT 'Plano o con formato sencillo (negrita, enlaces, listas).',
    longitud_max                 SMALLINT UNSIGNED NULL COMMENT 'Longitud máxima que admite la pantalla sin descuadrarse; nulo = sin límite.',
    descripcion                  VARCHAR(500) NULL COMMENT 'Dónde aparece y para qué sirve; ayuda a quien lo edita.',
    version                      INT UNSIGNED NOT NULL DEFAULT 1 COMMENT 'Versión vigente; la anterior queda en nucleo_contenido_version (RNF-08).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_nucleo_contenido_texto_1 (clave, idioma),
    KEY ix_nucleo_contenido_texto_1 (pantalla, idioma)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Textos que muestra la aplicación (títulos, menús, botones, etiquetas, ayudas, avisos), por clave e idioma. Se cambian sin tocar código (RF-139); alcance según PI-116.';

CREATE TABLE IF NOT EXISTS nucleo_contenido_imagen (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    clave                        VARCHAR(150) NOT NULL COMMENT 'Clave estable que usa el código: pantalla.elemento, p. ej. comun.logotipo.',
    idioma                       VARCHAR(10) NOT NULL DEFAULT 'es' COMMENT 'Idioma de la imagen si lleva texto; ''es'' en la primera versión (PI-113).',
    pantalla                     VARCHAR(100) NOT NULL COMMENT 'Pantalla o funcionalidad donde aparece.',
    datos                        MEDIUMBLOB NOT NULL COMMENT 'Contenido binario de la imagen.',
    tipo_mime                    ENUM('image/png','image/jpeg','image/webp','image/svg+xml') NOT NULL COMMENT 'Formato.',
    tamano_bytes                 INT UNSIGNED NOT NULL COMMENT 'Tamaño; máximo según el parámetro contenidos.imagen_max_bytes.',
    ancho                        SMALLINT UNSIGNED NULL COMMENT 'Ancho en píxeles (nulo en SVG).',
    alto                         SMALLINT UNSIGNED NULL COMMENT 'Alto en píxeles (nulo en SVG).',
    huella                       CHAR(64) NOT NULL COMMENT 'SHA-256 de datos: la aplicación la usa para guardar la imagen en caché y no descargarla de nuevo (RNF-03).',
    texto_alternativo            VARCHAR(255) NOT NULL COMMENT 'Descripción para lectores de pantalla y si la imagen no carga.',
    descripcion                  VARCHAR(500) NULL COMMENT 'Dónde aparece y medidas recomendadas.',
    version                      INT UNSIGNED NOT NULL DEFAULT 1 COMMENT 'Versión vigente; la anterior queda en nucleo_contenido_version (RNF-08).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_nucleo_contenido_imagen_1 (clave, idioma),
    KEY ix_nucleo_contenido_imagen_1 (pantalla, idioma),
    CONSTRAINT ck_nucleo_contenido_imagen_1 CHECK (tamano_bytes > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Imágenes que muestra la aplicación (logotipos, iconos, ilustraciones, fondos), guardadas en la propia base de datos por petición del Product Owner (RF-139). Distinto de los documentos de negocio, que van en MinIO (docs).';

CREATE TABLE IF NOT EXISTS nucleo_contenido_version (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    tipo                         ENUM('texto','imagen') NOT NULL COMMENT 'Qué clase de contenido.',
    clave                        VARCHAR(150) NOT NULL COMMENT 'Clave del contenido.',
    idioma                       VARCHAR(10) NOT NULL COMMENT 'Idioma.',
    version                      INT UNSIGNED NOT NULL COMMENT 'Número de la versión guardada.',
    valor                        TEXT NULL COMMENT 'Texto de esa versión (tipo texto).',
    datos                        MEDIUMBLOB NULL COMMENT 'Imagen de esa versión (tipo imagen).',
    tipo_mime                    VARCHAR(40) NULL COMMENT 'Formato de la imagen.',
    huella                       CHAR(64) NULL COMMENT 'SHA-256 de la imagen.',
    texto_alternativo            VARCHAR(255) NULL COMMENT 'Texto alternativo de esa versión.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo dejó de estar vigente (UTC).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Quién la sustituyó. Sin FK, como en nucleo_auditoria.',
    motivo                       VARCHAR(255) NULL COMMENT 'Comentario opcional del cambio.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_nucleo_contenido_version_1 (tipo, clave, idioma, version),
    CONSTRAINT ck_nucleo_contenido_version_1 CHECK ((tipo = 'texto' AND valor IS NOT NULL) OR (tipo = 'imagen' AND datos IS NOT NULL))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Historial de cada texto e imagen: guarda la versión que se sustituye para poder consultarla y recuperarla (RF-140, RNF-08). Solo inserción.';

CREATE TABLE IF NOT EXISTS nucleo_modulo (
    codigo                       VARCHAR(64) NOT NULL,
    nombre                       VARCHAR(128) NOT NULL,
    version                      VARCHAR(32) NOT NULL,
    activo                       BOOLEAN NOT NULL DEFAULT FALSE,
    actualizado                  DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    PRIMARY KEY (codigo)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Módulos del monolito y su versión; la aplicación activa o no cada uno (ADR-0005, PR #4). La columna actualizado se pone sola al cambiar la fila (ON UPDATE).';


-- Parámetros iniciales (valores de los PI respondidos; se cambian sin tocar código, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('auditoria.retencion_dias', '365', 'entero', 'Días que se conserva la auditoría (decisión D-07).'),
 ('moneda.defecto', 'EUR', 'texto', 'Moneda por defecto (ADR-0007, RNF-16).'),
 ('contenidos.idioma_defecto', 'es', 'texto', 'Idioma de los textos e imágenes de la aplicación (RF-139, PI-113).'),
 ('contenidos.imagen_max_bytes', '2097152', 'entero', 'Tamaño máximo de una imagen de la aplicación: 2 MB (RF-139). Provisional.');

-- Ejemplo de textos de la pantalla de acceso (RF-139). Cada módulo siembra los suyos en su
-- migración; las imágenes (logotipo, ilustraciones) las carga el servidor al instalarse.
INSERT INTO nucleo_contenido_texto (clave, pantalla, valor, longitud_max, descripcion) VALUES
 ('acceso.titulo', 'acceso', 'Entrar en amaSón', 40, 'Título de la pantalla de acceso.'),
 ('acceso.campo_usuario', 'acceso', 'Correo corporativo', 40, 'Etiqueta del campo de usuario.'),
 ('acceso.campo_clave', 'acceso', 'Contraseña', 40, 'Etiqueta del campo de contraseña.'),
 ('acceso.boton_entrar', 'acceso', 'Entrar', 20, 'Botón para iniciar sesión.'),
 ('acceso.error_credenciales', 'acceso', 'El usuario o la contraseña no son correctos.', 120, 'Aviso cuando falla el acceso.'),
 ('comun.cargando', 'comun', 'Cargando…', 30, 'Aviso mientras se cargan datos, en cualquier pantalla.');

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

-- Módulo docs: Gestión documental
-- Depende de: ident
-- Carpetas, documentos y versiones; ficheros en MinIO/S3.

CREATE TABLE IF NOT EXISTS docs_carpeta (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Nombre.',
    carpeta_padre_id             BIGINT UNSIGNED NULL COMMENT 'Nulo en la raíz.',
    padre_clave                  BIGINT UNSIGNED AS (COALESCE(carpeta_padre_id,0)) PERSISTENT,
    departamento_id              BIGINT UNSIGNED NULL COMMENT 'Departamento propietario (permisos).',
    zona                         ENUM('clientes','cliente','privada','publica','facturas') NULL COMMENT 'Carpeta de las zonas de clientes (RF-150): la raíz, la del cliente, sus partes privada y pública y la de sus facturas.',
    cliente_id                   BIGINT UNSIGNED NULL COMMENT 'Ficha de cliente (terceros) de la zona; sin FK porque terceros depende de docs.',
    estado                       ENUM('activa','papelera') NOT NULL DEFAULT 'activa' COMMENT 'Papelera 1 semana (PI-93).',
    en_papelera_desde            DATETIME(3) NULL COMMENT 'Para purgar al cumplir el plazo.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_docs_carpeta_1 (padre_clave, nombre),
    UNIQUE KEY uk_docs_carpeta_2 (cliente_id, zona),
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

CREATE TABLE IF NOT EXISTS docs_privilegio (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    carpeta_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Rama a la que se da el privilegio; se hereda hacia abajo (RF-149).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Usuario al que se da (o rol_id).',
    rol_id                       BIGINT UNSIGNED NULL COMMENT 'Rol al que se da (o usuario_id).',
    departamento_id              BIGINT UNSIGNED NULL COMMENT 'Con rol: solo quien tiene el rol en ese departamento; nulo, en cualquiera.',
    nivel                        ENUM('oculto','leer','escribir','gestionar') NOT NULL COMMENT 'Oculto no ve la rama; gestionar concede privilegios (RF-149).',
    destinatario_clave           VARCHAR(80) AS (IF(usuario_id IS NOT NULL, CONCAT('u:', usuario_id), CONCAT('r:', rol_id, ':', COALESCE(departamento_id, 0)))) PERSISTENT,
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


-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('docs.papelera_dias', '7', 'entero', 'Días en la papelera antes del borrado definitivo (PI-93).');

-- Módulo notif: Notificaciones
-- Depende de: ident
-- Avisos del propio ERP a usuarios y a destinos externos.

CREATE TABLE IF NOT EXISTS notif_notificacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Destinatario con cuenta.',
    destino_externo              VARCHAR(254) NULL COMMENT 'Correo de quien no tiene cuenta (cliente no registrado).',
    canal                        ENUM('app','correo') NOT NULL DEFAULT 'app' COMMENT 'Por dónde se entrega.',
    evento                       VARCHAR(64) NOT NULL COMMENT 'envios.estado_cambiado, reparto.cambio_ruta...',
    prioridad                    ENUM('normal','critica') NOT NULL DEFAULT 'normal' COMMENT 'Las críticas van en tiempo real (RNF-12).',
    titulo                       VARCHAR(200) NOT NULL COMMENT 'Resumen.',
    cuerpo                       TEXT NULL COMMENT 'Detalle.',
    entidad                      VARCHAR(64) NULL COMMENT 'Registro relacionado.',
    entidad_id                   BIGINT UNSIGNED NULL COMMENT 'Su identificador.',
    requiere_confirmacion        BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Cancelaciones y cambios de ruta (PI-107).',
    enviada_en                   DATETIME(3) NULL COMMENT 'Entrega.',
    leida_en                     DATETIME(3) NULL COMMENT 'Lectura.',
    confirmada_en                DATETIME(3) NULL COMMENT 'Confirmación explícita.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_notif_notificacion_1 (usuario_id, leida_en),
    KEY ix_notif_notificacion_2 (entidad, entidad_id),
    CONSTRAINT fk_notif_notificacion_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_notif_notificacion_1 CHECK (usuario_id IS NOT NULL OR destino_externo IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Avisos del propio ERP (PI-77): cambios de estado, cancelaciones en reparto, cambios de ruta, alertas, impagos...';

CREATE TABLE IF NOT EXISTS notif_correo (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    notificacion_id              BIGINT UNSIGNED NOT NULL COMMENT 'Aviso que se envía también por correo.',
    destino                      VARCHAR(254) NOT NULL COMMENT 'Dirección del cliente (su nombre de acceso) al encolarlo.',
    adjunto_nombre               VARCHAR(200) NULL COMMENT 'Nombre del fichero adjunto (la factura en PDF).',
    adjunto_tipo                 VARCHAR(100) NULL COMMENT 'Tipo MIME del adjunto.',
    adjunto                      MEDIUMBLOB NULL COMMENT 'Contenido del adjunto, tal como se envió.',
    estado                       ENUM('pendiente','enviado','error') NOT NULL DEFAULT 'pendiente' COMMENT 'Situación.',
    intentos                     SMALLINT NOT NULL DEFAULT 0 COMMENT 'Intentos hechos.',
    proximo_intento              DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo se vuelve a intentar.',
    ultimo_error                 VARCHAR(500) NULL COMMENT 'Respuesta del servidor SMTP en el último fallo.',
    enviado_en                   DATETIME(3) NULL COMMENT 'Cuándo lo aceptó el servidor SMTP.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_notif_correo_notificacion_id (notificacion_id),
    KEY ix_notif_correo_1 (estado, proximo_intento),
    CONSTRAINT fk_notif_correo_notificacion_id FOREIGN KEY (notificacion_id) REFERENCES notif_notificacion (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT ck_notif_correo_1 CHECK ((adjunto IS NULL) = (adjunto_nombre IS NULL))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cola de envío por correo real de los avisos a clientes dados de alta: confirmación de compra con su factura y cambios de estado del envío. Sale por la cuenta de Gmail del correo con el exterior y se reintenta hasta que sale (RNF-08). Ampliación de PI-86 y RN-20 decidida por el Product Owner el 17 dic 2026.';

-- Módulo terceros: Clientes, proveedores y direcciones
-- Depende de: ident, docs
-- Terceros con los que trabaja amaSón y sus solicitudes de alta.

CREATE TABLE IF NOT EXISTS terceros_direccion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    linea1                       VARCHAR(150) NOT NULL COMMENT 'Calle y número.',
    linea2                       VARCHAR(150) NULL COMMENT 'Piso, puerta...',
    codigo_postal                VARCHAR(10) NOT NULL COMMENT '5 dígitos en España (PI-97).',
    localidad                    VARCHAR(100) NOT NULL COMMENT 'Localidad.',
    provincia                    VARCHAR(100) NOT NULL COMMENT 'Provincia.',
    pais                         CHAR(2) NOT NULL DEFAULT 'ES' COMMENT 'ISO 3166-1.',
    latitud                      DECIMAL(9,6) NULL COMMENT 'Para rutas y mapa.',
    longitud                     DECIMAL(9,6) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    CONSTRAINT ck_terceros_direccion_1 CHECK (pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$')
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Direcciones postales reutilizables.';

CREATE TABLE IF NOT EXISTS terceros_solicitud (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    origen                       ENUM('correo','alta') NOT NULL DEFAULT 'correo' COMMENT 'Correo de un no registrado o solicitud de alta directa.',
    tipo                         ENUM('cliente','proveedor','punto_recogida') NULL COMMENT 'Qué se concede; se fija al clasificar o resolver.',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Nombre o razón social del remitente.',
    documento_fiscal             VARCHAR(15) NULL COMMENT 'DNI, NIE o CIF.',
    cuenta_clave_hash            VARCHAR(255) NULL COMMENT 'Hash Argon2id de la contraseña elegida al pedir el alta como cliente; se borra al resolver (PI-68).',
    email                        VARCHAR(254) NOT NULL COMMENT 'Correo del remitente.',
    telefono                     VARCHAR(20) NULL COMMENT 'Contacto.',
    destinatario_usuario_id      BIGINT UNSIGNED NULL COMMENT 'Trabajador al que escribió.',
    destinatario_email           VARCHAR(254) NULL COMMENT 'Buzón al que escribió.',
    asunto                       VARCHAR(255) NULL COMMENT 'Asunto del correo recibido.',
    texto                        TEXT NULL COMMENT 'Texto del correo recibido.',
    direccion_id                 BIGINT UNSIGNED NULL COMMENT 'Obligatoria para puntos de recogida.',
    datos                        LONGTEXT NULL COMMENT 'Resto de datos aportados, p. ej. reseñas del comercio (PI-41).' CHECK (datos IS NULL OR JSON_VALID(datos)),
    estado                       ENUM('pendiente','aprobada','rechazada') NOT NULL DEFAULT 'pendiente' COMMENT 'Situación.',
    pendiente_clave              VARCHAR(254) AS (IF(estado = 'pendiente', email, NULL)) PERSISTENT,
    motivo_resolucion            VARCHAR(500) NULL COMMENT 'Criterio aplicado (PI-42).',
    revisada_por                 BIGINT UNSIGNED NULL COMMENT 'Revisor.',
    revisada_en                  DATETIME(3) NULL COMMENT 'Fecha de revisión.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_terceros_solicitud_1 (pendiente_clave),
    KEY ix_terceros_solicitud_1 (estado, tipo),
    CONSTRAINT fk_terceros_solicitud_destinatario_usuario_id FOREIGN KEY (destinatario_usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_terceros_solicitud_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_terceros_solicitud_revisada_por FOREIGN KEY (revisada_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_terceros_solicitud_1 CHECK (tipo <> 'punto_recogida' OR direccion_id IS NOT NULL),
    CONSTRAINT ck_terceros_solicitud_2 CHECK (estado <> 'aprobada' OR tipo IS NOT NULL),
    CONSTRAINT ck_terceros_solicitud_3 CHECK (estado = 'pendiente' OR revisada_en IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cola única de solicitudes de colaboración: el correo de un remitente no registrado (formulario público «Escribir a amaSón», PI-86) y las solicitudes de alta de clientes, proveedores y comercios. Las resuelve administración, jefatura o superadministrador.';

CREATE TABLE IF NOT EXISTS terceros_solicitud_mensaje (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    solicitud_id                 BIGINT UNSIGNED NOT NULL COMMENT 'Solicitud.',
    autor                        ENUM('solicitante','amason') NOT NULL COMMENT 'Quién escribe.',
    autor_usuario_id             BIGINT UNSIGNED NULL COMMENT 'Trabajador que responde.',
    texto                        TEXT NOT NULL COMMENT 'Mensaje.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo (UTC).',
    PRIMARY KEY (id),
    KEY ix_terceros_solicitud_mensaje_1 (solicitud_id, momento),
    CONSTRAINT fk_terceros_solicitud_mensaje_solicitud_id FOREIGN KEY (solicitud_id) REFERENCES terceros_solicitud (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_terceros_solicitud_mensaje_autor_usuario_id FOREIGN KEY (autor_usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_terceros_solicitud_mensaje_1 CHECK (autor = 'solicitante' OR autor_usuario_id IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Conversación dentro de una solicitud: quien la resuelve puede responder al solicitante (RF-98, PI-89). El aviso del resultado sale por notif_notificacion con destino externo.';

CREATE TABLE IF NOT EXISTS terceros_cliente (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'CLI-000123 (PI-97).',
    tipo                         ENUM('particular','empresa') NOT NULL COMMENT 'Clase de cliente.',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Nombre o razón social.',
    apellidos                    VARCHAR(150) NULL COMMENT 'Solo particulares.',
    documento_fiscal             VARCHAR(15) NOT NULL COMMENT 'DNI, NIE o CIF, sin duplicados (PI-97).',
    email                        VARCHAR(254) NOT NULL COMMENT 'Sin duplicados (PI-97).',
    telefono                     VARCHAR(20) NOT NULL COMMENT '9 dígitos o con prefijo internacional.',
    foto_documento_id            BIGINT UNSIGNED NULL COMMENT 'Foto de perfil (PI-02).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Cuenta, si está registrado.',
    solicitud_id                 BIGINT UNSIGNED NULL COMMENT 'Solicitud de la que procede (RF-98).',
    es_comercial                 BOOLEAN NOT NULL DEFAULT TRUE COMMENT 'Compra en la distribución.',
    es_logistico                 BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Contrata envíos.',
    periodo_facturacion          ENUM('por_envio','mensual','bimestral','trimestral') NOT NULL DEFAULT 'por_envio' COMMENT 'Máximo 3 meses (RN-23, PI-103).',
    vencimiento_dias             SMALLINT UNSIGNED NOT NULL DEFAULT 30 COMMENT 'Días desde la factura (PI-103).',
    modalidad_pago               ENUM('efectivo','tarjeta','plazos','acumulado') NOT NULL DEFAULT 'tarjeta' COMMENT 'Modalidad habitual (RF-124).',
    dia_cobro                    TINYINT UNSIGNED NULL COMMENT 'Para cobro acumulado (RN-12).',
    acumulado_autorizado_por     BIGINT UNSIGNED NULL COMMENT 'Quién autorizó el cobro acumulado (PI-63, PI-64).',
    codigo_origen                VARCHAR(40) NULL COMMENT 'Identificador en el sistema antiguo (RF-06).',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_terceros_cliente_codigo (codigo),
    UNIQUE KEY uk_terceros_cliente_documento_fiscal (documento_fiscal),
    UNIQUE KEY uk_terceros_cliente_email (email),
    UNIQUE KEY uk_terceros_cliente_usuario_id (usuario_id),
    CONSTRAINT fk_terceros_cliente_foto_documento_id FOREIGN KEY (foto_documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_terceros_cliente_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_terceros_cliente_solicitud_id FOREIGN KEY (solicitud_id) REFERENCES terceros_solicitud (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_terceros_cliente_acumulado_autorizado_por FOREIGN KEY (acumulado_autorizado_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_terceros_cliente_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL),
    CONSTRAINT ck_terceros_cliente_1 CHECK (modalidad_pago <> 'acumulado' OR (dia_cobro BETWEEN 1 AND 31 AND acumulado_autorizado_por IS NOT NULL)),
    CONSTRAINT ck_terceros_cliente_2 CHECK (tipo = 'particular' OR apellidos IS NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Ficha del cliente (PI-02, PI-97).';

CREATE TABLE IF NOT EXISTS terceros_cliente_direccion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    cliente_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Cliente.',
    direccion_id                 BIGINT UNSIGNED NOT NULL COMMENT 'Dirección.',
    tipo                         ENUM('facturacion','envio','recogida') NOT NULL COMMENT 'Uso.',
    predeterminada               BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Predeterminada para ese uso.',
    predeterminada_clave         BIGINT UNSIGNED AS (IF(predeterminada, cliente_id, NULL)) PERSISTENT,
    PRIMARY KEY (id),
    UNIQUE KEY uk_terceros_cliente_direccion_1 (cliente_id, direccion_id, tipo),
    UNIQUE KEY uk_terceros_cliente_direccion_2 (predeterminada_clave, tipo),
    CONSTRAINT fk_terceros_cliente_direccion_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_terceros_cliente_direccion_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Direcciones de cada cliente.';

CREATE TABLE IF NOT EXISTS terceros_proveedor (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'PRV-000045 (PI-97).',
    razon_social                 VARCHAR(150) NOT NULL COMMENT 'Nombre.',
    documento_fiscal             VARCHAR(15) NOT NULL COMMENT 'CIF.',
    email                        VARCHAR(254) NOT NULL COMMENT 'Contacto.',
    telefono                     VARCHAR(20) NOT NULL COMMENT 'Contacto.',
    direccion_id                 BIGINT UNSIGNED NOT NULL COMMENT 'Domicilio.',
    condiciones                  TEXT NULL COMMENT 'Condiciones comerciales.',
    solicitud_id                 BIGINT UNSIGNED NULL COMMENT 'Solicitud de la que procede.',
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
    UNIQUE KEY uk_terceros_proveedor_codigo (codigo),
    UNIQUE KEY uk_terceros_proveedor_documento_fiscal (documento_fiscal),
    UNIQUE KEY uk_terceros_proveedor_email (email),
    CONSTRAINT fk_terceros_proveedor_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_terceros_proveedor_solicitud_id FOREIGN KEY (solicitud_id) REFERENCES terceros_solicitud (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_terceros_proveedor_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Ficha del proveedor (dropshipping).';

CREATE TABLE IF NOT EXISTS terceros_contacto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    cliente_id                   BIGINT UNSIGNED NULL COMMENT 'De un cliente...',
    proveedor_id                 BIGINT UNSIGNED NULL COMMENT '...o de un proveedor.',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Nombre.',
    cargo                        VARCHAR(80) NULL,
    email                        VARCHAR(254) NULL,
    telefono                     VARCHAR(20) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    CONSTRAINT fk_terceros_contacto_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_terceros_contacto_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT ck_terceros_contacto_1 CHECK ((cliente_id IS NULL) <> (proveedor_id IS NULL))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Personas de contacto de clientes y proveedores.';

-- Módulo rrhh: Empleados
-- Depende de: ident, terceros, docs
-- Ficha del empleado, horarios y ausencias (PI-101).

CREATE TABLE IF NOT EXISTS rrhh_empleado (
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

CREATE TABLE IF NOT EXISTS rrhh_horario (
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

CREATE TABLE IF NOT EXISTS rrhh_ausencia (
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

CREATE TABLE IF NOT EXISTS rrhh_documento (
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

-- Módulo correo: Correo corporativo
-- Depende de: ident, docs, terceros, puntos
-- Correo interno y externo simulado (PI-86); también es la mensajería interna (RF-100).

CREATE TABLE IF NOT EXISTS correo_buzon (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    direccion                    VARCHAR(254) NOT NULL COMMENT 'Dirección del buzón.',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Titular...',
    departamento_id              BIGINT UNSIGNED NULL COMMENT '...o departamento.',
    estado                       ENUM('activo','suspendido','baja') NOT NULL DEFAULT 'activo' COMMENT 'Situación.',
    siguiente_uid                INT UNSIGNED NOT NULL DEFAULT 1 COMMENT '[PROPUESTA] Próximo UID IMAP del buzón (RNF-17).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_correo_buzon_direccion (direccion),
    CONSTRAINT fk_correo_buzon_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_correo_buzon_departamento_id FOREIGN KEY (departamento_id) REFERENCES ident_departamento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_correo_buzon_1 CHECK ((usuario_id IS NULL) <> (departamento_id IS NULL))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Buzones corporativos de cada trabajador o departamento. Todos escriben a trabajadores y a colaboradores validados (correo_v_colaborador); el correo de no registrados no se entrega: entra como solicitud (terceros_solicitud) (RF-95, RF-96, RN-19, RN-20).';

CREATE TABLE IF NOT EXISTS correo_contacto_confianza (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    email                        VARCHAR(254) NOT NULL COMMENT 'Dirección autorizada.',
    nombre                       VARCHAR(150) NULL,
    cliente_id                   BIGINT UNSIGNED NULL COMMENT 'Si corresponde a un cliente.',
    proveedor_id                 BIGINT UNSIGNED NULL COMMENT 'Si corresponde a un proveedor.',
    activo                       BOOLEAN NOT NULL DEFAULT TRUE,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_correo_contacto_confianza_email (email),
    CONSTRAINT fk_correo_contacto_confianza_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_correo_contacto_confianza_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Círculo de confianza: direcciones externas a las que se puede escribir, además de los colaboradores de alta (RF-96, RN-20).';

CREATE TABLE IF NOT EXISTS correo_mensaje (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    buzon_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Buzón.',
    sentido                      ENUM('entrante','saliente') NOT NULL COMMENT 'Dirección.',
    message_id                   VARCHAR(255) NOT NULL COMMENT 'Identificador estándar del correo.',
    hilo_id                      VARCHAR(255) NULL COMMENT 'Conversación.',
    asunto                       VARCHAR(998) NOT NULL DEFAULT '' COMMENT 'Asunto.',
    cuerpo                       MEDIUMTEXT NOT NULL COMMENT 'Contenido.',
    momento                      DATETIME(3) NOT NULL COMMENT 'Envío o recepción.',
    carpeta                      ENUM('entrada','enviados','borradores','spam','papelera','archivo') NOT NULL COMMENT 'Carpeta (PI-88).',
    puntuacion_spam              DECIMAL(5,2) NULL COMMENT 'Filtro (RF-99).',
    leido                        BOOLEAN NOT NULL DEFAULT FALSE,
    destacado                    BOOLEAN NOT NULL DEFAULT FALSE,
    uid_imap                     INT UNSIGNED NULL COMMENT '[PROPUESTA] UID para IMAP; cambia al moverlo de carpeta (RNF-17).',
    carpeta_anterior             ENUM('entrada','enviados','borradores','spam','archivo') NULL COMMENT '[PROPUESTA] Carpeta que ocupaba antes de ir a la papelera, para restaurarlo (QA-51).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_correo_mensaje_1 (buzon_id, message_id),
    KEY ix_correo_mensaje_1 (buzon_id, carpeta, momento),
    KEY ix_correo_mensaje_2 (hilo_id),
    CONSTRAINT fk_correo_mensaje_buzon_id FOREIGN KEY (buzon_id) REFERENCES correo_buzon (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Copia de un correo en un buzón (simulado, PI-86). Un mismo correo genera una fila por buzón.';

CREATE TABLE IF NOT EXISTS correo_participante (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    mensaje_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Correo.',
    tipo                         ENUM('de','para','cc','cco') NOT NULL COMMENT 'Papel.',
    email                        VARCHAR(254) NOT NULL COMMENT 'Dirección.',
    nombre                       VARCHAR(150) NULL,
    PRIMARY KEY (id),
    KEY ix_correo_participante_1 (email),
    CONSTRAINT fk_correo_participante_mensaje_id FOREIGN KEY (mensaje_id) REFERENCES correo_mensaje (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Remitente y destinatarios de cada correo.';

CREATE TABLE IF NOT EXISTS correo_adjunto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    mensaje_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Correo.',
    documento_id                 BIGINT UNSIGNED NOT NULL COMMENT 'Fichero.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_correo_adjunto_1 (mensaje_id, documento_id),
    CONSTRAINT fk_correo_adjunto_mensaje_id FOREIGN KEY (mensaje_id) REFERENCES correo_mensaje (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_correo_adjunto_documento_id FOREIGN KEY (documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Adjuntos, guardados en la gestión documental.';

CREATE TABLE IF NOT EXISTS correo_salida (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    mensaje_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Copia en «enviados» del remitente.',
    destinatarios                LONGTEXT NOT NULL COMMENT 'Direcciones de fuera a las que se envía.' CHECK (JSON_VALID(destinatarios)),
    estado                       ENUM('pendiente','enviado','error') NOT NULL DEFAULT 'pendiente' COMMENT 'Situación.',
    intentos                     SMALLINT NOT NULL DEFAULT 0 COMMENT 'Intentos hechos.',
    proximo_intento              DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo se vuelve a intentar.',
    ultimo_error                 VARCHAR(500) NULL COMMENT 'Respuesta del servidor SMTP en el último fallo.',
    enviado_en                   DATETIME(3) NULL COMMENT 'Cuándo lo aceptó el servidor SMTP.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_correo_salida_mensaje_id (mensaje_id),
    KEY ix_correo_salida_1 (estado, proximo_intento),
    CONSTRAINT fk_correo_salida_mensaje_id FOREIGN KEY (mensaje_id) REFERENCES correo_mensaje (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cola de envío por SMTP de los correos a direcciones de fuera (colaboradores validados y contactos de confianza): se reintenta hasta que sale, para no perder ninguno (RNF-08). [PROPUESTA] No estaba en el modelo: el envío real lo pidió el usuario el 14 dic 2026.';

CREATE TABLE IF NOT EXISTS correo_entrega (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    mensaje_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Copia en «enviados» del remitente.',
    destinatarios                LONGTEXT NOT NULL COMMENT 'Direcciones de dentro (trabajadores y buzones de departamento) a las que se entrega.' CHECK (JSON_VALID(destinatarios)),
    estado                       ENUM('pendiente','entregado','error') NOT NULL DEFAULT 'pendiente' COMMENT 'Situación.',
    intentos                     SMALLINT NOT NULL DEFAULT 0 COMMENT 'Intentos hechos.',
    proximo_intento              DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo se vuelve a intentar.',
    ultimo_error                 VARCHAR(500) NULL COMMENT 'Respuesta del servidor SMTP en el último fallo.',
    entregado_en                 DATETIME(3) NULL COMMENT 'Cuándo lo entregó el servidor SMTP propio.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_correo_entrega_mensaje_id (mensaje_id),
    KEY ix_correo_entrega_1 (estado, proximo_intento),
    CONSTRAINT fk_correo_entrega_mensaje_id FOREIGN KEY (mensaje_id) REFERENCES correo_mensaje (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cola de entrega por SMTP del correo entre trabajadores enviado desde la aplicación: el servidor SMTP propio deja la copia en cada buzón; se reintenta hasta entregarlo (RNF-17, RNF-08). Decisión del Product Owner del 16 dic 2026.';

CREATE TABLE IF NOT EXISTS correo_regla (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    buzon_id                     BIGINT UNSIGNED NULL COMMENT 'Nulo = regla global.',
    nombre                       VARCHAR(100) NOT NULL,
    condicion                    LONGTEXT NOT NULL COMMENT 'Remitente, dominio, asunto, palabras...' CHECK (JSON_VALID(condicion)),
    accion                       ENUM('a_spam','permitir','a_carpeta','marcar_leido','bloquear') NOT NULL COMMENT 'Qué hace.',
    prioridad                    SMALLINT NOT NULL DEFAULT 100 COMMENT 'Orden de aplicación.',
    activa                       BOOLEAN NOT NULL DEFAULT TRUE,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    CONSTRAINT fk_correo_regla_buzon_id FOREIGN KEY (buzon_id) REFERENCES correo_buzon (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Reglas de filtrado y antispam al estilo Gmail (PI-88): globales o de un buzón.';


-- Direcciones externas a las que se puede escribir y cuyo correo se entrega (RF-95, RF-96, RN-19, RN-20).
-- Colaborador (PI-114, definido por el usuario el 13 dic): empresa que usa los servicios de amaSón (cliente empresa),
-- que es punto de recogida o entrega (puntos_punto) o que vende sus productos a través de amaSón (proveedor), dada de alta.
CREATE OR REPLACE VIEW correo_v_colaborador AS
SELECT c.email AS email, 'cliente_empresa' AS clase, c.id AS referencia_id
  FROM terceros_cliente c WHERE c.tipo = 'empresa' AND c.estado = 'alta'
UNION ALL
SELECT p.email, 'proveedor', p.id FROM terceros_proveedor p WHERE p.estado = 'alta'
UNION ALL
SELECT pr.email, 'punto_recogida', pr.id FROM puntos_punto pr WHERE pr.estado = 'alta'
UNION ALL
SELECT k.email, 'contacto', k.id
  FROM terceros_contacto k
  LEFT JOIN terceros_cliente c ON c.id = k.cliente_id
  LEFT JOIN terceros_proveedor p ON p.id = k.proveedor_id
 WHERE k.email IS NOT NULL
   AND ((c.id IS NOT NULL AND c.tipo = 'empresa' AND c.estado = 'alta') OR (p.id IS NOT NULL AND p.estado = 'alta'))
UNION ALL
SELECT t.email, 'confianza', t.id FROM correo_contacto_confianza t WHERE t.activo;

-- Módulo catalogo: Catálogo
-- Depende de: terceros
-- Artículos, impuestos y proveedores de cada artículo.

CREATE TABLE IF NOT EXISTS catalogo_tipo_impuesto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'IVA21, IVA10, IVA4, EXENTO.',
    nombre                       VARCHAR(60) NOT NULL,
    porcentaje                   DECIMAL(5,2) NOT NULL COMMENT '21.00',
    vigente_desde                DATE NOT NULL,
    vigente_hasta                DATE NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_catalogo_tipo_impuesto_codigo (codigo),
    CONSTRAINT ck_catalogo_tipo_impuesto_1 CHECK (porcentaje >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Tipos de IVA: 21, 10, 4 % o exento (PI-104).';

CREATE TABLE IF NOT EXISTS catalogo_articulo (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'ART-000123 o SKU (PI-97).',
    ean                          VARCHAR(14) NULL COMMENT 'Código de barras.',
    nombre                       VARCHAR(150) NOT NULL,
    descripcion                  TEXT NULL,
    fabricante                   VARCHAR(100) NULL COMMENT 'PI-04.',
    precio_venta_cent            BIGINT NOT NULL COMMENT 'Precio actual sin IVA. Sus cambios quedan en nucleo_auditoria.',
    moneda                       CHAR(3) NOT NULL COMMENT 'ADR-0007.',
    tipo_impuesto_id             BIGINT UNSIGNED NOT NULL,
    peso_g                       INT UNSIGNED NULL COMMENT 'Tamaño y peso (PI-04), para tarifa y vehículo (RN-01).',
    largo_mm                     INT UNSIGNED NULL,
    ancho_mm                     INT UNSIGNED NULL,
    alto_mm                      INT UNSIGNED NULL,
    gestiona_stock               BOOLEAN NOT NULL DEFAULT TRUE COMMENT 'amaSón puede comprar stock propio (PI-16).',
    stock_minimo                 INT UNSIGNED NULL COMMENT 'Umbral de aviso; si es nulo se usa el parámetro (50 por defecto, PI-100).',
    origen_stock                 ENUM('almacen_propio','vendedor') NOT NULL DEFAULT 'almacen_propio' COMMENT 'De dónde sale la mercancía al venderla en el Marketplace (HU-21) [PROVISIONAL · PI-120].',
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
    UNIQUE KEY uk_catalogo_articulo_codigo (codigo),
    UNIQUE KEY uk_catalogo_articulo_ean (ean),
    CONSTRAINT fk_catalogo_articulo_tipo_impuesto_id FOREIGN KEY (tipo_impuesto_id) REFERENCES catalogo_tipo_impuesto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_catalogo_articulo_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL),
    CONSTRAINT ck_catalogo_articulo_1 CHECK (precio_venta_cent >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Ficha del artículo (PI-04, PI-97).';

CREATE TABLE IF NOT EXISTS catalogo_articulo_proveedor (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    proveedor_id                 BIGINT UNSIGNED NOT NULL,
    referencia_proveedor         VARCHAR(60) NULL,
    precio_compra_cent           BIGINT NOT NULL COMMENT 'Precio de compra sin IVA.',
    moneda                       CHAR(3) NOT NULL,
    plazo_entrega_dias           SMALLINT UNSIGNED NULL,
    preferente                   BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Proveedor al que se compra automáticamente.',
    preferente_clave             BIGINT UNSIGNED AS (IF(preferente, articulo_id, NULL)) PERSISTENT,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_catalogo_articulo_proveedor_1 (articulo_id, proveedor_id),
    UNIQUE KEY uk_catalogo_articulo_proveedor_2 (preferente_clave),
    CONSTRAINT fk_catalogo_articulo_proveedor_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_catalogo_articulo_proveedor_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_catalogo_articulo_proveedor_1 CHECK (precio_compra_cent >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Qué proveedores sirven cada artículo; uno es el preferente (PI-99).';

CREATE TABLE IF NOT EXISTS catalogo_articulo_imagen (
    articulo_id                  BIGINT UNSIGNED NOT NULL COMMENT 'Artículo al que pertenece la foto.',
    datos                        MEDIUMBLOB NOT NULL COMMENT 'Contenido binario de la imagen.',
    tipo_mime                    ENUM('image/png','image/jpeg','image/webp','image/svg+xml') NOT NULL COMMENT 'Formato, reconocido por el contenido.',
    tamano_bytes                 INT UNSIGNED NOT NULL COMMENT 'Tamaño; máximo según el parámetro contenidos.imagen_max_bytes.',
    ancho                        SMALLINT UNSIGNED NULL COMMENT 'Ancho en píxeles, si se conoce.',
    alto                         SMALLINT UNSIGNED NULL COMMENT 'Alto en píxeles, si se conoce.',
    huella                       CHAR(64) NOT NULL COMMENT 'SHA-256 de datos: la aplicación la usa para la caché (RNF-03).',
    texto_alternativo            VARCHAR(255) NOT NULL COMMENT 'Descripción para lectores de pantalla y si la imagen no carga.',
    actualizado_en               DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Último cambio (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario que la subió. Sin FK, como en la auditoría.',
    PRIMARY KEY (articulo_id),
    CONSTRAINT fk_catalogo_articulo_imagen_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Foto de cada artículo [PROPUESTA · RF-142].';


INSERT INTO catalogo_tipo_impuesto (codigo, nombre, porcentaje, vigente_desde) VALUES
 ('IVA21', 'IVA general', 21.00, '2012-09-01'),
 ('IVA10', 'IVA reducido', 10.00, '2012-09-01'),
 ('IVA4', 'IVA superreducido', 4.00, '1995-01-01'),
 ('EXENTO', 'Exento', 0.00, '1993-01-01');

-- Módulo almacen: Almacén e inventario
-- Depende de: catalogo, terceros, ident
-- Almacenes, ubicaciones, existencias y movimientos.

CREATE TABLE IF NOT EXISTS almacen_almacen (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    nombre                       VARCHAR(100) NOT NULL,
    direccion_id                 BIGINT UNSIGNED NOT NULL,
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_almacen_almacen_codigo (codigo),
    CONSTRAINT fk_almacen_almacen_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_almacen_almacen_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Almacenes; hoy uno, que es el centro logístico.';

CREATE TABLE IF NOT EXISTS almacen_ubicacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    codigo                       VARCHAR(30) NOT NULL COMMENT 'Pasillo-estante-hueco.',
    tipo                         ENUM('articulos','paquetes','devoluciones','cancelados','muelle') NOT NULL COMMENT 'Uso.',
    capacidad                    INT UNSIGNED NULL COMMENT 'Unidades o bultos.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_almacen_ubicacion_1 (almacen_id, codigo),
    CONSTRAINT fk_almacen_ubicacion_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Zonas y huecos del almacén (PI-17, PI-18: dentro de lo posible).';

CREATE TABLE IF NOT EXISTS almacen_existencia (
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Entera y >= 0 (PI-97).',
    cantidad_reservada           INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Comprometida en pedidos no servidos.',
    PRIMARY KEY (articulo_id, almacen_id),
    CONSTRAINT fk_almacen_existencia_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_existencia_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Existencias por artículo y almacén. Caché de los movimientos: solo la actualiza el servicio al registrar un movimiento.';

CREATE TABLE IF NOT EXISTS almacen_movimiento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    ubicacion_id                 BIGINT UNSIGNED NULL,
    tipo                         ENUM('entrada','salida','ajuste','devolucion','inventario','merma') NOT NULL,
    cantidad                     INT NOT NULL COMMENT 'Con signo; nunca 0.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    origen_tipo                  ENUM('compra','albaran','devolucion','inventario','manual','pedido') NOT NULL COMMENT 'Documento que lo origina; ''pedido'' al servir un pedido con reserva.',
    origen_id                    BIGINT UNSIGNED NULL COMMENT 'Línea de compra, línea de albarán o devolución. Sin FK: almacen no depende de compras, facturación ni envíos.',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Quién lo registró.',
    observaciones                VARCHAR(255) NULL,
    PRIMARY KEY (id),
    KEY ix_almacen_movimiento_1 (articulo_id, momento),
    KEY ix_almacen_movimiento_2 (origen_tipo, origen_id),
    CONSTRAINT fk_almacen_movimiento_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_movimiento_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_movimiento_ubicacion_id FOREIGN KEY (ubicacion_id) REFERENCES almacen_ubicacion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_movimiento_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_almacen_movimiento_1 CHECK (cantidad <> 0),
    CONSTRAINT ck_almacen_movimiento_2 CHECK (origen_tipo IN ('inventario','manual') OR origen_id IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Entradas, salidas y ajustes (PI-19, PI-22). Solo inserción.';

CREATE TABLE IF NOT EXISTS almacen_alerta_stock (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    cantidad                     INT NOT NULL COMMENT 'Existencias al saltar.',
    estado                       ENUM('abierta','atendida') NOT NULL DEFAULT 'abierta',
    abierta_clave                BIGINT UNSIGNED AS (IF(estado = 'abierta', articulo_id, NULL)) PERSISTENT,
    atendida_por                 BIGINT UNSIGNED NULL,
    atendida_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_almacen_alerta_stock_1 (abierta_clave, almacen_id),
    CONSTRAINT fk_almacen_alerta_stock_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_alerta_stock_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_alerta_stock_atendida_por FOREIGN KEY (atendida_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Avisos de existencias bajas a los departamentos correspondientes (RF-117, PI-100).';

CREATE TABLE IF NOT EXISTS almacen_reserva (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    pedido_id                    BIGINT UNSIGNED NOT NULL COMMENT 'Pedido comercial. Sin FK: almacen no depende de pedidos.',
    cantidad                     INT UNSIGNED NOT NULL COMMENT 'Unidades reservadas; mayor que cero.',
    estado                       ENUM('reservada','consumida','liberada','devuelta') NOT NULL DEFAULT 'reservada',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta de la reserva (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que la originó.',
    cerrado_en                   DATETIME(3) NULL COMMENT 'Cuándo se consumió o se liberó (UTC).',
    PRIMARY KEY (id),
    KEY ix_almacen_reserva_1 (pedido_id, estado),
    KEY ix_almacen_reserva_2 (articulo_id, almacen_id),
    CONSTRAINT fk_almacen_reserva_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_reserva_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_almacen_reserva_1 CHECK (cantidad > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Unidades comprometidas en pedidos no servidos (PROVISIONAL, PI-120). Nunca se borran filas.';


-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('stock.minimo_defecto', '50', 'entero', 'Umbral de stock por defecto (PI-100).');

-- Módulo pedidos: Pedidos comerciales
-- Depende de: terceros, catalogo, ident
-- Pedidos de venta y sus líneas.

CREATE TABLE IF NOT EXISTS pedidos_pedido (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'PED-2026-000123.',
    cliente_id                   BIGINT UNSIGNED NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Fecha del pedido.',
    canal                        ENUM('portal','telefono','correo','otro','marketplace') NOT NULL COMMENT 'PI-10; marketplace: compra en el escaparate (RF-143) [PROPUESTA · RL2].',
    estado                       ENUM('en_preparacion','preparado','enviado','en_reparto','recibido','problema','cancelado') NOT NULL DEFAULT 'en_preparacion' COMMENT 'PI-12 más cancelado (RF-74).',
    servicio                     ENUM('pendiente','parcial','completo') NOT NULL DEFAULT 'pendiente' COMMENT 'Entregas parciales (PI-102).',
    direccion_entrega_id         BIGINT UNSIGNED NULL,
    moneda                       CHAR(3) NOT NULL COMMENT 'Moneda de todas sus líneas.',
    observaciones                VARCHAR(1000) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_pedidos_pedido_codigo (codigo),
    KEY ix_pedidos_pedido_1 (cliente_id, momento),
    KEY ix_pedidos_pedido_2 (estado),
    CONSTRAINT fk_pedidos_pedido_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_pedidos_pedido_direccion_entrega_id FOREIGN KEY (direccion_entrega_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Pedido comercial (de venta). No es un envío ni una factura (RF-18, RN-22). Teléfono y correo se registran igual que los del portal (PI-10).';

CREATE TABLE IF NOT EXISTS pedidos_linea (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    pedido_id                    BIGINT UNSIGNED NOT NULL,
    linea                        SMALLINT UNSIGNED NOT NULL COMMENT 'Número de línea.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL,
    precio_unitario_cent         BIGINT NOT NULL COMMENT 'Copia del precio al pedir.',
    descuento_pct                DECIMAL(5,2) NOT NULL DEFAULT 0,
    tipo_impuesto_id             BIGINT UNSIGNED NOT NULL,
    porcentaje_impuesto          DECIMAL(5,2) NOT NULL COMMENT 'Copia del porcentaje al pedir.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_pedidos_linea_1 (pedido_id, linea),
    CONSTRAINT fk_pedidos_linea_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_pedidos_linea_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_pedidos_linea_tipo_impuesto_id FOREIGN KEY (tipo_impuesto_id) REFERENCES catalogo_tipo_impuesto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_pedidos_linea_1 CHECK (cantidad > 0),
    CONSTRAINT ck_pedidos_linea_2 CHECK (precio_unitario_cent >= 0),
    CONSTRAINT ck_pedidos_linea_3 CHECK (descuento_pct BETWEEN 0 AND 100)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Líneas del pedido: uno o varios artículos (RN-22).';

-- Módulo compras: Compras a proveedor
-- Depende de: catalogo, terceros, almacen, pedidos, docs, ident
-- Pedidos y facturas de proveedor y sus pagos (PI-99, PI-101).

CREATE TABLE IF NOT EXISTS compras_pedido (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    proveedor_id                 BIGINT UNSIGNED NOT NULL,
    pedido_venta_id              BIGINT UNSIGNED NULL COMMENT 'Pedido de cliente que lo origina.',
    almacen_destino_id           BIGINT UNSIGNED NOT NULL COMMENT 'El proveedor envía al centro logístico (PI-99).',
    fecha                        DATE NOT NULL,
    estado                       ENUM('borrador','enviado','confirmado','recibido_parcial','recibido','cancelado') NOT NULL DEFAULT 'borrador',
    moneda                       CHAR(3) NOT NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_compras_pedido_codigo (codigo),
    CONSTRAINT fk_compras_pedido_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_pedido_pedido_venta_id FOREIGN KEY (pedido_venta_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_pedido_almacen_destino_id FOREIGN KEY (almacen_destino_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Pedido a proveedor. Se genera solo al confirmar un pedido sin stock propio (PI-99) o a mano para comprar stock (PI-16).';

CREATE TABLE IF NOT EXISTS compras_linea (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    pedido_id                    BIGINT UNSIGNED NOT NULL,
    linea                        SMALLINT UNSIGNED NOT NULL,
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL,
    precio_unitario_cent         BIGINT NOT NULL,
    porcentaje_impuesto          DECIMAL(5,2) NOT NULL,
    cantidad_recibida            INT UNSIGNED NOT NULL DEFAULT 0,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_compras_linea_1 (pedido_id, linea),
    CONSTRAINT fk_compras_linea_pedido_id FOREIGN KEY (pedido_id) REFERENCES compras_pedido (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_linea_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_compras_linea_1 CHECK (cantidad > 0),
    CONSTRAINT ck_compras_linea_2 CHECK (cantidad_recibida <= cantidad)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Líneas del pedido a proveedor.';

CREATE TABLE IF NOT EXISTS compras_factura (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    proveedor_id                 BIGINT UNSIGNED NOT NULL,
    numero_proveedor             VARCHAR(40) NOT NULL COMMENT 'Número que pone el proveedor.',
    pedido_id                    BIGINT UNSIGNED NULL COMMENT 'Pedido que factura.',
    fecha                        DATE NOT NULL,
    vencimiento                  DATE NULL,
    moneda                       CHAR(3) NOT NULL,
    total_cent                   BIGINT NOT NULL COMMENT 'Total con IVA, tal como figura en la factura.',
    documento_id                 BIGINT UNSIGNED NULL COMMENT 'PDF recibido.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_compras_factura_1 (proveedor_id, numero_proveedor),
    CONSTRAINT fk_compras_factura_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_factura_pedido_id FOREIGN KEY (pedido_id) REFERENCES compras_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_factura_documento_id FOREIGN KEY (documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Factura recibida del proveedor (PI-99, PI-101).';

CREATE TABLE IF NOT EXISTS compras_factura_impuesto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    factura_id                   BIGINT UNSIGNED NOT NULL,
    porcentaje                   DECIMAL(5,2) NOT NULL,
    base_cent                    BIGINT NOT NULL,
    cuota_cent                   BIGINT NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_compras_factura_impuesto_1 (factura_id, porcentaje),
    CONSTRAINT fk_compras_factura_impuesto_factura_id FOREIGN KEY (factura_id) REFERENCES compras_factura (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Desglose de IVA soportado por tipo, para el resumen trimestral (PI-101).';

CREATE TABLE IF NOT EXISTS compras_pago (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    factura_id                   BIGINT UNSIGNED NOT NULL,
    fecha                        DATE NOT NULL,
    importe_cent                 BIGINT NOT NULL,
    moneda                       CHAR(3) NOT NULL,
    metodo                       ENUM('transferencia','tarjeta','efectivo','domiciliacion') NOT NULL,
    referencia                   VARCHAR(80) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    CONSTRAINT fk_compras_pago_factura_id FOREIGN KEY (factura_id) REFERENCES compras_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_compras_pago_1 CHECK (importe_cent > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Pagos a proveedores (PI-101).';


-- Resumen trimestral de IVA soportado (PI-101)
CREATE OR REPLACE VIEW compras_v_iva_trimestre AS
SELECT YEAR(f.fecha) AS anio, QUARTER(f.fecha) AS trimestre, f.moneda, i.porcentaje,
       SUM(i.base_cent) AS base_cent, SUM(i.cuota_cent) AS cuota_cent
FROM compras_factura f JOIN compras_factura_impuesto i ON i.factura_id = f.id
GROUP BY YEAR(f.fecha), QUARTER(f.fecha), f.moneda, i.porcentaje;

-- Módulo envios: Envíos y trazabilidad
-- Depende de: pedidos, terceros, puntos, almacen, ident, notif
-- Envíos, paquetes, trazabilidad, devoluciones, cancelaciones e incidencias.

CREATE TABLE IF NOT EXISTS envios_tipo_paquete (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    nombre                       VARCHAR(60) NOT NULL,
    peso_max_g                   INT UNSIGNED NULL,
    largo_max_mm                 INT UNSIGNED NULL,
    ancho_max_mm                 INT UNSIGNED NULL,
    alto_max_mm                  INT UNSIGNED NULL,
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_tipo_paquete_codigo (codigo),
    CONSTRAINT ck_envios_tipo_paquete_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Tipos de paquetería por tamaño y peso (RF-23, PI-15).';

CREATE TABLE IF NOT EXISTS envios_tarifa (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    tipo_paquete_id              BIGINT UNSIGNED NOT NULL,
    modalidad                    ENUM('domicilio','punto_recogida','devolucion') NOT NULL,
    peso_desde_g                 INT UNSIGNED NOT NULL DEFAULT 0,
    peso_hasta_g                 INT UNSIGNED NULL,
    precio_cent                  BIGINT NOT NULL,
    moneda                       CHAR(3) NOT NULL,
    vigente_desde                DATE NOT NULL,
    vigente_hasta                DATE NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    CONSTRAINT fk_envios_tarifa_tipo_paquete_id FOREIGN KEY (tipo_paquete_id) REFERENCES envios_tipo_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_tarifa_1 CHECK (precio_cent >= 0),
    CONSTRAINT ck_envios_tarifa_2 CHECK (peso_hasta_g IS NULL OR peso_hasta_g > peso_desde_g)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Tarifa fija personalizable por tipo, modalidad y tramo de peso (PI-15 parcial).';

CREATE TABLE IF NOT EXISTS envios_estado (
    codigo                       VARCHAR(30) NOT NULL COMMENT 'Los de envios_orden (PI-12, ADR-0023): recibida, en_preparacion, en_transito, en_reparto, entregada...',
    nombre                       VARCHAR(60) NOT NULL,
    orden                        SMALLINT UNSIGNED NOT NULL,
    es_final                     BOOLEAN NOT NULL DEFAULT FALSE,
    visible_cliente              BOOLEAN NOT NULL DEFAULT TRUE,
    PRIMARY KEY (codigo)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Estados de envíos y paquetes, con su visibilidad para el cliente no registrado (PI-70).';

CREATE TABLE IF NOT EXISTS envios_orden (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'ENV-2026-000123.',
    pedido_id                    BIGINT UNSIGNED NULL COMMENT 'Pedido comercial que la origina (RN-22); vacío en un envío directo.',
    pedido_codigo                VARCHAR(20) NOT NULL COMMENT 'Número del pedido, para el seguimiento público (RF-26, PI-71).',
    cliente_usuario_id           BIGINT UNSIGNED NULL COMMENT 'Cuenta del cliente a la que avisar (HU-20, PI-122).',
    origen                       ENUM('almacen_propio','vendedor','cliente') NOT NULL COMMENT 'Dónde está la mercancía (RL2 §5, PI-120); cliente en una devolución.',
    almacen_id                   BIGINT UNSIGNED NULL COMMENT 'Almacén propio de salida, si sale de uno.',
    unidades                     INT UNSIGNED NOT NULL COMMENT 'Unidades a transportar.',
    destinatario                 VARCHAR(150) NOT NULL COMMENT 'Quién recibe.',
    linea1                       VARCHAR(150) NOT NULL COMMENT 'Calle y número.',
    linea2                       VARCHAR(150) NULL COMMENT 'Piso, puerta...',
    codigo_postal                VARCHAR(10) NOT NULL,
    localidad                    VARCHAR(100) NOT NULL,
    provincia                    VARCHAR(100) NOT NULL,
    pais                         CHAR(2) NOT NULL DEFAULT 'ES' COMMENT 'ISO 3166-1.',
    direccion_destino_id         BIGINT UNSIGNED NULL COMMENT 'Dirección de la libreta del cliente de la que se copió.',
    plazo_entrega                DATE NOT NULL COMMENT 'Fecha comprometida de entrega.',
    estado                       ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','en_punto','entregada','en_centro','devuelta','incidencia','cancelada') NOT NULL DEFAULT 'recibida',
    tipo                         ENUM('entrega','devolucion','directo') NOT NULL DEFAULT 'entrega' COMMENT 'Entrega de una compra, devolución (RN-07) o envío directo de un cliente (RF-145).',
    orden_origen_id              BIGINT UNSIGNED NULL COMMENT 'En una devolución, la orden de entrega que deshace.',
    motivo                       VARCHAR(255) NULL COMMENT 'Motivo de la devolución que da el comprador.',
    pago_vuelta                  ENUM('no_aplica','pendiente','simulado') NOT NULL DEFAULT 'no_aplica' COMMENT 'Pago del envío de vuelta (RF-57) o del envío directo (RF-145); simulado mientras no haya pasarela (PI-112).',
    punto_destino_id             BIGINT UNSIGNED NULL COMMENT 'Punto de recogida al que va la entrega (RF-64).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_orden_codigo (codigo),
    KEY ix_envios_orden_1 (pedido_id),
    KEY ix_envios_orden_2 (pedido_codigo),
    KEY ix_envios_orden_3 (estado, creado_en),
    KEY ix_envios_orden_4 (orden_origen_id),
    KEY ix_envios_orden_5 (punto_destino_id, estado),
    CONSTRAINT fk_envios_orden_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_cliente_usuario_id FOREIGN KEY (cliente_usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_direccion_destino_id FOREIGN KEY (direccion_destino_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_orden_origen_id FOREIGN KEY (orden_origen_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_punto_destino_id FOREIGN KEY (punto_destino_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_orden_1 CHECK (unidades > 0),
    CONSTRAINT ck_envios_orden_2 CHECK (pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$'),
    CONSTRAINT ck_envios_orden_3 CHECK ((tipo = 'entrega' AND origen <> 'cliente' AND orden_origen_id IS NULL AND pedido_id IS NOT NULL AND (origen = 'almacen_propio') = (almacen_id IS NOT NULL)) OR (tipo = 'devolucion' AND origen = 'cliente' AND orden_origen_id IS NOT NULL AND almacen_id IS NOT NULL AND pedido_id IS NOT NULL) OR (tipo = 'directo' AND origen = 'cliente' AND orden_origen_id IS NULL AND almacen_id IS NULL AND pedido_id IS NULL)),
    CONSTRAINT ck_envios_orden_4 CHECK (unidades > 0),
    CONSTRAINT ck_envios_orden_5 CHECK (pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$')
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Orden de envío del Marketplace a Logística (HU-17, RL2 §4). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS envios_envio (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo_seguimiento           VARCHAR(20) NOT NULL COMMENT 'Código público (RN-11).',
    orden_id                     BIGINT UNSIGNED NULL COMMENT 'Orden de envío que lo origina (ADR-0015); una orden tiene un envío.',
    etiqueta                     ENUM('comercial','particular','devolucion') NOT NULL COMMENT 'PI-14.',
    cliente_id                   BIGINT UNSIGNED NULL COMMENT 'Quien contrata o paga.',
    pedido_id                    BIGINT UNSIGNED NULL COMMENT 'Si transporta un pedido comercial.',
    remitente_nombre             VARCHAR(150) NOT NULL,
    direccion_origen_id          BIGINT UNSIGNED NULL,
    punto_origen_id              BIGINT UNSIGNED NULL COMMENT 'Entregado en un punto (RF-64).',
    destinatario_nombre          VARCHAR(150) NOT NULL,
    destinatario_telefono        VARCHAR(20) NULL,
    destinatario_email           VARCHAR(254) NULL COMMENT 'Avisos y códigos de consulta (PI-71).',
    direccion_destino_id         BIGINT UNSIGNED NULL,
    punto_destino_id             BIGINT UNSIGNED NULL,
    tarifa_id                    BIGINT UNSIGNED NULL,
    precio_cent                  BIGINT NULL COMMENT 'Precio cobrado.',
    moneda                       CHAR(3) NOT NULL,
    pagado                       BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Copia mantenida por evento desde facturacion (pago confirmado).',
    estado_codigo                VARCHAR(30) NOT NULL COMMENT 'Estado actual (resumen de sus paquetes).',
    fecha_estimada               DATE NULL COMMENT 'Por distancia (RF-28, PI-31).',
    entregado_en                 DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_envio_codigo_seguimiento (codigo_seguimiento),
    UNIQUE KEY uk_envios_envio_orden_id (orden_id),
    KEY ix_envios_envio_1 (pedido_id),
    KEY ix_envios_envio_2 (cliente_id),
    KEY ix_envios_envio_3 (estado_codigo),
    CONSTRAINT fk_envios_envio_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_direccion_origen_id FOREIGN KEY (direccion_origen_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_punto_origen_id FOREIGN KEY (punto_origen_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_direccion_destino_id FOREIGN KEY (direccion_destino_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_punto_destino_id FOREIGN KEY (punto_destino_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_tarifa_id FOREIGN KEY (tarifa_id) REFERENCES envios_tarifa (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_estado_codigo FOREIGN KEY (estado_codigo) REFERENCES envios_estado (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_envio_1 CHECK ((direccion_destino_id IS NULL) <> (punto_destino_id IS NULL) OR (orden_id IS NOT NULL AND direccion_destino_id IS NULL AND punto_destino_id IS NULL)),
    CONSTRAINT ck_envios_envio_2 CHECK (direccion_origen_id IS NULL OR punto_origen_id IS NULL),
    CONSTRAINT ck_envios_envio_3 CHECK (etiqueta <> 'comercial' OR pedido_id IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Envío: servicio de transporte, distinto del pedido (RF-20). Se distingue por etiqueta (PI-14). Un pedido puede tener varios envíos y paquetes (PI-13).';

CREATE TABLE IF NOT EXISTS envios_paquete (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    envio_id                     BIGINT UNSIGNED NOT NULL,
    codigo_qr                    VARCHAR(40) NOT NULL COMMENT 'Único en todo el sistema.',
    tipo_paquete_id              BIGINT UNSIGNED NOT NULL,
    peso_g                       INT UNSIGNED NULL,
    largo_mm                     INT UNSIGNED NULL,
    ancho_mm                     INT UNSIGNED NULL,
    alto_mm                      INT UNSIGNED NULL,
    caracteristicas              SET('fragil','refrigerado','voluminoso','peligroso') NULL COMMENT 'Para asignar vehículo (RN-01).',
    estado_codigo                VARCHAR(30) NOT NULL COMMENT 'Igual al de su último evento.',
    almacen_id                   BIGINT UNSIGNED NULL COMMENT 'Dónde está, si en almacén.',
    ubicacion_id                 BIGINT UNSIGNED NULL COMMENT 'Ubicación exacta (PI-18).',
    punto_id                     BIGINT UNSIGNED NULL COMMENT 'Si está en un punto de recogida.',
    llegada_punto_en             DATETIME(3) NULL COMMENT 'Para el plazo de custodia (PI-45).',
    preparado_en                 DATETIME(3) NULL COMMENT 'Preparado y listo para salir (ADR-0023).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_paquete_codigo_qr (codigo_qr),
    KEY ix_envios_paquete_1 (envio_id),
    KEY ix_envios_paquete_2 (estado_codigo),
    CONSTRAINT fk_envios_paquete_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_tipo_paquete_id FOREIGN KEY (tipo_paquete_id) REFERENCES envios_tipo_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_estado_codigo FOREIGN KEY (estado_codigo) REFERENCES envios_estado (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_ubicacion_id FOREIGN KEY (ubicacion_id) REFERENCES almacen_ubicacion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_paquete_1 CHECK (punto_id IS NULL OR almacen_id IS NULL),
    CONSTRAINT ck_envios_paquete_2 CHECK (punto_id IS NULL OR llegada_punto_en IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Bulto físico con QR propio.';

CREATE TABLE IF NOT EXISTS envios_evento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    paquete_id                   BIGINT UNSIGNED NOT NULL,
    estado_codigo                VARCHAR(30) NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    origen                       ENUM('app_repartidor','panel','punto_recogida','almacen','cinta','sistema','cliente') NOT NULL COMMENT 'Cinta transportadora (PI-23).',
    usuario_id                   BIGINT UNSIGNED NULL,
    almacen_id                   BIGINT UNSIGNED NULL,
    punto_id                     BIGINT UNSIGNED NULL,
    latitud                      DECIMAL(9,6) NULL,
    longitud                     DECIMAL(9,6) NULL,
    observaciones                VARCHAR(255) NULL,
    PRIMARY KEY (id),
    KEY ix_envios_evento_1 (paquete_id, momento),
    CONSTRAINT fk_envios_evento_paquete_id FOREIGN KEY (paquete_id) REFERENCES envios_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_evento_estado_codigo FOREIGN KEY (estado_codigo) REFERENCES envios_estado (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_evento_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_evento_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_evento_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Trazabilidad: cada lectura de QR o cambio de estado (RF-25). Solo inserción.';

CREATE TABLE IF NOT EXISTS envios_cancelacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    envio_id                     BIGINT UNSIGNED NULL,
    pedido_id                    BIGINT UNSIGNED NULL,
    solicitada_por               BIGINT UNSIGNED NULL COMMENT 'Usuario registrado...',
    email_solicitante            VARCHAR(254) NULL COMMENT '...o no registrado (PI-70).',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    estado_al_cancelar           VARCHAR(30) NOT NULL,
    durante_reparto              BOOLEAN NOT NULL DEFAULT FALSE,
    notificacion_id              BIGINT UNSIGNED NULL COMMENT 'Aviso al repartidor en tiempo real (RF-55), sin FK, como en el programa.',
    retorno_almacen_en           DATETIME(3) NULL,
    motivo                       VARCHAR(255) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    CONSTRAINT fk_envios_cancelacion_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_cancelacion_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_cancelacion_solicitada_por FOREIGN KEY (solicitada_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_cancelacion_estado_al_cancelar FOREIGN KEY (estado_al_cancelar) REFERENCES envios_estado (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_cancelacion_1 CHECK (envio_id IS NOT NULL OR pedido_id IS NOT NULL),
    CONSTRAINT ck_envios_cancelacion_2 CHECK (solicitada_por IS NOT NULL OR email_solicitante IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cancelación de pedido o envío, también en reparto: no se entrega y vuelve al almacén (RN-10).';

CREATE TABLE IF NOT EXISTS envios_orden_evento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL,
    estado                       ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','en_punto','entregada','en_centro','devuelta','incidencia','cancelada') NOT NULL COMMENT 'Estado al que pasa.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Quién hizo el cambio.',
    nota                         VARCHAR(255) NULL COMMENT 'Explicación (obligatoria en una incidencia).',
    origen                       ENUM('panel','app_repartidor','sistema','punto_recogida','cliente') NOT NULL DEFAULT 'panel' COMMENT 'Quién provoca el cambio.',
    PRIMARY KEY (id),
    KEY ix_envios_orden_evento_1 (orden_id, momento),
    CONSTRAINT fk_envios_orden_evento_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_evento_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Historial de estados de una orden de envío (RF-25). Solo inserción.';

CREATE TABLE IF NOT EXISTS envios_orden_recogida (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden de envío.',
    proveedor_id                 BIGINT UNSIGNED NULL COMMENT 'Vendedor al que se recoge (provisional: el proveedor preferente del artículo, PI-119).',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Quién entrega la mercancía.',
    telefono                     VARCHAR(20) NULL COMMENT 'Teléfono de contacto para la recogida.',
    linea1                       VARCHAR(150) NOT NULL COMMENT 'Calle y número.',
    linea2                       VARCHAR(150) NULL COMMENT 'Piso, puerta...',
    codigo_postal                VARCHAR(10) NOT NULL,
    localidad                    VARCHAR(100) NOT NULL,
    provincia                    VARCHAR(100) NOT NULL,
    pais                         CHAR(2) NOT NULL DEFAULT 'ES' COMMENT 'ISO 3166-1.',
    unidades                     INT UNSIGNED NOT NULL COMMENT 'Unidades que se recogen allí.',
    PRIMARY KEY (id),
    KEY ix_envios_orden_recogida_1 (orden_id),
    CONSTRAINT fk_envios_orden_recogida_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_recogida_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_orden_recogida_1 CHECK (unidades > 0),
    CONSTRAINT ck_envios_orden_recogida_2 CHECK (pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$')
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Dónde recoge Logística la mercancía que custodia el vendedor (RL2 §6.2). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS envios_aviso (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    tipo                         VARCHAR(40) NOT NULL COMMENT 'orden.admitida, orden.estado_cambiado...',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden de envío a la que se refiere.',
    contenido                    LONGTEXT NOT NULL COMMENT 'Datos del aviso (JSON).' CHECK (JSON_VALID(contenido)),
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo pasó (UTC).',
    entregado_en                 DATETIME(3) NULL COMMENT 'Cuándo lo aceptó el Marketplace; vacío si está pendiente.',
    intentos                     INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Envíos fallidos.',
    siguiente_intento            DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'No se reintenta antes de esta hora (UTC).',
    ultimo_error                 VARCHAR(255) NULL COMMENT 'Por qué falló el último envío.',
    PRIMARY KEY (id),
    KEY ix_envios_aviso_1 (entregado_en, id),
    KEY ix_envios_aviso_2 (orden_id),
    CONSTRAINT fk_envios_aviso_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Avisos de Logística al Marketplace pendientes y entregados (PI-122). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS envios_entrega_punto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden entregada.',
    punto_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Punto donde se recogió.',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Quién recoge (PI-48).',
    documento                    VARCHAR(20) NOT NULL COMMENT 'DNI o NIE de quien recoge (PI-48). [PROVISIONAL · PI-112]',
    firma                        MEDIUMTEXT NOT NULL COMMENT 'Firma como imagen PNG en data URL (PI-48). [PROVISIONAL · PI-112]',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo se entregó (UTC).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Cuenta del comercio que la registró.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_entrega_punto_orden_id (orden_id),
    KEY ix_envios_entrega_punto_1 (punto_id, momento),
    CONSTRAINT fk_envios_entrega_punto_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_entrega_punto_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_entrega_punto_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Quién recogió un paquete en un punto de recogida (PI-48). Solo inserción. [PROVISIONAL · PI-112]';

CREATE TABLE IF NOT EXISTS envios_credencial_api (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    cliente_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Empresa cliente (terceros_cliente).',
    nombre                       VARCHAR(100) NOT NULL COMMENT 'Para qué la usa: «ERP de la tienda», «pruebas»...',
    prefijo                      CHAR(8) NOT NULL COMMENT 'Primeros caracteres de la clave, para reconocerla.',
    clave_hash                   CHAR(64) NOT NULL COMMENT 'SHA-256 de la clave, en hexadecimal.',
    estado                       ENUM('activa','revocada') NOT NULL DEFAULT 'activa',
    ultimo_uso_en                DATETIME(3) NULL COMMENT 'Último uso (UTC).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Emisión (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Quien la emitió (sin FK: lo audita nucleo_auditoria).',
    revocada_en                  DATETIME(3) NULL,
    revocada_por                 BIGINT UNSIGNED NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_credencial_api_clave_hash (clave_hash),
    KEY ix_envios_credencial_api_1 (cliente_id, estado),
    CONSTRAINT fk_envios_credencial_api_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Credenciales de la API para empresas (RF-147). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS envios_extra (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    nombre                       VARCHAR(60) NOT NULL,
    precio_cent                  BIGINT NOT NULL COMMENT 'Precio sin impuestos, en céntimos.',
    moneda                       CHAR(3) NOT NULL DEFAULT 'EUR' COMMENT 'ISO 4217 (ADR-0007).',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_extra_codigo (codigo),
    CONSTRAINT ck_envios_extra_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL),
    CONSTRAINT ck_envios_extra_1 CHECK (precio_cent >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Extras de la tarifa de envío que define Logística: seguro, urgente… (RF-24, PI-15).';

CREATE TABLE IF NOT EXISTS envios_envio_extra (
    envio_id                     BIGINT UNSIGNED NOT NULL,
    extra_id                     BIGINT UNSIGNED NOT NULL,
    precio_cent                  BIGINT NOT NULL COMMENT 'Precio del extra cuando se contrató.',
    moneda                       CHAR(3) NOT NULL DEFAULT 'EUR' COMMENT 'ISO 4217 (ADR-0007).',
    PRIMARY KEY (envio_id, extra_id),
    KEY ix_envios_envio_extra_1 (extra_id),
    CONSTRAINT fk_envios_envio_extra_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_extra_extra_id FOREIGN KEY (extra_id) REFERENCES envios_extra (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Extras contratados en cada envío, con el precio de ese momento (RF-24, RNF-08).';


-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('devolucion.dias', '3', 'entero', 'Días para devolver desde la recepción (PI-55, PI-56). Provisional: PI-112 (14 días a consumidores).');
-- Estados: una sola lista, la de envios_orden (PI-12 con su equivalencia, ADR-0023)
INSERT INTO envios_estado (codigo, nombre, orden, es_final, visible_cliente) VALUES
 ('recibida', 'Recibida', 10, FALSE, TRUE),
 ('en_preparacion', 'En preparación', 20, FALSE, TRUE),
 ('recogida_pendiente', 'Recogida pendiente', 30, FALSE, TRUE),
 ('recogida', 'Recogida', 40, FALSE, TRUE),
 ('en_transito', 'En transporte', 50, FALSE, TRUE),
 ('en_reparto', 'En reparto', 60, FALSE, TRUE),
 ('entregada', 'Entregada', 70, TRUE, TRUE),
 ('en_centro', 'En el centro logístico', 80, FALSE, TRUE),
 ('devuelta', 'Devuelta', 90, TRUE, TRUE),
 ('incidencia', 'Incidencia', 95, FALSE, TRUE),
 ('cancelada', 'Cancelada', 99, TRUE, TRUE);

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

-- Módulo reparto: Rutas y reparto
-- Depende de: flota, envios, puntos, terceros, rrhh, notif, docs, ident
-- Rutas, paradas, intentos y pruebas de entrega, posiciones, pausas, alertas y mensajes cliente-repartidor.

CREATE TABLE IF NOT EXISTS reparto_zona (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    nombre                       VARCHAR(80) NOT NULL,
    codigos_postales             LONGTEXT NOT NULL COMMENT 'Lista de códigos postales.' CHECK (JSON_VALID(codigos_postales)),
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_zona_codigo (codigo),
    CONSTRAINT ck_reparto_zona_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Zonas de reparto (simuladas, PI-28); sirven para decidir si una parada está fuera de ruta (PI-108).';

CREATE TABLE IF NOT EXISTS reparto_ruta (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    fecha                        DATE NOT NULL,
    vehiculo_id                  BIGINT UNSIGNED NOT NULL,
    repartidor_id                BIGINT UNSIGNED NOT NULL,
    zona_id                      BIGINT UNSIGNED NULL,
    estado                       ENUM('planificada','en_curso','finalizada','cancelada') NOT NULL DEFAULT 'planificada',
    generada_automaticamente     BOOLEAN NOT NULL DEFAULT TRUE,
    criterio                     ENUM('distancia','tiempo','distancia_tiempo') NOT NULL DEFAULT 'distancia_tiempo' COMMENT 'PI-29.',
    distancia_estimada_m         INT UNSIGNED NULL,
    duracion_estimada_s          INT UNSIGNED NULL,
    inicio_real                  DATETIME(3) NULL,
    iniciada_desde               ENUM('panel','app_repartidor','sistema') NULL COMMENT 'Quién la inició: si fue el repartidor desde la app, el simulador no registra sus resultados (ADR-0023).',
    fin_real                     DATETIME(3) NULL,
    version                      INT UNSIGNED NOT NULL DEFAULT 1 COMMENT 'Sube con cada cambio (RF-132).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_reparto_ruta_1 (fecha, vehiculo_id),
    KEY ix_reparto_ruta_2 (repartidor_id, fecha),
    CONSTRAINT fk_reparto_ruta_vehiculo_id FOREIGN KEY (vehiculo_id) REFERENCES flota_vehiculo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_ruta_repartidor_id FOREIGN KEY (repartidor_id) REFERENCES rrhh_empleado (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_ruta_zona_id FOREIGN KEY (zona_id) REFERENCES reparto_zona (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Ruta de un día de un vehículo y un repartidor.';

CREATE TABLE IF NOT EXISTS reparto_parada (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    ruta_id                      BIGINT UNSIGNED NOT NULL,
    orden                        SMALLINT UNSIGNED NOT NULL,
    tipo                         ENUM('entrega','recogida','recogida_devolucion','punto_recogida','almacen') NOT NULL,
    direccion_id                 BIGINT UNSIGNED NULL,
    punto_id                     BIGINT UNSIGNED NULL,
    hora_estimada                DATETIME(3) NULL,
    hora_real                    DATETIME(3) NULL,
    estado                       ENUM('pendiente','completada','fallida','anulada') NOT NULL DEFAULT 'pendiente',
    anadida_manualmente          BOOLEAN NOT NULL DEFAULT FALSE,
    fuera_de_ruta                BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Se avisa pero se permite (RN-25, PI-108).',
    anadida_por                  BIGINT UNSIGNED NULL,
    notificacion_id              BIGINT UNSIGNED NULL COMMENT 'Aviso del cambio al repartidor; si no confirma se le llama (PI-107).',
    orden_id                     BIGINT UNSIGNED NULL COMMENT 'Orden de envío que mueve la parada (envios_orden, ADR-0015), sin pasar por los paquetes.',
    latitud                      DECIMAL(9,6) NULL COMMENT 'Copiada al planificar: la ruta no cambia si luego cambia la dirección (RNF-08).',
    longitud                     DECIMAL(9,6) NULL COMMENT 'Copiada al planificar (RNF-08).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_parada_1 (ruta_id, orden),
    CONSTRAINT fk_reparto_parada_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_anadida_por FOREIGN KEY (anadida_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_notificacion_id FOREIGN KEY (notificacion_id) REFERENCES notif_notificacion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_parada_1 CHECK (tipo = 'almacen' OR orden_id IS NOT NULL OR (direccion_id IS NULL) <> (punto_id IS NULL))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Paradas ordenadas: entregas, recogidas de devolución, puntos y almacén (RN-15).';

CREATE TABLE IF NOT EXISTS reparto_parada_paquete (
    parada_id                    BIGINT UNSIGNED NOT NULL,
    paquete_id                   BIGINT UNSIGNED NOT NULL,
    accion                       ENUM('entregar','recoger') NOT NULL,
    PRIMARY KEY (parada_id, paquete_id),
    KEY ix_reparto_parada_paquete_1 (paquete_id),
    CONSTRAINT fk_reparto_parada_paquete_parada_id FOREIGN KEY (parada_id) REFERENCES reparto_parada (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_paquete_paquete_id FOREIGN KEY (paquete_id) REFERENCES envios_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Paquetes que se entregan o recogen en cada parada.';

CREATE TABLE IF NOT EXISTS reparto_intento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    paquete_id                   BIGINT UNSIGNED NOT NULL,
    parada_id                    BIGINT UNSIGNED NULL,
    numero                       TINYINT UNSIGNED NOT NULL COMMENT '1 o 2.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    resultado                    ENUM('entregado','ausente','rechazado','sin_firma','direccion_erronea','dejado_en_lugar_acordado','otro') NOT NULL COMMENT 'Sin firma no se entrega (PI-53).',
    latitud                      DECIMAL(9,6) NULL,
    longitud                     DECIMAL(9,6) NULL,
    observaciones                VARCHAR(255) NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_intento_1 (paquete_id, numero),
    CONSTRAINT fk_reparto_intento_paquete_id FOREIGN KEY (paquete_id) REFERENCES envios_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_intento_parada_id FOREIGN KEY (parada_id) REFERENCES reparto_parada (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_intento_1 CHECK (numero BETWEEN 1 AND 2)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Intentos de entrega o recogida; máximo 2 (PI-49, PI-50).';

CREATE TABLE IF NOT EXISTS reparto_prueba_entrega (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    intento_id                   BIGINT UNSIGNED NOT NULL,
    receptor_nombre              VARCHAR(150) NOT NULL,
    receptor_es_destinatario     BOOLEAN NOT NULL COMMENT 'Otra persona solo con autorización (PI-51).',
    autorizacion                 VARCHAR(255) NULL COMMENT 'Cómo consta la autorización.',
    documento_tipo               ENUM('dni','nie','pasaporte') NOT NULL,
    documento_cifrado            VARBINARY(255) NOT NULL COMMENT 'Número cifrado (AES-GCM en la aplicación).',
    documento_metodo             ENUM('manual','escaneado') NOT NULL COMMENT 'PI-52.',
    firma_documento_id           BIGINT UNSIGNED NOT NULL COMMENT 'Imagen de la firma, cifrada en disco (ADR-0020).',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_prueba_entrega_intento_id (intento_id),
    CONSTRAINT fk_reparto_prueba_entrega_intento_id FOREIGN KEY (intento_id) REFERENCES reparto_intento (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_prueba_entrega_firma_documento_id FOREIGN KEY (firma_documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_prueba_entrega_1 CHECK (receptor_es_destinatario OR autorizacion IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='DNI y firma del receptor (RN-02, PI-48, PI-51, PI-52). Cifrado por campo; pendiente de validación legal (PI-112).';

CREATE TABLE IF NOT EXISTS reparto_lectura (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    paquete_id                   BIGINT UNSIGNED NOT NULL,
    ruta_id                      BIGINT UNSIGNED NOT NULL,
    parada_id                    BIGINT UNSIGNED NULL,
    usuario_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Quién leyó el QR.',
    accion                       ENUM('cargar','entregar','no_entregado','recoger','devolver_almacen') NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    observaciones                VARCHAR(255) NULL,
    PRIMARY KEY (id),
    KEY ix_reparto_lectura_1 (paquete_id, ruta_id),
    KEY ix_reparto_lectura_2 (ruta_id),
    CONSTRAINT fk_reparto_lectura_paquete_id FOREIGN KEY (paquete_id) REFERENCES envios_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_lectura_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_lectura_parada_id FOREIGN KEY (parada_id) REFERENCES reparto_parada (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_lectura_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Lecturas del QR de los bultos por el repartidor (RF-21, RF-25).';

CREATE TABLE IF NOT EXISTS reparto_posicion (
    vehiculo_id                  BIGINT UNSIGNED NOT NULL,
    momento                      DATETIME(3) NOT NULL,
    ruta_id                      BIGINT UNSIGNED NULL,
    latitud                      DECIMAL(9,6) NOT NULL,
    longitud                     DECIMAL(9,6) NOT NULL,
    velocidad_kmh                DECIMAL(5,1) NULL,
    origen                       ENUM('simulacion','gps_movil') NOT NULL DEFAULT 'simulacion',
    PRIMARY KEY (vehiculo_id, momento),
    CONSTRAINT fk_reparto_posicion_vehiculo_id FOREIGN KEY (vehiculo_id) REFERENCES flota_vehiculo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_posicion_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Posición de cada vehículo cada minuto (PI-35); simulada hoy, GPS del móvil después (PI-33). Serie temporal: solo inserción.';

CREATE TABLE IF NOT EXISTS reparto_pausa (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    ruta_id                      BIGINT UNSIGNED NOT NULL,
    tipo                         ENUM('descanso','parada','incidencia') NOT NULL,
    inicio                       DATETIME(3) NOT NULL,
    fin                          DATETIME(3) NULL,
    PRIMARY KEY (id),
    CONSTRAINT fk_reparto_pausa_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_pausa_1 CHECK (fin IS NULL OR fin > inicio)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Descansos y paradas cronometrados que activa el conductor (PI-37).';

CREATE TABLE IF NOT EXISTS reparto_alerta (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    ruta_id                      BIGINT UNSIGNED NOT NULL,
    tipo                         ENUM('desviacion','parada_prolongada','cambio_no_confirmado','fuera_de_ruta') NOT NULL COMMENT 'fuera_de_ruta: parada que alarga la ruta más de lo permitido (PI-108).',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    valor                        DECIMAL(10,2) NULL COMMENT 'Km de desvío o minutos.',
    clave_agrupacion             VARCHAR(64) NOT NULL COMMENT 'Mismo episodio = misma clave.',
    estado                       ENUM('abierta','vista','cerrada') NOT NULL DEFAULT 'abierta',
    atendida_por                 BIGINT UNSIGNED NULL,
    atendida_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_alerta_1 (ruta_id, clave_agrupacion),
    CONSTRAINT fk_reparto_alerta_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_alerta_atendida_por FOREIGN KEY (atendida_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Alertas de ruta sin repeticiones (RF-41, RN-14); destinatarios: administración, jefes y superadministrador (PI-38).';

CREATE TABLE IF NOT EXISTS reparto_decision (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden de envío (envios_orden, ADR-0015).',
    ruta_propuesta_id            BIGINT UNSIGNED NULL COMMENT 'La que menos se alarga.',
    coste_m                      INT UNSIGNED NULL COMMENT 'Metros que añade a la ruta propuesta.',
    coste_pct                    DECIMAL(5,2) NULL COMMENT 'Porcentaje que añade a la ruta propuesta.',
    motivo                       VARCHAR(255) NOT NULL,
    estado                       ENUM('pendiente','aceptada','pospuesta') NOT NULL DEFAULT 'pendiente',
    resuelta_por                 BIGINT UNSIGNED NULL,
    resuelta_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_reparto_decision_1 (estado, creado_en),
    KEY ix_reparto_decision_2 (orden_id),
    CONSTRAINT fk_reparto_decision_ruta_propuesta_id FOREIGN KEY (ruta_propuesta_id) REFERENCES reparto_ruta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_decision_resuelta_por FOREIGN KEY (resuelta_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_decision_1 CHECK (estado = 'pendiente' OR resuelta_en IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Decisión pendiente para Administración cuando una orden lista no cabe en ninguna ruta en curso sin quedar fuera de ruta: aceptarla en una ruta o pasarla al día siguiente (RN-25, PI-108, ADR-0023).';

CREATE TABLE IF NOT EXISTS reparto_codigo_postal (
    codigo_postal                VARCHAR(10) NOT NULL COMMENT '5 dígitos en España.',
    latitud                      DECIMAL(9,6) NOT NULL,
    longitud                     DECIMAL(9,6) NOT NULL,
    zona_id                      BIGINT UNSIGNED NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (codigo_postal),
    KEY ix_reparto_codigo_postal_1 (zona_id),
    CONSTRAINT fk_reparto_codigo_postal_zona_id FOREIGN KEY (zona_id) REFERENCES reparto_zona (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Centro de cada código postal, para dar coordenadas a una dirección sin latitud ni longitud sin geocodificación externa (RNF-18, ADR-0023). Datos de prueba de Málaga (RF-06).';

CREATE TABLE IF NOT EXISTS reparto_mensaje (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    envio_id                     BIGINT UNSIGNED NOT NULL,
    autor_tipo                   ENUM('repartidor','cliente','administracion') NOT NULL,
    autor_usuario_id             BIGINT UNSIGNED NULL COMMENT 'Nulo si escribe un cliente no registrado.',
    texto                        VARCHAR(2000) NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    leido_en                     DATETIME(3) NULL,
    PRIMARY KEY (id),
    KEY ix_reparto_mensaje_1 (envio_id, momento),
    CONSTRAINT fk_reparto_mensaje_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_mensaje_autor_usuario_id FOREIGN KEY (autor_usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Mensajes entre cliente, repartidor y administración sobre un envío, sin mostrar datos personales; el canal se cierra al entregar (PI-106).';


-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('reparto.intentos_max', '2', 'entero', 'Intentos de entrega antes de devolver al almacén (PI-49, PI-50).'),
 ('reparto.intervalo_posicion_s', '60', 'entero', 'Cada cuántos segundos se guarda la posición (PI-35).'),
 ('reparto.paradas_ver_posicion', '0', 'entero', 'Con menos de estas paradas antes de la suya, quien tenga el número de seguimiento ve la furgoneta en el mapa; 0, durante todo el reparto (RF-135, PI-110).'),
 ('reparto.alerta_desvio_km', '1', 'decimal', 'Desvío respecto a la línea de la ruta que dispara alerta. Provisional: PI-36.'),
 ('reparto.fuera_ruta_pct', '15', 'decimal', 'Fuera de ruta si alarga más de este % (PI-108).'),
 ('reparto.fuera_ruta_km', '5', 'decimal', 'Fuera de ruta si alarga más de estos km (PI-108).'),
 ('reparto.cambio_estimacion_min', '30', 'entero', 'Minutos de cambio en la estimación que generan aviso.'),
 ('reparto.factor_rodeo', '1.3', 'decimal', 'Distancia por calle = línea recta × este factor (ADR-0023, PI-29).'),
 ('reparto.velocidad_media_kmh', '25', 'decimal', 'Velocidad media para estimar tiempos (PI-31).'),
 ('reparto.hora_planificacion', '08:00', 'texto', 'Hora a la que se planifican las rutas del día (HH:MM).'),
 ('reparto.hora_salida', '09:00', 'texto', 'Hora de salida de las furgonetas (HH:MM).'),
 ('reparto.minutos_servicio', '3', 'entero', 'Minutos que se estiman en cada parada.'),
 ('simulador.activo', 'no', 'texto', 'Simulador encendido (si/no). Arranca apagado (ADR-0023).'),
 ('simulador.velocidad', '1', 'entero', 'Multiplicador del simulador: divide las esperas y acelera el movimiento (ADR-0023).'),
 ('simulador.minutos_preparacion', '120', 'entero', 'Minutos que tarda en prepararse una orden en el simulador.'),
 ('simulador.prob_ausente', '0.10', 'decimal', 'Probabilidad de que el destinatario esté ausente en el simulador.'),
 ('simulador.desde', '', 'texto', 'Solo se simulan órdenes creadas después de este instante; se fija al encenderlo por primera vez.');

-- Módulo marketplace: Marketplace [PROPUESTA · RL2]
-- Depende de: terceros, catalogo, ident
-- Productos propuestos por clientes y avisos recibidos de Logística (RF-142 a RF-146, ADR-0015).

CREATE TABLE IF NOT EXISTS marketplace_producto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'PRP-000123.',
    cliente_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Cliente que lo vende.',
    nombre                       VARCHAR(150) NOT NULL,
    descripcion                  TEXT NOT NULL COMMENT 'Para el comprador.',
    fabricante                   VARCHAR(100) NULL COMMENT 'Marca o fabricante.',
    ean                          VARCHAR(14) NULL COMMENT 'Código de barras, si lo tiene.',
    precio_venta_cent            BIGINT NOT NULL COMMENT 'Precio que propone el cliente, sin impuestos.',
    moneda                       CHAR(3) NOT NULL COMMENT 'ADR-0007.',
    peso_g                       INT UNSIGNED NULL COMMENT 'Para la tarifa y el vehículo (RN-01).',
    largo_mm                     INT UNSIGNED NULL,
    ancho_mm                     INT UNSIGNED NULL,
    alto_mm                      INT UNSIGNED NULL,
    estado                       ENUM('pendiente','publicado','rechazado','retirado') NOT NULL DEFAULT 'pendiente',
    motivo                       VARCHAR(500) NULL COMMENT 'Motivo del rechazo o de la retirada.',
    articulo_id                  BIGINT UNSIGNED NULL COMMENT 'Artículo del catálogo creado al publicarlo.',
    revisado_por                 BIGINT UNSIGNED NULL COMMENT 'Quién lo publicó o lo rechazó por última vez.',
    revisado_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_marketplace_producto_codigo (codigo),
    UNIQUE KEY uk_marketplace_producto_articulo_id (articulo_id),
    KEY ix_marketplace_producto_1 (cliente_id, estado),
    KEY ix_marketplace_producto_2 (estado, creado_en),
    CONSTRAINT fk_marketplace_producto_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_marketplace_producto_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_marketplace_producto_1 CHECK (precio_venta_cent >= 0),
    CONSTRAINT ck_marketplace_producto_2 CHECK (estado <> 'publicado' OR articulo_id IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Producto propuesto por un cliente para el Marketplace (RF-146). [PROPUESTA]';

CREATE TABLE IF NOT EXISTS marketplace_aviso_logistica (
    aviso_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Número del aviso en Logística.',
    tipo                         VARCHAR(40) NOT NULL COMMENT 'orden.admitida, orden.estado_cambiado...',
    orden_codigo                 VARCHAR(20) NOT NULL COMMENT 'ENV-2026-000123.',
    pedido_codigo                VARCHAR(20) NOT NULL COMMENT 'PED-2026-000123.',
    estado                       VARCHAR(30) NOT NULL COMMENT 'Estado de la orden que comunica.',
    recibido_en                  DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo llegó (UTC).',
    PRIMARY KEY (aviso_id),
    KEY ix_marketplace_aviso_logistica_1 (pedido_codigo)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Avisos de Logística ya atendidos por el Marketplace (PI-122). [PROPUESTA · RL2]';

-- Módulo facturacion: Facturación y cobros
-- Depende de: pedidos, envios, terceros, catalogo, docs, ident
-- Albaranes, facturas, cobros, reembolsos y reclamaciones.

CREATE TABLE IF NOT EXISTS facturacion_factura (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    serie                        VARCHAR(10) NOT NULL COMMENT 'A ordinaria, R rectificativa (PI-104).',
    numero                       INT UNSIGNED NOT NULL COMMENT 'Correlativo por serie.',
    cliente_id                   BIGINT UNSIGNED NOT NULL,
    pedido_id                    BIGINT UNSIGNED NULL COMMENT 'Pedido cobrado: la factura sale al pagar (PI-66). Nula en las de periodo y en las rectificativas.',
    fecha_emision                DATE NOT NULL,
    periodo_desde                DATE NULL,
    periodo_hasta                DATE NULL,
    fecha_vencimiento            DATE NOT NULL COMMENT 'Emisión + vencimiento_dias del cliente.',
    moneda                       CHAR(3) NOT NULL,
    base_cent                    BIGINT NOT NULL COMMENT 'Copia fija (documento fiscal).',
    impuestos_cent               BIGINT NOT NULL,
    total_cent                   BIGINT NOT NULL,
    estado                       ENUM('borrador','emitida','anulada') NOT NULL DEFAULT 'borrador',
    origen                       ENUM('manual','automatica','solicitud_cliente') NOT NULL DEFAULT 'automatica' COMMENT 'PI-66.',
    rectifica_id                 BIGINT UNSIGNED NULL COMMENT 'Factura original, si es rectificativa.',
    documento_id                 BIGINT UNSIGNED NULL COMMENT 'PDF emitido.',
    emitida_por                  BIGINT UNSIGNED NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_factura_1 (serie, numero),
    KEY ix_facturacion_factura_1 (cliente_id, fecha_emision),
    KEY ix_facturacion_factura_2 (pedido_id),
    CONSTRAINT fk_facturacion_factura_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_rectifica_id FOREIGN KEY (rectifica_id) REFERENCES facturacion_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_documento_id FOREIGN KEY (documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_emitida_por FOREIGN KEY (emitida_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_factura_1 CHECK (total_cent = base_cent + impuestos_cent),
    CONSTRAINT ck_facturacion_factura_2 CHECK (periodo_hasta IS NULL OR periodo_hasta >= periodo_desde)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Factura emitida; agrupa albaranes no facturados del mismo cliente y/o servicios de envío. Emitida = inmutable (PI-104).';

CREATE TABLE IF NOT EXISTS facturacion_albaran (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    pedido_id                    BIGINT UNSIGNED NOT NULL,
    envio_id                     BIGINT UNSIGNED NULL COMMENT 'Envío que lo transporta. Sin FK, como en el programa.',
    fecha                        DATE NOT NULL,
    estado                       ENUM('emitido','entregado','anulado') NOT NULL DEFAULT 'emitido',
    factura_id                   BIGINT UNSIGNED NULL COMMENT 'Una sola factura por albarán (RF-122).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_albaran_codigo (codigo),
    KEY ix_facturacion_albaran_1 (pedido_id),
    KEY ix_facturacion_albaran_2 (factura_id),
    CONSTRAINT fk_facturacion_albaran_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_albaran_factura_id FOREIGN KEY (factura_id) REFERENCES facturacion_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Albarán: se genera al salir la mercancía, uno por salida (PI-102). El cliente se obtiene por el pedido.';

CREATE TABLE IF NOT EXISTS facturacion_albaran_linea (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    albaran_id                   BIGINT UNSIGNED NOT NULL,
    pedido_linea_id              BIGINT UNSIGNED NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_albaran_linea_1 (albaran_id, pedido_linea_id),
    CONSTRAINT fk_facturacion_albaran_linea_albaran_id FOREIGN KEY (albaran_id) REFERENCES facturacion_albaran (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_albaran_linea_pedido_linea_id FOREIGN KEY (pedido_linea_id) REFERENCES pedidos_linea (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_albaran_linea_1 CHECK (cantidad > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cantidad servida de cada línea de pedido.';

CREATE TABLE IF NOT EXISTS facturacion_factura_linea (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    factura_id                   BIGINT UNSIGNED NOT NULL,
    linea                        SMALLINT UNSIGNED NOT NULL,
    albaran_linea_id             BIGINT UNSIGNED NULL COMMENT 'Mercancía; cada línea de albarán se factura una vez.',
    envio_id                     BIGINT UNSIGNED NULL COMMENT 'Servicio de envío (RF-83). Sin FK, como en el programa.',
    concepto                     VARCHAR(255) NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL,
    precio_unitario_cent         BIGINT NOT NULL,
    porcentaje_impuesto          DECIMAL(5,2) NOT NULL,
    base_cent                    BIGINT NOT NULL,
    cuota_cent                   BIGINT NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_factura_linea_albaran_linea_id (albaran_linea_id),
    UNIQUE KEY uk_facturacion_factura_linea_1 (factura_id, linea),
    CONSTRAINT fk_facturacion_factura_linea_factura_id FOREIGN KEY (factura_id) REFERENCES facturacion_factura (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_linea_albaran_linea_id FOREIGN KEY (albaran_linea_id) REFERENCES facturacion_albaran_linea (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_factura_linea_1 CHECK (albaran_linea_id IS NULL OR envio_id IS NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Líneas de factura: copia fija de lo facturado (IVA por línea, PI-104).';

CREATE TABLE IF NOT EXISTS facturacion_reclamacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    cliente_id                   BIGINT UNSIGNED NOT NULL,
    tipo                         ENUM('reclamacion','reembolso','cancelacion','pago_pendiente') NOT NULL,
    pedido_id                    BIGINT UNSIGNED NULL,
    factura_id                   BIGINT UNSIGNED NULL,
    envio_id                     BIGINT UNSIGNED NULL COMMENT 'Sin FK, como en el programa.',
    incidencia_id                BIGINT UNSIGNED NULL COMMENT 'Incidencia del envío. Sin FK: el programa no tiene tabla de incidencias (RF-136, propuesta).',
    descripcion                  TEXT NOT NULL,
    estado                       ENUM('abierta','en_revision','resuelta','rechazada') NOT NULL DEFAULT 'abierta',
    resolucion                   TEXT NULL,
    resuelta_por                 BIGINT UNSIGNED NULL,
    resuelta_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_reclamacion_codigo (codigo),
    KEY ix_facturacion_reclamacion_1 (cliente_id),
    KEY ix_facturacion_reclamacion_2 (estado),
    CONSTRAINT fk_facturacion_reclamacion_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_reclamacion_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_reclamacion_factura_id FOREIGN KEY (factura_id) REFERENCES facturacion_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_reclamacion_resuelta_por FOREIGN KEY (resuelta_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Reclamaciones, solicitudes de reembolso y cancelaciones con su documentación (RF-127).';

CREATE TABLE IF NOT EXISTS facturacion_pago (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    cliente_id                   BIGINT UNSIGNED NULL COMMENT 'Nulo si paga un no registrado.',
    tipo                         ENUM('cobro','reembolso') NOT NULL DEFAULT 'cobro',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    importe_cent                 BIGINT NOT NULL COMMENT 'Siempre positivo; el tipo da el signo.',
    moneda                       CHAR(3) NOT NULL,
    modalidad                    ENUM('efectivo','tarjeta','plazos','acumulado') NOT NULL,
    estado                       ENUM('pendiente','confirmado','fallido','devuelto') NOT NULL DEFAULT 'pendiente',
    referencia_redsys            VARCHAR(64) NULL,
    pago_original_id             BIGINT UNSIGNED NULL COMMENT 'Cobro que se reembolsa.',
    reclamacion_id               BIGINT UNSIGNED NULL,
    cancelacion_id               BIGINT UNSIGNED NULL COMMENT 'Dinero de un pedido cancelado, menos el envío (PI-57). Sin FK, como en el programa.',
    devolucion_id                BIGINT UNSIGNED NULL COMMENT 'Reembolso de una devolución (PI-62): la orden de devolución de envios_orden. Sin FK.',
    pedido_id                    BIGINT UNSIGNED NULL COMMENT 'Pedido cobrado a cuenta para facturar sus albaranes al cierre (PI-66, RN-12). Sin FK, como en el programa.',
    autorizado_por               BIGINT UNSIGNED NULL,
    registrado_por               BIGINT UNSIGNED NULL COMMENT 'Cobros manuales.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_pago_referencia_redsys (referencia_redsys),
    UNIQUE KEY uk_facturacion_pago_pedido_id (pedido_id),
    KEY ix_facturacion_pago_1 (cliente_id, momento),
    CONSTRAINT fk_facturacion_pago_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_pago_original_id FOREIGN KEY (pago_original_id) REFERENCES facturacion_pago (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_reclamacion_id FOREIGN KEY (reclamacion_id) REFERENCES facturacion_reclamacion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_autorizado_por FOREIGN KEY (autorizado_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_registrado_por FOREIGN KEY (registrado_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_pago_1 CHECK (importe_cent > 0),
    CONSTRAINT ck_facturacion_pago_2 CHECK (tipo = 'cobro' OR autorizado_por IS NOT NULL),
    CONSTRAINT ck_facturacion_pago_3 CHECK (modalidad <> 'tarjeta' OR estado <> 'confirmado' OR referencia_redsys IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cobros y reembolsos (PI-104). Tarjeta por Redsys en todas las operaciones (PI-59).';

CREATE TABLE IF NOT EXISTS facturacion_pago_aplicacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    pago_id                      BIGINT UNSIGNED NOT NULL,
    factura_id                   BIGINT UNSIGNED NULL,
    envio_id                     BIGINT UNSIGNED NULL COMMENT 'Sin FK, como en el programa.',
    devolucion_id                BIGINT UNSIGNED NULL COMMENT 'Transporte de devolución (RF-57, RN-03). Sin FK.',
    importe_cent                 BIGINT NOT NULL,
    PRIMARY KEY (id),
    KEY ix_facturacion_pago_aplicacion_1 (factura_id),
    KEY ix_facturacion_pago_aplicacion_2 (envio_id),
    KEY ix_facturacion_pago_aplicacion_3 (devolucion_id),
    CONSTRAINT fk_facturacion_pago_aplicacion_pago_id FOREIGN KEY (pago_id) REFERENCES facturacion_pago (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_aplicacion_factura_id FOREIGN KEY (factura_id) REFERENCES facturacion_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_pago_aplicacion_1 CHECK (importe_cent > 0),
    CONSTRAINT ck_facturacion_pago_aplicacion_2 CHECK ((factura_id IS NOT NULL) + (envio_id IS NOT NULL) + (devolucion_id IS NOT NULL) = 1)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Reparto de un cobro entre facturas, envíos y devoluciones (pagos parciales, PI-104).';


DELIMITER //
-- Lo servido en albaranes no supera lo pedido (PI-102: entregas parciales sí, excesos no)
CREATE TRIGGER facturacion_albaran_linea_bi BEFORE INSERT ON facturacion_albaran_linea FOR EACH ROW
BEGIN
  IF (SELECT COALESCE(SUM(al.cantidad), 0) FROM facturacion_albaran_linea al
        JOIN facturacion_albaran a ON a.id = al.albaran_id AND a.estado <> 'anulado'
       WHERE al.pedido_linea_id = NEW.pedido_linea_id) + NEW.cantidad
     > (SELECT cantidad FROM pedidos_linea WHERE id = NEW.pedido_linea_id) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_albaran_linea: se serviria mas de lo pedido';
  END IF;
  IF (SELECT pedido_id FROM pedidos_linea WHERE id = NEW.pedido_linea_id)
     <> (SELECT pedido_id FROM facturacion_albaran WHERE id = NEW.albaran_id) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_albaran_linea: la linea es de otro pedido';
  END IF;
END//
-- Un albarán solo se factura al cliente de su pedido (RN-22)
CREATE TRIGGER facturacion_albaran_bu BEFORE UPDATE ON facturacion_albaran FOR EACH ROW
BEGIN
  IF NEW.factura_id IS NOT NULL AND NOT (OLD.factura_id <=> NEW.factura_id) AND
     (SELECT cliente_id FROM facturacion_factura WHERE id = NEW.factura_id)
     <> (SELECT cliente_id FROM pedidos_pedido WHERE id = NEW.pedido_id) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_albaran: la factura es de otro cliente';
  END IF;
END//
-- Al facturar una línea de albarán: el albarán debe estar ya ligado a esta factura (RF-122).
-- El servicio pone facturacion_albaran.factura_id en la misma transacción, antes de insertar las líneas.
CREATE TRIGGER facturacion_factura_linea_bi BEFORE INSERT ON facturacion_factura_linea FOR EACH ROW
BEGIN
  IF NEW.albaran_linea_id IS NOT NULL AND NOT EXISTS (
       SELECT 1 FROM facturacion_albaran_linea al JOIN facturacion_albaran a ON a.id = al.albaran_id
        WHERE al.id = NEW.albaran_linea_id AND a.factura_id = NEW.factura_id) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_factura_linea: el albaran no esta ligado a esta factura';
  END IF;
END//
-- Un pago solo se aplica a documentos de su misma moneda (no hay cambio de divisa: PI-113)
CREATE TRIGGER facturacion_pago_aplicacion_bi BEFORE INSERT ON facturacion_pago_aplicacion FOR EACH ROW
BEGIN
  -- Como en el programa: solo se comprueba la factura; envio_id y devolucion_id no llevan FK.
  -- Sin variables locales: en MariaDB 11 toman la intercalación por defecto del servidor y la
  -- comparación con la columna fallaría por mezcla de intercalaciones.
  IF NEW.factura_id IS NOT NULL
     AND (SELECT moneda FROM facturacion_pago WHERE id = NEW.pago_id)
         <> (SELECT moneda FROM facturacion_factura WHERE id = NEW.factura_id) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_pago_aplicacion: moneda distinta de la del pago';
  END IF;
END//
DELIMITER ;

-- Saldo de cada factura: lo pendiente se calcula, no se guarda (PI-104)
CREATE OR REPLACE VIEW facturacion_v_saldo AS
SELECT f.id AS factura_id, f.serie, f.numero, f.cliente_id, f.moneda, f.total_cent,
       COALESCE(SUM(CASE WHEN p.tipo = 'cobro' AND p.estado = 'confirmado' THEN pa.importe_cent ELSE 0 END), 0) AS cobrado_cent,
       f.total_cent - COALESCE(SUM(CASE WHEN p.tipo = 'cobro' AND p.estado = 'confirmado' THEN pa.importe_cent ELSE 0 END), 0) AS pendiente_cent,
       CASE
         WHEN f.estado = 'anulada' THEN 'anulada'
         WHEN COALESCE(SUM(CASE WHEN p.tipo = 'cobro' AND p.estado = 'confirmado' THEN pa.importe_cent ELSE 0 END), 0) >= f.total_cent THEN 'pagada'
         WHEN f.fecha_vencimiento < CURRENT_DATE THEN 'vencida'
         WHEN COALESCE(SUM(CASE WHEN p.tipo = 'cobro' AND p.estado = 'confirmado' THEN pa.importe_cent ELSE 0 END), 0) > 0 THEN 'parcial'
         ELSE 'pendiente'
       END AS estado_pago
FROM facturacion_factura f
LEFT JOIN facturacion_pago_aplicacion pa ON pa.factura_id = f.id
LEFT JOIN facturacion_pago p ON p.id = pa.pago_id
WHERE f.estado <> 'borrador'
GROUP BY f.id, f.serie, f.numero, f.cliente_id, f.moneda, f.total_cent, f.estado, f.fecha_vencimiento;

-- Resumen trimestral de IVA repercutido (PI-101)
CREATE OR REPLACE VIEW facturacion_v_iva_trimestre AS
SELECT YEAR(f.fecha_emision) AS anio, QUARTER(f.fecha_emision) AS trimestre, f.moneda,
       l.porcentaje_impuesto, SUM(l.base_cent) AS base_cent, SUM(l.cuota_cent) AS cuota_cent
FROM facturacion_factura f JOIN facturacion_factura_linea l ON l.factura_id = f.id
WHERE f.estado = 'emitida'
GROUP BY YEAR(f.fecha_emision), QUARTER(f.fecha_emision), f.moneda, l.porcentaje_impuesto;
