-- Módulo envios: cada orden de envío tiene su envío y sus paquetes (RF-20, RF-21, RN-01, PI-14;
-- ADR-0023, plan de reparto PR 3).
--
-- 1. Un envío que nace de una orden guarda el destino en la propia orden (copiado al admitirla,
--    RNF-08): puede no tener dirección de la libreta ni punto de recogida.
ALTER TABLE envios_envio
    DROP CONSTRAINT ck_envios_envio_1;
ALTER TABLE envios_envio
    ADD CONSTRAINT ck_envios_envio_1 CHECK (
        (direccion_destino_id IS NULL) <> (punto_destino_id IS NULL)
        OR (orden_id IS NOT NULL AND direccion_destino_id IS NULL AND punto_destino_id IS NULL)
    );

-- 2. Paquete listo para salir: preparado en el almacén y a la espera de ruta (ADR-0023).
ALTER TABLE envios_paquete
    ADD COLUMN preparado_en DATETIME(3) NULL COMMENT 'Preparado y listo para salir (ADR-0023).' AFTER llegada_punto_en,
    ADD KEY ix_envios_paquete_3 (preparado_en);

-- 3. Quién provoca cada cambio de estado de una orden: una persona en el panel, el repartidor o
--    el sistema (reparto automático y simulador, ADR-0023).
ALTER TABLE envios_orden_evento
    ADD COLUMN origen ENUM('panel','app_repartidor','sistema') NOT NULL DEFAULT 'panel' COMMENT 'Quién provoca el cambio.' AFTER usuario_id;

-- 4. Cancelaciones, también durante el reparto (RN-10, RF-74, RF-82): tabla del modelo de
--    referencia (docs/bd/modelo/sql/13_envios.sql). El aviso al repartidor lo da `reparto` al oír
--    el suceso `envios.orden_cancelada`; `notificacion_id` va sin FK porque `envios` no depende de
--    `notif`.
CREATE TABLE IF NOT EXISTS envios_cancelacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    envio_id                     BIGINT UNSIGNED NULL,
    pedido_id                    BIGINT UNSIGNED NULL,
    solicitada_por               BIGINT UNSIGNED NULL COMMENT 'Usuario registrado...',
    email_solicitante            VARCHAR(254) NULL COMMENT '...o no registrado (PI-70).',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    estado_al_cancelar           VARCHAR(30) NOT NULL,
    durante_reparto              BOOLEAN NOT NULL DEFAULT FALSE,
    notificacion_id              BIGINT UNSIGNED NULL COMMENT 'Aviso al repartidor en tiempo real (RF-55), sin FK.',
    retorno_almacen_en           DATETIME(3) NULL,
    motivo                       VARCHAR(255) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_envios_cancelacion_1 (envio_id),
    CONSTRAINT fk_envios_cancelacion_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_cancelacion_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_cancelacion_solicitada_por FOREIGN KEY (solicitada_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_cancelacion_estado_al_cancelar FOREIGN KEY (estado_al_cancelar) REFERENCES envios_estado (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_cancelacion_1 CHECK (envio_id IS NOT NULL OR pedido_id IS NOT NULL),
    CONSTRAINT ck_envios_cancelacion_2 CHECK (solicitada_por IS NOT NULL OR email_solicitante IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cancelación de pedido o envío, también en reparto: no se entrega y vuelve al almacén (RN-10).';

-- 5. Peso de un paquete cuando no se sabe el de los artículos (RN-01).
INSERT IGNORE INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('envios.peso_defecto_g', '1000', 'entero', 'Peso de una unidad sin peso en el catálogo, en gramos (RN-01, ADR-0023).');

-- 6. Órdenes que ya existían: un envío y un paquete por orden, sin cambiar su estado. El número de
--    la orden es el código de seguimiento del envío y, con «-1», el código del paquete, que pesa
--    1000 g por unidad (el valor de envios.peso_defecto_g) hasta el tipo de paquete más grande.
INSERT INTO envios_envio (codigo_seguimiento, orden_id, etiqueta, pedido_id, remitente_nombre,
                          destinatario_nombre, direccion_destino_id, moneda, estado_codigo,
                          fecha_estimada, creado_por)
SELECT o.codigo, o.id, IF(o.tipo = 'devolucion', 'devolucion', 'comercial'), o.pedido_id,
       'amaSón', o.destinatario, o.direccion_destino_id, 'EUR', o.estado, o.plazo_entrega, o.creado_por
FROM envios_orden o
WHERE NOT EXISTS (SELECT 1 FROM envios_envio e WHERE e.orden_id = o.id);

INSERT INTO envios_paquete (envio_id, codigo_qr, tipo_paquete_id, peso_g, estado_codigo, almacen_id, creado_por)
SELECT x.id, CONCAT(x.codigo_seguimiento, '-1'),
       (SELECT t.id FROM envios_tipo_paquete t
        WHERE t.estado = 'alta' AND t.peso_max_g IS NOT NULL
        ORDER BY t.peso_max_g < x.peso, t.peso_max_g LIMIT 1),
       x.peso, x.estado_codigo, x.almacen_id, x.creado_por
FROM (
    SELECT e.id, e.codigo_seguimiento, e.estado_codigo, e.creado_por,
           -- Unidades × peso por defecto, hasta el tipo de paquete más grande.
           LEAST(o.unidades * 1000,
                 (SELECT MAX(t.peso_max_g) FROM envios_tipo_paquete t WHERE t.estado = 'alta')) AS peso,
           IF(o.origen = 'almacen_propio' AND o.estado IN ('recibida', 'en_preparacion'),
              o.almacen_id, NULL) AS almacen_id
    FROM envios_envio e
    JOIN envios_orden o ON o.id = e.orden_id
    WHERE NOT EXISTS (SELECT 1 FROM envios_paquete p WHERE p.envio_id = e.id)
) AS x;
