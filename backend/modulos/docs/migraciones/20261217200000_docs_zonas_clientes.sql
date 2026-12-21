-- Zona de documentos de cada cliente o empresa (RF-150, RN-28; §8.1 punto 14). Decisión del
-- Product Owner del 17 dic 2026. Copia del modelo de referencia (docs/bd/modelo/sql/03_docs.sql).
--
-- Cada cliente tiene su carpeta dentro de «Clientes y empresas», con dos subcarpetas: la parte
-- privada, solo para amaSón, y la pública, donde el cliente sube sus archivos y ve solo los
-- suyos. El cliente es una ficha del módulo terceros, que depende de docs: por eso `cliente_id`
-- no lleva clave foránea (la guía de módulos solo la permite hacia un módulo del que se depende).

ALTER TABLE docs_carpeta
    ADD COLUMN zona ENUM('clientes','cliente','privada','publica') NULL
        COMMENT 'Carpeta de las zonas de clientes (RF-150): la raíz, la del cliente y sus partes privada y pública.' AFTER departamento_id,
    ADD COLUMN cliente_id BIGINT UNSIGNED NULL
        COMMENT 'Ficha de cliente (terceros) de la zona; sin FK porque terceros depende de docs.' AFTER zona,
    ADD UNIQUE KEY uk_docs_carpeta_2 (cliente_id, zona);

-- Permiso del cliente para su zona (matriz de permisos, fila docs.mi_zona_usar).
INSERT INTO ident_permiso (codigo, modulo, descripcion, sensible) VALUES
 ('docs.mi_zona_usar', 'docs', 'Subir y consultar sus propios archivos en la parte pública de su zona de documentos (RF-150, RN-28)', FALSE);

INSERT INTO ident_rol_permiso (rol_id, permiso_id, departamento_id, ambito)
SELECT r.id, p.id, NULL, 'propio'
FROM ident_rol r JOIN ident_permiso p ON p.codigo = 'docs.mi_zona_usar'
WHERE r.codigo = 'CLIENTE';
