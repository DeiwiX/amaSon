-- Pago con tarjeta en el entorno de PRUEBAS de Redsys (RF-124, PI-59) [PROVISIONAL · PI-112].
-- No mueve dinero. La compra se guarda aquí mientras el cliente paga en la página de Redsys y el
-- pedido se crea cuando vuelve con el pago aceptado y firmado. No se guarda ningún dato de tarjeta.
CREATE TABLE IF NOT EXISTS marketplace_pago (
    id             BIGINT UNSIGNED NOT NULL AUTO_INCREMENT COMMENT 'Identificador interno.',
    referencia     CHAR(12) CHARACTER SET ascii COLLATE ascii_bin NOT NULL COMMENT 'Número de pedido que ve Redsys (Ds_Order).',
    usuario_id     BIGINT UNSIGNED NOT NULL COMMENT 'Quién paga.',
    estado         ENUM('pendiente','pagado','denegado','sin_pedido') NOT NULL DEFAULT 'pendiente'
                   COMMENT 'sin_pedido: Redsys aceptó el pago, pero la compra ya no se pudo registrar.',
    importe_cent   BIGINT NOT NULL COMMENT 'Total con impuestos que se pide a Redsys.',
    moneda         CHAR(3) NOT NULL COMMENT 'ADR-0007.',
    peticion       TEXT NOT NULL COMMENT 'Compra pedida (JSON de POST /marketplace/pagos).',
    respuesta      VARCHAR(10) NULL COMMENT 'Ds_Response de Redsys.',
    motivo         VARCHAR(500) NULL COMMENT 'Por qué no hay pedido (estado sin_pedido).',
    pedido_id      BIGINT UNSIGNED NULL COMMENT 'Pedido creado al pagar.',
    resultado      TEXT NULL COMMENT 'Compra confirmada (JSON), para enseñársela a quien ha pagado.',
    creado_en      DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) COMMENT 'Alta del registro (UTC).',
    actualizado_en DATETIME(3) NULL COMMENT 'Última modificación (UTC).',
    PRIMARY KEY (id),
    UNIQUE KEY uk_marketplace_pago_referencia (referencia),
    KEY ix_marketplace_pago_1 (usuario_id, creado_en),
    CONSTRAINT ck_marketplace_pago_1 CHECK (importe_cent > 0)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Pago de una compra en el entorno de pruebas de Redsys (PI-59). [PROVISIONAL · PI-112]';

INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('marketplace.redsys_pruebas', 'false', 'booleano',
  'Pagar con tarjeta en la pasarela de pruebas de Redsys (true/false). No cobra dinero real; necesita Internet (PI-59, PI-112).');
