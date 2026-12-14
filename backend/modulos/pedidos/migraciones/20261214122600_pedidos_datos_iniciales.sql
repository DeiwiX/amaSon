-- Datos iniciales del módulo pedidos: permisos y concesiones.
-- Los permisos y las concesiones son las filas `pedidos.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('pedidos.pedidos_ver', 'pedidos', 'Consultar pedidos comerciales (RF-18, RN-22)', FALSE),
 ('pedidos.pedidos_crear', 'pedidos', 'Crear pedidos comerciales', FALSE),
 ('pedidos.pedidos_modificar', 'pedidos', 'Modificar pedidos comerciales', FALSE),
 ('pedidos.pedidos_dar_baja', 'pedidos', 'Dar de baja y reactivar pedidos comerciales (PI-98)', FALSE),
 ('pedidos.pedidos_eliminar', 'pedidos', 'Eliminar definitivamente pedidos comerciales (PI-98, P-08)', FALSE),
 ('pedidos.mis_pedidos_ver', 'pedidos', 'Consultar sus propios pedidos (RF-26, RF-70)', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'pedidos.pedidos_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'ADMINISTRATIVO', 'pedidos.pedidos_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'pedidos.pedidos_ver', NULL, 'todos'
    UNION ALL SELECT 'COMPRAS', 'pedidos.pedidos_ver', NULL, 'todos'
    UNION ALL SELECT 'VENTAS', 'pedidos.pedidos_ver', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'pedidos.pedidos_ver', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'pedidos.pedidos_ver', NULL, 'todos'
    UNION ALL SELECT 'ALMACEN', 'pedidos.pedidos_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'pedidos.pedidos_crear', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'pedidos.pedidos_crear', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'pedidos.pedidos_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'pedidos.pedidos_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'pedidos.pedidos_modificar', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'pedidos.pedidos_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'pedidos.pedidos_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'pedidos.pedidos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'pedidos.pedidos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'pedidos.pedidos_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'pedidos.pedidos_eliminar', NULL, 'propio'
    UNION ALL SELECT 'CLIENTE', 'pedidos.mis_pedidos_ver', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
