-- Datos iniciales del módulo envios: permisos y concesiones de las órdenes de envío.
-- [PROPUESTA · RL2] Filas `envios.ordenes_*` que la propuesta de requisitos del Marketplace (HU-16)
-- añade a la matriz de permisos: Logística, Almacén y Administración. Después se gestionan a mano
-- (RN-17). El resto de filas `envios.*` de la matriz llegan con sus casos de uso.

INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('envios.ordenes_ver', 'envios', 'Consultar las órdenes de envío y su historial (HU-17, RL2)', FALSE),
 ('envios.ordenes_gestionar', 'envios', 'Cambiar el estado de las órdenes de envío (HU-17, HU-20)', FALSE);

-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'envios.ordenes_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'LOGISTICA', 'envios.ordenes_ver', NULL, 'todos'
    UNION ALL SELECT 'ALMACEN', 'envios.ordenes_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'envios.ordenes_gestionar', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'envios.ordenes_gestionar', NULL, 'todos'
    UNION ALL SELECT 'ALMACEN', 'envios.ordenes_gestionar', NULL, 'todos'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
