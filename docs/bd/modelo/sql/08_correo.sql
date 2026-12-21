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
