-- Textos de la hoja del cliente del 21 dic 2026 (RF-139, RN-27, ADR-0012): tipo y base del
-- vehículo en «Flota», número de servicio en «Rutas» y contadores de la ficha del punto.
-- INSERT IGNORE: no pisa lo que ya estaba sembrado ni lo que se haya editado.
INSERT IGNORE INTO nucleo_contenido_texto (clave, pantalla, valor, descripcion) VALUES
 ('flota.tipo_base_ayuda', 'flota', 'El tipo y la base numeran los servicios de reparto: cada ruta que sale de una base con un tipo de vehículo recibe el número siguiente, por ejemplo MLG-F-000001 (furgoneta) o MLG-M-000001 (monovolumen). Sin base, se usa MLG (Málaga).', 'Texto de la interfaz.'),
 ('rutas.servicio', 'rutas', 'Servicio', 'Texto de la interfaz.'),
 ('puntos.bloque_contadores', 'puntos', 'Actividad del punto', 'Texto de la interfaz.'),
 ('puntos.contador_servicios', 'puntos', 'Servicios', 'Texto de la interfaz.'),
 ('puntos.contador_entregados', 'puntos', 'Entregados en el punto', 'Texto de la interfaz.'),
 ('puntos.contador_recogidos', 'puntos', 'Recogidos por el cliente', 'Texto de la interfaz.'),
 ('puntos.contadores_ayuda', 'puntos', 'Servicios: envíos dirigidos a este punto, sin los cancelados. Entregados: los que el repartidor ya ha dejado aquí. Recogidos: los que el cliente ya se ha llevado.', 'Texto de la interfaz.');
