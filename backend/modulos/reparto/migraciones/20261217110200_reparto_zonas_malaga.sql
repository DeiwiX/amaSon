-- Datos de prueba (RF-06): zonas de reparto de Málaga por código postal y el centro aproximado de
-- cada código postal, para dar coordenadas a las direcciones sin geocodificación externa (PI-28,
-- RNF-18, D-13 de ADR-0023). Son valores aproximados, no datos oficiales; se cambian desde la
-- aplicación (zonas) o a mano en la BD (centros).
INSERT IGNORE INTO reparto_zona (codigo, nombre, codigos_postales) VALUES
 ('MLG-CENTRO', 'Málaga Centro', '["29001","29005","29008","29012","29015"]'),
 ('MLG-ESTE', 'Málaga Este', '["29016","29017","29018"]'),
 ('MLG-NORTE', 'Málaga Norte', '["29009","29011","29013","29014"]'),
 ('MLG-OESTE', 'Málaga Oeste', '["29002","29006","29007"]'),
 ('MLG-CADIZ', 'Carretera de Cádiz', '["29003","29004"]'),
 ('MLG-TEATINOS', 'Teatinos', '["29010"]');

INSERT IGNORE INTO reparto_codigo_postal (codigo_postal, latitud, longitud, zona_id)
SELECT c.cp, c.lat, c.lon, z.id
FROM (
    SELECT '29001' AS cp, 36.718600 AS lat, -4.420600 AS lon, 'MLG-CENTRO' AS zona
    UNION ALL SELECT '29005', 36.723000, -4.423000, 'MLG-CENTRO'
    UNION ALL SELECT '29008', 36.725000, -4.428000, 'MLG-CENTRO'
    UNION ALL SELECT '29012', 36.727000, -4.415000, 'MLG-CENTRO'
    UNION ALL SELECT '29015', 36.723000, -4.413000, 'MLG-CENTRO'
    UNION ALL SELECT '29016', 36.718000, -4.400000, 'MLG-ESTE'
    UNION ALL SELECT '29017', 36.720000, -4.370000, 'MLG-ESTE'
    UNION ALL SELECT '29018', 36.723000, -4.355000, 'MLG-ESTE'
    UNION ALL SELECT '29009', 36.731000, -4.438000, 'MLG-NORTE'
    UNION ALL SELECT '29011', 36.735000, -4.433000, 'MLG-NORTE'
    UNION ALL SELECT '29013', 36.740000, -4.415000, 'MLG-NORTE'
    UNION ALL SELECT '29014', 36.747000, -4.425000, 'MLG-NORTE'
    UNION ALL SELECT '29002', 36.711000, -4.431000, 'MLG-OESTE'
    UNION ALL SELECT '29006', 36.713000, -4.458000, 'MLG-OESTE'
    UNION ALL SELECT '29007', 36.728000, -4.443000, 'MLG-OESTE'
    UNION ALL SELECT '29003', 36.702000, -4.446000, 'MLG-CADIZ'
    UNION ALL SELECT '29004', 36.693000, -4.460000, 'MLG-CADIZ'
    UNION ALL SELECT '29010', 36.730000, -4.465000, 'MLG-TEATINOS'
) AS c
JOIN reparto_zona z ON z.codigo = c.zona;
