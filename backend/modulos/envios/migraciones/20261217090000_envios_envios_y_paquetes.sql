-- Módulo envios: envíos y paquetes (RF-20, RF-21, RF-23, RF-25, RN-22, PI-13, PI-14; ADR-0023).
--
-- Tablas sacadas de la PR 100 (Carlos), que a su vez las copió del modelo de referencia
-- (docs/bd/modelo/sql/13_envios.sql): tipos de paquete, tarifas, estados, envíos, paquetes y su
-- trazabilidad. Aquí entran solas, sin los envíos de particulares, los vendedores externos ni la
-- API para empresas de esa PR, para que el reparto automático pueda apoyarse en ellas (plan de
-- reparto, D-01). El envío es el servicio de transporte, distinto del pedido comercial (RF-20,
-- RN-22); se distingue por etiqueta (PI-14).
--
-- Cambio respecto a la PR 100: envios_envio.orden_id enlaza cada orden de envío del Marketplace
-- (envios_orden) con su envío; una orden tiene un envío (docs/bd/modelo, 16 dic 2026).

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

CREATE TABLE IF NOT EXISTS envios_envio (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo_seguimiento           VARCHAR(20) NOT NULL COMMENT 'Código público (RN-11).',
    orden_id                     BIGINT UNSIGNED NULL COMMENT 'Orden de envío que lo origina; una orden tiene un envío.',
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
    CONSTRAINT ck_envios_envio_1 CHECK ((direccion_destino_id IS NULL) <> (punto_destino_id IS NULL)),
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
    origen                       ENUM('app_repartidor','panel','punto_recogida','almacen','cinta','sistema') NOT NULL COMMENT 'Cinta transportadora (PI-23).',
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
