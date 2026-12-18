-- Mercancía de un pedido que vuelve al almacén (RF-32, RN-08, RN-10; QA-26, QA-27).
-- Una reserva consumida (salió del almacén) pasa a «devuelta» cuando sus unidades vuelven: por una
-- devolución recibida en el centro o por una entrega que no se hizo y vuelve con la ruta.
-- También se apuntan como reservas consumidas las salidas por albarán de pedidos sin reserva
-- (QA-25), para saber qué ha salido de cada pedido y no descontarlo dos veces.
ALTER TABLE almacen_reserva
    MODIFY estado ENUM('reservada','consumida','liberada','devuelta') NOT NULL DEFAULT 'reservada';
