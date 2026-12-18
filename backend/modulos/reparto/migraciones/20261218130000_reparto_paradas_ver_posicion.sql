-- Paradas que pueden quedar antes de la de un envío para que se vea la furgoneta en el mapa del
-- seguimiento (RF-135, RN-26, PI-109, PI-110). Logística decidió el 17 dic 2026 que las «siete
-- paradas» son un ejemplo y que es un parámetro (ADR-0023, revisión del 17 dic). Mismo cambio en
-- docs/bd/modelo (15_reparto.sql).
INSERT IGNORE INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('reparto.paradas_ver_posicion', '7', 'entero',
  'Con menos de estas paradas antes de la suya, quien tenga el número de seguimiento ve la furgoneta en el mapa (RF-135, PI-110).');
