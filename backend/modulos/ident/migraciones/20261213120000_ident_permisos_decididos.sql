-- Ajusta el catálogo de identidad a las reglas de permisos decididas el 13 dic 2026
-- (requisitos §8.1, P-01 a P-23). La matriz sigue siendo PROVISIONAL hasta que la revisen los
-- jefes de departamento (PI-67); después se gestiona a mano (RN-17).

-- P-18: recursos humanos queda dentro de administración, no es un departamento aparte.
-- Si alguna fila lo referencia, la clave ajena detiene la migración: hay que reasignarla antes.
DELETE FROM ident_departamento WHERE codigo = 'RRHH';

-- P-01, P-08, P-11, P-12, P-19, P-20 y P-07: permisos que faltaban.
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('ident.usuarios_eliminar', 'ident', 'Eliminar definitivamente usuarios (PI-98)', FALSE),
 ('ident.roles_asignar', 'ident', 'Asignar y retirar roles a usuarios, con fecha de fin opcional', FALSE),
 ('ident.roles_gestionar', 'ident', 'Crear, modificar y dar de baja roles que no son de sistema', FALSE),
 ('ident.auditoria_ver', 'ident', 'Consultar la auditoría (RF-106, PI-94)', TRUE),
 ('ident.parametros_gestionar', 'ident', 'Cambiar los parámetros del sistema', TRUE);

-- Concesiones nuevas. El administrador elimina (P-08) y gestiona roles (P-20); la auditoría la
-- ven administración entera y cada jefe la de su departamento (P-11); el jefe asigna roles de
-- empleado en su departamento (P-12). Los parámetros del sistema no se conceden a nadie: solo
-- los cambia el superadministrador (P-07).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'ident.usuarios_eliminar' AS permiso, 'todos' AS ambito
    UNION ALL SELECT 'ADMIN', 'ident.roles_asignar', 'todos'
    UNION ALL SELECT 'ADMIN', 'ident.roles_gestionar', 'todos'
    UNION ALL SELECT 'ADMIN', 'ident.auditoria_ver', 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'ident.roles_asignar', 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'ident.auditoria_ver', 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso;
