-- Textos de «Rutas» para añadir envíos, reordenar paradas y cambiar de repartidor (RF-139, RN-27).
INSERT IGNORE INTO nucleo_contenido_texto (clave, pantalla, valor, descripcion) VALUES
 ('rutas.cambiar_repartidor', 'rutas', 'Cambiar de repartidor', 'Texto de la interfaz.'),
 ('rutas.repartidor_cambiado', 'rutas', 'Repartidor cambiado', 'Texto de la interfaz.'),
 ('rutas.anadir_envios', 'rutas', 'Añadir envíos', 'Texto de la interfaz.'),
 ('rutas.anadir_seleccionados', 'rutas', 'Añadir los marcados', 'Texto de la interfaz.'),
 ('rutas.sin_envios_libres', 'rutas', 'No hay envíos preparados sin ruta.', 'Texto de la interfaz.'),
 ('rutas.envios_anadidos', 'rutas', 'Envíos añadidos a la ruta', 'Texto de la interfaz.'),
 ('rutas.fuera_de_ruta', 'rutas', 'Alguno queda lejos de la ruta: revisa el orden.', 'Texto de la interfaz.'),
 ('rutas.subir', 'rutas', 'Subir', 'Texto de la interfaz.'),
 ('rutas.bajar', 'rutas', 'Bajar', 'Texto de la interfaz.'),
 ('rutas.col_mover', 'rutas', 'Orden', 'Texto de la interfaz.'),
 ('rutas.bultos', 'rutas', 'bultos', 'Texto de la interfaz.');
