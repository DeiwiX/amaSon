-- UID de IMAP de cada copia (RNF-17, ADR-0013). Pedido del usuario el 14 dic 2026: que los
-- trabajadores lean su buzón con su propio programa de correo por POP3 o IMAP. Copia fiel de
-- docs/bd/modelo/sql/08_correo.sql.
--
-- [PROPUESTA] Las columnas no estaban en el modelo de referencia; se añaden en la misma PR.
-- IMAP exige que, dentro de una carpeta, los correos nuevos tengan siempre un UID mayor que los
-- anteriores. El identificador de la fila no sirve, porque un correo que se mueve a otra carpeta
-- (por ejemplo, el que se saca de la papelera) llegaría con un número antiguo y el programa de
-- correo no lo vería. Cada buzón lleva su contador y la copia toma un UID nuevo al crearse, al
-- cambiar de carpeta y al guardar de nuevo un borrador.

ALTER TABLE correo_buzon
    ADD COLUMN siguiente_uid INT UNSIGNED NOT NULL DEFAULT 1 COMMENT '[PROPUESTA] Próximo UID IMAP del buzón (RNF-17).' AFTER estado;

ALTER TABLE correo_mensaje
    ADD COLUMN uid_imap INT UNSIGNED NULL COMMENT '[PROPUESTA] UID para IMAP; cambia al moverlo de carpeta (RNF-17).' AFTER destacado;

-- Lo que ya existe toma como UID su identificador, y cada contador sigue al mayor.
UPDATE correo_mensaje SET uid_imap = id;
UPDATE correo_buzon b
   SET siguiente_uid = COALESCE((SELECT MAX(m.id) FROM correo_mensaje m WHERE m.buzon_id = b.id), 0) + 1;
