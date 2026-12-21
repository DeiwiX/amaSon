-- Módulo envios: Envíos y trazabilidad
-- Depende de: pedidos, terceros, puntos, almacen, ident, notif
-- Envíos, paquetes, trazabilidad, devoluciones, cancelaciones e incidencias.

CREATE TABLE IF NOT EXISTS envios_tipo_paquete (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    nombre                       VARCHAR(60) NOT NULL,
    peso_max_g                   INT UNSIGNED NULL,
    largo_max_mm                 INT UNSIGNED NULL,
    ancho_max_mm                 INT UNSIGNED NULL,
    alto_max_mm                  INT UNSIGNED NULL,
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_tipo_paquete_codigo (codigo),
    CONSTRAINT ck_envios_tipo_paquete_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Tipos de paquetería por tamaño y peso (RF-23, PI-15).';

CREATE TABLE IF NOT EXISTS envios_tarifa (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    tipo_paquete_id              BIGINT UNSIGNED NOT NULL,
    modalidad                    ENUM('domicilio','punto_recogida','devolucion') NOT NULL,
    peso_desde_g                 INT UNSIGNED NOT NULL DEFAULT 0,
    peso_hasta_g                 INT UNSIGNED NULL,
    precio_cent                  BIGINT NOT NULL,
    moneda                       CHAR(3) NOT NULL,
    vigente_desde                DATE NOT NULL,
    vigente_hasta                DATE NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    CONSTRAINT fk_envios_tarifa_tipo_paquete_id FOREIGN KEY (tipo_paquete_id) REFERENCES envios_tipo_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_tarifa_1 CHECK (precio_cent >= 0),
    CONSTRAINT ck_envios_tarifa_2 CHECK (peso_hasta_g IS NULL OR peso_hasta_g > peso_desde_g)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Tarifa fija personalizable por tipo, modalidad y tramo de peso (PI-15 parcial).';

CREATE TABLE IF NOT EXISTS envios_estado (
    codigo                       VARCHAR(30) NOT NULL COMMENT 'Los de envios_orden (PI-12, ADR-0023): recibida, en_preparacion, en_transito, en_reparto, entregada...',
    nombre                       VARCHAR(60) NOT NULL,
    orden                        SMALLINT UNSIGNED NOT NULL,
    es_final                     BOOLEAN NOT NULL DEFAULT FALSE,
    visible_cliente              BOOLEAN NOT NULL DEFAULT TRUE,
    PRIMARY KEY (codigo)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Estados de envíos y paquetes, con su visibilidad para el cliente no registrado (PI-70).';

CREATE TABLE IF NOT EXISTS envios_orden (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL COMMENT 'ENV-2026-000123.',
    pedido_id                    BIGINT UNSIGNED NULL COMMENT 'Pedido comercial que la origina (RN-22); vacío en un envío directo.',
    pedido_codigo                VARCHAR(20) NOT NULL COMMENT 'Número del pedido, para el seguimiento público (RF-26, PI-71).',
    cliente_usuario_id           BIGINT UNSIGNED NULL COMMENT 'Cuenta del cliente a la que avisar (HU-20, PI-122).',
    origen                       ENUM('almacen_propio','vendedor','cliente') NOT NULL COMMENT 'Dónde está la mercancía (RL2 §5, PI-120); cliente en una devolución.',
    almacen_id                   BIGINT UNSIGNED NULL COMMENT 'Almacén propio de salida, si sale de uno.',
    unidades                     INT UNSIGNED NOT NULL COMMENT 'Unidades a transportar.',
    destinatario                 VARCHAR(150) NOT NULL COMMENT 'Quién recibe.',
    linea1                       VARCHAR(150) NOT NULL COMMENT 'Calle y número.',
    linea2                       VARCHAR(150) NULL COMMENT 'Piso, puerta...',
    codigo_postal                VARCHAR(10) NOT NULL,
    localidad                    VARCHAR(100) NOT NULL,
    provincia                    VARCHAR(100) NOT NULL,
    pais                         CHAR(2) NOT NULL DEFAULT 'ES' COMMENT 'ISO 3166-1.',
    direccion_destino_id         BIGINT UNSIGNED NULL COMMENT 'Dirección de la libreta del cliente de la que se copió.',
    plazo_entrega                DATE NOT NULL COMMENT 'Fecha comprometida de entrega.',
    estado                       ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','en_punto','entregada','en_centro','devuelta','incidencia','cancelada') NOT NULL DEFAULT 'recibida',
    tipo                         ENUM('entrega','devolucion','directo') NOT NULL DEFAULT 'entrega' COMMENT 'Entrega de una compra, devolución (RN-07) o envío directo de un cliente (RF-145).',
    orden_origen_id              BIGINT UNSIGNED NULL COMMENT 'En una devolución, la orden de entrega que deshace.',
    motivo                       VARCHAR(255) NULL COMMENT 'Motivo de la devolución que da el comprador.',
    pago_vuelta                  ENUM('no_aplica','pendiente','simulado') NOT NULL DEFAULT 'no_aplica' COMMENT 'Pago del envío de vuelta (RF-57) o del envío directo (RF-145); simulado mientras no haya pasarela (PI-112).',
    punto_destino_id             BIGINT UNSIGNED NULL COMMENT 'Punto de recogida al que va la entrega (RF-64).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_orden_codigo (codigo),
    KEY ix_envios_orden_1 (pedido_id),
    KEY ix_envios_orden_2 (pedido_codigo),
    KEY ix_envios_orden_3 (estado, creado_en),
    KEY ix_envios_orden_4 (orden_origen_id),
    KEY ix_envios_orden_5 (punto_destino_id, estado),
    CONSTRAINT fk_envios_orden_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_cliente_usuario_id FOREIGN KEY (cliente_usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_direccion_destino_id FOREIGN KEY (direccion_destino_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_orden_origen_id FOREIGN KEY (orden_origen_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_punto_destino_id FOREIGN KEY (punto_destino_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_orden_1 CHECK (unidades > 0),
    CONSTRAINT ck_envios_orden_2 CHECK (pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$'),
    CONSTRAINT ck_envios_orden_3 CHECK ((tipo = 'entrega' AND origen <> 'cliente' AND orden_origen_id IS NULL AND pedido_id IS NOT NULL AND (origen = 'almacen_propio') = (almacen_id IS NOT NULL)) OR (tipo = 'devolucion' AND origen = 'cliente' AND orden_origen_id IS NOT NULL AND almacen_id IS NOT NULL AND pedido_id IS NOT NULL) OR (tipo = 'directo' AND origen = 'cliente' AND orden_origen_id IS NULL AND almacen_id IS NULL AND pedido_id IS NULL)),
    CONSTRAINT ck_envios_orden_4 CHECK (unidades > 0),
    CONSTRAINT ck_envios_orden_5 CHECK (pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$')
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Orden de envío del Marketplace a Logística (HU-17, RL2 §4). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS envios_envio (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo_seguimiento           VARCHAR(20) NOT NULL COMMENT 'Código público (RN-11).',
    orden_id                     BIGINT UNSIGNED NULL COMMENT 'Orden de envío que lo origina (ADR-0015); una orden tiene un envío.',
    etiqueta                     ENUM('comercial','particular','devolucion') NOT NULL COMMENT 'PI-14.',
    cliente_id                   BIGINT UNSIGNED NULL COMMENT 'Quien contrata o paga.',
    pedido_id                    BIGINT UNSIGNED NULL COMMENT 'Si transporta un pedido comercial.',
    remitente_nombre             VARCHAR(150) NOT NULL,
    direccion_origen_id          BIGINT UNSIGNED NULL,
    punto_origen_id              BIGINT UNSIGNED NULL COMMENT 'Entregado en un punto (RF-64).',
    destinatario_nombre          VARCHAR(150) NOT NULL,
    destinatario_telefono        VARCHAR(20) NULL,
    destinatario_email           VARCHAR(254) NULL COMMENT 'Avisos y códigos de consulta (PI-71).',
    direccion_destino_id         BIGINT UNSIGNED NULL,
    punto_destino_id             BIGINT UNSIGNED NULL,
    tarifa_id                    BIGINT UNSIGNED NULL,
    precio_cent                  BIGINT NULL COMMENT 'Precio cobrado.',
    moneda                       CHAR(3) NOT NULL,
    pagado                       BOOLEAN NOT NULL DEFAULT FALSE COMMENT 'Copia mantenida por evento desde facturacion (pago confirmado).',
    estado_codigo                VARCHAR(30) NOT NULL COMMENT 'Estado actual (resumen de sus paquetes).',
    fecha_estimada               DATE NULL COMMENT 'Por distancia (RF-28, PI-31).',
    entregado_en                 DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_envio_codigo_seguimiento (codigo_seguimiento),
    UNIQUE KEY uk_envios_envio_orden_id (orden_id),
    KEY ix_envios_envio_1 (pedido_id),
    KEY ix_envios_envio_2 (cliente_id),
    KEY ix_envios_envio_3 (estado_codigo),
    CONSTRAINT fk_envios_envio_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_direccion_origen_id FOREIGN KEY (direccion_origen_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_punto_origen_id FOREIGN KEY (punto_origen_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_direccion_destino_id FOREIGN KEY (direccion_destino_id) REFERENCES terceros_direccion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_punto_destino_id FOREIGN KEY (punto_destino_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_tarifa_id FOREIGN KEY (tarifa_id) REFERENCES envios_tarifa (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_estado_codigo FOREIGN KEY (estado_codigo) REFERENCES envios_estado (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_envio_1 CHECK ((direccion_destino_id IS NULL) <> (punto_destino_id IS NULL) OR (orden_id IS NOT NULL AND direccion_destino_id IS NULL AND punto_destino_id IS NULL)),
    CONSTRAINT ck_envios_envio_2 CHECK (direccion_origen_id IS NULL OR punto_origen_id IS NULL),
    CONSTRAINT ck_envios_envio_3 CHECK (etiqueta <> 'comercial' OR pedido_id IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Envío: servicio de transporte, distinto del pedido (RF-20). Se distingue por etiqueta (PI-14). Un pedido puede tener varios envíos y paquetes (PI-13).';

CREATE TABLE IF NOT EXISTS envios_paquete (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    envio_id                     BIGINT UNSIGNED NOT NULL,
    codigo_qr                    VARCHAR(40) NOT NULL COMMENT 'Único en todo el sistema.',
    tipo_paquete_id              BIGINT UNSIGNED NOT NULL,
    peso_g                       INT UNSIGNED NULL,
    largo_mm                     INT UNSIGNED NULL,
    ancho_mm                     INT UNSIGNED NULL,
    alto_mm                      INT UNSIGNED NULL,
    caracteristicas              SET('fragil','refrigerado','voluminoso','peligroso') NULL COMMENT 'Para asignar vehículo (RN-01).',
    estado_codigo                VARCHAR(30) NOT NULL COMMENT 'Igual al de su último evento.',
    almacen_id                   BIGINT UNSIGNED NULL COMMENT 'Dónde está, si en almacén.',
    ubicacion_id                 BIGINT UNSIGNED NULL COMMENT 'Ubicación exacta (PI-18).',
    punto_id                     BIGINT UNSIGNED NULL COMMENT 'Si está en un punto de recogida.',
    llegada_punto_en             DATETIME(3) NULL COMMENT 'Para el plazo de custodia (PI-45).',
    preparado_en                 DATETIME(3) NULL COMMENT 'Preparado y listo para salir (ADR-0023).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_paquete_codigo_qr (codigo_qr),
    KEY ix_envios_paquete_1 (envio_id),
    KEY ix_envios_paquete_2 (estado_codigo),
    CONSTRAINT fk_envios_paquete_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_tipo_paquete_id FOREIGN KEY (tipo_paquete_id) REFERENCES envios_tipo_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_estado_codigo FOREIGN KEY (estado_codigo) REFERENCES envios_estado (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_ubicacion_id FOREIGN KEY (ubicacion_id) REFERENCES almacen_ubicacion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_paquete_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_paquete_1 CHECK (punto_id IS NULL OR almacen_id IS NULL),
    CONSTRAINT ck_envios_paquete_2 CHECK (punto_id IS NULL OR llegada_punto_en IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Bulto físico con QR propio.';

CREATE TABLE IF NOT EXISTS envios_evento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    paquete_id                   BIGINT UNSIGNED NOT NULL,
    estado_codigo                VARCHAR(30) NOT NULL,
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    origen                       ENUM('app_repartidor','panel','punto_recogida','almacen','cinta','sistema','cliente') NOT NULL COMMENT 'Cinta transportadora (PI-23).',
    usuario_id                   BIGINT UNSIGNED NULL,
    almacen_id                   BIGINT UNSIGNED NULL,
    punto_id                     BIGINT UNSIGNED NULL,
    latitud                      DECIMAL(9,6) NULL,
    longitud                     DECIMAL(9,6) NULL,
    observaciones                VARCHAR(255) NULL,
    PRIMARY KEY (id),
    KEY ix_envios_evento_1 (paquete_id, momento),
    CONSTRAINT fk_envios_evento_paquete_id FOREIGN KEY (paquete_id) REFERENCES envios_paquete (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_evento_estado_codigo FOREIGN KEY (estado_codigo) REFERENCES envios_estado (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_evento_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_evento_almacen_id FOREIGN KEY (almacen_id) REFERENCES almacen_almacen (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_evento_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Trazabilidad: cada lectura de QR o cambio de estado (RF-25). Solo inserción.';

CREATE TABLE IF NOT EXISTS envios_cancelacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    envio_id                     BIGINT UNSIGNED NULL,
    pedido_id                    BIGINT UNSIGNED NULL,
    solicitada_por               BIGINT UNSIGNED NULL COMMENT 'Usuario registrado...',
    email_solicitante            VARCHAR(254) NULL COMMENT '...o no registrado (PI-70).',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    estado_al_cancelar           VARCHAR(30) NOT NULL,
    durante_reparto              BOOLEAN NOT NULL DEFAULT FALSE,
    notificacion_id              BIGINT UNSIGNED NULL COMMENT 'Aviso al repartidor en tiempo real (RF-55), sin FK, como en el programa.',
    retorno_almacen_en           DATETIME(3) NULL,
    motivo                       VARCHAR(255) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    CONSTRAINT fk_envios_cancelacion_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_cancelacion_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_cancelacion_solicitada_por FOREIGN KEY (solicitada_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_cancelacion_estado_al_cancelar FOREIGN KEY (estado_al_cancelar) REFERENCES envios_estado (codigo) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_cancelacion_1 CHECK (envio_id IS NOT NULL OR pedido_id IS NOT NULL),
    CONSTRAINT ck_envios_cancelacion_2 CHECK (solicitada_por IS NOT NULL OR email_solicitante IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cancelación de pedido o envío, también en reparto: no se entrega y vuelve al almacén (RN-10).';

CREATE TABLE IF NOT EXISTS envios_orden_evento (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL,
    estado                       ENUM('recibida','en_preparacion','recogida_pendiente','recogida','en_transito','en_reparto','en_punto','entregada','en_centro','devuelta','incidencia','cancelada') NOT NULL COMMENT 'Estado al que pasa.',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Quién hizo el cambio.',
    nota                         VARCHAR(255) NULL COMMENT 'Explicación (obligatoria en una incidencia).',
    origen                       ENUM('panel','app_repartidor','sistema','punto_recogida','cliente') NOT NULL DEFAULT 'panel' COMMENT 'Quién provoca el cambio.',
    PRIMARY KEY (id),
    KEY ix_envios_orden_evento_1 (orden_id, momento),
    CONSTRAINT fk_envios_orden_evento_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_evento_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Historial de estados de una orden de envío (RF-25). Solo inserción.';

CREATE TABLE IF NOT EXISTS envios_orden_recogida (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden de envío.',
    proveedor_id                 BIGINT UNSIGNED NULL COMMENT 'Vendedor al que se recoge (provisional: el proveedor preferente del artículo, PI-119).',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Quién entrega la mercancía.',
    telefono                     VARCHAR(20) NULL COMMENT 'Teléfono de contacto para la recogida.',
    linea1                       VARCHAR(150) NOT NULL COMMENT 'Calle y número.',
    linea2                       VARCHAR(150) NULL COMMENT 'Piso, puerta...',
    codigo_postal                VARCHAR(10) NOT NULL,
    localidad                    VARCHAR(100) NOT NULL,
    provincia                    VARCHAR(100) NOT NULL,
    pais                         CHAR(2) NOT NULL DEFAULT 'ES' COMMENT 'ISO 3166-1.',
    unidades                     INT UNSIGNED NOT NULL COMMENT 'Unidades que se recogen allí.',
    PRIMARY KEY (id),
    KEY ix_envios_orden_recogida_1 (orden_id),
    CONSTRAINT fk_envios_orden_recogida_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_orden_recogida_proveedor_id FOREIGN KEY (proveedor_id) REFERENCES terceros_proveedor (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_envios_orden_recogida_1 CHECK (unidades > 0),
    CONSTRAINT ck_envios_orden_recogida_2 CHECK (pais <> 'ES' OR codigo_postal REGEXP '^[0-9]{5}$')
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Dónde recoge Logística la mercancía que custodia el vendedor (RL2 §6.2). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS envios_aviso (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    tipo                         VARCHAR(40) NOT NULL COMMENT 'orden.admitida, orden.estado_cambiado...',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden de envío a la que se refiere.',
    contenido                    LONGTEXT NOT NULL COMMENT 'Datos del aviso (JSON).' CHECK (JSON_VALID(contenido)),
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo pasó (UTC).',
    entregado_en                 DATETIME(3) NULL COMMENT 'Cuándo lo aceptó el Marketplace; vacío si está pendiente.',
    intentos                     INT UNSIGNED NOT NULL DEFAULT 0 COMMENT 'Envíos fallidos.',
    siguiente_intento            DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'No se reintenta antes de esta hora (UTC).',
    ultimo_error                 VARCHAR(255) NULL COMMENT 'Por qué falló el último envío.',
    PRIMARY KEY (id),
    KEY ix_envios_aviso_1 (entregado_en, id),
    KEY ix_envios_aviso_2 (orden_id),
    CONSTRAINT fk_envios_aviso_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Avisos de Logística al Marketplace pendientes y entregados (PI-122). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS envios_entrega_punto (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    orden_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Orden entregada.',
    punto_id                     BIGINT UNSIGNED NOT NULL COMMENT 'Punto donde se recogió.',
    nombre                       VARCHAR(150) NOT NULL COMMENT 'Quién recoge (PI-48).',
    documento                    VARCHAR(20) NOT NULL COMMENT 'DNI o NIE de quien recoge (PI-48). [PROVISIONAL · PI-112]',
    firma                        MEDIUMTEXT NOT NULL COMMENT 'Firma como imagen PNG en data URL (PI-48). [PROVISIONAL · PI-112]',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Cuándo se entregó (UTC).',
    usuario_id                   BIGINT UNSIGNED NULL COMMENT 'Cuenta del comercio que la registró.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_entrega_punto_orden_id (orden_id),
    KEY ix_envios_entrega_punto_1 (punto_id, momento),
    CONSTRAINT fk_envios_entrega_punto_orden_id FOREIGN KEY (orden_id) REFERENCES envios_orden (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_entrega_punto_punto_id FOREIGN KEY (punto_id) REFERENCES puntos_punto (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_entrega_punto_usuario_id FOREIGN KEY (usuario_id) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Quién recogió un paquete en un punto de recogida (PI-48). Solo inserción. [PROVISIONAL · PI-112]';

CREATE TABLE IF NOT EXISTS envios_credencial_api (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    cliente_id                   BIGINT UNSIGNED NOT NULL COMMENT 'Empresa cliente (terceros_cliente).',
    nombre                       VARCHAR(100) NOT NULL COMMENT 'Para qué la usa: «ERP de la tienda», «pruebas»...',
    prefijo                      CHAR(8) NOT NULL COMMENT 'Primeros caracteres de la clave, para reconocerla.',
    clave_hash                   CHAR(64) NOT NULL COMMENT 'SHA-256 de la clave, en hexadecimal.',
    estado                       ENUM('activa','revocada') NOT NULL DEFAULT 'activa',
    ultimo_uso_en                DATETIME(3) NULL COMMENT 'Último uso (UTC).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Emisión (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Quien la emitió (sin FK: lo audita nucleo_auditoria).',
    revocada_en                  DATETIME(3) NULL,
    revocada_por                 BIGINT UNSIGNED NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_credencial_api_clave_hash (clave_hash),
    KEY ix_envios_credencial_api_1 (cliente_id, estado),
    CONSTRAINT fk_envios_credencial_api_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Credenciales de la API para empresas (RF-147). [PROPUESTA · RL2]';

CREATE TABLE IF NOT EXISTS envios_extra (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    nombre                       VARCHAR(60) NOT NULL,
    precio_cent                  BIGINT NOT NULL COMMENT 'Precio sin impuestos, en céntimos.',
    moneda                       CHAR(3) NOT NULL DEFAULT 'EUR' COMMENT 'ISO 4217 (ADR-0007).',
    estado                       ENUM('alta','baja') NOT NULL DEFAULT 'alta' COMMENT 'Baja lógica: una baja admite alta posterior (PI-98).',
    fecha_alta                   DATE NOT NULL DEFAULT (CURRENT_DATE) COMMENT 'Fecha de alta.',
    fecha_baja                   DATE NULL COMMENT 'Fecha de baja.',
    motivo_baja                  VARCHAR(255) NULL COMMENT 'Motivo de la baja.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_envios_extra_codigo (codigo),
    CONSTRAINT ck_envios_extra_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL),
    CONSTRAINT ck_envios_extra_1 CHECK (precio_cent >= 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Extras de la tarifa de envío que define Logística: seguro, urgente… (RF-24, PI-15).';

CREATE TABLE IF NOT EXISTS envios_envio_extra (
    envio_id                     BIGINT UNSIGNED NOT NULL,
    extra_id                     BIGINT UNSIGNED NOT NULL,
    precio_cent                  BIGINT NOT NULL COMMENT 'Precio del extra cuando se contrató.',
    moneda                       CHAR(3) NOT NULL DEFAULT 'EUR' COMMENT 'ISO 4217 (ADR-0007).',
    PRIMARY KEY (envio_id, extra_id),
    KEY ix_envios_envio_extra_1 (extra_id),
    CONSTRAINT fk_envios_envio_extra_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_envios_envio_extra_extra_id FOREIGN KEY (extra_id) REFERENCES envios_extra (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Extras contratados en cada envío, con el precio de ese momento (RF-24, RNF-08).';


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
