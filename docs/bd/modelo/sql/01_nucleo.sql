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
