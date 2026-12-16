# ADR-0015 · Marketplace y Logística: módulos separados que solo se hablan por interfaz

**Estado:** Propuesto **[PROPUESTA · RL2]** (15 dic 2026). Sale de la 2ª reunión con Logística
(`docs/requisitos/reuniones/2026-12-15_reunion-logistica-2.md`, §2, §4 y §5) y de los requisitos propuestos
RF-142 a RF-144. Aplica ADR-0001 (monolito modular) y ADR-0004 (reglas de dependencias) a los dos
bloques nuevos; no los sustituye. Pasa a Aceptado cuando ambos departamentos aprueben RF-142 a
RF-144 y se cierre PI-09.

## Contexto

RL2 describe dos bloques desacoplados: **Logística**, una plataforma autónoma que da servicio al
Marketplace, a empresas externas y a particulares, y el **Marketplace** (amaSón), escaparate público
que delega el despacho físico en Logística. Pide que se comuniquen «por API», sin puentes manuales,
y que no compartan controladores ni servicios (RL2 §4, §5, §6.1).

Leído al pie de la letra, eso serían dos servidores que se llaman por HTTP. Choca con:

- **RNF-03:** el sistema tiene que funcionar en portátiles de gama media-baja; un segundo servidor
  duplica procesos, memoria, configuración y despliegue.
- **ADR-0001:** un único servidor organizado por módulos, que se comunican solo por sus interfaces
  públicas o por eventos del núcleo.
- La escala de amaSón (un almacén, unos 50 usuarios internos, 200–300 clientes al mes, §1).

Para la Sprint Review del 16 dic 2026 hay que enseñar el recorrido completo: compra en el escaparate,
pedido y orden de envío creados solos, bandeja de Logística y estado de vuelta al comprador.

## Decisión

1. **Dos módulos del monolito, en el mismo servidor.** `marketplace` (escaparate, carrito y compra)
   y `envios` (órdenes de envío de Logística y su historial) se crean con
   `cargo xtask nuevo-modulo`, como el resto. No hay servidor, base de datos ni despliegue aparte.
2. **Solo se hablan por interfaz.** `marketplace` llama a `envios::interfaz::crear_orden` al
   confirmar la compra y a `envios::interfaz::estado_por_pedido` para «Mis compras». El pedido lo
   crea `pedidos::interfaz::crear_pedido_marketplace` y los artículos se leen con
   `catalogo::interfaz`. Ningún módulo lee tablas de otro (ADR-0004) y cada uno tiene sus propias
   rutas, servicios y migraciones: no se comparten controladores (RL2 §5).
3. **Dependencia en un solo sentido.** `marketplace` depende de `envios`, `pedidos` y `catalogo`;
   `envios` no depende de `marketplace`. El retorno de estado hacia el comprador sale de `envios`
   por `notif::interfaz` (RF-144) y por la consulta de estado, no por una llamada de vuelta.
   El esquema de eventos de retorno es **[PROVISIONAL · PI-122]**.
4. **Pedido y orden de envío distintos.** La compra crea un pedido comercial (canal
   «marketplace») y una orden de envío con su propio código, en la misma transacción de base de
   datos para no dejar una compra sin orden (RF-18, RF-20, RN-22, RNF-08).
5. **Lenguaje propio de cada bloque.** En `envios` solo se habla de admisión, transporte, ruteo y
   entrega; nunca de venta (RL2 §6.3).
6. **Origen de la mercancía [PROVISIONAL · PI-120].** La orden guarda si sale del almacén propio o
   del vendedor y lo muestra, pero no decide la ruta ni hace cross-docking.
7. **Fuera de esta decisión:** vendedores externos y su catálogo, API pública y credenciales
   (PI-123), pago real (PI-112) y la topología de Administración (PI-119).

## Alternativas

- **Dos servidores que se hablan por HTTP (lectura literal de RL2):** independencia de despliegue,
  pero duplica la operación, rompe RNF-03 y ADR-0001 y obliga a resolver consistencia distribuida
  (compra sin orden si falla la llamada) sin necesidad a esta escala.
- **Un solo módulo «ventas y envíos»:** más rápido de escribir, pero mezcla los dos lenguajes y los
  controladores que RL2 pide separar, y la orden de envío no serviría para empresas externas ni
  particulares (RL2 §3).
- **Cola de mensajes entre módulos:** desacopla en el tiempo, pero añade un servicio más (RNF-03) y
  hoy no hay un volumen que lo justifique; la llamada por interfaz puede pasar a evento del núcleo
  si PI-122 lo pide.

## Consecuencias

- El recorrido de la demo funciona con un solo servidor y una sola base de datos.
- Si un día Logística necesita desplegarse aparte (RL2 §2), el límite ya está trazado: bastaría con
  poner HTTP detrás de `envios::interfaz` y separar sus tablas, que ya tienen prefijo propio.
- La API pública para terceros (PI-121) se construirá sobre las mismas funciones de `envios`, no
  sobre las del Marketplace.
- Mientras RF-142 a RF-144 no se aprueben, las rutas y pantallas del Marketplace van marcadas como
  **[PROPUESTA · RL2]**.

## Actualización (16 dic 2026)

Decisión del Product Owner del 16 dic 2026, todo **[PROVISIONAL]** mientras Logística no responda:

- **Punto 3:** `envios` ya no avisa al comprador. Deja avisos en su bandeja de salida y los manda
  por HTTP firmado al Marketplace, que es quien avisa (ADR-0018, PI-122). `envios` ya no depende de
  `notif`; `marketplace` sí.
- **Punto 6:** el origen decide el recorrido de la orden. Desde un almacén propio: recibida → en
  preparación → en tránsito → en reparto → entregada. Desde el vendedor: recibida → pendiente de
  recogida → recogida → en tránsito → en reparto → entregada, con dónde recoger (el domicilio de su
  proveedor preferente; PI-119, PI-120). Una compra mixta sale en una sola orden «del vendedor».
  Sigue sin haber cross-docking.
- **Devoluciones:** el comprador la pide desde «Mis pedidos» dentro de los días del parámetro
  `marketplace.plazo_devolucion_dias` (14 por defecto; RN-09 dice 3, PI-55, PI-112). `envios` crea
  una orden de tipo devolución (DEV-…): se recoge donde se entregó y pasa por el centro logístico
  (RN-08) hasta «devuelta». El envío de vuelta queda marcado como pagado sin cobro real (RN-03,
  RF-57, PI-112). La mercancía no vuelve a sumar existencias porque la compra tampoco las descuenta
  todavía (HU-19).

