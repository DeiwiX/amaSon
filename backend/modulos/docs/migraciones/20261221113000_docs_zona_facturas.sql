-- Carpeta «Facturas» en la zona de documentos de cada cliente (RF-150; petición del Product
-- Owner del 21 dic 2026). La aplicación la crea la primera vez que el cliente compra y guarda en
-- ella el PDF de cada factura que se le emite. El cliente la ve en «Mis documentos» y descarga
-- sus facturas, pero no las cambia ni las borra (no son archivos suyos: RN-28 no se aplica).

ALTER TABLE docs_carpeta
    MODIFY COLUMN zona ENUM('clientes','cliente','privada','publica','facturas') NULL
        COMMENT 'Carpeta de las zonas de clientes (RF-150): la raíz, la del cliente, sus partes privada y pública y la de sus facturas.';
