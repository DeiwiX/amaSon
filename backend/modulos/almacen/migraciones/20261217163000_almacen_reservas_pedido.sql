-- Reserva de existencias para los pedidos del Marketplace (RF-142, RF-143, RF-114)
-- [PROVISIONAL · PI-120, HU-19] [PROPUESTA · RL2]: esta tabla no está todavía en el modelo de
-- referencia (docs/bd/modelo/sql/10_almacen.sql).
--
-- Al confirmar una compra se reservan sus unidades en el almacén (sube
-- `almacen_existencia.cantidad_reservada` y bajan las disponibles que ve el comprador). Cuando la
-- orden de envío sale del almacén, la reserva se consume con un movimiento de salida que cita el
-- pedido; si la orden se cancela antes, la reserva se libera.
CREATE TABLE almacen_reserva (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    articulo_id                  BIGINT UNSIGNED NOT NULL,
    almacen_id                   BIGINT UNSIGNED NOT NULL,
    pedido_id                    BIGINT UNSIGNED NOT NULL COMMENT 'Pedido comercial. Sin FK: almacen no depende de pedidos.',
    cantidad                     INT UNSIGNED NOT NULL COMMENT 'Unidades reservadas; mayor que cero.',
    estado                       ENUM('reservada','consumida','liberada') NOT NULL DEFAULT 'reservada',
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

-- La salida que consume una reserva cita el pedido que la originó.
ALTER TABLE almacen_movimiento
    MODIFY origen_tipo ENUM('compra','albaran','devolucion','inventario','manual','pedido') NOT NULL
        COMMENT 'Documento que lo origina.',
    MODIFY origen_id BIGINT UNSIGNED NULL
        COMMENT 'Línea de compra, línea de albarán, devolución o pedido. Sin FK: almacen no depende de compras, facturación, envíos ni pedidos.';
