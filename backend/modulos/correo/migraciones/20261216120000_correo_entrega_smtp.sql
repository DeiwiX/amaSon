-- Entrega por SMTP del correo entre trabajadores enviado desde la aplicación (RNF-17, RF-95,
-- RF-100, RNF-08). Decisión del Product Owner del 16 dic 2026: «el correo viaja por SMTP».
--
-- Al enviar desde la aplicación, la copia de «enviados» se guarda al momento y los destinatarios
-- de dentro quedan en esta cola. El servidor la vacía entregando cada correo por SMTP al servidor
-- de correo propio (crate `pop3imap`, AMASON_BUZON_SMTP), que es quien deja la copia en el buzón de
-- cada destinatario. Si el SMTP no responde se reintenta: nada se pierde (RNF-08).

CREATE TABLE correo_entrega (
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
