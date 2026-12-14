-- Carpeta «archivo» y umbral del filtro de spam (RF-99, PI-88).
--
-- [PROPUESTA] La carpeta «archivo» no estaba en el modelo de datos de referencia: guarda el correo
-- que se quita de la bandeja de entrada sin borrarlo, como «Archivar» en Gmail (PI-88). El modelo
-- (docs/bd/modelo/sql/08_correo.sql) se actualiza en la misma PR.

ALTER TABLE correo_mensaje
    MODIFY carpeta ENUM('entrada','enviados','borradores','spam','papelera','archivo') NOT NULL
        COMMENT 'Carpeta (PI-88).';

-- [PROVISIONAL] RF-99 no fija la sensibilidad del filtro: se cambia sin tocar código.
INSERT INTO nucleo_parametro (clave, valor, tipo, descripcion) VALUES
 ('correo.umbral_spam', '4.0', 'decimal',
  'Puntuación a partir de la cual el correo externo se trata como spam (RF-99, PI-88).');
