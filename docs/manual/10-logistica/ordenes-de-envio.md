---
id: logistica.ordenes-de-envio
titulo: Gestionar las órdenes de envío del Marketplace
roles: [Logística, Almacén, Jefe de departamento, Administración]
requisitos: [RF-143, RF-144, RNF-01, RNF-05, RN-22]
pi_abiertos: [PI-120, PI-122]
pantallas: [ordenes, orden]
estado: provisional
version_erp: "2026-12-15 (demostración, datos ficticios)"
---

# Gestionar las órdenes de envío del Marketplace

> **[PROPUESTA · RL2]** Pantalla nueva de la 2.ª reunión con Logística. Los estados y los cambios
> permitidos son provisionales hasta validarlos con Logística.

**Para qué sirve.** Cada compra que se confirma en el Marketplace crea sola una **orden de envío**
(RF-143). Desde «Órdenes de envío» Logística la ve llegar y la mueve por sus etapas: admisión,
preparación, transporte, reparto y entrega. Cada cambio llega al comprador, que lo ve en «Mis compras»
y en el seguimiento público (RF-144).

Una orden de envío **no es el pedido**: el pedido es la venta, con sus precios; la orden es el
movimiento de la mercancía (RN-22). Por eso aquí no salen importes.

**Antes de empezar.** Necesitas el permiso «Consultar las órdenes de envío» (`envios.ordenes_ver`)
para ver la bandeja y «Cambiar el estado de las órdenes de envío» (`envios.ordenes_gestionar`) para
moverlas. En esta versión los tienen Logística, Almacén (su departamento), Jefe de departamento y
Administración. Si no los tienes, la opción no aparece en el menú, y el servidor te lo niega aunque
escribas la dirección a mano (RNF-05).

## Pasos

### Ver la bandeja

1. Inicia sesión y pulsa «Órdenes de envío» en el menú de la izquierda.
2. Verás una **tabla como la de Excel** con una fila por orden, la que cambió más recientemente arriba:
   «Orden» (código ENV-AAAA-NNNNNN), «Pedido», «Origen» (de dónde sale la mercancía), «Destino»
   (código postal y localidad), «Plazo», «Estado» y «Último cambio».

   ![Bandeja de órdenes de envío](../capturas/logistica/01-bandeja.jpg)

3. Para encontrar una orden, escribe en «Buscar» el código de la orden, el número de pedido, el código
   postal o la localidad. La tabla se filtra mientras escribes.
4. Para ver solo las de una etapa, elige en «Estado», por ejemplo «En reparto». «Quitar filtros»
   vuelve a enseñarlas todas.

   ![Bandeja filtrada por estado](../capturas/logistica/02-filtro-estado.jpg)

### Cambiar el estado de una orden

5. Pulsa en la fila (o en el código de la orden). Se abre su ficha con los **datos de la orden** (pedido,
   origen, almacén, dirección completa de entrega, unidades y plazo) y el **historial**, con el cambio más
   reciente arriba, quién lo hizo y su nota.

   ![Ficha de la orden con su historial](../capturas/logistica/03-ficha.jpg)

6. En «Cambiar el estado», elige el «Nuevo estado». Solo salen los pasos posibles desde el actual
   (por ejemplo, de «En preparación» se puede pasar a «En transporte», «Con incidencia» o «Cancelada»).
7. Si quieres, escribe una nota («Sale en la ruta de la mañana»). Es **obligatoria** si eliges «Con
   incidencia»: explica qué pasa.
8. Pulsa «Guardar el cambio». Verás «Estado cambiado. Se avisa al comprador.» y el cambio aparece el
   primero en el historial.

   ![Cambio de estado guardado](../capturas/logistica/04-cambio-guardado.jpg)

### Las etapas

| Estado | Qué significa | A qué puede pasar |
|---|---|---|
| Recibida en admisión | Acaba de llegar del Marketplace | En preparación, Con incidencia, Cancelada |
| En preparación | Se está preparando en el almacén | En transporte, Con incidencia, Cancelada |
| En transporte | Va camino de la plataforma de destino | En reparto, Con incidencia |
| En reparto | Está en la ruta del repartidor | Entregada, Con incidencia |
| Entregada | Ha llegado. La orden queda cerrada | — |
| Con incidencia | Hay un problema (se explica en la nota) | En preparación, En transporte, En reparto, Cancelada |
| Cancelada | No se envía. La orden queda cerrada | — |

Cuando el repartidor cierra una parada en «Mi reparto», la orden pasa sola a «Entregada» o a «Con
incidencia».

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Ninguna orden cumple los filtros.» | La búsqueda o el estado no coinciden con ninguna orden | Pulsa «Quitar filtros» |
| «No tienes permiso para esta acción» | Tu cuenta no tiene `envios.ordenes_ver` | Pídeselo a Administración |
| «Puedes consultar la orden, pero no cambiar su estado.» | Tienes permiso para ver, pero no para gestionar | Pídeselo a Administración |
| «Guardar el cambio» no se puede pulsar | No has elegido estado o falta la nota de la incidencia | Completa lo que está en rojo |
| «Una orden … no puede pasar a …» | Otra persona la movió mientras la tenías abierta | Vuelve a abrir la ficha y elige otra vez |
| «La orden está cerrada: ya no cambia de estado.» | Está entregada o cancelada | Si hay un problema, ábrelo como incidencia aparte |

## Preguntas frecuentes

**¿El comprador ve mis notas?** No. Las notas son internas de Logística: el comprador ve el estado y la
fecha de cada etapa, pero no la nota ni quién hizo el cambio.

**¿Se avisa al comprador?** Sí, cada cambio genera un aviso. **[PROVISIONAL · PI-122]** cómo y por qué
canal se le avisa está pendiente de decidir.

**¿Qué quiere decir «Origen: Vendedor»?** Que la mercancía la tiene un vendedor y no está en un almacén
de amaSón. De momento solo se guarda y se enseña: el enrutado real con cross-docking queda fuera de
esta versión **[PROVISIONAL · PI-120]**.

**¿Puedo crear una orden a mano?** No. Las crea el Marketplace al confirmar la compra (RF-143).
