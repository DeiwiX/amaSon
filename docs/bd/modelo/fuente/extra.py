"""Datos iniciales, vistas y disparadores que acompañan a cada módulo."""

EXTRA = {}

# Nota de concurrencia: los disparadores que suman o buscan solapes leen sin bloqueo (REPEATABLE READ),
# así que dos transacciones simultáneas podrían pasar ambas. La garantía real la da el servicio
# bloqueando la fila padre (SELECT ... FOR UPDATE); el disparador es una red de seguridad.

EXTRA["nucleo"] = """
-- Parámetros iniciales (valores de los PI respondidos; se cambian sin tocar código, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('auditoria.retencion_dias', '365', 'entero', 'Días que se conserva la auditoría (decisión D-07).'),
 ('moneda.defecto', 'EUR', 'texto', 'Moneda por defecto (ADR-0007, RNF-16).'),
 ('contenidos.idioma_defecto', 'es', 'texto', 'Idioma de los textos e imágenes de la aplicación (RF-139, PI-113).'),
 ('contenidos.imagen_max_bytes', '2097152', 'entero', 'Tamaño máximo de una imagen de la aplicación: 2 MB (RF-139). Provisional.');

-- Ejemplo de textos de la pantalla de acceso (RF-139). Cada módulo siembra los suyos en su
-- migración; las imágenes (logotipo, ilustraciones) las carga el servidor al instalarse.
INSERT INTO nucleo_contenido_texto (clave, pantalla, valor, longitud_max, descripcion) VALUES
 ('acceso.titulo', 'acceso', 'Entrar en amaSón', 40, 'Título de la pantalla de acceso.'),
 ('acceso.campo_usuario', 'acceso', 'Correo corporativo', 40, 'Etiqueta del campo de usuario.'),
 ('acceso.campo_clave', 'acceso', 'Contraseña', 40, 'Etiqueta del campo de contraseña.'),
 ('acceso.boton_entrar', 'acceso', 'Entrar', 20, 'Botón para iniciar sesión.'),
 ('acceso.error_credenciales', 'acceso', 'El usuario o la contraseña no son correctos.', 120, 'Aviso cuando falla el acceso.'),
 ('comun.cargando', 'comun', 'Cargando…', 30, 'Aviso mientras se cargan datos, en cualquier pantalla.');
"""

EXTRA["ident"] = """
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
 ('CONT', 'Contabilidad'), ('LOG', 'Logística'), ('ALM', 'Almacén');
-- Recursos humanos no es un departamento: queda dentro de administración (P-18, §8.1).
"""

EXTRA["catalogo"] = """
INSERT INTO catalogo_tipo_impuesto (codigo, nombre, porcentaje, vigente_desde) VALUES
 ('IVA21', 'IVA general', 21.00, '2012-09-01'),
 ('IVA10', 'IVA reducido', 10.00, '2012-09-01'),
 ('IVA4', 'IVA superreducido', 4.00, '1995-01-01'),
 ('EXENTO', 'Exento', 0.00, '1993-01-01');
"""

EXTRA["envios"] = """
-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('devolucion.dias', '3', 'entero', 'Días para devolver desde la recepción (PI-55, PI-56). Provisional: PI-112 (14 días a consumidores).');
-- Estados: una sola lista, la de envios_orden (PI-12 con su equivalencia, ADR-0023)
INSERT INTO envios_estado (codigo, nombre, orden, es_final, visible_cliente) VALUES
 ('recibida', 'Recibida', 10, FALSE, TRUE),
 ('en_preparacion', 'En preparación', 20, FALSE, TRUE),
 ('recogida_pendiente', 'Recogida pendiente', 30, FALSE, TRUE),
 ('recogida', 'Recogida', 40, FALSE, TRUE),
 ('en_transito', 'En transporte', 50, FALSE, TRUE),
 ('en_reparto', 'En reparto', 60, FALSE, TRUE),
 ('entregada', 'Entregada', 70, TRUE, TRUE),
 ('en_centro', 'En el centro logístico', 80, FALSE, TRUE),
 ('devuelta', 'Devuelta', 90, TRUE, TRUE),
 ('incidencia', 'Incidencia', 95, FALSE, TRUE),
 ('cancelada', 'Cancelada', 99, TRUE, TRUE);
"""

EXTRA["flota"] = """
-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('flota.capacidad_kg_defecto', '500', 'decimal', 'Capacidad de carga por defecto de una furgoneta (PI-25).'),
 ('flota.dias_aviso_mantenimiento', '15', 'entero', 'Días de antelación con que se avisa a Logística de la próxima revisión o ITV (RF-137).');
-- Base por defecto de los vehículos (hoja del cliente, 21 dic 2026; PI-34)
INSERT INTO flota_base (codigo, nombre) VALUES ('MLG', 'Centro logístico de Málaga');
DELIMITER //
-- Un vehículo no puede tener dos asignaciones que se solapen (RF-36)
CREATE TRIGGER flota_asignacion_bi BEFORE INSERT ON flota_asignacion FOR EACH ROW
BEGIN
  IF EXISTS (SELECT 1 FROM flota_asignacion a WHERE a.vehiculo_id = NEW.vehiculo_id
             AND a.desde < COALESCE(NEW.hasta, '9999-12-31') AND NEW.desde < COALESCE(a.hasta, '9999-12-31')) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'flota_asignacion: el vehiculo ya esta asignado en ese periodo';
  END IF;
END//
CREATE TRIGGER flota_asignacion_bu BEFORE UPDATE ON flota_asignacion FOR EACH ROW
BEGIN
  IF EXISTS (SELECT 1 FROM flota_asignacion a WHERE a.vehiculo_id = NEW.vehiculo_id AND a.id <> NEW.id
             AND a.desde < COALESCE(NEW.hasta, '9999-12-31') AND NEW.desde < COALESCE(a.hasta, '9999-12-31')) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'flota_asignacion: el vehiculo ya esta asignado en ese periodo';
  END IF;
END//
DELIMITER ;
"""

EXTRA["facturacion"] = """
DELIMITER //
-- Lo servido en albaranes no supera lo pedido (PI-102: entregas parciales sí, excesos no)
CREATE TRIGGER facturacion_albaran_linea_bi BEFORE INSERT ON facturacion_albaran_linea FOR EACH ROW
BEGIN
  IF (SELECT COALESCE(SUM(al.cantidad), 0) FROM facturacion_albaran_linea al
        JOIN facturacion_albaran a ON a.id = al.albaran_id AND a.estado <> 'anulado'
       WHERE al.pedido_linea_id = NEW.pedido_linea_id) + NEW.cantidad
     > (SELECT cantidad FROM pedidos_linea WHERE id = NEW.pedido_linea_id) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_albaran_linea: se serviria mas de lo pedido';
  END IF;
  IF (SELECT pedido_id FROM pedidos_linea WHERE id = NEW.pedido_linea_id)
     <> (SELECT pedido_id FROM facturacion_albaran WHERE id = NEW.albaran_id) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_albaran_linea: la linea es de otro pedido';
  END IF;
END//
-- Un albarán solo se factura al cliente de su pedido (RN-22)
CREATE TRIGGER facturacion_albaran_bu BEFORE UPDATE ON facturacion_albaran FOR EACH ROW
BEGIN
  IF NEW.factura_id IS NOT NULL AND NOT (OLD.factura_id <=> NEW.factura_id) AND
     (SELECT cliente_id FROM facturacion_factura WHERE id = NEW.factura_id)
     <> (SELECT cliente_id FROM pedidos_pedido WHERE id = NEW.pedido_id) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_albaran: la factura es de otro cliente';
  END IF;
END//
-- Al facturar una línea de albarán: el albarán debe estar ya ligado a esta factura (RF-122).
-- El servicio pone facturacion_albaran.factura_id en la misma transacción, antes de insertar las líneas.
CREATE TRIGGER facturacion_factura_linea_bi BEFORE INSERT ON facturacion_factura_linea FOR EACH ROW
BEGIN
  IF NEW.albaran_linea_id IS NOT NULL AND NOT EXISTS (
       SELECT 1 FROM facturacion_albaran_linea al JOIN facturacion_albaran a ON a.id = al.albaran_id
        WHERE al.id = NEW.albaran_linea_id AND a.factura_id = NEW.factura_id) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_factura_linea: el albaran no esta ligado a esta factura';
  END IF;
END//
-- Un pago solo se aplica a documentos de su misma moneda (no hay cambio de divisa: PI-113)
CREATE TRIGGER facturacion_pago_aplicacion_bi BEFORE INSERT ON facturacion_pago_aplicacion FOR EACH ROW
BEGIN
  DECLARE v_moneda CHAR(3) CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;  -- misma intercalación que las columnas (MariaDB 11)
  SELECT moneda INTO v_moneda FROM facturacion_pago WHERE id = NEW.pago_id;
  IF (NEW.factura_id IS NOT NULL AND v_moneda <> (SELECT moneda FROM facturacion_factura WHERE id = NEW.factura_id))
     OR (NEW.envio_id IS NOT NULL AND v_moneda <> (SELECT moneda FROM envios_envio WHERE id = NEW.envio_id))
     OR (NEW.devolucion_id IS NOT NULL AND v_moneda <> (SELECT moneda FROM envios_devolucion WHERE id = NEW.devolucion_id)) THEN
    SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'facturacion_pago_aplicacion: moneda distinta de la del pago';
  END IF;
END//
DELIMITER ;

-- Saldo de cada factura: lo pendiente se calcula, no se guarda (PI-104)
CREATE OR REPLACE VIEW facturacion_v_saldo AS
SELECT f.id AS factura_id, f.serie, f.numero, f.cliente_id, f.moneda, f.total_cent,
       COALESCE(SUM(CASE WHEN p.tipo = 'cobro' AND p.estado = 'confirmado' THEN pa.importe_cent ELSE 0 END), 0) AS cobrado_cent,
       f.total_cent - COALESCE(SUM(CASE WHEN p.tipo = 'cobro' AND p.estado = 'confirmado' THEN pa.importe_cent ELSE 0 END), 0) AS pendiente_cent,
       CASE
         WHEN f.estado = 'anulada' THEN 'anulada'
         WHEN COALESCE(SUM(CASE WHEN p.tipo = 'cobro' AND p.estado = 'confirmado' THEN pa.importe_cent ELSE 0 END), 0) >= f.total_cent THEN 'pagada'
         WHEN f.fecha_vencimiento < CURRENT_DATE THEN 'vencida'
         WHEN COALESCE(SUM(CASE WHEN p.tipo = 'cobro' AND p.estado = 'confirmado' THEN pa.importe_cent ELSE 0 END), 0) > 0 THEN 'parcial'
         ELSE 'pendiente'
       END AS estado_pago
FROM facturacion_factura f
LEFT JOIN facturacion_pago_aplicacion pa ON pa.factura_id = f.id
LEFT JOIN facturacion_pago p ON p.id = pa.pago_id
WHERE f.estado <> 'borrador'
GROUP BY f.id, f.serie, f.numero, f.cliente_id, f.moneda, f.total_cent, f.estado, f.fecha_vencimiento;

-- Resumen trimestral de IVA repercutido (PI-101)
CREATE OR REPLACE VIEW facturacion_v_iva_trimestre AS
SELECT YEAR(f.fecha_emision) AS anio, QUARTER(f.fecha_emision) AS trimestre, f.moneda,
       l.porcentaje_impuesto, SUM(l.base_cent) AS base_cent, SUM(l.cuota_cent) AS cuota_cent
FROM facturacion_factura f JOIN facturacion_factura_linea l ON l.factura_id = f.id
WHERE f.estado = 'emitida'
GROUP BY YEAR(f.fecha_emision), QUARTER(f.fecha_emision), f.moneda, l.porcentaje_impuesto;
"""

EXTRA["docs"] = """
-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('docs.papelera_dias', '7', 'entero', 'Días en la papelera antes del borrado definitivo (PI-93).');
"""

EXTRA["almacen"] = """
-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('stock.minimo_defecto', '50', 'entero', 'Umbral de stock por defecto (PI-100).');
"""

EXTRA["puntos"] = """
-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('puntos.dias_custodia', '3', 'entero', 'Días que un punto de recogida guarda un paquete (PI-45).');
"""

EXTRA["reparto"] = """
-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('reparto.intentos_max', '2', 'entero', 'Intentos de entrega antes de devolver al almacén (PI-49, PI-50).'),
 ('reparto.intervalo_posicion_s', '60', 'entero', 'Cada cuántos segundos se guarda la posición (PI-35).'),
 ('reparto.alerta_desvio_km', '1', 'decimal', 'Desvío respecto a la línea de la ruta que dispara alerta. Provisional: PI-36.'),
 ('reparto.fuera_ruta_pct', '15', 'decimal', 'Fuera de ruta si alarga más de este % (PI-108).'),
 ('reparto.fuera_ruta_km', '5', 'decimal', 'Fuera de ruta si alarga más de estos km (PI-108).'),
 ('reparto.cambio_estimacion_min', '30', 'entero', 'Minutos de cambio en la estimación que generan aviso.'),
 ('reparto.factor_rodeo', '1.3', 'decimal', 'Distancia por calle = línea recta × este factor (ADR-0023, PI-29).'),
 ('reparto.velocidad_media_kmh', '25', 'decimal', 'Velocidad media para estimar tiempos (PI-31).'),
 ('reparto.hora_planificacion', '08:00', 'texto', 'Hora a la que se planifican las rutas del día (HH:MM).'),
 ('reparto.hora_salida', '09:00', 'texto', 'Hora de salida de las furgonetas (HH:MM).'),
 ('reparto.minutos_servicio', '3', 'entero', 'Minutos que se estiman en cada parada.'),
 ('simulador.activo', 'no', 'texto', 'Simulador encendido (si/no). Arranca apagado (ADR-0023).'),
 ('simulador.velocidad', '1', 'entero', 'Multiplicador del simulador: divide las esperas y acelera el movimiento (ADR-0023).'),
 ('simulador.minutos_preparacion', '120', 'entero', 'Minutos que tarda en prepararse una orden en el simulador.'),
 ('simulador.prob_ausente', '0.10', 'decimal', 'Probabilidad de que el destinatario esté ausente en el simulador.'),
 ('simulador.desde', '', 'texto', 'Solo se simulan órdenes creadas después de este instante; se fija al encenderlo por primera vez.');
DELIMITER //
-- Servicios numerados por punto: con código 0, el siguiente número de su punto (hoja del cliente)
CREATE TRIGGER reparto_servicio_codigo_bi BEFORE INSERT ON reparto_servicio FOR EACH ROW
BEGIN
  IF NEW.codigo = 0 THEN
    SET NEW.codigo = (SELECT COALESCE(MAX(s.codigo), 0) + 1 FROM reparto_servicio s WHERE s.punto_id = NEW.punto_id);
  END IF;
END//
-- Contador de servicios del punto siempre al día (puntos_punto.contador_servicios)
CREATE TRIGGER reparto_servicio_contador_ai AFTER INSERT ON reparto_servicio FOR EACH ROW
BEGIN
  UPDATE puntos_punto SET contador_servicios = contador_servicios + 1 WHERE id = NEW.punto_id;
END//
CREATE TRIGGER reparto_servicio_contador_ad AFTER DELETE ON reparto_servicio FOR EACH ROW
BEGIN
  UPDATE puntos_punto SET contador_servicios = IF(contador_servicios > 0, contador_servicios - 1, 0) WHERE id = OLD.punto_id;
END//
CREATE TRIGGER reparto_servicio_contador_au AFTER UPDATE ON reparto_servicio FOR EACH ROW
BEGIN
  IF NEW.punto_id <> OLD.punto_id THEN
    UPDATE puntos_punto SET contador_servicios = IF(contador_servicios > 0, contador_servicios - 1, 0) WHERE id = OLD.punto_id;
    UPDATE puntos_punto SET contador_servicios = contador_servicios + 1 WHERE id = NEW.punto_id;
  END IF;
END//
DELIMITER ;
"""

EXTRA["compras"] = """
-- Resumen trimestral de IVA soportado (PI-101)
CREATE OR REPLACE VIEW compras_v_iva_trimestre AS
SELECT YEAR(f.fecha) AS anio, QUARTER(f.fecha) AS trimestre, f.moneda, i.porcentaje,
       SUM(i.base_cent) AS base_cent, SUM(i.cuota_cent) AS cuota_cent
FROM compras_factura f JOIN compras_factura_impuesto i ON i.factura_id = f.id
GROUP BY YEAR(f.fecha), QUARTER(f.fecha), f.moneda, i.porcentaje;
"""

EXTRA["correo"] = """
-- Direcciones externas a las que se puede escribir y cuyo correo se entrega (RF-95, RF-96, RN-19, RN-20).
-- Colaborador (PI-114, definido por el usuario el 13 dic): empresa que usa los servicios de amaSón (cliente empresa),
-- que es punto de recogida o entrega (puntos_punto) o que vende sus productos a través de amaSón (proveedor), dada de alta.
CREATE OR REPLACE VIEW correo_v_colaborador AS
SELECT c.email AS email, 'cliente_empresa' AS clase, c.id AS referencia_id
  FROM terceros_cliente c WHERE c.tipo = 'empresa' AND c.estado = 'alta'
UNION ALL
SELECT p.email, 'proveedor', p.id FROM terceros_proveedor p WHERE p.estado = 'alta'
UNION ALL
SELECT pr.email, 'punto_recogida', pr.id FROM puntos_punto pr WHERE pr.estado = 'alta'
UNION ALL
SELECT k.email, 'contacto', k.id
  FROM terceros_contacto k
  LEFT JOIN terceros_cliente c ON c.id = k.cliente_id
  LEFT JOIN terceros_proveedor p ON p.id = k.proveedor_id
 WHERE k.email IS NOT NULL
   AND ((c.id IS NOT NULL AND c.tipo = 'empresa' AND c.estado = 'alta') OR (p.id IS NOT NULL AND p.estado = 'alta'))
UNION ALL
SELECT t.email, 'confianza', t.id FROM correo_contacto_confianza t WHERE t.activo;
"""
