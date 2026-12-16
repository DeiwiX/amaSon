# Modelo de datos de referencia (v1.0-borrador)

Base de datos del ERP diseñada por el equipo sobre los requisitos **v0.4**. Es la referencia con la que se comparan las entregas de la subcontrata (ver [`../revisiones/`](../revisiones/)). Sustituye como referencia al modelo v0.1/v0.2 y al enunciado v0.3, que se basaban en la v0.3.

- `amaSon_modelo_datos_v1.0-borrador.pdf`: módulos y dependencias, E-R por módulo, modelo relacional, normalización, reglas, puntos provisionales y diccionario.
- `sql/`: un script por módulo, numerado en orden de dependencias, y `esquema_completo.sql`. Incluye datos iniciales (roles, departamentos, estados, IVA, parámetros y textos de ejemplo), 6 disparadores y 4 vistas.
- `fuente/`: el modelo se edita en `modelo.py` (tablas) y `extra.py` (datos iniciales, disparadores, vistas); el SQL y el PDF se generan.

## Convenciones

MariaDB 10.11, InnoDB, utf8mb4_unicode_ci; nombres ASCII en español con prefijo de módulo; importes en céntimos con moneda ISO 4217; fechas en UTC; baja lógica en maestros (PI-98). Entre módulos las FK siguen el grafo de dependencias y usan RESTRICT; CASCADE solo dentro de un módulo (ADR-0002, 0005, 0006, 0007).

| Módulo | Depende de |
|---|---|
| nucleo | — |
| ident | nucleo |
| docs, notif | ident |
| terceros | ident, docs |
| rrhh | ident, terceros, docs |
| correo | ident, docs, terceros, puntos |
| catalogo | terceros |
| almacen | catalogo, terceros, ident |
| pedidos | terceros, catalogo, ident |
| compras | catalogo, terceros, almacen, pedidos, docs, ident |
| puntos | terceros, ident |
| envios | pedidos, terceros, puntos, almacen, ident, notif |
| flota | rrhh, terceros, docs, ident |
| reparto | flota, envios, puntos, terceros, rrhh, notif, docs, ident |
| facturacion | pedidos, envios, terceros, catalogo, docs, ident |

## Regenerar y probar

```bash
cd fuente
python3 generar.py ../sql          # SQL por módulo
./probar.sh                        # crea amason_test en la MariaDB local y carga el esquema
sudo mariadb amason_test --force < prueba_datos.sql   # prueba de humo: 7 rechazos esperados
python3 doc.py && node render.js svg && node render.js pdf ../amaSon_modelo_datos_vX.pdf X   # PDF (npm i @viz-js/viz playwright)
```

## Puntos provisionales

ident_rol_permiso (PI-67), envios_tarifa (PI-15), envios_paquete (PI-11), envios_devolucion y reparto_prueba_entrega (PI-112), envios_incidencia (RF-136, propuesta), flota_mantenimiento (RF-137, propuesta). Aplazados: permisos por usuario y carpeta (PI-67) y calendario de plazos de pago.

Las migraciones de cada módulo del backend son las que crean hoy la base de datos real; el [enunciado v0.7](../enunciado/amaSon_enunciado_BD_v0.7.pdf) la describe tal cual. Este modelo sigue siendo la referencia para lo que aún no está hecho (compras, facturación, reparto y envíos completos).
