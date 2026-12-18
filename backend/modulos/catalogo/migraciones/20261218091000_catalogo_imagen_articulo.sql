-- Foto de cada artículo para el escaparate del Marketplace y la ficha del catálogo
-- [PROPUESTA · RF-142]. Una foto por artículo; al sustituirla, la anterior queda en la
-- auditoría solo con su huella (la tabla de versiones de contenidos es del núcleo).
-- No está todavía en docs/bd/modelo/sql/09_catalogo.sql: hay que llevarla al modelo.
CREATE TABLE catalogo_articulo_imagen (
    articulo_id       BIGINT UNSIGNED NOT NULL COMMENT 'Artículo al que pertenece la foto.',
    datos             MEDIUMBLOB NOT NULL COMMENT 'Contenido binario de la imagen.',
    tipo_mime         ENUM('image/png','image/jpeg','image/webp','image/svg+xml') NOT NULL COMMENT 'Formato, reconocido por el contenido.',
    tamano_bytes      INT UNSIGNED NOT NULL COMMENT 'Tamaño; máximo según el parámetro contenidos.imagen_max_bytes.',
    ancho             SMALLINT UNSIGNED NULL COMMENT 'Ancho en píxeles, si se conoce.',
    alto              SMALLINT UNSIGNED NULL COMMENT 'Alto en píxeles, si se conoce.',
    huella            CHAR(64) NOT NULL COMMENT 'SHA-256 de datos: la aplicación la usa para la caché (RNF-03).',
    texto_alternativo VARCHAR(255) NOT NULL COMMENT 'Descripción para lectores de pantalla y si la imagen no carga.',
    actualizado_en    DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3) ON UPDATE CURRENT_TIMESTAMP(3) COMMENT 'Último cambio (UTC).',
    actualizado_por   BIGINT UNSIGNED NULL COMMENT 'Usuario que la subió. Sin FK, como en la auditoría.',
    PRIMARY KEY (articulo_id),
    CONSTRAINT fk_catalogo_articulo_imagen_articulo FOREIGN KEY (articulo_id)
        REFERENCES catalogo_articulo (id) ON DELETE CASCADE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
  COMMENT='Foto de cada artículo [PROPUESTA · RF-142].';
