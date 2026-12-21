-- Carpeta de la que salió cada copia al ir a la papelera (RF-93, RNF-08; defecto QA-51).
--
-- [PROPUESTA] La columna no está en el modelo de referencia (docs/bd/modelo/sql/08_correo.sql).
-- Al restaurar, el correo vuelve a la carpeta que ocupaba (archivo, spam, entrada o enviados)
-- y no siempre a entrada o enviados según su sentido. Lo que ya está en la papelera no la tiene
-- y se restaura como hasta ahora.

ALTER TABLE correo_mensaje
    ADD COLUMN carpeta_anterior ENUM('entrada','enviados','borradores','spam','archivo') NULL
        COMMENT '[PROPUESTA] Carpeta que ocupaba antes de ir a la papelera (QA-51).' AFTER carpeta;
