-- Módulo envios: avisos de Logística al Marketplace (RF-144, RL2 §4, §7.4).
-- [PROPUESTA · RL2] [PROVISIONAL] PI-122.
--
-- Cada vez que se admite una orden o cambia su estado, Logística guarda aquí un aviso en la misma
-- transacción que el cambio, para que ninguno se pierda (RNF-08). Un proceso del servidor los
-- manda después por HTTP al Marketplace, firmados con una clave compartida, en orden y
-- reintentando los que fallan. Así los dos bloques se hablan como si fueran sistemas separados,
-- aunque hoy corran en el mismo servidor de la red local (RNF-18). Solo inserción y marca de
-- entrega: los avisos no se borran.

CREATE TABLE IF NOT EXISTS envios_aviso (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Número del aviso, creciente: es el orden de entrega.',
    tipo                         VARCHAR(40) NOT NULL COMMENT 'orden.admitida, orden.estado_cambiado...',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden de envío a la que se refiere.',
    contenido                    LONGTEXT NOT NULL COMMENT 'Datos del aviso (JSON).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo pasó (UTC).',
    entregado_en                 DATETIME(3) NULL COMMENT 'Cuándo lo aceptó el Marketplace; vacío si está pendiente.',
    intentos                     INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Envíos fallidos.',
    siguiente_intento            DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'No se reintenta antes de esta hora (UTC).',
    ultimo_error                 VARCHAR(255) NULL COMMENT 'Por qué falló el último envío.',
    PRIMARY KEY (id),
    KEY ix_envios_aviso_1 (entregado_en, id),
    KEY ix_envios_aviso_2 (orden_id),
    CONSTRAINT fk_envios_aviso_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_aviso_1 CHECK (JSON_VALID(contenido))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Avisos de Logística al Marketplace pendientes y entregados (PI-122). [PROPUESTA · RL2]';
