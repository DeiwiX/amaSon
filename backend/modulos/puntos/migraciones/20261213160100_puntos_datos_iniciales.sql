-- Datos iniciales del módulo puntos: parámetros, permisos y concesiones.
-- Los permisos y las concesiones son las filas `puntos.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).

-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('puntos.dias_custodia', '3', 'entero', 'Días que un punto de recogida guarda un paquete (PI-45).');

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('puntos.puntos_ver', 'puntos', 'Consultar puntos de recogida y horarios', FALSE),
 ('puntos.puntos_crear', 'puntos', 'Dar de alta un comercio colaborador como punto (RN-13)', FALSE),
 ('puntos.puntos_modificar', 'puntos', 'Modificar datos y horarios de un punto', FALSE),
 ('puntos.puntos_dar_baja', 'puntos', 'Dar de baja y reactivar un punto', FALSE),
 ('puntos.puntos_eliminar', 'puntos', 'Eliminar definitivamente un punto (P-08)', FALSE),
 ('puntos.mi_punto_gestionar', 'puntos', 'Ver y registrar los paquetes de su punto: código, destinatario y estado (P-14)', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'puntos.puntos_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'ADMINISTRATIVO', 'puntos.puntos_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'puntos.puntos_ver', NULL, 'todos'
    UNION ALL SELECT 'VENTAS', 'puntos.puntos_ver', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'puntos.puntos_ver', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'puntos.puntos_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'puntos.puntos_crear', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'puntos.puntos_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'puntos.puntos_modificar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'puntos.puntos_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'puntos.puntos_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'puntos.puntos_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'puntos.puntos_eliminar', NULL, 'propio'
    UNION ALL SELECT 'COMERCIO', 'puntos.mi_punto_gestionar', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
