-- Datos iniciales del módulo flota: parámetros, permisos y concesiones (RF-36, RF-137; PI-25).
-- Los permisos y las concesiones son las filas `flota.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).
-- Los datos de flota son del departamento de Logística: «Su dpto.» es Logística.

-- Parámetros del módulo (se siembran con el módulo, RN-14).
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('flota.capacidad_kg_defecto', '500', 'decimal', 'Capacidad de carga por defecto de una furgoneta (PI-25).'),
 ('flota.dias_aviso_mantenimiento', '15', 'entero', 'Días de antelación con que se avisa a Logística de la próxima revisión o ITV (RF-137).');

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('flota.vehiculos_ver', 'flota', 'Consultar vehículos y talleres', FALSE),
 ('flota.vehiculos_crear', 'flota', 'Crear vehículos y talleres', FALSE),
 ('flota.vehiculos_modificar', 'flota', 'Modificar vehículos y talleres', FALSE),
 ('flota.vehiculos_dar_baja', 'flota', 'Dar de baja y reactivar vehículos y talleres (PI-98)', FALSE),
 ('flota.vehiculos_eliminar', 'flota', 'Eliminar definitivamente vehículos y talleres (PI-98, P-08)', FALSE),
 ('flota.mantenimientos_gestionar', 'flota', 'Registrar mantenimientos', FALSE),
 ('flota.asignaciones_gestionar', 'flota', 'Asignar vehículos a repartidores (RN-01)', FALSE),
 ('flota.mi_vehiculo_ver', 'flota', 'Consultar el vehículo que tiene asignado', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'flota.vehiculos_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'JEFE_DEPTO', 'flota.vehiculos_ver', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'flota.vehiculos_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'flota.vehiculos_crear', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'flota.vehiculos_crear', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'flota.vehiculos_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'flota.vehiculos_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'flota.vehiculos_modificar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'flota.vehiculos_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'flota.vehiculos_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'flota.vehiculos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'flota.vehiculos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'flota.vehiculos_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'flota.vehiculos_eliminar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'flota.mantenimientos_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'flota.mantenimientos_gestionar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'flota.mantenimientos_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'flota.asignaciones_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'flota.asignaciones_gestionar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'flota.asignaciones_gestionar', NULL, 'propio'
    UNION ALL SELECT 'REPARTIDOR', 'flota.mi_vehiculo_ver', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
