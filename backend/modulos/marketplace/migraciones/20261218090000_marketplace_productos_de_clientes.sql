-- Productos que proponen los clientes para vender en el Marketplace y que publica administración
-- (RF-146) [PROPUESTA]. Petición del Product Owner del 18 dic 2026.
--
-- El cliente dado de alta por administración (PI-68) rellena la ficha del producto; queda
-- `pendiente` hasta que administración la publica (se crea el artículo del catálogo con origen
-- `vendedor`, y el cliente queda como su proveedor preferente) o la rechaza con un motivo.
-- [PROVISIONAL · PI-119] El vendedor no tiene ficha propia: es el cliente, y como proveedor se le
-- reconoce por su documento fiscal. [PROVISIONAL · PI-09] Falta el sí de Ventas a los vendedores
-- externos. Esta tabla no está todavía en el modelo de referencia (docs/bd/modelo).

CREATE TABLE IF NOT EXISTS marketplace_producto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'PRP-000123.',
    cliente_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Cliente que lo vende.',
    nombre                       VARCHAR(150) NOT NULL,
    descripcion                  TEXT NOT NULL COMMENT 'Para el comprador.',
    fabricante                   VARCHAR(100) NULL COMMENT 'Marca o fabricante.',
    ean                          VARCHAR(14) NULL COMMENT 'Código de barras, si lo tiene.',
    precio_venta_cent            BIGINT NOT NULL COMMENT 'Precio que propone el cliente, sin impuestos.',
    moneda                       CHAR(3) NOT NULL COMMENT 'ADR-0007.',
    peso_g                       INT UNSIGNED NULL COMMENT 'Para la tarifa y el vehículo (RN-01).',
    largo_mm                     INT UNSIGNED NULL,
    ancho_mm                     INT UNSIGNED NULL,
    alto_mm                      INT UNSIGNED NULL,
    estado                       ENUM('pendiente','publicado','rechazado','retirado') NOT NULL DEFAULT 'pendiente',
    motivo                       VARCHAR(500) NULL COMMENT 'Motivo del rechazo o de la retirada.',
    articulo_id                  BIGINT UNSIGNED NULL COMMENT 'Artículo del catálogo creado al publicarlo.',
    revisado_por                 BIGINT UNSIGNED NULL COMMENT 'Quién lo publicó o lo rechazó por última vez.',
    revisado_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_marketplace_producto_codigo (codigo),
    UNIQUE KEY uk_marketplace_producto_articulo_id (articulo_id),
    KEY ix_marketplace_producto_1 (cliente_id, estado),
    KEY ix_marketplace_producto_2 (estado, creado_en),
    CONSTRAINT fk_marketplace_producto_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_marketplace_producto_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_marketplace_producto_1 CHECK (precio_venta_cent >= 0),
    CONSTRAINT ck_marketplace_producto_2 CHECK (estado <> 'publicado' OR articulo_id IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Producto propuesto por un cliente para el Marketplace (RF-146). [PROPUESTA]';

INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('marketplace.mis_productos_proponer', 'marketplace', 'Proponer productos propios para vender en el Marketplace y seguir su revisión (RF-146)', FALSE),
 ('marketplace.productos_publicar', 'marketplace', 'Revisar, publicar, rechazar y retirar los productos que proponen los clientes (RF-146)', FALSE);

-- Concesiones iniciales; después se gestionan a mano (RN-17). El superadministrador lo puede todo.
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, c.ambito
FROM (
    SELECT 'CLIENTE' AS rol, 'marketplace.mis_productos_proponer' AS permiso, 'propio' AS ambito
    UNION ALL SELECT 'ADMIN', 'marketplace.productos_publicar', 'todos'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso;
