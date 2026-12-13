-- Datos iniciales del módulo docs: parámetros, permisos y concesiones.
-- Los permisos y las concesiones son las filas `docs.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).

-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('docs.papelera_dias', '7', 'entero', 'Días en la papelera antes del borrado definitivo (PI-93).');

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('docs.documentos_ver', 'docs', 'Consultar y descargar carpetas y documentos (RF-16, RN-24)', FALSE),
 ('docs.documentos_crear', 'docs', 'Crear carpetas y subir documentos', FALSE),
 ('docs.documentos_modificar', 'docs', 'Editar, renombrar, mover y versionar documentos (PI-92)', FALSE),
 ('docs.documentos_dar_baja', 'docs', 'Enviar a la papelera y restaurar durante una semana (PI-93)', FALSE),
 ('docs.documentos_eliminar', 'docs', 'Eliminar definitivamente o vaciar la papelera antes de plazo (P-08)', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'docs.documentos_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'ADMINISTRATIVO', 'docs.documentos_ver', NULL, 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'docs.documentos_ver', NULL, 'todos'
    UNION ALL SELECT 'COMPRAS', 'docs.documentos_ver', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'docs.documentos_ver', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'docs.documentos_ver', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'docs.documentos_ver', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'docs.documentos_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'docs.documentos_crear', NULL, 'todos'
    UNION ALL SELECT 'ADMINISTRATIVO', 'docs.documentos_crear', NULL, 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'docs.documentos_crear', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'docs.documentos_crear', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'docs.documentos_crear', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'docs.documentos_crear', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'docs.documentos_crear', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'docs.documentos_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'docs.documentos_modificar', NULL, 'todos'
    UNION ALL SELECT 'ADMINISTRATIVO', 'docs.documentos_modificar', NULL, 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'docs.documentos_modificar', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'docs.documentos_modificar', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'docs.documentos_modificar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'docs.documentos_modificar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'docs.documentos_modificar', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'docs.documentos_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'docs.documentos_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'ADMINISTRATIVO', 'docs.documentos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'docs.documentos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'COMPRAS', 'docs.documentos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'VENTAS', 'docs.documentos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'docs.documentos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'docs.documentos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'docs.documentos_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'docs.documentos_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'docs.documentos_eliminar', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
