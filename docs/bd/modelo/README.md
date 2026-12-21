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
| marketplace [PROPUESTA · RL2] | terceros, catalogo, ident |
| facturacion | pedidos, envios, terceros, catalogo, docs, ident |

## Regenerar y probar

```bash
cd fuente
python3 generar.py ../sql          # SQL por módulo (en Windows: PYTHONUTF8=1 y finales de línea LF)
./probar.sh                        # crea amason_test en la MariaDB local y carga el esquema
sudo mariadb amason_test --force < prueba_datos.sql   # prueba de humo: 7 rechazos esperados
python3 doc.py && node render.js svg && node render.js pdf ../amaSon_modelo_datos_vX.pdf X   # PDF (npm i @viz-js/viz playwright)
```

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

## Cambios del 21 dic 2026: alineación con las migraciones

El modelo se pone al día con lo que crean hoy las migraciones de `backend/modulos/*/migraciones/` (99 tablas). Se cambia `modelo.py` y `extra.py` y se regenera el SQL; el PDF **no** se regenera (sigue faltando `fuente/enunciado.py`).

- **Tablas nuevas (14):** `nucleo_modulo`, `catalogo_articulo_imagen` [PROPUESTA · RF-142], `almacen_reserva` [PROVISIONAL · PI-120], `docs_privilegio` (RF-149), `envios_orden`, `envios_orden_evento`, `envios_orden_recogida`, `envios_aviso`, `envios_entrega_punto` [PROVISIONAL · PI-112], `envios_credencial_api` (RF-147), `envios_extra` y `envios_envio_extra` (RF-24), y el módulo nuevo `marketplace` con `marketplace_producto` (RF-146) y `marketplace_aviso_logistica` (PI-122), los dos [PROPUESTA · RL2].
- **Tablas retiradas (3):** `envios_codigo_consulta`, `envios_devolucion` y `envios_incidencia`. El programa no las tiene: la devolución es una orden de `envios_orden` con `tipo = 'devolucion'` (RN-07) y el seguimiento público usa el número del pedido (RF-26). Las incidencias siguen siendo una propuesta (RF-136).
- **Columnas:** `ident_sesion.equipo_hash` (RF-151, RF-152), `terceros_solicitud.cuenta_clave_hash` (PI-68), `correo_mensaje.carpeta_anterior`, `docs_carpeta.zona` y `cliente_id` (RF-150, con la zona `facturas`), `envios_paquete.preparado_en` (ADR-0023), `facturacion_pago.pedido_id` (PI-66, RN-12) y `almacen_movimiento.origen_tipo` admite `pedido`.
- **FK:** `envios_envio.orden_id` apunta ya a `envios_orden`. Las columnas de `facturacion` que señalan a `envios` (`envio_id`, `devolucion_id`, `cancelacion_id`, `incidencia_id`) y `envios_cancelacion.notificacion_id` se quedan sin FK, como en el programa. El disparador de moneda de `facturacion_pago_aplicacion` solo comprueba la factura, también como en el programa.
- **Cambios a mano pasados a la fuente:** `docs_carpeta.zona` y `docs_privilegio` (estaban solo en `03_docs.sql`) y el parámetro `reparto.paradas_ver_posicion` (#228, solo en `15_reparto.sql`). Con el módulo nuevo, `16_facturacion.sql` pasa a ser `17_facturacion.sql`.
- Comprobado comparando el esquema generado con el de las migraciones, tabla a tabla (columnas, tipos, nulos, FK y claves únicas). No se ha cargado en MariaDB: queda por pasar `./probar.sh`.

## Puntos provisionales

ident_rol_permiso (PI-67), envios_tarifa (PI-15), envios_paquete (PI-11), reparto_prueba_entrega y envios_entrega_punto (PI-112), almacen_reserva (PI-120), reparto.alerta_desvio_km (PI-36), envios_orden y el módulo marketplace (RL2, PI-09, PI-119, PI-120, PI-122), flota_mantenimiento (RF-137, propuesta). Aplazados: permisos por usuario y carpeta (PI-67) y calendario de plazos de pago.

Las migraciones de cada módulo del backend son las que crean hoy la base de datos real; el [enunciado v0.7](../enunciado/amaSon_enunciado_BD_v0.7.pdf) la describe tal cual. Desde el 21 dic 2026 este modelo recoge también todo lo que crean las migraciones; sigue siendo la referencia para lo que aún no está hecho.
