-- Textos del bloque 2 de la hoja del cliente (21 dic 2026, tarde; RF-139, RN-27, ADR-0012):
-- pestañas «Bases», «Rutas fijas» y «Servicios» de Flota y pedido entre puntos en «Envíos».
-- INSERT IGNORE: no pisa lo que ya estaba sembrado ni lo que se haya editado.
INSERT IGNORE INTO nucleo_contenido_texto (clave, pantalla, valor, descripcion) VALUES
 ('flota.pestana_bases', 'flota', 'Bases', 'Texto de la interfaz.'),
 ('flota.pestana_rutas', 'flota', 'Rutas fijas', 'Texto de la interfaz.'),
 ('flota.pestana_servicios', 'flota', 'Servicios', 'Texto de la interfaz.'),
 ('flota.nueva_base', 'flota', 'Nueva base', 'Texto de la interfaz.'),
 ('flota.nueva_ruta', 'flota', 'Nueva ruta fija', 'Texto de la interfaz.'),
 ('flota.nuevo_servicio', 'flota', 'Nuevo servicio', 'Texto de la interfaz.'),
 ('flota.vacio_bases', 'flota', 'No hay bases con ese filtro.', 'Texto de la interfaz.'),
 ('flota.vacio_rutas', 'flota', 'No hay rutas fijas con esos filtros.', 'Texto de la interfaz.'),
 ('flota.vacio_servicios', 'flota', 'No hay servicios con esos filtros.', 'Texto de la interfaz.'),
 ('flota.bases_ayuda', 'flota', 'Cada vehículo sale de una base. El código (de 2 a 10 letras o cifras, por ejemplo MLG) no cambia una vez creada. Para dar de baja una base no puede tener vehículos ni rutas fijas de alta; para eliminarla, no puede tener ninguno.', 'Texto de la interfaz.'),
 ('flota.rutas_ayuda', 'flota', 'Una ruta fija es el recorrido habitual por varios puntos de entrega, en orden. Un punto puede estar en varias rutas. El vehículo que la hace tiene que salir de la misma base. No es el viaje de un día: ese se planifica en «Rutas».', 'Texto de la interfaz.'),
 ('flota.servicios_ayuda', 'flota', 'Cada punto numera sus servicios desde 1: el 1 del punto A y el 1 del punto B son distintos. Si dejas el número vacío se usa el siguiente libre. Al iniciar una ruta del día se apunta solo un servicio de entrega en cada punto por el que pasa.', 'Texto de la interfaz.'),
 ('flota.ruta_vehiculo_ayuda', 'flota', 'Solo salen las rutas fijas de alta de la base elegida.', 'Texto de la interfaz.'),
 ('flota.puntos_ruta_ayuda', 'flota', 'Añade los puntos en el orden en que se recorren. Puedes subirlos, bajarlos o quitarlos.', 'Texto de la interfaz.'),
 ('ordenes.nuevo_pedido', 'ordenes', 'Nuevo pedido entre puntos', 'Texto de la interfaz.'),
 ('ordenes.modificar_pedido', 'ordenes', 'Modificar el pedido', 'Texto de la interfaz.'),
 ('ordenes.eliminar_pedido', 'ordenes', 'Eliminar el pedido', 'Texto de la interfaz.'),
 ('ordenes.pedido_puntos_ayuda', 'ordenes', 'Un pedido entre puntos se recoge en el punto de origen y se lleva al de destino, que tienen que ser distintos y estar de alta. Sigue el mismo camino que las demás órdenes. Se puede cambiar mientras no ha salido; solo se elimina recién dado de alta (después, se cancela).', 'Texto de la interfaz.');
