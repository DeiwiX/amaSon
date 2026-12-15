-- Origen de la mercancía de cada artículo al venderlo en el Marketplace (HU-21, RL2 §4)
-- [PROVISIONAL · PI-120]: de un almacén propio de amaSón o del vendedor. Por ahora solo se
-- guarda y se muestra; el enrutado real con cross-docking está fuera de alcance (PI-120).
-- Copia fiel del modelo de datos de referencia (docs/bd/modelo/sql/09_catalogo.sql).

ALTER TABLE catalogo_articulo
    ADD COLUMN origen_stock ENUM('almacen_propio','vendedor') NOT NULL DEFAULT 'almacen_propio'
        COMMENT 'De dónde sale la mercancía al venderla en el Marketplace (HU-21) [PROVISIONAL · PI-120].'
        AFTER stock_minimo;
