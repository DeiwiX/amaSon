---
id: marketplace.comprar
titulo: Comprar en el Marketplace
roles: [cualquier persona (ver el escaparate), cliente registrado (comprar)]
requisitos: [RF-142, RF-143, RF-144, RF-26, RN-22, RNF-01]
pi_abiertos: [PI-09, PI-112, PI-120, PI-122]
pantallas: [escaparate, articulo, carrito, confirmar, compras]
estado: provisional
version_erp: "2026-12-15"
---

# Comprar en el Marketplace

> [PROPUESTA · RL2] El Marketplace sale de la 2.ª reunión con Logística y está pendiente de aprobar
> (PI-09). El pago es de demostración: no se cobra nada ni se pide tarjeta (PI-112). Las capturas
> están hechas con datos ficticios (RF-06).

**Para qué sirve.** Para ver los artículos del catálogo de amaSón con su precio y disponibilidad,
meterlos en el carrito y comprarlos. Al confirmar, amaSón crea el **pedido** y Logística recibe la
**orden de envío** para llevártelo; después puedes ver en qué punto está en «Mis pedidos» o en el
seguimiento público.

**Antes de empezar.** Para mirar el escaparate y llenar el carrito no hace falta cuenta. Para
confirmar la compra necesitas una cuenta de **cliente** con una dirección de envío guardada; si
no la tienes, pide el alta (ver [Solicitar el alta como cliente](solicitar-alta.md)).

## Pasos

1. Abre el escaparate (`/marketplace`). Cada artículo enseña su precio con IVA y si está
   «Disponible», en «Últimas unidades» o «Agotado». Escribe en «Buscar artículos» para filtrar por
   nombre o código. Pulsa «Añadir» para meter una unidad en el carrito.

   ![Escaparate del Marketplace con seis artículos y su disponibilidad](../capturas/marketplace/01-escaparate.jpg)

2. Si quieres más detalle, pulsa el nombre del artículo. En su ficha ves el precio sin IVA, las
   unidades libres y puedes elegir la «Cantidad» antes de pulsar «Añadir al carrito».

   ![Ficha de un artículo con la cantidad y el aviso de añadido al carrito](../capturas/marketplace/02-articulo.jpg)

3. Pulsa «Carrito» arriba a la derecha (el número indica cuántas unidades llevas). Puedes cambiar la
   cantidad de cada línea o pulsar «Quitar». El total es orientativo: el precio que vale es el que
   fija el pedido al confirmar. Pulsa «Continuar con la compra».

   ![Carrito con dos artículos y el total orientativo](../capturas/marketplace/03-carrito.jpg)

4. Si no habías iniciado sesión, se abre una ventana para entrar encima del carrito, que queda
   difuminado detrás. Escribe tu correo y tu contraseña de cliente y pulsa «Entrar»: pasas al resumen
   de la compra sin perder el carrito. Para volver al carrito sin entrar, pulsa la X de la esquina,
   pincha fuera de la ventana o pulsa Esc. Si aún no eres cliente, pulsa «Solicitar el alta» en la
   misma ventana.

   ![Ventana de inicio de sesión encima del carrito](../capturas/marketplace/04-iniciar-sesion.jpg)

5. Revisa el resumen. La compra se envía a tu dirección de envío predeterminada. Pulsa
   «Confirmar la compra».

   ![Resumen de la compra antes de confirmar](../capturas/marketplace/05-confirmar.jpg)

6. Verás el **número de pedido** (por ejemplo, PED-2042), el número de la **orden de envío** de
   Logística y el total. Apunta el número de pedido: con él cualquiera puede seguir el envío sin
   cuenta. Pulsa «Seguir el pedido» o «Ver mis compras».

   ![Compra confirmada con el número de pedido y la orden de envío](../capturas/marketplace/06-compra-confirmada.jpg)

7. En «Mis pedidos» tienes todos tus pedidos, los del Marketplace y los demás, del más reciente al más
   antiguo, con su estado y el canal («Marketplace», «Portal»…). Pulsa «Seguir el envío» para ver en
   qué punto está («Recibida en admisión», «En preparación», «En transporte», «En reparto»,
   «Entregada»…); cambia cuando Logística mueve la orden. Desde aquí, «Comprar en el Marketplace» te
   devuelve al escaparate.

   ![Mis pedidos con el botón de seguimiento de cada uno](../capturas/marketplace/07-mis-pedidos.jpg)

8. El seguimiento enseña el recorrido y el historial del envío. Es la misma pantalla que se abre
   desde «Seguir un pedido» escribiendo el número (ver [Seguir un pedido](../01-seguimiento/seguir-pedido.md)).

   ![Seguimiento público del pedido recién comprado](../capturas/marketplace/08-seguimiento.jpg)

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| El botón «Añadir» está apagado y pone «Agotado» | No quedan unidades libres en el almacén | Elige otro artículo o vuelve más tarde |
| «Revisa la compra: No hay unidades suficientes de …» | Otra persona ha comprado mientras tanto | Baja la cantidad en el carrito y vuelve a confirmar |
| «Revisa la compra» en la dirección de entrega | Tu cuenta no tiene dirección de envío | Pide a amaSón que la añada a tu ficha de cliente |
| «Tu cuenta no tiene ficha de cliente» | La cuenta no está vinculada a una ficha de cliente | Pide a amaSón que la vincule |
| Al pulsar «Continuar con la compra» vuelves a tu panel | Tu cuenta no es de cliente (por ejemplo, eres trabajador) | Entra con una cuenta de cliente |

## Preguntas frecuentes

**¿Se cobra algo?** No. De momento el pago es de demostración (PI-112): no hay pasarela ni se pide
tarjeta, y no se emite factura.

**¿El pedido y el envío son lo mismo?** No (RN-22). El **pedido** recoge lo que compras y su precio;
la **orden de envío** es el trabajo de Logística para llevártelo. Por eso la confirmación enseña los
dos números.

**¿Se pierde el carrito si cierro la página?** No: se guarda en el navegador de ese equipo hasta que
confirmas la compra o lo vacías.

**¿Cuándo cambia el estado del envío?** Cada vez que Logística mueve la orden de envío en su
bandeja. El aviso por correo de cada cambio es provisional (PI-122).

**¿Puedo devolver una compra?** Sí, durante 14 días desde la entrega (provisional, PI-112). Mira
[Devolver una compra](devolver.md).

**¿Por qué un artículo dice que lo envía el vendedor?** Porque no está en un almacén de amaSón:
Logística lo recoge en el vendedor y por eso tarda un poco más.

**¿Cómo llego al Marketplace?** Desde la primera pantalla de la aplicación («¿Quieres comprar? Entra
en el Marketplace») o, con tu cuenta, desde la opción «Marketplace» de tu panel.

**¿Cómo vuelvo a mi panel desde el escaparate?** Si has iniciado sesión, pulsa «Mi panel» en la barra
de arriba del Marketplace o del seguimiento. Sin sesión no aparece, porque el panel es solo para cuentas.
En esa misma barra ves con qué cuenta has entrado y puedes «Cerrar sesión».

**¿Y desde el seguimiento?** Con la sesión iniciada, el seguimiento ofrece volver a «Mis pedidos», a
«Mi panel» o al Marketplace.
