-- Datos iniciales de envíos y paquetes (RF-23, RF-24, PI-12; ADR-0023).
--
-- Estados: una sola lista, la de envios_orden, con la equivalencia de PI-12 (preparado →
-- en_transito, enviado y en reparto → en_reparto, recibido → entregada, problema o fallo →
-- incidencia). visible_cliente: lo ve quien no tiene cuenta (PI-70).
INSERT IGNORE INTO envios_estado (codigo, nombre, orden, es_final, visible_cliente) VALUES
 ('recibida',           'Recibida',               10, FALSE, TRUE),
 ('en_preparacion',     'En preparación',         20, FALSE, TRUE),
 ('recogida_pendiente', 'Recogida pendiente',     30, FALSE, TRUE),
 ('recogida',           'Recogida',               40, FALSE, TRUE),
 ('en_transito',        'En transporte',          50, FALSE, TRUE),
 ('en_reparto',         'En reparto',             60, FALSE, TRUE),
 ('entregada',          'Entregada',              70, TRUE,  TRUE),
 ('en_centro',          'En el centro logístico', 80, FALSE, TRUE),
 ('devuelta',           'Devuelta',               90, TRUE,  TRUE),
 ('incidencia',         'Incidencia',             95, FALSE, TRUE),
 ('cancelada',          'Cancelada',              99, TRUE,  TRUE);

-- Tipos de paquete y tarifas a domicilio, los mismos de la PR 100 (RF-23, RF-24).
-- [PROVISIONAL · PI-15] Tamaños y precios ficticios; céntimos de euro (ADR-0007).
INSERT IGNORE INTO envios_tipo_paquete (codigo, nombre, peso_max_g, largo_max_mm, ancho_max_mm, alto_max_mm) VALUES
 ('CARTA',   'Carta o sobre',     500,  353, 250,  20),
 ('PAQ_PEQ', 'Paquete pequeño',  2000,  400, 300, 150),
 ('PAQ_MED', 'Paquete mediano', 10000,  600, 400, 400),
 ('PAQ_GRA', 'Paquete grande',  30000, 1000, 600, 600);

INSERT INTO envios_tarifa (tipo_paquete_id, modalidad, peso_desde_g, peso_hasta_g, precio_cent, moneda, vigente_desde)
SELECT t.id, 'domicilio', c.desde, c.hasta, c.precio, 'EUR', '2026-01-01'
FROM (
    SELECT 'CARTA' AS tipo, 0 AS desde, 500 AS hasta, 350 AS precio
    UNION ALL SELECT 'PAQ_PEQ', 0, 2000, 595
    UNION ALL SELECT 'PAQ_MED', 0, 5000, 895
    UNION ALL SELECT 'PAQ_MED', 5000, 10000, 1195
    UNION ALL SELECT 'PAQ_GRA', 0, 15000, 1495
    UNION ALL SELECT 'PAQ_GRA', 15000, 30000, 1995
) AS c
JOIN envios_tipo_paquete t ON t.codigo = c.tipo
WHERE NOT EXISTS (SELECT 1 FROM envios_tarifa x WHERE x.tipo_paquete_id = t.id AND x.modalidad = 'domicilio');
