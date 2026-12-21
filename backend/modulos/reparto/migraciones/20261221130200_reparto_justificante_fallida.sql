-- Foto del justificante de una entrega fallida (hoja del cliente, 21 dic 2026; RF-136, RNF-08).
-- La foto se guarda en la gestión documental, como la firma de la prueba de entrega, y el intento
-- apunta a ella. Una parada con varios bultos comparte la misma foto.

ALTER TABLE reparto_intento
    ADD COLUMN justificante_documento_id BIGINT UNSIGNED NULL
        COMMENT 'Foto del justificante si el intento falló (docs_documento).' AFTER observaciones,
    ADD CONSTRAINT fk_reparto_intento_justificante FOREIGN KEY (justificante_documento_id)
        REFERENCES docs_documento (id) ON DELETE RESTRICT ON UPDATE RESTRICT;
