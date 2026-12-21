# ADR-0027 · Bases, rutas fijas, servicios por punto y contadores con disparadores

- **Estado:** Aceptado
- **Fecha:** 2026-12-21
- **Requisitos:** RF-44, RF-58, RF-64, RN-22, RNF-08, PI-24, PI-34; ADR-0004, ADR-0005 y ADR-0023

## Contexto

La hoja con la que el cliente revisa el proyecto pide, como regla del enunciado, un modelo de
datos logístico concreto (21 dic 2026, tarde, bloque 1): bases; camiones de tipo furgoneta o
monovolumen vinculados a una base y a una ruta; rutas fijas en relación N:M con los puntos de
entrega; servicios con numeración independiente por punto y clave compuesta (punto, código);
pedidos con punto de origen y de destino; contadores por punto (servicios, entregados y
recogidos) siempre consistentes, y códigos únicos de ruta y punto.

Hasta ahora la ruta era solo la del día que planifica el sistema (`reparto_ruta`, ADR-0023), la
base era un código suelto en el vehículo y los contadores se calculaban al leer la ficha.

## Decisión

1. **Bases y rutas fijas en `flota`.** `flota_base` (código único) y `flota_ruta_fija` (código
   único, de una base) con `flota_ruta_fija_punto` para la N:M con `puntos_punto`, en orden.
   `flota` pasa a depender de `puntos`. Van en `flota` porque el vehículo las apunta con claves
   ajenas y las migraciones se aplican en orden de dependencias: `flota` no puede apuntar a tablas
   de `reparto`.
2. **El vehículo** conserva la columna `base` con el código (las migraciones ya aplicadas de
   `reparto` la leen), que ahora es clave ajena a `flota_base.codigo`, y gana `ruta_fija_id`. El
   tipo queda restringido por el `ENUM` y por un `CHECK`.
3. **La ruta del día no cambia.** El sistema sigue planificando `reparto_ruta` como dice
   ADR-0023; la ruta fija es la línea que cubre cada camión. El código `MLG-F-000001` pasa a ser
   el número del viaje del día.
4. **Servicios en `reparto`.** `reparto_servicio` con clave primaria (`punto_id`, `codigo`). El
   código se numera dentro del punto: la aplicación lo calcula y, si se inserta con 0, lo pone un
   disparador.
5. **El pedido de la hoja es la orden de envío** (`envios_orden`), que ya tenía punto de destino
   y gana `punto_origen_id`. Las dos claves apuntan a `puntos_punto` y un `CHECK` impide que sean
   el mismo punto. El pedido comercial no se toca: RN-22 lo separa del envío.
6. **Contadores como columnas de `puntos_punto` mantenidas por disparadores.** Es la única
   excepción a que un módulo no escriba en las tablas de otro (ADR-0004): los disparadores de
   `envios` (eventos de las órdenes y recogidas en el punto) y de `reparto` (servicios) suman y
   restan en las columnas `contador_*` del punto. La aplicación nunca las escribe. Se eligen
   disparadores porque la regla pide que los contadores sean siempre consistentes aunque los datos
   cambien por cualquier camino, y porque así se pueden consultar sin recalcular.

7. **API y errores (bloque 2).** Bases y rutas fijas se gestionan en `/flota/bases` y
   `/flota/rutas-fijas` con los permisos de los vehículos (`flota.vehiculos_*`); los servicios en
   `/reparto/servicios/{punto_id}/{codigo}` con los de las rutas (`reparto.rutas_*`); el pedido
   entre puntos con `POST`, `PATCH` y `DELETE /envios/ordenes` y los permisos `envios.envios_*`.
   Cada servicio valida antes de escribir; lo que aun así rechaza la BD (clave repetida, clave
   ajena, `CHECK`, `ENUM`, nulo) lo traduce `nucleo` a 409 o 422 con un mensaje claro, nunca a 500.
   Al iniciar una ruta del día se apunta un servicio de entrega en cada punto de destino.

## Consecuencias

- Una sentencia que modifique `reparto_servicio`, `envios_orden_evento` o `envios_entrega_punto`
  leyendo a la vez `puntos_punto` (por ejemplo, un `DELETE ... JOIN puntos_punto`) falla con el
  error 1442 de MariaDB. Hay que borrar o insertar por id; las pruebas ya lo hacen así.
- Activar `flota` exige tener activo `puntos`.
- Para comprobar que los contadores cuadran basta un recuento desde cero (prueba
  `hoja_modelo_real`, caso T-HOJA-M09).
- El diagrama E-R de este núcleo está en `docs/bd/modelo/er/hoja-logistica.svg`.
