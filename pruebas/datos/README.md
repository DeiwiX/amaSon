# Datos ficticios para las pruebas

Solo datos inventados (RF-06). Nunca se copian datos de la BD real del portátil ni de la del
instituto.

**Fase 0 del plan (David):** aquí se describen los datos comunes que crean las utilidades de
`backend/crates/api/tests/comun/`, para que todos los módulos partan de lo mismo:

- Un usuario por cada rol del §8 de los requisitos, en su departamento (superadministrador,
  administrador, administrativo, logística, almacén, repartidor, compras, ventas, contabilidad,
  jefe de cada departamento), más un cliente del portal y un comercio colaborador.
- Clientes (particular, empresa y uno con cobro acumulado), proveedores, artículos con y sin
  existencias, tipos de impuesto, un almacén con ubicaciones, dos furgonetas, un taller, zonas de
  reparto y un punto de recogida.

Correos con dominio de ejemplo (`@amason.example`) y prefijo de la prueba
(`prueba-<modulo>-…`) para poder borrarlos sin tocar nada más.
