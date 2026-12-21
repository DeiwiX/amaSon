-- Texto del aviso de cobro a cuenta de un cliente acumulado (QA-19, PI-66), que llegó con el
-- bloque de Carlos (PR 201) después de sembrar los textos del frontend (QA-64, RN-27).
-- INSERT IGNORE: no pisa lo que ya estaba sembrado ni lo que se haya editado.
INSERT IGNORE INTO nucleo_contenido_texto (clave, pantalla, valor, descripcion) VALUES
 ('facturacion.cobro_a_cuenta', 'facturacion', 'Cobro registrado. Se facturará al cierre del periodo.', 'Texto de la interfaz.');
