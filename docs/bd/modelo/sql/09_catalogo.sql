-- Módulo catalogo: Catálogo
-- Depende de: terceros
-- Artículos, impuestos y proveedores de cada artículo.

CREATE TABLE IF NOT EXISTS catalogo_tipo_impuesto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'IVA21, IVA10, IVA4, EXENTO.',
    nombre                       VARCHAR(60) NOT NULL,
    porcentaje                   DECIMAL(5,2) NOT NULL COMMENT '21.00',
    vigente_desde                DATE NOT NULL,
    vigente_hasta                DATE NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_catalogo_tipo_impuesto_codigo (codigo),
    CONSTRAINT ck_catalogo_tipo_impuesto_1 CHECK (porcentaje >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Tipos de IVA: 21, 10, 4 % o exento (PI-104).';

CREATE TABLE IF NOT EXISTS catalogo_articulo (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'ART-000123 o SKU (PI-97).',
    ean                          VARCHAR(14) NULL COMMENT 'Código de barras.',
    nombre                       VARCHAR(150) NOT NULL,
    descripcion                  TEXT NULL,
    fabricante                   VARCHAR(100) NULL COMMENT 'PI-04.',
    precio_venta_cent            BIGINT NOT NULL COMMENT 'Precio actual sin IVA. Sus cambios quedan en nucleo_auditoria.',
    moneda                       CHAR(3) NOT NULL COMMENT 'ADR-0007.',
    tipo_impuesto_id             BIGINT UNSIGNED NOT NULL,
    peso_g                       INT UNSIGNED NULL COMMENT 'Tamaño y peso (PI-04), para tarifa y vehículo (RN-01).',
    largo_mm                     INT UNSIGNED NULL,
    ancho_mm                     INT UNSIGNED NULL,
    alto_mm                      INT UNSIGNED NULL,
    gestiona_stock               BOOLEAN NOT NULL DEFAULT TRUE COMMENT 'amaSón puede comprar stock propio (PI-16).',
    stock_minimo                 INT UNSIGNED NULL COMMENT 'Umbral de aviso; si es nulo se usa el parámetro (50 por defecto, PI-100).',
    origen_stock                 ENUM('almacen_propio','vendedor') NOT NULL DEFAULT 'almacen_propio' COMMENT 'De dónde sale la mercancía al venderla en el Marketplace (HU-21) [PROVISIONAL · PI-120].',
    codigo_origen                VARCHAR(40) NULL COMMENT 'Migración (RF-06).',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_catalogo_articulo_codigo (codigo),
    UNIQUE KEY uk_catalogo_articulo_ean (ean),
    CONSTRAINT fk_catalogo_articulo_tipo_impuesto_id FOREIGN KEY (tipo_impuesto_id) REFERENCES catalogo_tipo_impuesto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_catalogo_articulo_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL),
    CONSTRAINT ck_catalogo_articulo_1 CHECK (precio_venta_cent >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Ficha del artículo (PI-04, PI-97).';

CREATE TABLE IF NOT EXISTS catalogo_articulo_proveedor (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    proveedor_id                 BIGINT UNSIGNED NOT NULL,
    referencia_proveedor         VARCHAR(60) NULL,
    precio_compra_cent           BIGINT NOT NULL COMMENT 'Precio de compra sin IVA.',
    moneda                       CHAR(3) NOT NULL,
    plazo_entrega_dias           SMALLINT UNSIGNED NULL,
    preferente                   BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Proveedor al que se compra automáticamente.',
    preferente_clave             BIGINT UNSIGNED AS (IF(preferente, articulo_id, NULL)) PERSISTENT,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_catalogo_articulo_proveedor_1 (articulo_id, proveedor_id),
    UNIQUE KEY uk_catalogo_articulo_proveedor_2 (preferente_clave),
    CONSTRAINT fk_catalogo_articulo_proveedor_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_catalogo_articulo_proveedor_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_catalogo_articulo_proveedor_1 CHECK (precio_compra_cent >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Qué proveedores sirven cada artículo; uno es el preferente (PI-99).';

CREATE TABLE IF NOT EXISTS catalogo_articulo_imagen (
    articulo_id                  BIGINT UNSIGNED NOT NULL COMMENT 'Artículo al que pertenece la foto.',
    datos                        MEDIUMBLOB NOT NULL COMMENT 'Contenido binario de la imagen.',
    tipo_mime                    ENUM('image/png','image/jpeg','image/webp','image/svg+xml') NOT NULL COMMENT 'Formato, reconocido por el contenido.',
    tamano_bytes                 INT UNSIGNED NOT NULL COMMENT 'Tamaño; máximo según el parámetro contenidos.imagen_max_bytes.',
    ancho                        SMALLINT UNSIGNED NULL COMMENT 'Ancho en píxeles, si se conoce.',
    alto                         SMALLINT UNSIGNED NULL COMMENT 'Alto en píxeles, si se conoce.',
    huella                       CHAR(64) NOT NULL COMMENT 'SHA-256 de datos: la aplicación la usa para la caché (RNF-03).',
    texto_alternativo            VARCHAR(255) NOT NULL COMMENT 'Descripción para lectores de pantalla y si la imagen no carga.',
    actualizado_en               DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Último cambio (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario que la subió. Sin FK, como en la auditoría.',
    PRIMARY KEY (articulo_id),
    CONSTRAINT fk_catalogo_articulo_imagen_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Foto de cada artículo [PROPUESTA · RF-142].';


INSERT INTO catalogo_tipo_impuesto (codigo, nombre, porcentaje, vigente_desde) VALUES
 ('IVA21', 'IVA general', 21.00, '2012-09-01'),
 ('IVA10', 'IVA reducido', 10.00, '2012-09-01'),
 ('IVA4', 'IVA superreducido', 4.00, '1995-01-01'),
 ('EXENTO', 'Exento', 0.00, '1993-01-01');
