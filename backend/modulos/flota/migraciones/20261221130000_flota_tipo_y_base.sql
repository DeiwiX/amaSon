-- Tipo de vehículo y base (regla del enunciado de la hoja del cliente, 21 dic 2026).
-- Amplía PI-24 («10 furgonetas»): la flota admite furgonetas y monovolúmenes. Cada vehículo tiene
-- una base, el punto desde el que sale; hoy solo hay una, Málaga (PI-34, ADR-0023).
-- Los servicios de reparto se numeran por base y tipo (reparto_ruta.codigo_servicio).

ALTER TABLE flota_vehiculo
    ADD COLUMN tipo ENUM('furgoneta','monovolumen') NOT NULL DEFAULT 'furgoneta'
        COMMENT 'Tipo de vehículo (amplía PI-24).' AFTER caracteristicas,
    ADD COLUMN base VARCHAR(10) NOT NULL DEFAULT 'MLG'
        COMMENT 'Código de la base desde la que sale (PI-34).' AFTER tipo;
