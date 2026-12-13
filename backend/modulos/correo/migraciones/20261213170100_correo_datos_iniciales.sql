-- Datos iniciales del módulo correo: permisos y concesiones.
-- Los permisos y las concesiones son las filas `correo.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('correo.mi_buzon_usar', 'correo', 'Usar su buzón: correo con otros trabajadores y con colaboradores validados (RF-95, RF-96, RF-100, RN-19)', FALSE),
 ('correo.buzon_departamento_usar', 'correo', 'Leer y enviar desde el buzón de su departamento (RF-93)', FALSE),
 ('correo.externo_usar', 'correo', 'Escribir a contactos del círculo de confianza que no son colaboradores (RF-96, RN-20)', FALSE),
 ('correo.cuentas_gestionar', 'correo', 'Crear y dar de baja buzones internos y externos (PI-87)', FALSE),
 ('correo.contactos_confianza_gestionar', 'correo', 'Administrar el círculo de confianza (PI-87, PI-89)', FALSE),
 ('correo.reglas_gestionar', 'correo', 'Configurar filtros y reglas contra el spam (RF-99, PI-88)', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'correo.mi_buzon_usar' AS permiso, NULL AS departamento, 'propio' AS ambito
    UNION ALL SELECT 'ADMINISTRATIVO', 'correo.mi_buzon_usar', NULL, 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'correo.mi_buzon_usar', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'correo.mi_buzon_usar', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'correo.mi_buzon_usar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'correo.mi_buzon_usar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'correo.mi_buzon_usar', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'correo.mi_buzon_usar', NULL, 'propio'
    UNION ALL SELECT 'REPARTIDOR', 'correo.mi_buzon_usar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'correo.buzon_departamento_usar', NULL, 'todos'
    UNION ALL SELECT 'ADMINISTRATIVO', 'correo.buzon_departamento_usar', NULL, 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'correo.buzon_departamento_usar', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'correo.buzon_departamento_usar', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'correo.buzon_departamento_usar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'correo.buzon_departamento_usar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'correo.buzon_departamento_usar', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'correo.buzon_departamento_usar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'correo.externo_usar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'correo.externo_usar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'correo.cuentas_gestionar', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'correo.contactos_confianza_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'correo.contactos_confianza_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'correo.reglas_gestionar', NULL, 'todos'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
