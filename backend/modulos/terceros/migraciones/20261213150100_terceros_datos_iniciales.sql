-- Datos iniciales del módulo terceros: parámetros, permisos y concesiones.
-- Los permisos y las concesiones son las filas `terceros.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('terceros.clientes_ver', 'terceros', 'Consultar clientes (RF-17)', FALSE),
 ('terceros.clientes_crear', 'terceros', 'Crear clientes', FALSE),
 ('terceros.clientes_modificar', 'terceros', 'Modificar clientes', FALSE),
 ('terceros.clientes_dar_baja', 'terceros', 'Dar de baja y reactivar clientes (PI-98)', FALSE),
 ('terceros.clientes_eliminar', 'terceros', 'Eliminar definitivamente clientes (PI-98, P-08)', FALSE),
 ('terceros.clientes_condiciones_modificar', 'terceros', 'Cambiar el periodo de facturación y el vencimiento de un cliente (PI-103, P-17)', FALSE),
 ('terceros.proveedores_ver', 'terceros', 'Consultar proveedores', FALSE),
 ('terceros.proveedores_crear', 'terceros', 'Crear proveedores', FALSE),
 ('terceros.proveedores_modificar', 'terceros', 'Modificar proveedores', FALSE),
 ('terceros.proveedores_dar_baja', 'terceros', 'Dar de baja y reactivar proveedores (PI-98)', FALSE),
 ('terceros.proveedores_eliminar', 'terceros', 'Eliminar definitivamente proveedores (PI-98, P-08)', FALSE),
 ('terceros.solicitudes_ver', 'terceros', 'Consultar las solicitudes de colaboración, incluido el correo de remitentes no registrados (RF-98, RN-13, RN-21)', FALSE),
 ('terceros.solicitudes_resolver', 'terceros', 'Responder al solicitante y aceptar o rechazar solicitudes de colaboración (RF-98, RN-13, PI-89)', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'terceros.clientes_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'ADMINISTRATIVO', 'terceros.clientes_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.clientes_ver', NULL, 'todos'
    UNION ALL SELECT 'VENTAS', 'terceros.clientes_ver', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'terceros.clientes_ver', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'terceros.clientes_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'terceros.clientes_crear', NULL, 'todos'
    UNION ALL SELECT 'ADMINISTRATIVO', 'terceros.clientes_crear', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.clientes_crear', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'terceros.clientes_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'terceros.clientes_modificar', NULL, 'todos'
    UNION ALL SELECT 'ADMINISTRATIVO', 'terceros.clientes_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.clientes_modificar', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'terceros.clientes_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'terceros.clientes_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'ADMINISTRATIVO', 'terceros.clientes_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.clientes_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'terceros.clientes_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'terceros.clientes_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.clientes_eliminar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'terceros.clientes_condiciones_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.clientes_condiciones_modificar', 'CONT', 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.clientes_condiciones_modificar', 'VENT', 'todos'
    UNION ALL SELECT 'ADMIN', 'terceros.proveedores_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMINISTRATIVO', 'terceros.proveedores_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.proveedores_ver', NULL, 'todos'
    UNION ALL SELECT 'COMPRAS', 'terceros.proveedores_ver', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'terceros.proveedores_ver', NULL, 'todos'
    UNION ALL SELECT 'ALMACEN', 'terceros.proveedores_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'terceros.proveedores_crear', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.proveedores_crear', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'terceros.proveedores_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'terceros.proveedores_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.proveedores_modificar', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'terceros.proveedores_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'terceros.proveedores_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.proveedores_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'terceros.proveedores_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'terceros.proveedores_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.proveedores_eliminar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'terceros.solicitudes_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.solicitudes_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'terceros.solicitudes_resolver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'terceros.solicitudes_resolver', NULL, 'todos'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
