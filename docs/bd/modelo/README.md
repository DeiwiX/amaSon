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
| flota | rrhh, terceros, docs, ident, puntos |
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

## Cambios del 21 dic 2026: núcleo logístico de la hoja del cliente (ADR-0027)

Diagrama E-R: [`er/hoja-logistica.svg`](er/hoja-logistica.svg) (fuente `er/hoja-logistica.dot`, generada con `python3 fuente/er_hoja.py ../er/hoja-logistica.dot` y dibujada con `@viz-js/viz`).

- `flota_base` (nueva): bases con código único (`MLG` sembrada).
- `flota_vehiculo`: `base` es ahora clave ajena a `flota_base.codigo`, gana `ruta_fija_id` y el tipo se restringe también con `CHECK (tipo IN ('furgoneta','monovolumen'))`.
- `flota_ruta_fija` (nueva): ruta fija con código único y su base. `flota_ruta_fija_punto` (nueva): puntos de cada ruta, en orden; N:M con `puntos_punto`. `flota` depende ahora de `puntos`.
- `reparto_servicio` (nueva): clave primaria (`punto_id`, `codigo`), numeración independiente por punto; un disparador da el siguiente código si se inserta con 0.
- `puntos_punto`: `contador_servicios`, `contador_entregados` y `contador_recogidos`, que solo escriben disparadores. Los de servicios están aquí (`15_reparto.sql`); los de entregados y recogidos van sobre `envios_orden_evento` y `envios_entrega_punto`, que solo crean las migraciones del backend (`envios/migraciones/20261221180200_…`), igual que `envios_orden.punto_origen_id` y su `CHECK` de origen distinto del destino.
- `motor.py` admite `fk=tabla.columna` para claves ajenas a una columna única.
- `esquema_completo.sql` se ha rehecho uniendo los ficheros por módulo: le faltaban `docs_privilegio` y la zona `facturas` de `03_docs.sql`.

## Cambios del 16 dic 2026: reparto automático y simulador (ADR-0023)

Cambios en `modelo.py` y `extra.py`, con el SQL regenerado. El PDF **no** se ha regenerado: falta `fuente/enunciado.py`, que necesita `doc.py`, y por eso el PDF todavía no recoge estos cambios.

- `envios_estado` se siembra con una sola lista, la de `envios_orden`: `recibida`, `en_preparacion`, `recogida_pendiente`, `recogida`, `en_transito`, `en_reparto`, `entregada`, `en_centro`, `devuelta`, `incidencia` y `cancelada` (PI-12 con su equivalencia).
- `envios_envio.orden_id` (única, nula): la orden de envío que lo origina. `envios_orden` la crean las migraciones del backend (ADR-0015) y no está en este modelo, así que aquí la columna no lleva FK; la pone la migración. Lo mismo vale para `reparto_parada.orden_id` y `reparto_decision.orden_id`.
- `reparto_parada.latitud` y `longitud`: se copian al planificar para que la ruta no cambie si luego cambia la dirección (RNF-08).
- `reparto_parada`: una parada de una orden de envío puede no tener dirección de la libreta ni punto, porque el destino va copiado en la orden (`ck_reparto_parada_1`; 17 dic 2026, con el módulo `reparto`).
- `reparto_decision` (nueva): una orden lista que no cabe en ninguna ruta en curso sin quedar fuera de ruta queda pendiente para que Administración la acepte en una ruta o la pase al día siguiente (RN-25, PI-108).
- `reparto_codigo_postal` (nueva): centro de cada código postal, para dar coordenadas sin geocodificación externa (RNF-18). Se siembra con datos de prueba de Málaga en el módulo (RF-06).
- `reparto_alerta.tipo` admite `fuera_de_ruta`.
- `reparto_prueba_entrega.firma_documento_id`: la firma se guarda en disco (ADR-0020), no en MinIO.
- Parámetros: `reparto.alerta_desvio_km` baja a 1 (provisional, PI-36), y se añaden `reparto.factor_rodeo`, `reparto.velocidad_media_kmh`, `reparto.hora_planificacion`, `reparto.hora_salida`, `reparto.minutos_servicio` y los `simulador.*` (`activo`, `velocidad`, `minutos_preparacion`, `prob_ausente`, `desde`).

## Puntos provisionales

ident_rol_permiso (PI-67), envios_tarifa (PI-15), envios_paquete (PI-11), envios_devolucion y reparto_prueba_entrega (PI-112), reparto.alerta_desvio_km (PI-36), envios_incidencia (RF-136, propuesta), flota_mantenimiento (RF-137, propuesta). Aplazados: permisos por usuario y carpeta (PI-67) y calendario de plazos de pago.

Las migraciones de cada módulo del backend son las que crean hoy la base de datos real; el [enunciado v0.7](../enunciado/amaSon_enunciado_BD_v0.7.pdf) la describe tal cual. Este modelo sigue siendo la referencia para lo que aún no está hecho (compras, facturación, reparto y envíos completos).
