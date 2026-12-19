-- Días de transporte configurables (RF-28, QA-31). [PROVISIONAL · PI-31] la fórmula (provincia
-- por las dos primeras cifras del código postal) y el calendario (de lunes a viernes, sin
-- festivos). Los valores iniciales son los que estaban fijos en el código.
INSERT IGNORE INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('envios.dias_misma_provincia', '2', 'entero', 'Días laborables de transporte dentro de la misma provincia (RF-28, PI-31).'),
 ('envios.dias_otra_provincia', '3', 'entero', 'Días laborables de transporte a otra provincia de España (RF-28, PI-31).'),
 ('envios.dias_extranjero', '5', 'entero', 'Días laborables de transporte fuera de España (RF-28, PI-31).');
