-- Datos iniciales de los envíos de particulares (HU-87, HU-60): estados, tipos de paquete,
-- tarifas y el permiso para contratar envíos desde el portal. [PROPUESTA · RL2]
--
-- [PROVISIONAL · PI-15] Tipos, tamaños y precios ficticios: PI-15 solo dice «tarifa fija
-- personalizable por tamaños de paquete y pesos». Se cambian desde la aplicación con
-- `envios.tarifas_gestionar` (RF-24) sin tocar código.

-- Estados del envío (PI-70: visible_cliente indica si lo ve quien no tiene cuenta).
INSERT INTO envios_estado (codigo, nombre, orden, es_final, visible_cliente) VALUES
 ('solicitado',  'Solicitado',   10, FALSE, TRUE),
 ('recogido',    'Recogido',     20, FALSE, TRUE),
 ('en_almacen',  'En almacén',   30, FALSE, TRUE),
 ('en_transito', 'En tránsito',  40, FALSE, TRUE),
 ('en_reparto',  'En reparto',   50, FALSE, TRUE),
 ('entregado',   'Entregado',    60, TRUE,  TRUE),
 ('incidencia',  'Incidencia',   70, FALSE, TRUE),
 ('cancelado',   'Cancelado',    80, TRUE,  TRUE);

-- Tipos de paquete (RF-23): cartas y tres tamaños de paquete.
INSERT INTO envios_tipo_paquete (codigo, nombre, peso_max_g, largo_max_mm, ancho_max_mm, alto_max_mm) VALUES
 ('CARTA',   'Carta o sobre',     500,  353, 250,  20),
 ('PAQ_PEQ', 'Paquete pequeño',  2000,  400, 300, 150),
 ('PAQ_MED', 'Paquete mediano', 10000,  600, 400, 400),
 ('PAQ_GRA', 'Paquete grande',  30000, 1000, 600, 600);

-- Tarifas a domicilio por tramo de peso (RF-24). Céntimos de euro (ADR-0007).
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
JOIN envios_tipo_paquete t ON t.codigo = c.tipo;

-- Permiso nuevo: contratar envíos desde el portal (HU-87). [PROPUESTA · RL2]
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('envios.mis_envios_contratar', 'envios', 'Contratar envíos desde el portal de Logística (RF-19, RL2 §3)', FALSE);

INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, 'propio'
FROM ident_rol r JOIN ident_permiso p ON p.codigo = 'envios.mis_envios_contratar'
WHERE r.codigo = 'CLIENTE';
