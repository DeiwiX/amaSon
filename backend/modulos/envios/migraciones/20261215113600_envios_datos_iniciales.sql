-- Datos iniciales del módulo envios: permisos y concesiones.
-- Son las filas `envios.*` de la matriz de permisos (docs/requisitos/permisos/matriz-permisos.csv,
-- PI-67). Las de `envios.ordenes_*` son [PROPUESTA · RL2] (RF-143, RF-144). Después se gestionan a
-- mano (RN-17).

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('envios.envios_ver', 'envios', 'Consultar envíos y paquetes', FALSE),
 ('envios.envios_crear', 'envios', 'Crear envíos y paquetes', FALSE),
 ('envios.envios_modificar', 'envios', 'Modificar envíos y paquetes', FALSE),
 ('envios.envios_dar_baja', 'envios', 'Dar de baja y reactivar envíos y paquetes (PI-98)', FALSE),
 ('envios.envios_eliminar', 'envios', 'Eliminar definitivamente envíos y paquetes (PI-98, P-08)', FALSE),
 ('envios.tarifas_gestionar', 'envios', 'Mantener tipos de paquete y tarifas', FALSE),
 ('envios.devoluciones_gestionar', 'envios', 'Tramitar devoluciones y cancelaciones (RN-07, RN-08, RN-10)', FALSE),
 ('envios.incidencias_gestionar', 'envios', 'Registrar y resolver incidencias', FALSE),
 ('envios.mis_envios_ver', 'envios', 'Consultar sus propios envíos y su historial (RF-26, RF-70)', FALSE),
 ('envios.mis_envios_cancelar_devolver', 'envios', 'Cancelar o devolver sus propios envíos (PI-70)', FALSE),
 ('envios.ordenes_ver', 'envios', 'Consultar las órdenes de envío y su historial (RF-143, RL2 §4)', FALSE),
 ('envios.ordenes_gestionar', 'envios', 'Cambiar el estado de las órdenes de envío: admisión, transporte, ruteo y entrega (RF-143, RF-144)', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'envios.envios_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'ADMINISTRATIVO', 'envios.envios_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.envios_ver', NULL, 'todos'
    UNION ALL SELECT 'VENTAS', 'envios.envios_ver', NULL, 'todos'
    UNION ALL SELECT 'CONTABILIDAD', 'envios.envios_ver', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'envios.envios_ver', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'envios.envios_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'envios.envios_crear', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.envios_crear', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'envios.envios_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'envios.envios_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.envios_modificar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'envios.envios_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'envios.envios_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.envios_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'envios.envios_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'envios.envios_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.envios_eliminar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'envios.tarifas_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.tarifas_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'envios.devoluciones_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.devoluciones_gestionar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'envios.devoluciones_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'envios.incidencias_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.incidencias_gestionar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'envios.incidencias_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'envios.incidencias_gestionar', NULL, 'todos'
    UNION ALL SELECT 'CLIENTE', 'envios.mis_envios_ver', NULL, 'propio'
    UNION ALL SELECT 'CLIENTE', 'envios.mis_envios_cancelar_devolver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'envios.ordenes_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.ordenes_ver', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'envios.ordenes_ver', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'envios.ordenes_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'envios.ordenes_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'envios.ordenes_gestionar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'envios.ordenes_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'envios.ordenes_gestionar', NULL, 'todos'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
