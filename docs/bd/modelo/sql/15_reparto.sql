-- Módulo reparto: Rutas y reparto
-- Depende de: flota, envios, puntos, terceros, rrhh, notif, docs, ident
-- Rutas, paradas, intentos y pruebas de entrega, posiciones, pausas, alertas y mensajes cliente-repartidor.

CREATE TABLE IF NOT EXISTS reparto_zona (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    nombre                       VARCHAR(80) NOT NULL,
    codigos_postales             LONGTEXT NOT NULL COMMENT 'Lista de códigos postales.' CHECK (JSON_VALID(codigos_postales)),
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_zona_codigo (codigo),
    CONSTRAINT ck_reparto_zona_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Zonas de reparto (simuladas, PI-28); sirven para decidir si una parada está fuera de ruta (PI-108).';

CREATE TABLE IF NOT EXISTS reparto_ruta (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    fecha                        DATE NOT NULL,
    vehiculo_id                  BIGINT UNSIGNED NOT NULL,
    repartidor_id                BIGINT UNSIGNED NOT NULL,
    zona_id                      BIGINT UNSIGNED NULL,
    base                         VARCHAR(10) NULL COMMENT 'Base del vehículo al crear la ruta (PI-24).',
    tipo_vehiculo                ENUM('furgoneta','monovolumen') NULL COMMENT 'Tipo del vehículo al crear la ruta (PI-24).',
    numero_servicio              INT UNSIGNED NULL COMMENT 'Correlativo dentro de la base y el tipo (hoja del cliente, 21 dic 2026).',
    codigo_servicio              VARCHAR(30) NULL COMMENT 'BASE-T-NNNNNN, p. ej. MLG-F-000001.',
    estado                       ENUM('planificada','en_curso','finalizada','cancelada') NOT NULL DEFAULT 'planificada',
    generada_automaticamente     BOOLEAN NOT NULL DEFAULT TRUE,
    criterio                     ENUM('distancia','tiempo','distancia_tiempo') NOT NULL DEFAULT 'distancia_tiempo' COMMENT 'PI-29.',
    distancia_estimada_m         INT UNSIGNED NULL,
    duracion_estimada_s          INT UNSIGNED NULL,
    inicio_real                  DATETIME(3) NULL,
    iniciada_desde               ENUM('panel','app_repartidor','sistema') NULL COMMENT 'Quién la inició: si fue el repartidor desde la app, el simulador no registra sus resultados (ADR-0023).',
    fin_real                     DATETIME(3) NULL,
    version                      INT UNSIGNED NOT NULL DEFAULT 1 COMMENT 'Sube con cada cambio (RF-132).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_ruta_codigo_servicio (codigo_servicio),
    UNIQUE KEY uk_reparto_ruta_1 (base, tipo_vehiculo, numero_servicio),
    KEY ix_reparto_ruta_1 (fecha, vehiculo_id),
    KEY ix_reparto_ruta_2 (repartidor_id, fecha),
    CONSTRAINT fk_reparto_ruta_vehiculo_id FOREIGN KEY (vehiculo_id) REFERENCES flota_vehiculo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_ruta_repartidor_id FOREIGN KEY (repartidor_id) REFERENCES rrhh_empleado (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_ruta_zona_id FOREIGN KEY (zona_id) REFERENCES reparto_zona (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Ruta de un día de un vehículo y un repartidor.';

CREATE TABLE IF NOT EXISTS reparto_contador_servicio (
    base                         VARCHAR(10) NOT NULL,
    tipo_vehiculo                ENUM('furgoneta','monovolumen') NOT NULL,
    ultimo                       INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Último número dado.',
    PRIMARY KEY (base, tipo_vehiculo)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Último número de servicio dado por base y tipo de vehículo; se reserva en la misma transacción que crea la ruta.';

CREATE TABLE IF NOT EXISTS reparto_servicio (
    punto_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Punto de entrega donde se hace.',
    codigo                       INT UNSIGNED NOT NULL COMMENT 'Número del servicio dentro de su punto: 1, 2, 3... Con 0, lo pone un disparador.',
    fecha                        DATE NOT NULL COMMENT 'Día del servicio.',
    tipo                         ENUM('entrega','recogida','entrega_y_recogida') NOT NULL DEFAULT 'entrega_y_recogida',
    vehiculo_id                  BIGINT UNSIGNED NOT NULL COMMENT 'Camión que lo hace.',
    ruta_fija_id                 BIGINT UNSIGNED NULL COMMENT 'Ruta fija a la que pertenece, si la hay.',
    ruta_id                      BIGINT UNSIGNED NULL COMMENT 'Ruta del día (ADR-0023) en la que se hizo, si la hay.',
    observaciones                VARCHAR(255) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (punto_id, codigo),
    KEY ix_reparto_servicio_1 (vehiculo_id, fecha),
    KEY ix_reparto_servicio_2 (fecha),
    CONSTRAINT fk_reparto_servicio_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_servicio_vehiculo_id FOREIGN KEY (vehiculo_id) REFERENCES flota_vehiculo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_servicio_ruta_fija_id FOREIGN KEY (ruta_fija_id) REFERENCES flota_ruta_fija (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_servicio_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_servicio_1 CHECK (codigo > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Servicios hechos en cada punto de entrega: cada paso de un vehículo por el punto para entregar o recoger. Numerados de forma independiente en cada punto: la clave es (punto_id, codigo), así el servicio 1 existe en el punto A y en el B sin chocar (hoja del cliente, 21 dic 2026).';

CREATE TABLE IF NOT EXISTS reparto_parada (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    ruta_id                      BIGINT UNSIGNED NOT NULL,
    orden                        SMALLINT UNSIGNED NOT NULL,
    tipo                         ENUM('entrega','recogida','recogida_devolucion','punto_recogida','almacen') NOT NULL,
    direccion_id                 BIGINT UNSIGNED NULL,
    punto_id                     BIGINT UNSIGNED NULL,
    hora_estimada                DATETIME(3) NULL,
    hora_real                    DATETIME(3) NULL,
    estado                       ENUM('pendiente','completada','fallida','anulada') NOT NULL DEFAULT 'pendiente',
    anadida_manualmente          BOOLEAN NOT NULL DEFAULT FALSE,
    fuera_de_ruta                BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Se avisa pero se permite (RN-25, PI-108).',
    anadida_por                  BIGINT UNSIGNED NULL,
    notificacion_id              BIGINT UNSIGNED NULL COMMENT 'Aviso del cambio al repartidor; si no confirma se le llama (PI-107).',
    orden_id                     BIGINT UNSIGNED NULL COMMENT 'Orden de envío que mueve la parada (envios_orden, ADR-0015), sin pasar por los paquetes.',
    latitud                      DECIMAL(9,6) NULL COMMENT 'Copiada al planificar: la ruta no cambia si luego cambia la dirección (RNF-08).',
    longitud                     DECIMAL(9,6) NULL COMMENT 'Copiada al planificar (RNF-08).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_parada_1 (ruta_id, orden),
    CONSTRAINT fk_reparto_parada_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_direccion_id FOREIGN KEY (direccion_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_anadida_por FOREIGN KEY (anadida_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_notificacion_id FOREIGN KEY (notificacion_id) REFERENCES notif_notificacion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_parada_1 CHECK (tipo = 'almacen' OR orden_id IS NOT NULL OR (direccion_id IS NULL) <> (punto_id IS NULL))
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Paradas ordenadas: entregas, recogidas de devolución, puntos y almacén (RN-15).';

CREATE TABLE IF NOT EXISTS reparto_parada_paquete (
    parada_id                    BIGINT UNSIGNED NOT NULL,
    paquete_id                   BIGINT UNSIGNED NOT NULL,
    accion                       ENUM('entregar','recoger') NOT NULL,
    PRIMARY KEY (parada_id, paquete_id),
    KEY ix_reparto_parada_paquete_1 (paquete_id),
    CONSTRAINT fk_reparto_parada_paquete_parada_id FOREIGN KEY (parada_id) REFERENCES reparto_parada (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_parada_paquete_paquete_id FOREIGN KEY (paquete_id) REFERENCES envios_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Paquetes que se entregan o recogen en cada parada.';

CREATE TABLE IF NOT EXISTS reparto_intento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    paquete_id                   BIGINT UNSIGNED NOT NULL,
    parada_id                    BIGINT UNSIGNED NULL,
    numero                       TINYINT UNSIGNED NOT NULL COMMENT '1 o 2.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    resultado                    ENUM('entregado','ausente','rechazado','sin_firma','direccion_erronea','dejado_en_lugar_acordado','otro') NOT NULL COMMENT 'Sin firma no se entrega (PI-53).',
    latitud                      DECIMAL(9,6) NULL,
    longitud                     DECIMAL(9,6) NULL,
    observaciones                VARCHAR(255) NULL,
    justificante_documento_id    BIGINT UNSIGNED NULL COMMENT 'Foto del justificante de una entrega fallida (RF-136; hoja del cliente, 21 dic 2026).',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_intento_1 (paquete_id, numero),
    CONSTRAINT fk_reparto_intento_paquete_id FOREIGN KEY (paquete_id) REFERENCES envios_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_intento_parada_id FOREIGN KEY (parada_id) REFERENCES reparto_parada (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_intento_justificante_documento_id FOREIGN KEY (justificante_documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_intento_1 CHECK (numero BETWEEN 1 AND 2)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Intentos de entrega o recogida; máximo 2 (PI-49, PI-50).';

CREATE TABLE IF NOT EXISTS reparto_prueba_entrega (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    intento_id                   BIGINT UNSIGNED NOT NULL,
    receptor_nombre              VARCHAR(150) NOT NULL,
    receptor_es_destinatario     BOOLEAN NOT NULL COMMENT 'Otra persona solo con autorización (PI-51).',
    autorizacion                 VARCHAR(255) NULL COMMENT 'Cómo consta la autorización.',
    documento_tipo               ENUM('dni','nie','pasaporte') NOT NULL,
    documento_cifrado            VARBINARY(255) NOT NULL COMMENT 'Número cifrado (AES-GCM en la aplicación).',
    documento_metodo             ENUM('manual','escaneado') NOT NULL COMMENT 'PI-52.',
    firma_documento_id           BIGINT UNSIGNED NOT NULL COMMENT 'Imagen de la firma, cifrada en disco (ADR-0020).',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_prueba_entrega_intento_id (intento_id),
    CONSTRAINT fk_reparto_prueba_entrega_intento_id FOREIGN KEY (intento_id) REFERENCES reparto_intento (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_prueba_entrega_firma_documento_id FOREIGN KEY (firma_documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_prueba_entrega_1 CHECK (receptor_es_destinatario OR autorizacion IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='DNI y firma del receptor (RN-02, PI-48, PI-51, PI-52). Cifrado por campo; pendiente de validación legal (PI-112).';

CREATE TABLE IF NOT EXISTS reparto_lectura (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    paquete_id                   BIGINT UNSIGNED NOT NULL,
    ruta_id                      BIGINT UNSIGNED NOT NULL,
    parada_id                    BIGINT UNSIGNED NULL,
    usuario_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Quién leyó el QR.',
    accion                       ENUM('cargar','entregar','no_entregado','recoger','devolver_almacen') NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    observaciones                VARCHAR(255) NULL,
    PRIMARY KEY (id),
    KEY ix_reparto_lectura_1 (paquete_id, ruta_id),
    KEY ix_reparto_lectura_2 (ruta_id),
    CONSTRAINT fk_reparto_lectura_paquete_id FOREIGN KEY (paquete_id) REFERENCES envios_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_lectura_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_lectura_parada_id FOREIGN KEY (parada_id) REFERENCES reparto_parada (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_lectura_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Lecturas del QR de los bultos por el repartidor (RF-21, RF-25).';

CREATE TABLE IF NOT EXISTS reparto_posicion (
    vehiculo_id                  BIGINT UNSIGNED NOT NULL,
    momento                      DATETIME(3) NOT NULL,
    ruta_id                      BIGINT UNSIGNED NULL,
    latitud                      DECIMAL(9,6) NOT NULL,
    longitud                     DECIMAL(9,6) NOT NULL,
    velocidad_kmh                DECIMAL(5,1) NULL,
    origen                       ENUM('simulacion','gps_movil') NOT NULL DEFAULT 'simulacion',
    PRIMARY KEY (vehiculo_id, momento),
    CONSTRAINT fk_reparto_posicion_vehiculo_id FOREIGN KEY (vehiculo_id) REFERENCES flota_vehiculo (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_posicion_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Posición de cada vehículo cada minuto (PI-35); simulada hoy, GPS del móvil después (PI-33). Serie temporal: solo inserción.';

CREATE TABLE IF NOT EXISTS reparto_pausa (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    ruta_id                      BIGINT UNSIGNED NOT NULL,
    tipo                         ENUM('descanso','parada','incidencia') NOT NULL,
    inicio                       DATETIME(3) NOT NULL,
    fin                          DATETIME(3) NULL,
    PRIMARY KEY (id),
    CONSTRAINT fk_reparto_pausa_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_pausa_1 CHECK (fin IS NULL OR fin > inicio)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Descansos y paradas cronometrados que activa el conductor (PI-37).';

CREATE TABLE IF NOT EXISTS reparto_alerta (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    ruta_id                      BIGINT UNSIGNED NOT NULL,
    tipo                         ENUM('desviacion','parada_prolongada','cambio_no_confirmado','fuera_de_ruta') NOT NULL COMMENT 'fuera_de_ruta: parada que alarga la ruta más de lo permitido (PI-108).',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    valor                        DECIMAL(10,2) NULL COMMENT 'Km de desvío o minutos.',
    clave_agrupacion             VARCHAR(64) NOT NULL COMMENT 'Mismo episodio = misma clave.',
    estado                       ENUM('abierta','vista','cerrada') NOT NULL DEFAULT 'abierta',
    atendida_por                 BIGINT UNSIGNED NULL,
    atendida_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_reparto_alerta_1 (ruta_id, clave_agrupacion),
    CONSTRAINT fk_reparto_alerta_ruta_id FOREIGN KEY (ruta_id) REFERENCES reparto_ruta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_alerta_atendida_por FOREIGN KEY (atendida_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Alertas de ruta sin repeticiones (RF-41, RN-14); destinatarios: administración, jefes y superadministrador (PI-38).';

CREATE TABLE IF NOT EXISTS reparto_decision (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden de envío (envios_orden, ADR-0015).',
    ruta_propuesta_id            BIGINT UNSIGNED NULL COMMENT 'La que menos se alarga.',
    coste_m                      INT UNSIGNED NULL COMMENT 'Metros que añade a la ruta propuesta.',
    coste_pct                    DECIMAL(5,2) NULL COMMENT 'Porcentaje que añade a la ruta propuesta.',
    motivo                       VARCHAR(255) NOT NULL,
    estado                       ENUM('pendiente','aceptada','pospuesta') NOT NULL DEFAULT 'pendiente',
    resuelta_por                 BIGINT UNSIGNED NULL,
    resuelta_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    KEY ix_reparto_decision_1 (estado, creado_en),
    KEY ix_reparto_decision_2 (orden_id),
    CONSTRAINT fk_reparto_decision_ruta_propuesta_id FOREIGN KEY (ruta_propuesta_id) REFERENCES reparto_ruta (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_decision_resuelta_por FOREIGN KEY (resuelta_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_reparto_decision_1 CHECK (estado = 'pendiente' OR resuelta_en IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Decisión pendiente para Administración cuando una orden lista no cabe en ninguna ruta en curso sin quedar fuera de ruta: aceptarla en una ruta o pasarla al día siguiente (RN-25, PI-108, ADR-0023).';

CREATE TABLE IF NOT EXISTS reparto_codigo_postal (
    codigo_postal                VARCHAR(10) NOT NULL COMMENT '5 dígitos en España.',
    latitud                      DECIMAL(9,6) NOT NULL,
    longitud                     DECIMAL(9,6) NOT NULL,
    zona_id                      BIGINT UNSIGNED NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (codigo_postal),
    KEY ix_reparto_codigo_postal_1 (zona_id),
    CONSTRAINT fk_reparto_codigo_postal_zona_id FOREIGN KEY (zona_id) REFERENCES reparto_zona (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Centro de cada código postal, para dar coordenadas a una dirección sin latitud ni longitud sin geocodificación externa (RNF-18, ADR-0023). Datos de prueba de Málaga (RF-06).';

CREATE TABLE IF NOT EXISTS reparto_mensaje (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    envio_id                     BIGINT UNSIGNED NOT NULL,
    autor_tipo                   ENUM('repartidor','cliente','administracion') NOT NULL,
    autor_usuario_id             BIGINT UNSIGNED NULL COMMENT 'Nulo si escribe un cliente no registrado.',
    texto                        VARCHAR(2000) NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    leido_en                     DATETIME(3) NULL,
    PRIMARY KEY (id),
    KEY ix_reparto_mensaje_1 (envio_id, momento),
    CONSTRAINT fk_reparto_mensaje_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_reparto_mensaje_autor_usuario_id FOREIGN KEY (autor_usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Mensajes entre cliente, repartidor y administración sobre un envío, sin mostrar datos personales; el canal se cierra al entregar (PI-106).';


-- Parámetros del módulo (se siembran con el módulo, RN-14)
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('reparto.intentos_max', '2', 'entero', 'Intentos de entrega antes de devolver al almacén (PI-49, PI-50).'),
 ('reparto.intervalo_posicion_s', '60', 'entero', 'Cada cuántos segundos se guarda la posición (PI-35).'),
 ('reparto.paradas_ver_posicion', '0', 'entero', 'Con menos de estas paradas antes de la suya, quien tenga el número de seguimiento ve la furgoneta en el mapa; 0, durante todo el reparto (RF-135, PI-110).'),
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
