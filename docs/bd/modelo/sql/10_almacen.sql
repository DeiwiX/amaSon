-- Módulo almacen: Almacén e inventario
-- Depende de: catalogo, terceros, ident
-- Almacenes, ubicaciones, existencias y movimientos.

CREATE TABLE IF NOT EXISTS almacen_almacen (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    nombre                       VARCHAR(100) NOT NULL,
    direccion_id                 BIGINT UNSIGNED NOT NULL,
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_almacen_almacen_codigo (codigo),
    CONSTRAINT fk_almacen_almacen_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_almacen_almacen_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Almacenes; hoy uno, que es el centro logístico.';

CREATE TABLE IF NOT EXISTS almacen_ubicacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    codigo                       VARCHAR(30) NOT NULL COMMENT 'Pasillo-estante-hueco.',
    tipo                         ENUM('articulos','paquetes','devoluciones','cancelados','muelle') NOT NULL COMMENT 'Uso.',
    capacidad                    INT UNSIGNED NULL COMMENT 'Unidades o bultos.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_almacen_ubicacion_1 (almacen_id, codigo),
    CONSTRAINT fk_almacen_ubicacion_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE CASCADE ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Zonas y huecos del almacén (PI-17, PI-18: dentro de lo posible).';

CREATE TABLE IF NOT EXISTS almacen_existencia (
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Entera y >= 0 (PI-97).',
    cantidad_reservada           INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Comprometida en pedidos no servidos.',
    PRIMARY KEY (articulo_id, almacen_id),
    CONSTRAINT fk_almacen_existencia_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_existencia_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Existencias por artículo y almacén. Caché de los movimientos: solo la actualiza el servicio al registrar un movimiento.';

CREATE TABLE IF NOT EXISTS almacen_movimiento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    ubicacion_id                 BIGINT UNSIGNED NULL,
    tipo                         ENUM('entrada','salida','ajuste','devolucion','inventario','merma') NOT NULL,
    cantidad                     INT NOT NULL COMMENT 'Con signo; nunca 0.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    origen_tipo                  ENUM('compra','albaran','devolucion','inventario','manual','pedido') NOT NULL COMMENT 'Documento que lo origina; ''pedido'' al servir un pedido con reserva.',
    origen_id                    BIGINT UNSIGNED NULL COMMENT 'Línea de compra, línea de albarán o devolución. Sin FK: almacen no depende de compras, facturación ni envíos.',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Quién lo registró.',
    observaciones                VARCHAR(255) NULL,
    PRIMARY KEY (id),
    KEY ix_almacen_movimiento_1 (articulo_id, momento),
    KEY ix_almacen_movimiento_2 (origen_tipo, origen_id),
    CONSTRAINT fk_almacen_movimiento_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_movimiento_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_movimiento_ubicacion_id FOREIGN KEY (ubicacion_id) REFERENCES almacen_ubicacion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_movimiento_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_almacen_movimiento_1 CHECK (cantidad <> 0),
    CONSTRAINT ck_almacen_movimiento_2 CHECK (origen_tipo IN ('inventario','manual') OR origen_id IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Entradas, salidas y ajustes (PI-19, PI-22). Solo inserción.';

CREATE TABLE IF NOT EXISTS almacen_alerta_stock (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    cantidad                     INT NOT NULL COMMENT 'Existencias al saltar.',
    estado                       ENUM('abierta','atendida') NOT NULL DEFAULT 'abierta',
    abierta_clave                BIGINT UNSIGNED AS (IF(estado = 'abierta', articulo_id, NULL)) PERSISTENT,
    atendida_por                 BIGINT UNSIGNED NULL,
    atendida_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_almacen_alerta_stock_1 (abierta_clave, almacen_id),
    CONSTRAINT fk_almacen_alerta_stock_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_alerta_stock_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_alerta_stock_atendida_por FOREIGN KEY (atendida_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Avisos de existencias bajas a los departamentos correspondientes (RF-117, PI-100).';

CREATE TABLE IF NOT EXISTS almacen_reserva (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    pedido_id                    BIGINT UNSIGNED NOT NULL COMMENT 'Pedido comercial. Sin FK: almacen no depende de pedidos.',
    cantidad                     INT UNSIGNED NOT NULL COMMENT 'Unidades reservadas; mayor que cero.',
    estado                       ENUM('reservada','consumida','liberada','devuelta') NOT NULL DEFAULT 'reservada',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta de la reserva (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que la originó.',
    cerrado_en                   DATETIME(3) NULL COMMENT 'Cuándo se consumió o se liberó (UTC).',
    PRIMARY KEY (id),
    KEY ix_almacen_reserva_1 (pedido_id, estado),
    KEY ix_almacen_reserva_2 (articulo_id, almacen_id),
    CONSTRAINT fk_almacen_reserva_articulo_id FOREIGN KEY (articulo_id) REFERENCES catalogo_articulo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_almacen_reserva_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_almacen_reserva_1 CHECK (cantidad > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Unidades comprometidas en pedidos no servidos (PROVISIONAL, PI-120). Nunca se borran filas.';


-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('stock.minimo_defecto', '50', 'entero', 'Umbral de stock por defecto (PI-100).');
