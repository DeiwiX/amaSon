-- Textos del bloque 1 de la hoja del cliente (21 dic 2026, tarde; RF-139, RN-27, ADR-0012).
-- Los contadores del punto cambian de significado (servicios por punto y recogidos también en
-- el origen) y el código MLG-F-000001 pasa a ser el del viaje del día. Solo se cambian los textos
-- que nadie ha editado (versión 1 y el valor sembrado), para no pisar lo que haya cambiado nadie.
UPDATE nucleo_contenido_texto SET valor = 'Recogidos en el punto'
 WHERE clave = 'puntos.contador_recogidos' AND idioma = 'es' AND version = 1 AND valor = 'Recogidos por el cliente';
UPDATE nucleo_contenido_texto SET valor = 'Servicios: veces que un vehículo ha pasado por el punto para entregar o recoger. Entregados: pedidos con destino en este punto que ya han llegado. Recogidos: pedidos recogidos aquí, por el cliente o por Logística cuando el punto es su origen. Se actualizan solos.'
 WHERE clave = 'puntos.contadores_ayuda' AND idioma = 'es' AND version = 1 AND valor = 'Servicios: envíos dirigidos a este punto, sin los cancelados. Entregados: los que el repartidor ya ha dejado aquí. Recogidos: los que el cliente ya se ha llevado.';
UPDATE nucleo_contenido_texto SET valor = 'El tipo solo puede ser furgoneta o monovolumen. La base es de dónde sale el vehículo y numera sus viajes del día: MLG-F-000001 (furgoneta) o MLG-M-000001 (monovolumen). Sin base, se usa MLG (Málaga).'
 WHERE clave = 'flota.tipo_base_ayuda' AND idioma = 'es' AND version = 1 AND valor = 'El tipo y la base numeran los servicios de reparto: cada ruta que sale de una base con un tipo de vehículo recibe el número siguiente, por ejemplo MLG-F-000001 (furgoneta) o MLG-M-000001 (monovolumen). Sin base, se usa MLG (Málaga).';
UPDATE nucleo_contenido_texto SET valor = 'Viaje'
 WHERE clave = 'rutas.servicio' AND idioma = 'es' AND version = 1 AND valor = 'Servicio';
