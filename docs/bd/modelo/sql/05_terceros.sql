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
