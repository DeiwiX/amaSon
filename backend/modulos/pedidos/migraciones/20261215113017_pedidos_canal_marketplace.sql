-- Canal «marketplace» del pedido comercial: compras confirmadas en el escaparate del
-- Marketplace (RF-142, RF-143, HU-18) [PROPUESTA · RL2]. Igual que el resto de canales, el
-- pedido se registra igual venga de donde venga (PI-10).
-- Copia fiel del modelo de datos de referencia (docs/bd/modelo/sql/11_pedidos.sql).

ALTER TABLE pedidos_pedido
    MODIFY COLUMN canal ENUM('portal','telefono','correo','otro','marketplace') NOT NULL
        COMMENT 'PI-10; marketplace: compra en el escaparate (RF-143) [PROPUESTA · RL2].';
