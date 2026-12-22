-- Textos del pago con la pasarela de pruebas de Redsys en «Confirmar la compra» (PI-59, RF-139,
-- RN-27, ADR-0012). INSERT IGNORE: no pisa lo que se haya editado.
INSERT IGNORE INTO nucleo_contenido_texto (clave, pantalla, valor, descripcion) VALUES
 ('confirmar.metodo_redsys', 'confirmar', 'Tarjeta (pruebas de Redsys)', 'Texto de la interfaz.'),
 ('confirmar.redsys_ayuda', 'confirmar', 'Pagarás en la página de pruebas de Redsys con una tarjeta de prueba. No se cobra dinero real; no escribas tu tarjeta.', 'Texto de la interfaz.'),
 ('confirmar.redsys_esperando', 'confirmar', 'Termina el pago en la ventana de Redsys. Esta página se actualiza sola.', 'Texto de la interfaz.'),
 ('confirmar.redsys_abrir', 'confirmar', 'Abrir la página de pago', 'Texto de la interfaz.'),
 ('confirmar.redsys_dejar', 'confirmar', 'Dejar de esperar', 'Texto de la interfaz.'),
 ('confirmar.redsys_denegado', 'confirmar', 'El pago no se ha aceptado y no se ha creado ningún pedido. Puedes volver a intentarlo.', 'Texto de la interfaz.'),
 ('confirmar.redsys_sin_pedido', 'confirmar', 'El pago de prueba se aceptó, pero no hemos podido crear el pedido. No se ha cobrado dinero real.', 'Texto de la interfaz.'),
 ('confirmar.redsys_aceptado', 'confirmar', 'Pago de prueba aceptado por Redsys', 'Texto de la interfaz.');
