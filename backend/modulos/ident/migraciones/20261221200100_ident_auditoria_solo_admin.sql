-- Hoja del cliente, bloque 4 (21 dic 2026): la auditoría la ven y la exportan solo
-- administración y superadministración. Cambia P-11, que dejaba a cada jefe de departamento ver
-- la de su departamento: se retira `ident.auditoria_ver` al rol JEFE_DEPTO. El servidor, además,
-- rechaza a quien no sea administración aunque alguien le conceda el permiso a mano.
DELETE rp FROM ident_rol_permiso rp
    JOIN ident_rol r ON r.id = rp.rol_id
    JOIN ident_permiso p ON p.id = rp.permiso_id
 WHERE r.codigo = 'JEFE_DEPTO' AND p.codigo = 'ident.auditoria_ver';
