-- Permiso para enviar desde el propio programa de correo por SMTP (RNF-17, RF-95).
-- Fila `correo.programa_enviar` de la matriz de permisos: administración y jefes de departamento
-- (pedido del usuario el 14 dic 2026); el superadministrador no necesita concesiones (RF-11).

INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('correo.programa_enviar', 'correo', 'Enviar desde su propio programa de correo por SMTP (RNF-17, RF-95)', FALSE);

INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, CASE r.codigo WHEN 'ADMIN' THEN 'todos' ELSE 'propio' END
FROM ident_rol r
JOIN ident_permiso p ON p.codigo = 'correo.programa_enviar'
WHERE r.codigo IN ('ADMIN', 'JEFE_DEPTO');
