-- Datos iniciales del módulo ident: roles del §8, departamentos, permisos del módulo y sus
-- concesiones iniciales. Roles y departamentos son los del modelo de datos de referencia.
-- La matriz de permisos es PROVISIONAL (PI-67, parcial): después se gestiona a mano (RN-17).

-- Roles de la sección 8 de requisitos (matriz de permisos provisional: PI-67 parcial)
INSERT INTO ident_rol (codigo, nombre, descripcion, es_sistema) VALUES
 ('SUPERADMIN', 'Superadministrador', 'Administración general del sistema.', TRUE),
 ('ADMIN', 'Administrador', 'Gestión del sistema, permisos y colaboradores.', TRUE),
 ('ADMINISTRATIVO', 'Administrativo', 'Información, documentos, clientes y facturas.', TRUE),
 ('LOGISTICA', 'Empleado de logística', 'Pedidos, paquetes y operaciones logísticas.', TRUE),
 ('ALMACEN', 'Empleado de almacén', 'Inventario, entradas y salidas.', TRUE),
 ('REPARTIDOR', 'Repartidor', 'Entregas, recogidas, rutas y confirmaciones.', TRUE),
 ('CLIENTE', 'Cliente registrado', 'Envíos, historial, facturas y devoluciones.', TRUE),
 ('COMERCIO', 'Comercio colaborador', 'Gestión de paquetes en puntos físicos de recogida.', TRUE),
 ('COMPRAS', 'Empleado de compras', 'Artículos, proveedores y compras.', TRUE),
 ('VENTAS', 'Empleado de ventas', 'Clientes y pedidos comerciales.', TRUE),
 ('CONTABILIDAD', 'Empleado de contabilidad', 'Facturación, albaranes y operaciones económicas.', TRUE),
 ('JEFE_DEPTO', 'Jefe de departamento', 'Acceso transversal a documentos de otros departamentos (RN-24).', TRUE);
-- El cliente no registrado no tiene cuenta: consulta con código de un solo uso (envios_codigo_consulta, PI-70/71).

INSERT INTO ident_departamento (codigo, nombre) VALUES
 ('ADM', 'Administración'), ('COMP', 'Compras'), ('VENT', 'Ventas'),
 ('CONT', 'Contabilidad'), ('LOG', 'Logística'), ('ALM', 'Almacén'), ('RRHH', 'Recursos humanos');

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('ident.usuarios_ver', 'ident', 'Consultar usuarios y sus perfiles', FALSE),
 ('ident.usuarios_crear', 'ident', 'Dar de alta usuarios (PI-68)', FALSE),
 ('ident.usuarios_modificar', 'ident', 'Modificar datos de usuarios', FALSE),
 ('ident.usuarios_dar_baja', 'ident', 'Dar de baja y reactivar usuarios (PI-98)', FALSE),
 ('ident.contrasenas_restablecer', 'ident', 'Restablecer la contraseña de otro usuario (PI-69)', TRUE),
 ('ident.permisos_ver', 'ident', 'Consultar roles, departamentos y permisos', FALSE),
 ('ident.permisos_gestionar', 'ident', 'Conceder y retirar permisos a roles y departamentos (RF-14, RN-17)', TRUE);

-- Concesiones iniciales (PI-68: altas por administración y jefatura; PI-69: contraseñas por
-- administración). El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'ident.usuarios_ver' AS permiso, 'todos' AS ambito
    UNION ALL SELECT 'ADMIN', 'ident.usuarios_crear', 'todos'
    UNION ALL SELECT 'ADMIN', 'ident.usuarios_modificar', 'todos'
    UNION ALL SELECT 'ADMIN', 'ident.usuarios_dar_baja', 'todos'
    UNION ALL SELECT 'ADMIN', 'ident.contrasenas_restablecer', 'todos'
    UNION ALL SELECT 'ADMIN', 'ident.permisos_ver', 'todos'
    UNION ALL SELECT 'ADMIN', 'ident.permisos_gestionar', 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'ident.usuarios_ver', 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'ident.usuarios_crear', 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'ident.usuarios_modificar', 'propio'
    UNION ALL SELECT 'JEFE_DEPTO', 'ident.permisos_ver', 'propio'
    UNION ALL SELECT 'ADMINISTRATIVO', 'ident.usuarios_ver', 'todos'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso;
