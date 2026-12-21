-- Textos del bloque 6 de la hoja del cliente (21 dic 2026, tarde; RF-139, RN-27, ADR-0012):
-- foto del justificante de las entregas fallidas en «Rutas».
-- INSERT IGNORE: no pisa lo que ya estaba sembrado ni lo que se haya editado.
INSERT IGNORE INTO nucleo_contenido_texto (clave, pantalla, valor, descripcion) VALUES
 ('rutas.ver_foto', 'rutas', 'Ver foto', 'Texto de la interfaz.'),
 ('rutas.con_foto', 'rutas', 'Con foto', 'Texto de la interfaz.'),
 ('rutas.foto_titulo', 'rutas', 'Foto del justificante de la parada', 'Texto de la interfaz.'),
 ('rutas.cerrar_foto', 'rutas', 'Cerrar la foto', 'Texto de la interfaz.'),
 ('rutas.foto_denegada', 'rutas', 'No tienes permiso para ver la foto del justificante.', 'Texto de la interfaz.'),
 ('rutas.foto_no_hay', 'rutas', 'Esta parada no tiene foto del justificante.', 'Texto de la interfaz.');
