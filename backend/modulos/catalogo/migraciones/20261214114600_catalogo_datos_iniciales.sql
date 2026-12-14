-- Datos iniciales del módulo catalogo: tipos de impuesto, permisos y concesiones.
-- Los permisos y las concesiones son las filas `catalogo.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).

-- Tipos de IVA (PI-104), como en el modelo de datos de referencia.
INSERT INTO catalogo_tipo_impuesto (codigo, nombre, porcentaje, vigente_desde) VALUES
 ('IVA21', 'IVA general', 21.00, '2012-09-01'),
 ('IVA10', 'IVA reducido', 10.00, '2012-09-01'),
 ('IVA4', 'IVA superreducido', 4.00, '1995-01-01'),
 ('EXENTO', 'Exento', 0.00, '1993-01-01');

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('catalogo.articulos_ver', 'catalogo', 'Consultar artículos y sus proveedores', FALSE),
 ('catalogo.articulos_crear', 'catalogo', 'Crear artículos y sus proveedores', FALSE),
 ('catalogo.articulos_modificar', 'catalogo', 'Modificar artículos y sus proveedores', FALSE),
 ('catalogo.articulos_dar_baja', 'catalogo', 'Dar de baja y reactivar artículos y sus proveedores (PI-98)', FALSE),
 ('catalogo.articulos_eliminar', 'catalogo', 'Eliminar definitivamente artículos y sus proveedores (PI-98, P-08)', FALSE),
 ('catalogo.impuestos_gestionar', 'catalogo', 'Mantener los tipos de impuesto', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'catalogo.articulos_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'ADMINISTRATIVO', 'catalogo.articulos_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'catalogo.articulos_ver', NULL, 'todos'
    UNION ALL SELECT 'COMPRAS', 'catalogo.articulos_ver', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'catalogo.articulos_ver', NULL, 'todos'
    UNION ALL SELECT 'CONTABILIDAD', 'catalogo.articulos_ver', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'catalogo.articulos_ver', NULL, 'todos'
    UNION ALL SELECT 'ALMACEN', 'catalogo.articulos_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'catalogo.articulos_crear', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'catalogo.articulos_crear', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'catalogo.articulos_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'catalogo.articulos_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'catalogo.articulos_modificar', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'catalogo.articulos_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'catalogo.articulos_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'catalogo.articulos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'catalogo.articulos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'catalogo.articulos_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'catalogo.articulos_eliminar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'catalogo.impuestos_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'catalogo.impuestos_gestionar', 'CONT', 'todos'
    UNION ALL SELECT 'CONTABILIDAD', 'catalogo.impuestos_gestionar', NULL, 'todos'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
