-- Vendedores externos del Marketplace, sus ofertas, las ventas divididas por vendedor con su
-- comisión y las valoraciones de los compradores (RL2 §3, §5) [PROPUESTA · RL2].
--
-- [PROVISIONAL · PI-119] «Colaborador» no es una tabla común: el vendedor tiene su ficha aquí y el
-- punto de recogida la suya en `puntos`; cada bloque con sus propios controladores (RL2 §5). Si un
-- comercio es las dos cosas, se reconoce por el mismo CIF y puede usar la misma cuenta (rol
-- COMERCIO). [PROVISIONAL · PI-123] El vendedor no opera hasta que Ventas aprueba su alta a mano.
-- [PROVISIONAL · PI-120] Las ofertas de vendedores salen siempre del vendedor (dropshipping).
-- Estas tablas no están todavía en el modelo de referencia (docs/bd/modelo).

CREATE TABLE IF NOT EXISTS marketplace_vendedor (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'VEN-000123.',
    razon_social                 VARCHAR(150) NOT NULL,
    documento_fiscal             VARCHAR(15) NOT NULL COMMENT 'CIF; enlaza con el punto de recogida si también lo es (PI-119).',
    email                        VARCHAR(254) NOT NULL,
    telefono                     VARCHAR(20) NULL,
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Cuenta del vendedor (rol COMERCIO).',
    estado                       ENUM('pendiente','activo','rechazado','suspendido') NOT NULL DEFAULT 'pendiente',
    comision_centesimas          INT UNSIGNED NOT NULL DEFAULT 1000 COMMENT 'Comisión de amaSón en centésimas de punto: 1000 = 10,00 %.',
    motivo                       VARCHAR(255) NULL COMMENT 'Motivo del rechazo o de la suspensión.',
    resuelto_por                 BIGINT UNSIGNED NULL,
    resuelto_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó; vacío si llegó por la solicitud pública.',
    actualizado_en               DATETIME(3) NULL,
    actualizado_por              BIGINT UNSIGNED NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_marketplace_vendedor_codigo (codigo),
    UNIQUE KEY uk_marketplace_vendedor_documento_fiscal (documento_fiscal),
    UNIQUE KEY uk_marketplace_vendedor_usuario_id (usuario_id),
    KEY ix_marketplace_vendedor_1 (estado),
    CONSTRAINT fk_marketplace_vendedor_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_marketplace_vendedor_1 CHECK (comision_centesimas <= 10000),
    CONSTRAINT ck_marketplace_vendedor_2 CHECK (estado <> 'activo' OR usuario_id IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Vendedor externo del Marketplace (RL2 §3). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS marketplace_oferta (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    vendedor_id                  BIGINT UNSIGNED NOT NULL,
    articulo_id                  BIGINT UNSIGNED NOT NULL COMMENT 'Artículo del catálogo común.',
    precio_venta_cent            BIGINT NOT NULL COMMENT 'Sin impuestos; el impuesto es el del artículo.',
    moneda                       CHAR(3) NOT NULL,
    existencias                  INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Unidades que declara el vendedor.',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    creado_por                   BIGINT UNSIGNED NULL,
    actualizado_en               DATETIME(3) NULL,
    actualizado_por              BIGINT UNSIGNED NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_marketplace_oferta_1 (vendedor_id, articulo_id),
    KEY ix_marketplace_oferta_1 (articulo_id, estado),
    CONSTRAINT fk_marketplace_oferta_vendedor_id FOREIGN KEY (vendedor_id) REFERENCES marketplace_vendedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_marketplace_oferta_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_marketplace_oferta_1 CHECK (precio_venta_cent >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Oferta de un vendedor sobre un artículo del catálogo. [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS marketplace_venta (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    pedido_id                    BIGINT UNSIGNED NOT NULL COMMENT 'Un pedido por vendedor y compra.',
    vendedor_id                  BIGINT UNSIGNED NULL COMMENT 'Vacío: vende amaSón.',
    comprador_usuario_id         BIGINT UNSIGNED NOT NULL,
    total_cent                   BIGINT NOT NULL COMMENT 'Total del pedido con impuestos.',
    comision_cent                BIGINT NOT NULL DEFAULT 0 COMMENT 'Parte de amaSón (PI-112).',
    moneda                       CHAR(3) NOT NULL,
    liquidada                    BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Pagada al vendedor [PROVISIONAL · PI-119].',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    PRIMARY KEY (id),
    UNIQUE KEY uk_marketplace_venta_pedido_id (pedido_id),
    KEY ix_marketplace_venta_1 (vendedor_id, liquidada),
    KEY ix_marketplace_venta_2 (comprador_usuario_id),
    CONSTRAINT fk_marketplace_venta_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_marketplace_venta_vendedor_id FOREIGN KEY (vendedor_id) REFERENCES marketplace_vendedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_marketplace_venta_comprador FOREIGN KEY (comprador_usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_marketplace_venta_1 CHECK (comision_cent >= 0 AND comision_cent <= total_cent)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Venta del Marketplace: pedido de cada vendedor con su comisión. [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS marketplace_valoracion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    venta_id                     BIGINT UNSIGNED NOT NULL,
    usuario_id                   BIGINT UNSIGNED NOT NULL,
    puntuacion                   TINYINT UNSIGNED NOT NULL COMMENT 'De 1 a 5.',
    comentario                   VARCHAR(500) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    PRIMARY KEY (id),
    UNIQUE KEY uk_marketplace_valoracion_venta_id (venta_id),
    CONSTRAINT fk_marketplace_valoracion_venta_id FOREIGN KEY (venta_id) REFERENCES marketplace_venta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_marketplace_valoracion_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_marketplace_valoracion_1 CHECK (puntuacion BETWEEN 1 AND 5)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Valoración del comprador a una venta entregada. [PROPUESTA · RL2]';

INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('marketplace.vendedores_gestionar', 'marketplace', 'Aprobar, rechazar y suspender vendedores y ver sus ventas y comisiones (RL2 §3, PI-119, PI-123)', FALSE),
 ('marketplace.mis_ofertas_gestionar', 'marketplace', 'Publicar sus ofertas y ver sus ventas como vendedor (RL2 §3)', FALSE);

INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'marketplace.vendedores_gestionar' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'JEFE_DEPTO', 'marketplace.vendedores_gestionar', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'marketplace.vendedores_gestionar', NULL, 'propio'
    UNION ALL SELECT 'COMERCIO', 'marketplace.mis_ofertas_gestionar', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
