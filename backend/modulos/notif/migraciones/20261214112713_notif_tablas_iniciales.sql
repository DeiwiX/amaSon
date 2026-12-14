-- Tablas iniciales del módulo notif: copia fiel de docs/bd/modelo/sql/04_notif.sql.
-- Avisos del propio ERP a usuarios y a destinos externos (PI-77, RF-55, RF-88, RNF-12).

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
