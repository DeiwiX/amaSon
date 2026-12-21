-- Tablas del módulo compras (RF-113, RN-22; PI-16, PI-99, PI-101).
-- Copia fiel del modelo de datos de referencia (docs/bd/modelo/sql/12_compras.sql). Si cambia el
-- esquema, se cambia primero el modelo y después se añade aquí una migración nueva.
--
-- Las facturas de proveedor, su desglose de IVA, los pagos y la vista del IVA soportado se crean
-- ya, aunque sus casos de uso llegan después (HU-49, PR 3).

CREATE TABLE IF NOT EXISTS compras_pedido (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    proveedor_id                 BIGINT UNSIGNED NOT NULL,
    pedido_venta_id              BIGINT UNSIGNED NULL COMMENT 'Pedido de cliente que lo origina.',
    almacen_destino_id           BIGINT UNSIGNED NOT NULL COMMENT 'El proveedor envía al centro logístico (PI-99).',
    fecha                        DATE NOT NULL,
    estado                       ENUM('borrador','enviado','confirmado','recibido_parcial','recibido','cancelado') NOT NULL DEFAULT 'borrador',
    moneda                       CHAR(3) NOT NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_compras_pedido_codigo (codigo),
    CONSTRAINT fk_compras_pedido_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_pedido_pedido_venta_id FOREIGN KEY (pedido_venta_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_pedido_almacen_destino_id FOREIGN KEY (almacen_destino_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Pedido a proveedor. Se genera solo al confirmar un pedido sin stock propio (PI-99) o a mano para comprar stock (PI-16).';

CREATE TABLE IF NOT EXISTS compras_linea (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    pedido_id                    BIGINT UNSIGNED NOT NULL,
    linea                        SMALLINT UNSIGNED NOT NULL,
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL,
    precio_unitario_cent         BIGINT NOT NULL,
    porcentaje_impuesto          DECIMAL(5,2) NOT NULL,
    cantidad_recibida            INT UNSIGNED NOT NULL DEFAULT 0,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_compras_linea_1 (pedido_id, linea),
    CONSTRAINT fk_compras_linea_pedido_id FOREIGN KEY (pedido_id) REFERENCES compras_pedido (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_linea_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_compras_linea_1 CHECK (cantidad > 0),
    CONSTRAINT ck_compras_linea_2 CHECK (cantidad_recibida <= cantidad)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Líneas del pedido a proveedor.';

CREATE TABLE IF NOT EXISTS compras_factura (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    proveedor_id                 BIGINT UNSIGNED NOT NULL,
    numero_proveedor             VARCHAR(40) NOT NULL COMMENT 'Número que pone el proveedor.',
    pedido_id                    BIGINT UNSIGNED NULL COMMENT 'Pedido que factura.',
    fecha                        DATE NOT NULL,
    vencimiento                  DATE NULL,
    moneda                       CHAR(3) NOT NULL,
    total_cent                   BIGINT NOT NULL COMMENT 'Total con IVA, tal como figura en la factura.',
    documento_id                 BIGINT UNSIGNED NULL COMMENT 'PDF recibido.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_compras_factura_1 (proveedor_id, numero_proveedor),
    CONSTRAINT fk_compras_factura_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_factura_pedido_id FOREIGN KEY (pedido_id) REFERENCES compras_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_compras_factura_documento_id FOREIGN KEY (documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Factura recibida del proveedor (PI-99, PI-101).';

CREATE TABLE IF NOT EXISTS compras_factura_impuesto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    factura_id                   BIGINT UNSIGNED NOT NULL,
    porcentaje                   DECIMAL(5,2) NOT NULL,
    base_cent                    BIGINT NOT NULL,
    cuota_cent                   BIGINT NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_compras_factura_impuesto_1 (factura_id, porcentaje),
    CONSTRAINT fk_compras_factura_impuesto_factura_id FOREIGN KEY (factura_id) REFERENCES compras_factura (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Desglose de IVA soportado por tipo, para el resumen trimestral (PI-101).';

CREATE TABLE IF NOT EXISTS compras_pago (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    factura_id                   BIGINT UNSIGNED NOT NULL,
    fecha                        DATE NOT NULL,
    importe_cent                 BIGINT NOT NULL,
    moneda                       CHAR(3) NOT NULL,
    metodo                       ENUM('transferencia','tarjeta','efectivo','domiciliacion') NOT NULL,
    referencia                   VARCHAR(80) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    CONSTRAINT fk_compras_pago_factura_id FOREIGN KEY (factura_id) REFERENCES compras_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_compras_pago_1 CHECK (importe_cent > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Pagos a proveedores (PI-101).';


-- Resumen trimestral de IVA soportado (PI-101)
CREATE OR REPLACE VIEW compras_v_iva_trimestre AS
SELECT YEAR(f.fecha) AS anio, QUARTER(f.fecha) AS trimestre, f.moneda, i.porcentaje,
       SUM(i.base_cent) AS base_cent, SUM(i.cuota_cent) AS cuota_cent
FROM compras_factura f JOIN compras_factura_impuesto i ON i.factura_id = f.id
GROUP BY YEAR(f.fecha), QUARTER(f.fecha), f.moneda, i.porcentaje;
