-- Datos iniciales del módulo marketplace: permiso y concesión (HU-18) [PROPUESTA · RL2].
-- Es la fila `marketplace.comprar` añadida a la matriz de permisos
-- (docs/requisitos/permisos/matriz-permisos.csv) con RF-142 y RF-143. Después se gestiona a mano
-- (RN-17). El escaparate es público y no necesita permiso.
-- El módulo no tiene tablas propias: el pedido lo guarda `pedidos` y la orden de envío `envios`,
-- cada uno en las suyas (ADR-0004, RL2 §4).

INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('marketplace.comprar', 'marketplace', 'Confirmar compras en el Marketplace y consultar las suyas (RF-142, RF-143, RF-144)', FALSE);

-- Concesión inicial. El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, 'propio'
FROM ident_rol r
JOIN ident_permiso p ON p.codigo = 'marketplace.comprar'
WHERE r.codigo = 'CLIENTE';
