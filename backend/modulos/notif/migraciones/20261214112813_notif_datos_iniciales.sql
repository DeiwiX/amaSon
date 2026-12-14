-- Datos iniciales del módulo notif: permisos y concesiones.
-- Los permisos y las concesiones son las filas `notif.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('notif.mis_avisos_ver', 'notif', 'Consultar y marcar como leídos sus propios avisos (PI-77)', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- Todos los perfiles ven sus propios avisos («Lo suyo»). El superadministrador no necesita
-- concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, 'propio'
FROM (
    SELECT 'ADMIN' AS rol
    UNION ALL SELECT 'ADMINISTRATIVO'
    UNION ALL SELECT 'JEFE_DEPTO'
    UNION ALL SELECT 'COMPRAS'
    UNION ALL SELECT 'VENTAS'
    UNION ALL SELECT 'CONTABILIDAD'
    UNION ALL SELECT 'LOGISTICA'
    UNION ALL SELECT 'ALMACEN'
    UNION ALL SELECT 'REPARTIDOR'
    UNION ALL SELECT 'CLIENTE'
    UNION ALL SELECT 'COMERCIO'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = 'notif.mis_avisos_ver';
