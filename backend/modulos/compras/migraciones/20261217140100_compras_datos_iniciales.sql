-- Datos iniciales del módulo compras: permisos y concesiones.
-- Los permisos y las concesiones son las filas `compras.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).
-- «Su dpto.» se guarda como ámbito `propio`: pedidos de compra, departamento Compras (COMP);
-- facturas y pagos, departamento Contabilidad (CONT).

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('compras.pedidos_ver', 'compras', 'Consultar pedidos de compra (RF-113)', FALSE),
 ('compras.pedidos_crear', 'compras', 'Crear pedidos de compra (RF-113, PI-16, PI-99)', FALSE),
 ('compras.pedidos_modificar', 'compras', 'Modificar pedidos de compra', FALSE),
 ('compras.pedidos_dar_baja', 'compras', 'Dar de baja y reactivar pedidos de compra (PI-98)', FALSE),
 ('compras.pedidos_eliminar', 'compras', 'Eliminar definitivamente pedidos de compra (PI-98, P-08)', FALSE),
 ('compras.facturas_ver', 'compras', 'Consultar facturas de proveedor (PI-101)', FALSE),
 ('compras.facturas_gestionar', 'compras', 'Registrar y corregir facturas de proveedor (PI-101)', FALSE),
 ('compras.pagos_ver', 'compras', 'Consultar pagos a proveedores (PI-101)', TRUE),
 ('compras.pagos_registrar', 'compras', 'Registrar pagos a proveedores (PI-101)', TRUE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'compras.pedidos_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'JEFE_DEPTO', 'compras.pedidos_ver', NULL, 'todos'
    UNION ALL SELECT 'COMPRAS', 'compras.pedidos_ver', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'compras.pedidos_ver', NULL, 'todos'
    UNION ALL SELECT 'ALMACEN', 'compras.pedidos_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'compras.pedidos_crear', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'compras.pedidos_crear', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'compras.pedidos_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'compras.pedidos_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'compras.pedidos_modificar', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'compras.pedidos_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'compras.pedidos_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'compras.pedidos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'compras.pedidos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'compras.pedidos_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'compras.pedidos_eliminar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'compras.facturas_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'compras.facturas_ver', NULL, 'todos'
    UNION ALL SELECT 'COMPRAS', 'compras.facturas_ver', NULL, 'todos'
    UNION ALL SELECT 'CONTABILIDAD', 'compras.facturas_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'compras.facturas_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'compras.facturas_gestionar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'compras.facturas_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'compras.pagos_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'compras.pagos_ver', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'compras.pagos_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'compras.pagos_registrar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'compras.pagos_registrar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'compras.pagos_registrar', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
