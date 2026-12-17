-- Parámetros del pedido de compra automático (HU-49, cuarta parte; PI-99).
-- Son filas de `nucleo_parametro`, no columnas nuevas (D-07: las tablas de compras se copian tal
-- cual del modelo de datos). Se cambian desde la pantalla de parámetros sin parar el servidor.

INSERT IGNORE INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('compras.reposicion_activa', 'si', 'texto', 'Crear borradores de compra para los pedidos sin existencias (si/no). PI-99.'),
 ('compras.reposicion_intervalo_min', '5', 'entero', 'Cada cuántos minutos se revisan los pedidos sin existencias (PI-99).'),
 ('compras.almacen_destino_defecto', '', 'texto', 'Código del almacén al que manda el proveedor; vacío: el primero de alta (PI-99).');
