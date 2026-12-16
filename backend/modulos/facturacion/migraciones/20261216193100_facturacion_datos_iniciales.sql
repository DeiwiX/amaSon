-- Datos iniciales del módulo facturacion: permisos y concesiones (PI-66, PI-104).
-- Los permisos y las concesiones son las filas `facturacion.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).
-- Los datos de facturación son del departamento de Contabilidad: «Su dpto.» es Contabilidad.
-- Ventas ve los albaranes de sus pedidos (P-09): su concesión «propio» se comprueba también
-- contra Ventas, el departamento de los pedidos.

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('facturacion.albaranes_ver', 'facturacion', 'Consultar albaranes (RF-18, P-09)', FALSE),
 ('facturacion.albaranes_gestionar', 'facturacion', 'Crear, corregir y anular albaranes (PI-102)', FALSE),
 ('facturacion.facturas_ver', 'facturacion', 'Consultar facturas emitidas', FALSE),
 ('facturacion.facturas_emitir', 'facturacion', 'Emitir facturas y agrupar albaranes (RN-23)', FALSE),
 ('facturacion.facturas_rectificar', 'facturacion', 'Anular o rectificar facturas emitidas', FALSE),
 ('facturacion.pagos_ver', 'facturacion', 'Consultar cobros y saldos de clientes', TRUE),
 ('facturacion.pagos_registrar', 'facturacion', 'Registrar cobros y aplicarlos a facturas', TRUE),
 ('facturacion.pagos_aplazados_autorizar', 'facturacion', 'Autorizar pagos aplazados (RN-12, PI-64, P-17)', FALSE),
 ('facturacion.reclamaciones_gestionar', 'facturacion', 'Registrar y seguir reclamaciones de cobro', FALSE),
 ('facturacion.mis_facturas_ver', 'facturacion', 'Consultar y descargar sus propias facturas (RF-26)', FALSE),
 ('facturacion.mis_pagos_realizar', 'facturacion', 'Pagar sus propias facturas y envíos', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'facturacion.albaranes_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'ADMINISTRATIVO', 'facturacion.albaranes_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.albaranes_ver', NULL, 'todos'
    UNION ALL SELECT 'VENTAS', 'facturacion.albaranes_ver', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'facturacion.albaranes_ver', NULL, 'propio'
    UNION ALL SELECT 'ALMACEN', 'facturacion.albaranes_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMIN', 'facturacion.albaranes_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.albaranes_gestionar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'facturacion.albaranes_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'facturacion.facturas_ver', NULL, 'todos'
    UNION ALL SELECT 'ADMINISTRATIVO', 'facturacion.facturas_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.facturas_ver', NULL, 'todos'
    UNION ALL SELECT 'CONTABILIDAD', 'facturacion.facturas_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'facturacion.facturas_emitir', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.facturas_emitir', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'facturacion.facturas_emitir', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'facturacion.facturas_rectificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.facturas_rectificar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'facturacion.facturas_rectificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'facturacion.pagos_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.pagos_ver', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'facturacion.pagos_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'facturacion.pagos_registrar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.pagos_registrar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'facturacion.pagos_registrar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'facturacion.pagos_aplazados_autorizar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.pagos_aplazados_autorizar', 'CONT', 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.pagos_aplazados_autorizar', 'VENT', 'todos'
    UNION ALL SELECT 'ADMIN', 'facturacion.reclamaciones_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'facturacion.reclamaciones_gestionar', NULL, 'propio'
    UNION ALL SELECT 'CONTABILIDAD', 'facturacion.reclamaciones_gestionar', NULL, 'propio'
    UNION ALL SELECT 'CLIENTE', 'facturacion.mis_facturas_ver', NULL, 'propio'
    UNION ALL SELECT 'CLIENTE', 'facturacion.mis_pagos_realizar', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
