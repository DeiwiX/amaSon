-- Datos iniciales del módulo almacen: parámetro del umbral, permisos y concesiones.
-- Los permisos y las concesiones son las filas `almacen.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).

-- Parámetros del módulo (se siembran con el módulo, RN-14), como en el modelo de referencia.
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('stock.minimo_defecto', '50', 'entero', 'Umbral de stock por defecto (PI-100).');

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('almacen.existencias_ver', 'almacen', 'Consultar existencias, ubicaciones y movimientos', FALSE),
 ('almacen.movimientos_crear', 'almacen', 'Registrar entradas, salidas y ajustes', FALSE),
 ('almacen.ubicaciones_gestionar', 'almacen', 'Crear y cambiar almacenes y ubicaciones', FALSE),
 ('almacen.alertas_gestionar', 'almacen', 'Configurar y atender alertas de existencias mínimas', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'almacen.existencias_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'JEFE_DEPTO', 'almacen.existencias_ver', NULL, 'todos'
    UNION ALL SELECT 'COMPRAS', 'almacen.existencias_ver', NULL, 'todos'
    UNION ALL SELECT 'VENTAS', 'almacen.existencias_ver', NULL, 'todos'
    UNION ALL SELECT 'CONTABILIDAD', 'almacen.existencias_ver', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'almacen.existencias_ver', NULL, 'todos'
    UNION ALL SELECT 'ALMACEN', 'almacen.existencias_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'almacen.movimientos_crear', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'almacen.movimientos_crear', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'almacen.movimientos_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'almacen.ubicaciones_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'almacen.ubicaciones_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'almacen.alertas_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'almacen.alertas_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'almacen.alertas_gestionar', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
