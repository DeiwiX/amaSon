-- Estado de los módulos del ERP (ADR-0005). Lo actualiza el servidor al arrancar.
-- Desactivar un módulo solo cambia `activo`; nunca borra sus tablas ni sus datos (RNF-08).
CREATE TABLE IF NOT EXISTS nucleo_modulo (
    codigo       VARCHAR(64)  NOT NULL,
    nombre       VARCHAR(128) NOT NULL,
    version      VARCHAR(32)  NOT NULL,
    activo       BOOLEAN      NOT NULL DEFAULT FALSE,
    actualizado  DATETIME(3)  NOT NULL DEFAULT CURRENT_TIMESTAMP(3) ON UPDATE CURRENT_TIMESTAMP(3),
    PRIMARY KEY (codigo)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci;
