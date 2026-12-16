-- Datos iniciales del módulo rrhh: permisos y concesiones. [PROVISIONAL · PI-112]
-- Los permisos y las concesiones son las filas `rrhh.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). `rrhh.mis_ausencias_solicitar` se añadió a
-- la matriz el 16 dic 2026 por decisión del Product Owner. Después se gestionan a mano (RN-17).
-- Los permisos sobre fichas y ausencias son sensibles (P-05): RR. HH. no es un departamento y
-- solo los protege el permiso (P-18).

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('rrhh.empleados_ver', 'rrhh', 'Consultar fichas de empleado, contratos y nóminas archivados (RF-118, PI-101)', TRUE),
 ('rrhh.empleados_crear', 'rrhh', 'Crear fichas de empleado, contratos y nóminas archivados', TRUE),
 ('rrhh.empleados_modificar', 'rrhh', 'Modificar fichas de empleado, contratos y nóminas archivados', TRUE),
 ('rrhh.empleados_dar_baja', 'rrhh', 'Dar de baja y reactivar fichas de empleado (PI-98)', TRUE),
 ('rrhh.empleados_eliminar', 'rrhh', 'Eliminar definitivamente fichas de empleado (PI-98, P-08)', TRUE),
 ('rrhh.horarios_ver', 'rrhh', 'Consultar horarios y calendario de vacaciones', FALSE),
 ('rrhh.horarios_gestionar', 'rrhh', 'Crear y cambiar horarios', FALSE),
 ('rrhh.ausencias_ver', 'rrhh', 'Consultar ausencias y sus motivos', TRUE),
 ('rrhh.ausencias_gestionar', 'rrhh', 'Registrar y aprobar vacaciones y ausencias', TRUE),
 ('rrhh.mi_ficha_ver', 'rrhh', 'Consultar su propia ficha, horario y vacaciones', FALSE),
 ('rrhh.mis_ausencias_solicitar', 'rrhh', 'Pedir sus propias vacaciones y permisos, que aprueba administración', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'rrhh.empleados_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'ADMIN', 'rrhh.empleados_crear', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'rrhh.empleados_modificar', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'rrhh.empleados_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'rrhh.empleados_eliminar', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'rrhh.horarios_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'rrhh.horarios_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'rrhh.horarios_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'rrhh.horarios_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'rrhh.ausencias_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'rrhh.ausencias_gestionar', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'rrhh.mi_ficha_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMINISTRATIVO', 'rrhh.mi_ficha_ver', NULL, 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'rrhh.mi_ficha_ver', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'rrhh.mi_ficha_ver', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'rrhh.mi_ficha_ver', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'rrhh.mi_ficha_ver', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'rrhh.mi_ficha_ver', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'rrhh.mi_ficha_ver', NULL, 'propio'
    UNION ALL SELECT 'REPARTIDOR', 'rrhh.mi_ficha_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'rrhh.mis_ausencias_solicitar', NULL, 'propio'
    UNION ALL SELECT 'ADMINISTRATIVO', 'rrhh.mis_ausencias_solicitar', NULL, 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'rrhh.mis_ausencias_solicitar', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'rrhh.mis_ausencias_solicitar', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'rrhh.mis_ausencias_solicitar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'rrhh.mis_ausencias_solicitar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'rrhh.mis_ausencias_solicitar', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'rrhh.mis_ausencias_solicitar', NULL, 'propio'
    UNION ALL SELECT 'REPARTIDOR', 'rrhh.mis_ausencias_solicitar', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
