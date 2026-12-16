-- Módulo facturacion: Facturación y cobros
-- Depende de: pedidos, envios, terceros, catalogo, docs, ident
-- Albaranes, facturas, cobros, reembolsos y reclamaciones.

CREATE TABLE IF NOT EXISTS facturacion_factura (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    serie                        VARCHAR(10) NOT NULL COMMENT 'A ordinaria, R rectificativa (PI-104).',
    numero                       INT UNSIGNED NOT NULL COMMENT 'Correlativo por serie.',
    cliente_id                   BIGINT UNSIGNED NOT NULL,
    pedido_id                    BIGINT UNSIGNED NULL COMMENT 'Pedido cobrado: la factura sale al pagar (PI-66). Nula en las de periodo y en las rectificativas.',
    fecha_emision                DATE NOT NULL,
    periodo_desde                DATE NULL,
    periodo_hasta                DATE NULL,
    fecha_vencimiento            DATE NOT NULL COMMENT 'Emisión + vencimiento_dias del cliente.',
    moneda                       CHAR(3) NOT NULL,
    base_cent                    BIGINT NOT NULL COMMENT 'Copia fija (documento fiscal).',
    impuestos_cent               BIGINT NOT NULL,
    total_cent                   BIGINT NOT NULL,
    estado                       ENUM('borrador','emitida','anulada') NOT NULL DEFAULT 'borrador',
    origen                       ENUM('manual','automatica','solicitud_cliente') NOT NULL DEFAULT 'automatica' COMMENT 'PI-66.',
    rectifica_id                 BIGINT UNSIGNED NULL COMMENT 'Factura original, si es rectificativa.',
    documento_id                 BIGINT UNSIGNED NULL COMMENT 'PDF emitido.',
    emitida_por                  BIGINT UNSIGNED NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_factura_1 (serie, numero),
    KEY ix_facturacion_factura_1 (cliente_id, fecha_emision),
    KEY ix_facturacion_factura_2 (pedido_id),
    CONSTRAINT fk_facturacion_factura_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_rectifica_id FOREIGN KEY (rectifica_id) REFERENCES facturacion_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_documento_id FOREIGN KEY (documento_id) REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_emitida_por FOREIGN KEY (emitida_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_factura_1 CHECK (total_cent = base_cent + impuestos_cent),
    CONSTRAINT ck_facturacion_factura_2 CHECK (periodo_hasta IS NULL OR periodo_hasta >= periodo_desde)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Factura emitida; agrupa albaranes no facturados del mismo cliente y/o servicios de envío. Emitida = inmutable (PI-104).';

CREATE TABLE IF NOT EXISTS facturacion_albaran (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    pedido_id                    BIGINT UNSIGNED NOT NULL,
    envio_id                     BIGINT UNSIGNED NULL COMMENT 'Envío que lo transporta.',
    fecha                        DATE NOT NULL,
    estado                       ENUM('emitido','entregado','anulado') NOT NULL DEFAULT 'emitido',
    factura_id                   BIGINT UNSIGNED NULL COMMENT 'Una sola factura por albarán (RF-122).',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_albaran_codigo (codigo),
    KEY ix_facturacion_albaran_1 (pedido_id),
    KEY ix_facturacion_albaran_2 (factura_id),
    CONSTRAINT fk_facturacion_albaran_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_albaran_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_albaran_factura_id FOREIGN KEY (factura_id) REFERENCES facturacion_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Albarán: se genera al salir la mercancía, uno por salida (PI-102). El cliente se obtiene por el pedido.';

CREATE TABLE IF NOT EXISTS facturacion_albaran_linea (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    albaran_id                   BIGINT UNSIGNED NOT NULL,
    pedido_linea_id              BIGINT UNSIGNED NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_albaran_linea_1 (albaran_id, pedido_linea_id),
    CONSTRAINT fk_facturacion_albaran_linea_albaran_id FOREIGN KEY (albaran_id) REFERENCES facturacion_albaran (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_albaran_linea_pedido_linea_id FOREIGN KEY (pedido_linea_id) REFERENCES pedidos_linea (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_albaran_linea_1 CHECK (cantidad > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cantidad servida de cada línea de pedido.';

CREATE TABLE IF NOT EXISTS facturacion_factura_linea (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    factura_id                   BIGINT UNSIGNED NOT NULL,
    linea                        SMALLINT UNSIGNED NOT NULL,
    albaran_linea_id             BIGINT UNSIGNED NULL COMMENT 'Mercancía; cada línea de albarán se factura una vez.',
    envio_id                     BIGINT UNSIGNED NULL COMMENT 'Servicio de envío (RF-83).',
    concepto                     VARCHAR(255) NOT NULL,
    cantidad                     INT UNSIGNED NOT NULL,
    precio_unitario_cent         BIGINT NOT NULL,
    porcentaje_impuesto          DECIMAL(5,2) NOT NULL,
    base_cent                    BIGINT NOT NULL,
    cuota_cent                   BIGINT NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_factura_linea_albaran_linea_id (albaran_linea_id),
    UNIQUE KEY uk_facturacion_factura_linea_1 (factura_id, linea),
    CONSTRAINT fk_facturacion_factura_linea_factura_id FOREIGN KEY (factura_id) REFERENCES facturacion_factura (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_linea_albaran_linea_id FOREIGN KEY (albaran_linea_id) REFERENCES facturacion_albaran_linea (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_factura_linea_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_factura_linea_1 CHECK (albaran_linea_id IS NULL OR envio_id IS NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Líneas de factura: copia fija de lo facturado (IVA por línea, PI-104).';

CREATE TABLE IF NOT EXISTS facturacion_reclamacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    codigo                       VARCHAR(20) NOT NULL,
    cliente_id                   BIGINT UNSIGNED NOT NULL,
    tipo                         ENUM('reclamacion','reembolso','cancelacion','pago_pendiente') NOT NULL,
    pedido_id                    BIGINT UNSIGNED NULL,
    factura_id                   BIGINT UNSIGNED NULL,
    envio_id                     BIGINT UNSIGNED NULL,
    incidencia_id                BIGINT UNSIGNED NULL,
    descripcion                  TEXT NOT NULL,
    estado                       ENUM('abierta','en_revision','resuelta','rechazada') NOT NULL DEFAULT 'abierta',
    resolucion                   TEXT NULL,
    resuelta_por                 BIGINT UNSIGNED NULL,
    resuelta_en                  DATETIME(3) NULL,
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_reclamacion_codigo (codigo),
    KEY ix_facturacion_reclamacion_1 (cliente_id),
    KEY ix_facturacion_reclamacion_2 (estado),
    CONSTRAINT fk_facturacion_reclamacion_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_reclamacion_pedido_id FOREIGN KEY (pedido_id) REFERENCES pedidos_pedido (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_reclamacion_factura_id FOREIGN KEY (factura_id) REFERENCES facturacion_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_reclamacion_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_reclamacion_incidencia_id FOREIGN KEY (incidencia_id) REFERENCES envios_incidencia (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_reclamacion_resuelta_por FOREIGN KEY (resuelta_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Reclamaciones, solicitudes de reembolso y cancelaciones con su documentación (RF-127).';

CREATE TABLE IF NOT EXISTS facturacion_pago (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    cliente_id                   BIGINT UNSIGNED NULL COMMENT 'Nulo si paga un no registrado.',
    tipo                         ENUM('cobro','reembolso') NOT NULL DEFAULT 'cobro',
    momento                      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
    importe_cent                 BIGINT NOT NULL COMMENT 'Siempre positivo; el tipo da el signo.',
    moneda                       CHAR(3) NOT NULL,
    modalidad                    ENUM('efectivo','tarjeta','plazos','acumulado') NOT NULL,
    estado                       ENUM('pendiente','confirmado','fallido','devuelto') NOT NULL DEFAULT 'pendiente',
    referencia_redsys            VARCHAR(64) NULL,
    pago_original_id             BIGINT UNSIGNED NULL COMMENT 'Cobro que se reembolsa.',
    reclamacion_id               BIGINT UNSIGNED NULL,
    cancelacion_id               BIGINT UNSIGNED NULL COMMENT 'Dinero de un pedido cancelado, menos el envío (PI-57).',
    devolucion_id                BIGINT UNSIGNED NULL COMMENT 'Reembolso de una devolución (PI-62).',
    autorizado_por               BIGINT UNSIGNED NULL,
    registrado_por               BIGINT UNSIGNED NULL COMMENT 'Cobros manuales.',
    creado_en                    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    creado_por                   BIGINT UNSIGNED NULL COMMENT 'Usuario que lo creó (sin FK: lo audita nucleo_auditoria).',
    actualizado_en               DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    actualizado_por              BIGINT UNSIGNED NULL COMMENT 'Usuario de la última modificación.',
    PRIMARY KEY (id),
    UNIQUE KEY uk_facturacion_pago_referencia_redsys (referencia_redsys),
    KEY ix_facturacion_pago_1 (cliente_id, momento),
    CONSTRAINT fk_facturacion_pago_cliente_id FOREIGN KEY (cliente_id) REFERENCES terceros_cliente (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_pago_original_id FOREIGN KEY (pago_original_id) REFERENCES facturacion_pago (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_reclamacion_id FOREIGN KEY (reclamacion_id) REFERENCES facturacion_reclamacion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_cancelacion_id FOREIGN KEY (cancelacion_id) REFERENCES envios_cancelacion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_devolucion_id FOREIGN KEY (devolucion_id) REFERENCES envios_devolucion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_autorizado_por FOREIGN KEY (autorizado_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_registrado_por FOREIGN KEY (registrado_por) REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_pago_1 CHECK (importe_cent > 0),
    CONSTRAINT ck_facturacion_pago_2 CHECK (tipo = 'cobro' OR autorizado_por IS NOT NULL),
    CONSTRAINT ck_facturacion_pago_3 CHECK (modalidad <> 'tarjeta' OR estado <> 'confirmado' OR referencia_redsys IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Cobros y reembolsos (PI-104). Tarjeta por Redsys en todas las operaciones (PI-59).';

CREATE TABLE IF NOT EXISTS facturacion_pago_aplicacion (
    id                           BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    pago_id                      BIGINT UNSIGNED NOT NULL,
    factura_id                   BIGINT UNSIGNED NULL,
    envio_id                     BIGINT UNSIGNED NULL,
    devolucion_id                BIGINT UNSIGNED NULL COMMENT 'Transporte de devolución (RF-57, RN-03).',
    importe_cent                 BIGINT NOT NULL,
    PRIMARY KEY (id),
    KEY ix_facturacion_pago_aplicacion_1 (factura_id),
    KEY ix_facturacion_pago_aplicacion_2 (envio_id),
    KEY ix_facturacion_pago_aplicacion_3 (devolucion_id),
    CONSTRAINT fk_facturacion_pago_aplicacion_pago_id FOREIGN KEY (pago_id) REFERENCES facturacion_pago (id) ON DELETE CASCADE ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_aplicacion_factura_id FOREIGN KEY (factura_id) REFERENCES facturacion_factura (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_aplicacion_envio_id FOREIGN KEY (envio_id) REFERENCES envios_envio (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT fk_facturacion_pago_aplicacion_devolucion_id FOREIGN KEY (devolucion_id) REFERENCES envios_devolucion (id) ON DELETE RESTRICT ON UPDATE RESTRICT,
    CONSTRAINT ck_facturacion_pago_aplicacion_1 CHECK (importe_cent > 0),
    CONSTRAINT ck_facturacion_pago_aplicacion_2 CHECK ((factura_id IS NOT NULL) + (envio_id IS NOT NULL) + (devolucion_id IS NOT NULL) = 1)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Reparto de un cobro entre facturas, envíos y devoluciones (pagos parciales, PI-104).';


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
