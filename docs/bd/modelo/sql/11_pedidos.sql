-- Módulo pedidos: Pedidos comerciales
-- Depende de: terceros, catalogo, ident
-- Pedidos de venta y sus líneas.

CREATE TABLE IF NOT EXISTS pedidos_pedido (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'PED-2026-000123.',
    cliente_id                   BIGINT UNSIGNED NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Fecha del pedido.',
    canal                        ENUM('portal','telefono','correo','otro','marketplace') NOT NULL COMMENT 'PI-10; marketplace: compra en el escaparate (RF-143) [PROPUESTA · RL2].',
    estado                       ENUM('en_preparacion','preparado','enviado','en_reparto','recibido','problema','cancelado') NOT NULL DEFAULT 'en_preparacion' COMMENT 'PI-12 más cancelado (RF-74).',
    servicio                     ENUM('pendiente','parcial','completo') NOT NULL DEFAULT 'pendiente' COMMENT 'Entregas parciales (PI-102).',
    direccion_entrega_id         BIGINT UNSIGNED NULL,
    moneda                       CHAR(3) NOT NULL COMMENT 'Moneda de todas sus líneas.',
    observaciones                VARCHAR(1000) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_pedidos_pedido_codigo (codigo),
    KEY ix_pedidos_pedido_1 (cliente_id, momento),
    KEY ix_pedidos_pedido_2 (estado),
    CONSTRAINT fk_pedidos_pedido_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_pedidos_pedido_direccion_entrega_id FOREIGN KEY (direccion_entrega_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Pedido comercial (de venta). No es un envío ni una factura (RF-18, RN-22). Teléfono y correo se registran igual que los del portal (PI-10).';

CREATE TABLE IF NOT EXISTS pedidos_linea (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    pedido_id                    BIGINT UNSIGNED NOT NULL,
    linea                        SMALLINT UNSIGNED NOT NULL COMMENT 'Número de línea.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL,
    precio_unitario_cent         BIGINT NOT NULL COMMENT 'Copia del precio al pedir.',
    descuento_pct                DECIMAL(5,2) NOT NULL DEFAULT 0,
    tipo_impuesto_id             BIGINT UNSIGNED NOT NULL,
    porcentaje_impuesto          DECIMAL(5,2) NOT NULL COMMENT 'Copia del porcentaje al pedir.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_pedidos_linea_1 (pedido_id, linea),
    CONSTRAINT fk_pedidos_linea_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_pedidos_linea_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_pedidos_linea_tipo_impuesto_id FOREIGN KEY (tipo_impuesto_id) REFERENCES catalogo_tipo_impuesto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_pedidos_linea_1 CHECK (cantidad > 0),
    CONSTRAINT ck_pedidos_linea_2 CHECK (precio_unitario_cent >= 0),
    CONSTRAINT ck_pedidos_linea_3 CHECK (descuento_pct BETWEEN 0 AND 100)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Líneas del pedido: uno o varios artículos (RN-22).';
