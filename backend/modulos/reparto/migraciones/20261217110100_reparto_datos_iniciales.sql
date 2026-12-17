-- Datos iniciales del módulo reparto: parámetros, permisos y concesiones (RF-37, RF-41, RN-14;
-- PI-35, PI-36, PI-49, PI-50, PI-108; ADR-0023).
-- Los permisos y las concesiones son las filas `reparto.*` de la matriz de permisos aprobada
-- (docs/requisitos/permisos/matriz-permisos.md, PI-67). Después se gestionan a mano (RN-17).
-- Los datos de reparto son del departamento de Logística: «Su dpto.» es Logística.

-- Parámetros del reparto y del simulador (docs/bd/modelo, 16 dic 2026). El simulador no tiene
-- tablas propias: sus parámetros se siembran aquí (ADR-0023).
INSERT IGNORE INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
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

-- Permisos que declara el módulo (los mismos que su descriptor en el código).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('reparto.rutas_ver', 'reparto', 'Consultar rutas y paradas (RN-25)', FALSE),
 ('reparto.rutas_crear', 'reparto', 'Crear rutas y paradas', FALSE),
 ('reparto.rutas_modificar', 'reparto', 'Modificar rutas y paradas', FALSE),
 ('reparto.rutas_dar_baja', 'reparto', 'Dar de baja y reactivar rutas y paradas (PI-98)', FALSE),
 ('reparto.rutas_eliminar', 'reparto', 'Eliminar definitivamente rutas y paradas (PI-98, P-08)', FALSE),
 ('reparto.zonas_gestionar', 'reparto', 'Mantener las zonas de reparto', FALSE),
 ('reparto.alertas_gestionar', 'reparto', 'Configurar y atender alertas de desviación (RN-14)', FALSE),
 ('reparto.posiciones_ver', 'reparto', 'Ver la posición de los repartidores en ruta', TRUE),
 ('reparto.pruebas_entrega_ver', 'reparto', 'Consultar DNI y firma de las entregas (RN-02)', TRUE),
 ('reparto.mis_rutas_ver', 'reparto', 'Consultar sus rutas y entregas asignadas y su historial (P-15)', FALSE),
 ('reparto.mis_entregas_registrar', 'reparto', 'Registrar entregas, recogidas, intentos, pausas y mensajes de sus rutas (RN-15)', FALSE),
 ('reparto.mi_seguimiento_ver', 'reparto', 'Ver el seguimiento de su envío cuando quedan menos de siete paradas (RN-26)', FALSE);

-- Concesiones iniciales: las filas del módulo en la matriz de permisos aprobada (PI-67).
-- El superadministrador no necesita concesiones: lo puede todo (RF-11).
INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, d.id, c.ambito
FROM (
    SELECT 'ADMIN' AS rol, 'reparto.rutas_ver' AS permiso, NULL AS departamento, 'todos' AS ambito
    UNION ALL SELECT 'JEFE_DEPTO', 'reparto.rutas_ver', NULL, 'todos'
    UNION ALL SELECT 'LOGISTICA', 'reparto.rutas_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'reparto.rutas_crear', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'reparto.rutas_crear', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'reparto.rutas_crear', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'reparto.rutas_modificar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'reparto.rutas_modificar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'reparto.rutas_modificar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'reparto.rutas_dar_baja', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'reparto.rutas_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'reparto.rutas_dar_baja', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'reparto.rutas_eliminar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'reparto.rutas_eliminar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'reparto.zonas_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'reparto.zonas_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'reparto.alertas_gestionar', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'reparto.alertas_gestionar', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'reparto.alertas_gestionar', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'reparto.posiciones_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'reparto.posiciones_ver', NULL, 'propio'
    UNION ALL SELECT 'LOGISTICA', 'reparto.posiciones_ver', NULL, 'propio'
    UNION ALL SELECT 'ADMIN', 'reparto.pruebas_entrega_ver', NULL, 'todos'
    UNION ALL SELECT 'JEFE_DEPTO', 'reparto.pruebas_entrega_ver', NULL, 'propio'
    UNION ALL SELECT 'REPARTIDOR', 'reparto.mis_rutas_ver', NULL, 'propio'
    UNION ALL SELECT 'REPARTIDOR', 'reparto.mis_entregas_registrar', NULL, 'propio'
    UNION ALL SELECT 'CLIENTE', 'reparto.mi_seguimiento_ver', NULL, 'propio'
) AS c
JOIN ident_rol r ON r.codigo = c.rol
JOIN ident_permiso p ON p.codigo = c.permiso
LEFT JOIN ident_departamento d ON d.codigo = c.departamento
WHERE c.departamento IS NULL OR d.id IS NOT NULL;
