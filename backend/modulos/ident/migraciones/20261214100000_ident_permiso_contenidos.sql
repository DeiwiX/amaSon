-- Permiso para gestionar los textos e imágenes de la aplicación (RF-140, PI-115), añadido a la
-- matriz de permisos el 14 dic 2026: lo tienen el administrador y el superadministrador (este
-- último no necesita concesión). [PROVISIONAL] El servicio de contenidos (RF-139, ADR-0012)
-- está por hacer; de momento solo existe el permiso.
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('ident.contenidos_gestionar', 'ident',
  'Modificar los textos e imágenes de la aplicación, ver su historial y restaurarlos (RF-140, PI-115)', FALSE);

INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, 'todos'
FROM ident_rol r
JOIN ident_permiso p ON p.codigo = 'ident.contenidos_gestionar'
WHERE r.codigo = 'ADMIN';
