-- Plazo para pedir una devolución desde el Marketplace (RF-73, RF-78, RN-09, PI-55).
-- [PROVISIONAL · PI-112] RN-09 dice 3 días desde la recepción; la ley de consumidores da 14 días
-- de desistimiento. Decisión del 16 de diciembre de 2026: 14 días por defecto hasta que se
-- valide. Se cambia aquí (o desde la configuración) sin tocar el código; el plazo se cuenta desde
-- la entrega y sin excepciones (PI-55).
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('marketplace.plazo_devolucion_dias', '14', 'entero',
  'Días desde la entrega para pedir una devolución en el Marketplace (RN-09, PI-55; provisional por PI-112).');
