-- Módulo marketplace: avisos recibidos de Logística (RF-144, RL2 §4, §7.4).
-- [PROPUESTA · RL2] [PROVISIONAL] PI-122.
--
-- Logística manda sus avisos por HTTP firmado y los repite si no recibe respuesta. Aquí se apunta
-- cada aviso atendido para no tratar dos veces el mismo (no avisar dos veces al comprador).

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
