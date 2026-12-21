-- Contadores de cada punto de entrega (hoja del cliente, 21 dic 2026; RF-58, RF-64).
-- Servicios hechos en el punto, pedidos entregados en él y pedidos recogidos en él. Son columnas
-- del propio punto para consultarlas sin recalcular, y las mantienen al día disparadores de la
-- base de datos, así que siempre cuadran con los datos de los que salen:
--   contador_servicios   ← reparto_servicio (disparadores de reparto).
--   contador_entregados  ← órdenes de envío con destino en el punto que llegan a él
--                          (estado «en_punto»; disparador de envios).
--   contador_recogidos   ← pedidos recogidos en el punto: los que el cliente recoge allí
--                          (envios_entrega_punto) y los que Logística recoge cuando el punto es el
--                          origen (estado «recogida»; disparadores de envios).
-- Nadie los escribe desde la aplicación: solo los disparadores.

ALTER TABLE puntos_punto
    ADD COLUMN contador_servicios INT UNSIGNED NOT NULL DEFAULT 0
        COMMENT 'Servicios hechos en el punto; lo mantiene un disparador.' AFTER activo,
    ADD COLUMN contador_entregados INT UNSIGNED NOT NULL DEFAULT 0
        COMMENT 'Pedidos entregados en el punto; lo mantiene un disparador.' AFTER contador_servicios,
    ADD COLUMN contador_recogidos INT UNSIGNED NOT NULL DEFAULT 0
        COMMENT 'Pedidos recogidos en el punto; lo mantiene un disparador.' AFTER contador_entregados;
