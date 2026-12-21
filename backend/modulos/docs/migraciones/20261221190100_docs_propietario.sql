-- Propietario de cada documento (hoja del cliente, bloque 3, 21 dic 2026; RF-149, RF-141).
-- Quien tiene «escribir» en una carpeta crea subcarpetas y sube documentos, pero solo el
-- propietario, quien gestiona la carpeta o la administración renombra, mueve o borra un
-- documento. Al principio el propietario es quien lo creó; la administración puede cambiarlo.
-- Entre módulos, ON DELETE RESTRICT (LEEME): una cuenta con documentos no se elimina; se da de baja.
ALTER TABLE docs_documento
    ADD COLUMN propietario_id BIGINT UNSIGNED NULL
        COMMENT 'Usuario propietario: renombra, mueve y borra el documento (además de quien gestiona la carpeta y la administración).'
        AFTER creado_por,
    ADD KEY ix_docs_documento_propietario (propietario_id),
    ADD CONSTRAINT fk_docs_documento_propietario FOREIGN KEY (propietario_id)
        REFERENCES ident_usuario (id) ON DELETE RESTRICT ON UPDATE RESTRICT;

UPDATE docs_documento d
   JOIN ident_usuario u ON u.id = d.creado_por
   SET d.propietario_id = d.creado_por
 WHERE d.propietario_id IS NULL;
