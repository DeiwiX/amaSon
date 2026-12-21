# ADR-0023 · Reparto automático con lógica real y simulador del mundo físico

**Estado:** Aceptado, provisional en los valores marcados **[PROVISIONAL · PI-36, PI-38, PI-110,
PI-112]** (16 dic 2026). El Product Owner pidió aplicar las decisiones propuestas por el equipo en el
análisis del diseño de reparto («con tus decisiones»). Resuelve PI-34 y desarrolla RF-40 y RF-48 sin
cambiar RNF-18.

## Contexto

Hoy los estados de un envío solo cambian a mano desde el panel, así que la demo no enseña el ciclo
de un pedido ni el seguimiento en directo. Los requisitos piden rutas, asignaciones y panel
automáticos en Logística (§10), seguimiento simulado de vehículos (RF-40, RF-48), mapa para el
cliente a menos de siete paradas (RN-26, PI-109), alertas de desvío (RF-41, PI-36, PI-38) y
recálculo al añadir paradas (PI-107, PI-108). PI-34 seguía Parcial por falta de diseño.

Restricciones: un solo almacén (§1), todo en la red local sin servicios en la nube (RNF-18,
ADR-0016), portátiles de gama media-baja (RNF-03), MariaDB remota con viajes caros (ADR-0022) y no
perder información (RNF-08). Mañana el móvil del repartidor dará posiciones reales (PI-33), así que lo
que se construya ahora tiene que servir entonces.

## Decisión

1. **Lógica real en los módulos, mundo simulado aparte.** Planificación, inserción de paradas,
   recálculo, alertas y avisos viven en `envios` y en un módulo nuevo `reparto`, y son los mismos que
   usará la app del repartidor. Lo único simulado es el mundo físico: la preparación en almacén, el
   movimiento de la furgoneta y el resultado en cada puerta.
2. **El simulador es un crate aparte (`crates/simulador`)**, sin tablas ni rutas de negocio propias,
   que solo llama a `envios::interfaz` y `reparto::interfaz`. Se compila con el servidor y se activa
   con `AMASON_SIMULADOR=si`, pero **arranca apagado**: se enciende y se apaga desde «Tráfico»
   (`simulador.activo`, con `ident.parametros_gestionar`). Solo toca órdenes creadas después de
   `simulador.desde`, que se fija al encenderlo por primera vez, así que los datos de la demo no
   cambian. Si una ruta la ha iniciado un repartidor desde la app, el simulador no registra sus
   resultados. *(21 dic 2026)* Tampoco los de las rutas que planifica una persona en «Rutas»; en
   esas rutas solo simula la posición de la furgoneta (no hay GPS real, RF-40, RF-48), que espera
   en cada parada a que el repartidor registre el intento, para que el seguimiento del cliente
   tenga mapa (RF-135).
3. **Un solo reloj con multiplicador.** Todo usa la hora real; `simulador.velocidad` (1, 10, 60…)
   divide las esperas y acelera el movimiento. Nunca se guardan fechas futuras. Con x≠1 las horas
   guardadas no coinciden con las horas fijas de los parámetros (planificación a las 8:00, salida a
   las 9:00): es lo esperado.
4. **Posiciones en memoria y por WebSocket.** La furgoneta se mueve en la memoria del servidor cada
   2 s y su posición se empuja por el WebSocket que ya existe (`/api/v1/eventos`, RNF-12). En la BD
   (`reparto_posicion`) se guarda al salir, en cada parada y cada `max(5, 60 ÷ velocidad)` segundos
   (PI-35). Tras un corte, todo se recalcula desde la BD y la posición sale de la última guardada
   (RNF-08). Cada paso del simulador es una transacción.
5. **Sin servicios externos (RNF-18).** Las distancias y tiempos los calcula una interfaz
   `Enrutador` con una sola implementación, `LineaRecta`: distancia en línea recta × factor de rodeo
   (`reparto.factor_rodeo`, 1,3) y tiempo a velocidad media (`reparto.velocidad_media_kmh`, 25;
   PI-31). Las coordenadas de una dirección sin latitud y longitud salen del centro de su código postal
   (`reparto_codigo_postal`). El mapa usa teselas locales de Málaga y, fuera, fondo liso sin pedir
   nada a Internet. Un enrutador con TomTom solo entraría si se cambia RNF-18.
6. **Sin ciclo entre módulos.** `envios` no depende de `reparto`: la cancelación en reparto (RF-74)
   publica el suceso `envios.orden_cancelada` y `reparto` lo escucha para anular la parada, recalcular
   y avisar al repartidor (RF-55).
7. **Una sola lista de estados**, la de `envios_orden`, con la equivalencia de PI-12. Tras un cambio
   manual, la orden sigue sola si el estado es normal, se para en `incidencia` hasta que alguien la
   resuelva y sale de la ruta si se cancela.
8. **Valores provisionales en parámetros:** desvío de 1 km (`reparto.alerta_desvio_km`, PI-36),
   destinatarios de alertas según `reparto.alertas_gestionar` más el superadministrador (PI-38),
   posición solo para el cliente dueño con sesión y redondeada a 3 decimales (PI-110), y entrega
   simulada sin DNI ni firma (PI-112). No hacen falta permisos nuevos: bastan los 12 de `reparto.*` y
   `ident.parametros_gestionar`.

## Alternativas

- **Simular dentro de los módulos de negocio** (estados que cambian con temporizadores en `envios`):
  más rápido de hacer, pero esa lógica no serviría para los repartidores reales y mezclaría la demo
  con el negocio.
- **Rutas reales con TomTom u OSRM:** recorridos más creíbles, pero son servicios en la nube (RNF-18)
  o un servidor de rutas pesado para un portátil (RNF-03). La interfaz `Enrutador` deja la puerta
  abierta.
- **Guardar cada posición en la BD:** sencillo, pero con la MariaDB remota (ADR-0022) serían cientos
  de escrituras por minuto a velocidades altas.
- **Un reloj simulado propio:** permitiría saltar días, pero obliga a guardar fechas futuras o a
  traducir todas las horas, y rompe la auditoría.

## Consecuencias

- La demo enseña el ciclo completo de un pedido sin tocar los datos existentes, y quien quiera puede
  seguir cambiando estados a mano.
- Cuando el móvil mande posiciones reales (`POST /reparto/posiciones`, PI-33), las alertas y el
  seguimiento funcionarán igual; solo se deja de usar el simulador.
- Las horas estimadas son aproximadas (línea recta con rodeo fijo).
- Quedan fuera: delegaciones y camión troncal, GPS real (RF-40), DNI y firma (RF-52), mensajes entre
  cliente y repartidor (RF-130, RF-131), pausas cronometradas (PI-37) y efectividad del reparto
  (RF-39).
- Al implementar el simulador (PR 6 del plan, 17 dic 2026) se precisó: solo mueve las rutas que
  planificó el propio sistema (`creado_por` nulo), porque una ruta planificada a mano puede llevar
  pedidos anteriores de la demo (D-08); y cada ruta guarda desde dónde se inició
  (`reparto_ruta.iniciada_desde`: panel, app del repartidor o sistema) para no registrar resultados
  en las que inició el repartidor. A x>1, la hora de planificación se cuenta desde la orden lista más
  antigua, así que un reinicio del servidor no retrasa el plan.
- Se implementa por fases (requisitos, modelo de datos, `envios`, `reparto`, simulador y frontend).
  Antes hay que fusionar la PR 100, que aporta envíos y paquetes.

## Revisión con Logística (17 dic 2026)

En la 3ª reunión con Logística se validan y corrigen las decisiones provisionales:

- **Se confirman:** una sola sede, sin delegaciones (PI-34), y la cancelación en reparto: el paquete se
  queda en la furgoneta y vuelve a la sede al terminar la ruta (RF-74, §7.3).
- **Cambia quién ve la posición (PI-110, RF-135):** ya no hace falta sesión. Cualquier persona con el
  número de seguimiento ve por dónde va el paquete cuando quedan menos de N paradas (N es un parámetro;
  siete era un ejemplo), y el comprador recibe además avisos con la posición en su correo. Se mantiene
  el redondeo a unos 100 m **[PROVISIONAL · PI-112]** porque mostrar en público la posición de un
  trabajador necesita validación legal. El Product Owner decide que esos correos salen por la
  cuenta de Gmail solo en momentos clave: al salir a reparto, al quedar menos de N paradas y al
  entregar (RNF-18, RN-20 amplía su excepción a los clientes dados de alta).
- Siguen provisionales PI-36 y PI-38 (no se trataron).
