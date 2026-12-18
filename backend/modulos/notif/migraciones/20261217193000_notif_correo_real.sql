-- Cola de envío por correo real de los avisos a clientes dados de alta (PI-86, PI-65, RN-20,
-- RF-135, RNF-08). Copia fiel de docs/bd/modelo/sql/04_notif.sql.
--
-- Decisión del Product Owner del 17 dic 2026: la confirmación de compra con su factura y los
-- cambios de estado del envío llegan también por correo a los clientes dados de alta, por la
-- cuenta de Gmail del correo con el exterior. Sin AMASON_SMTP_SERVIDOR la cola se queda en
-- «pendiente» y el aviso sigue llegando solo a la campana de la aplicación.

CREATE TABLE notif_correo (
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
