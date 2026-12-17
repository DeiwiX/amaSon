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
