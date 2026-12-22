-- Textos del apartado «Dimensiones del paquete» de «Enviar un paquete» (RF-145, RF-23; RF-139,
-- RN-27, ADR-0012).
-- INSERT IGNORE: no pisa lo que ya estaba sembrado ni lo que se haya editado.
INSERT IGNORE INTO nucleo_contenido_texto (clave, pantalla, valor, descripcion) VALUES
 ('nuevo.medidas', 'nuevo', 'Dimensiones del paquete', 'Texto de la interfaz.'),
 ('nuevo.medidas_ayuda', 'nuevo', 'Mide el paquete ya cerrado, en centímetros. Tiene que caber en el tipo elegido.', 'Texto de la interfaz.'),
 ('nuevo.largo', 'nuevo', 'Largo (cm)', 'Texto de la interfaz.'),
 ('nuevo.ancho', 'nuevo', 'Ancho (cm)', 'Texto de la interfaz.'),
 ('nuevo.alto', 'nuevo', 'Alto (cm)', 'Texto de la interfaz.'),
 ('envio.medidas', 'envio', 'Medidas (largo × ancho × alto)', 'Texto de la interfaz.');
