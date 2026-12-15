-- Módulo envios: órdenes de envío que Logística recibe del Marketplace (HU-17, RL2 §4).
-- [PROPUESTA · RL2] [PROVISIONAL] PI-120, PI-122.
--
-- La orden es el manifiesto con el que Logística admite, transporta y entrega la mercancía de un
-- pedido comercial: no es el pedido (RF-18, RF-20, RN-22) ni lleva precios ni condiciones de venta
-- (RL2 §6.3). Lleva copia de la dirección de entrega tal y como estaba al admitirla (RNF-08).
--
-- Estas dos tablas no están todavía en el modelo de referencia (docs/bd/modelo/sql/13_envios.sql):
-- son la propuesta de RL2 para la demo del Marketplace. Cuando se diseñe el ciclo completo de
-- envíos, paquetes y eventos (envios_envio, envios_paquete, envios_evento), la orden pasará a
-- originar un envío con etiqueta «comercial» (PI-14) y estas tablas se revisarán en el modelo.

CREATE TABLE IF NOT EXISTS envios_orden (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'ENV-2026-000123.',
    pedido_id                    BIGINT UNSIGNED NOT NULL COMMENT 'Pedido comercial que la origina (RN-22).',
    pedido_codigo                VARCHAR(20) NOT NULL COMMENT 'Número del pedido, para el seguimiento público (RF-26, PI-71).',
    cliente_usuario_id           BIGINT UNSIGNED NULL COMMENT 'Cuenta del cliente a la que avisar (HU-20, PI-122).',
    origen                       ENUM('almacen_propio','vendedor') NOT NULL COMMENT 'Dónde está la mercancía (RL2 §5, PI-120).',
    almacen_id                   BIGINT UNSIGNED NULL COMMENT 'Almacén propio de salida, si sale de uno.',
    unidades                     INT UNSIGNED NOT NULL COMMENT 'Unidades a transportar.',
    destinatario                 VARCHAR(150) NOT NULL COMMENT 'Quién recibe.',
    linea1                       VARCHAR(150) NOT NULL COMMENT 'Calle y número.',
    linea2                       VARCHAR(150) NULL COMMENT 'Piso, puerta...',
    codigo_postal                VARCHAR(10) NOT NULL,
    localidad                    VARCHAR(100) NOT NULL,
    provincia                    VARCHAR(100) NOT NULL,
    pais                         CHAR(2) NOT NULL DEFAULT 'ES' COMMENT 'ISO 3166-1.',
    direccion_destino_id         BIGINT UNSIGNED NULL COMMENT 'Dirección de la libreta del cliente de la que se copió.',
    plazo_entrega                DATE NOT NULL COMMENT 'Fecha comprometida de entrega.',
    estado                       ENUM('recibida','en_preparacion','en_transito','en_reparto','entregada','incidencia','cancelada') NOT NULL DEFAULT 'recibida',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_orden_codigo (codigo),
    KEY ix_envios_orden_1 (pedido_id),
    KEY ix_envios_orden_2 (pedido_codigo),
    KEY ix_envios_orden_3 (estado, creado_en),
    CONSTRAINT fk_envios_orden_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_cliente_usuario_id FOREIGN KEY (cliente_usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_direccion_destino_id FOREIGN KEY (direccion_destino_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_orden_1 CHECK ((origen = 'almacen_propio') = (almacen_id IS NOT NULL)),
    CONSTRAINT ck_envios_orden_2 CHECK (unidades > 0),
    CONSTRAINT ck_envios_orden_3 CHECK (pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$')
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Orden de envío del Marketplace a Logística (HU-17, RL2 §4). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS envios_orden_evento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL,
    estado                       ENUM('recibida','en_preparacion','en_transito','en_reparto','entregada','incidencia','cancelada') NOT NULL COMMENT 'Estado al que pasa.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Quién hizo el cambio.',
    nota                         VARCHAR(255) NULL COMMENT 'Explicación (obligatoria en una incidencia).',
    PRIMARY KEY (id),
    KEY ix_envios_orden_evento_1 (orden_id, momento),
    CONSTRAINT fk_envios_orden_evento_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_evento_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Historial de estados de una orden de envío (RF-25). Solo inserción.';
