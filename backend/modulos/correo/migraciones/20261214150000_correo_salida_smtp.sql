-- Cola de envío por SMTP (RF-96, RNF-08). Pedido del usuario el 14 dic 2026: el correo usa SMTP
-- para enviar y POP3 para recibir. Copia fiel de docs/bd/modelo/sql/08_correo.sql.
--
-- [PROPUESTA] La tabla no estaba en el modelo de referencia; se añade en la misma PR. Choca con
-- la respuesta a PI-86 («el correo se simula»): sin servidor SMTP configurado, la cola se queda
-- en «pendiente» y el correo sigue siendo simulado.

CREATE TABLE correo_salida (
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
