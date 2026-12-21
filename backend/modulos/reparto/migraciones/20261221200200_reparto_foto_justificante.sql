-- Hoja del cliente (21 dic 2026), bloque 6: la foto del justificante de una entrega fallida solo
-- la abre quien tiene `reparto.pruebas_entrega_ver` (administración y la jefatura de Logística;
-- se concede a mano a quien más haga falta, RNF-05). El permiso ya existía para el DNI y la firma
-- de las entregas (RN-02); solo cambia su descripción, la misma que en el descriptor del módulo.
-- [PROVISIONAL · PI-112]

UPDATE ident_permiso
   SET descripcion = 'Consultar DNI y firma de las entregas y la foto de las entregas fallidas (RN-02)'
 WHERE codigo = 'reparto.pruebas_entrega_ver';
