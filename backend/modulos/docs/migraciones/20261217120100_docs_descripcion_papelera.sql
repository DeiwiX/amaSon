-- Descripción del parámetro de la papelera al día con la decisión del 16 dic 2026: la papelera se
-- vacía a mano y nada se borra solo al cumplirse el plazo (PI-93, RN-18). Solo cambia el texto que
-- se enseña en «Configuración»; el valor no se toca.
UPDATE nucleo_parametro
   SET descripcion = 'Días que se puede recuperar un documento de la papelera; luego se vacía a mano (PI-93, RN-18).'
 WHERE clave = 'docs.papelera_dias';
