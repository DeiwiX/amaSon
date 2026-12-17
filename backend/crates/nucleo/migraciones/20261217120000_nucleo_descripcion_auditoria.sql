-- Descripción del plazo de la auditoría al día: PI-94 está resuelto (un año, RNF-13). Solo cambia
-- el texto que se enseña en «Configuración»; el valor no se toca.
UPDATE nucleo_parametro
   SET descripcion = 'Días que se conserva la auditoría (PI-94, RNF-13).'
 WHERE clave = 'auditoria.retencion_dias';
