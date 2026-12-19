-- Extras de las tarifas de envío (RF-24, PI-15: «todo configurable: tipos y tarifas por tamaño,
-- peso, extras y otros conceptos que defina Logística»; QA-32). Logística los da de alta con su
-- precio fijo; no hay extras de serie. El precio de un extra no cambia: se da de baja y se crea
-- otro, para que los envíos ya contratados conserven lo que pagaron (RNF-08).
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
    CONSTRAINT ck_envios_extra_precio CHECK (precio_cent >= 0),
    CONSTRAINT ck_envios_extra_baja CHECK (estado = 'alta' OR fecha_baja IS NOT NULL)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Extras de la tarifa de envío que define Logística: seguro, urgente… (RF-24, PI-15).';

CREATE TABLE IF NOT EXISTS envios_envio_extra (
    envio_id                     BIGINT UNSIGNED NOT NULL,
    extra_id                     BIGINT UNSIGNED NOT NULL,
    precio_cent                  BIGINT NOT NULL COMMENT 'Precio del extra cuando se contrató.',
    moneda                       CHAR(3) NOT NULL DEFAULT 'EUR' COMMENT 'ISO 4217 (ADR-0007).',
    PRIMARY KEY (envio_id, extra_id),
    KEY ix_envios_envio_extra_1 (extra_id),
    CONSTRAINT fk_envios_envio_extra_envio FOREIGN KEY (envio_id) REFERENCES envios_envio (id),
    CONSTRAINT fk_envios_envio_extra_extra FOREIGN KEY (extra_id) REFERENCES envios_extra (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Extras contratados en cada envío, con el precio de ese momento (RF-24, RNF-08).';
