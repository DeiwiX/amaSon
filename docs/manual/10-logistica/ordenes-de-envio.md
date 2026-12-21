---
id: logistica.ordenes-de-envio
titulo: Gestionar las órdenes de envío del Marketplace
roles: [Logística, Almacén, Jefe de departamento, Administración]
requisitos: [RF-143, RF-144, RF-73, RF-75, RF-51, RF-37, RF-64, RN-07, RN-08, RNF-01, RNF-05, RN-22]
pi_abiertos: [PI-112, PI-119, PI-120, PI-122]
pantallas: [ordenes, orden]
estado: provisional
version_erp: "2026-12-16 (demostración, datos ficticios)"
---

# Gestionar las órdenes de envío del Marketplace

> **[PROPUESTA · RL2]** Pantalla nueva de la 2.ª reunión con Logística. Los estados y los cambios
> permitidos son provisionales hasta validarlos con Logística.

**Para qué sirve.** Cada compra que se confirma en el Marketplace crea sola una **orden de envío**
(RF-143). Desde «Envíos» Logística la ve llegar y la mueve por sus etapas: admisión,
preparación, transporte, reparto y entrega. Cada cambio llega al comprador, que lo ve en «Mis pedidos»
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

1. Inicia sesión y pulsa «Envíos» en el menú de la izquierda.
2. Verás una **tabla como la de Excel** con una fila por orden, la que cambió más recientemente arriba:
   «Orden» (código ENV-AAAA-NNNNNN), «Pedido», «Origen» (de dónde sale la mercancía), «Destino»
   (código postal y localidad), «Plazo», «Estado» y «Último cambio».

   ![Bandeja de órdenes de envío](../capturas/logistica/01-bandeja.jpg)

3. Para encontrar una orden, escribe en «Buscar» el código de la orden, el número de pedido, el código
   postal o la localidad. La tabla se filtra mientras escribes.
4. Para ver solo las de una etapa, elige en «Estado», por ejemplo «En reparto». Para separar las
   entregas de las devoluciones, elige en «Tipo». «Quitar filtros» vuelve a enseñarlas todas.

   ![Bandeja filtrada por estado](../capturas/logistica/02-filtro-estado.jpg)

### Cambiar el estado de una orden

5. Pulsa en la fila (o en el código de la orden). Se abre su ficha con los **datos de la orden** (pedido,
   origen, almacén, dirección completa de entrega, unidades y plazo) y el **historial**, con el cambio más
   reciente arriba, quién lo hizo y su nota.

   ![Ficha de la orden con su historial](../capturas/logistica/03-ficha.jpg)

   Si la mercancía la tiene el vendedor, o si es una devolución, a la derecha sale **«Dónde
   recoger»**: quién entrega la mercancía, su dirección, su teléfono y cuántas unidades.

   ![Orden de un artículo del vendedor con la recogida](../capturas/logistica/06-orden-del-vendedor.jpg)

6. En «Cambiar el estado», elige el «Nuevo estado». Solo salen los pasos posibles desde el actual,
   según el recorrido de la orden (lo decide el servidor).
7. Si quieres, escribe una nota («Sale en la ruta de la mañana»). Es **obligatoria** si eliges «Con
   incidencia»: explica qué pasa.
8. Pulsa «Guardar el cambio». Verás «Estado cambiado. Se avisa al comprador.» y el cambio aparece el
   primero en el historial.

   ![Cambio de estado guardado](../capturas/logistica/04-cambio-guardado.jpg)

### Dejar preparados los paquetes en el almacén (RF-51, ADR-0023)

Una orden que sale de un almacén de amaSón se queda «En preparación» mientras Almacén la prepara.
Cuando los paquetes estén listos para salir:

9. Abre la ficha de la orden. En el recuadro **«Preparación en el almacén»** pulsa **«Marcar los
   paquetes como preparados»**.
10. Verás «Paquetes preparados. Entrarán en la próxima ruta de reparto.» y, en el recuadro, la fecha
    y la hora en que se prepararon. La orden **sigue «En preparación»**: pasa a «En transporte» sola
    cuando el reparto la mete en una ruta. Si el día ya está planificado, entra en las rutas que ya
    están en marcha o deja una decisión pendiente a Logística.

> Capturas pendientes de este apartado (se harán con datos ficticios en la próxima ronda del manual).

### Las etapas **[PROVISIONAL · PI-120]**

Cada orden sigue un recorrido según de dónde sale la mercancía. La ficha lo enseña en «Recorrido».

| Recorrido | Etapas |
|---|---|
| Desde un almacén de amaSón | Recibida en admisión → En preparación → En transporte → En reparto → Entregada |
| Desde el vendedor | Recibida en admisión → Pendiente de recogida → Recogida → En transporte → En reparto → Entregada |
| Devolución | Recibida en admisión → Pendiente de recogida → Recogida → En transporte → En el centro logístico → Devuelta |

Además, cualquier orden abierta puede pasar a **«Con incidencia»** (con nota) y desde ahí volver a
cualquier etapa intermedia. Se puede **cancelar** mientras la mercancía no ha salido (recibida, en
preparación, pendiente de recogida o con incidencia). «Entregada», «Devuelta» y «Cancelada» cierran la
orden.

Si la entrega falla, el repartidor puede hacer una **foto del justificante** (el aviso que deja o la
puerta cerrada) desde «Mi reparto» o al escanear el bulto: se guarda en la gestión documental con el
intento y Flota recibe el aviso en la campana y un correo en su buzón, enviado desde el buzón del
repartidor, con el envío, el servicio, el vehículo, el repartidor, el motivo y si hay foto. La foto
no va en el correo: se abre en «Rutas» y solo la ven las personas autorizadas (ver
[Rutas](rutas.md)).

Cuando el repartidor cierra una parada en «Mi reparto», la orden pasa sola a «Entregada» o a «Con
incidencia».

### Las devoluciones **[PROVISIONAL · PI-112]**

Cuando un comprador pide una devolución desde «Mis pedidos», aparece en la bandeja una orden con
código **DEV-…** y tipo «Devolución». Se recoge en la dirección donde se entregó y vuelve al centro
logístico (RN-08). La ficha enseña el motivo que dio el comprador y que el envío de vuelta está
**pagado sin cobro real**: de momento no hay pagos (PI-112).

![Ficha de una devolución](../capturas/logistica/07-devolucion.jpg)

## Pedido entre dos puntos de entrega

Logística puede dar de alta un **pedido entre puntos**: se recoge en un punto de entrega (origen) y se
lleva a otro (destino).

1. En **Envíos**, pulsa «Nuevo pedido entre puntos».
2. Elige el **punto de origen** y el **punto de destino** (tienen que ser distintos y estar de alta), las
   unidades y, si quieres, el plazo (si no, dentro de dos días) y el destinatario (si no, el comercio del
   punto de destino).
3. Pulsa «Dar de alta». Se abre su ficha; sigue el mismo camino que las demás órdenes.

Mientras no ha salido (recibida, en preparación o pendiente de recogida), en su ficha puedes
«Modificar el pedido» (puntos, unidades, plazo o destinatario). «Eliminar el pedido» solo vale recién
dado de alta; si ya se ha movido, se cancela cambiando su estado.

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

**¿Se avisa al comprador?** Sí. Cada cambio deja un aviso que el servidor manda al Marketplace, y el
Marketplace avisa al comprador en la aplicación. Logística no habla con el comprador. **[PROVISIONAL ·
PI-122]** el formato de los avisos está pendiente de cerrar con Logística.

**¿Qué quiere decir «Origen: Vendedor»?** Que la mercancía la tiene el vendedor y no está en un almacén
de amaSón: Logística va a recogerla («Pendiente de recogida» → «Recogida») y luego sigue igual. Por
ahora el vendedor es el proveedor preferente del artículo (PI-119). Si en una compra hay artículos
del almacén y del vendedor, sale una sola orden desde el vendedor. No hay cross-docking **[PROVISIONAL
· PI-120]**. Qué artículos tiene el vendedor se marca en [Artículos del vendedor](articulos-del-vendedor.md).

**¿La mercancía devuelta vuelve al stock?** De momento no: las compras tampoco descuentan unidades
todavía, así que sumarlas las contaría dos veces (HU-19).

**¿Puedo crear una orden a mano?** No. Las crea el Marketplace al confirmar la compra (RF-143).
