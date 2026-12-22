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
> (PI-09). El pago es simulado: no se cobra nada ni se piden datos de la tarjeta (PI-112). Las capturas
> están hechas con datos ficticios (RF-06).

**Para qué sirve.** Para ver los artículos del catálogo de amaSón con su precio y disponibilidad,
meterlos en el carrito y comprarlos. Al confirmar, amaSón crea el **pedido** y Logística recibe la
**orden de envío** para llevártelo; después puedes ver en qué punto está en «Mis pedidos» o en el
seguimiento público.

**Antes de empezar.** Para mirar el escaparate y llenar el carrito no hace falta cuenta. Para
confirmar la compra necesitas una cuenta de **cliente**; la dirección de entrega puedes elegirla
entre las guardadas o escribir una nueva al comprar. Si no eres cliente, pide el alta (ver [Solicitar el alta como cliente](solicitar-alta.md)).

## Pasos

1. Abre el escaparate (`/marketplace`). Cada artículo enseña su foto, su precio con IVA y si está
   «Disponible», en «Últimas unidades» o «Agotado». Escribe en «Buscar artículos» para filtrar por
   nombre o código. Pulsa «Añadir» para meter una unidad en el carrito.

   Las fotos las pone Compras en «Artículos» (`/catalogo/articulos`, columna «Foto»: «Poner foto»,
   «Cambiar foto» o «Quitar»; PNG, JPEG, WebP o SVG de hasta 2 MB) [PROPUESTA · RF-142]. Un
   artículo sin foto enseña el dibujo de una caja.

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

5. Revisa el resumen y elige dónde recibirlo:
   - **A mi dirección**: marca una de tus direcciones guardadas (la «Predeterminada» viene marcada) o
     «Otra dirección» y escribe la calle, el código postal, la localidad y la provincia. La dirección
     nueva se guarda entre las tuyas; marca «Usarla por defecto en mis próximas compras» si quieres
     que sea la predeterminada.
   - **Recoger en un punto de recogida**: busca y elige el punto.

   Elige cómo pagar (tarjeta, Bizum o transferencia; todos **simulados**) y pulsa «Pagar y confirmar».
   Verás «Procesando el pago simulado…» un momento. Las unidades que compras quedan **reservadas**
   para ti: el escaparate ya no las ofrece a otros compradores.

   Si la tarjeta pone «pruebas de Redsys» [PROVISIONAL · PI-112], se abre la página de pago de Redsys en
   otra ventana. Usa una **tarjeta de prueba**, nunca la tuya: `4548 8100 0000 0003`, caducidad `12/49` y
   CVV `123`. Al terminar, vuelve a amaSón: la compra se confirma sola. Lo enciende el
   superadministrador en «Configuración» → «Marketplace» y necesita Internet.

   ![Resumen de la compra antes de confirmar](../capturas/marketplace/05-confirmar.jpg)

6. Verás el **número de pedido** (por ejemplo, PED-2042), el número de la **orden de envío** de
   Logística, la dirección de entrega, el pago simulado y el total. Apunta el número de pedido: con él cualquiera puede seguir el envío sin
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
| «Completa la calle, el código postal, la localidad y la provincia» | Falta un dato de la dirección nueva | Rellénalo y vuelve a pulsar «Pagar y confirmar» |
| «Termina el pago en la ventana de Redsys» y no ves la ventana | El navegador la ha bloqueado o la has cerrado | Pulsa «Abrir la página de pago» |
| «El pago no se ha aceptado y no se ha creado ningún pedido» | Redsys ha denegado o se ha cancelado el pago de prueba | Vuelve a pulsar «Pagar y confirmar» |
| «El pago de prueba se aceptó, pero no hemos podido crear el pedido» | El artículo se agotó o cambió mientras pagabas | Revisa el carrito; no se ha cobrado dinero real |
| «El código postal tiene 5 dígitos» | El código postal español no es válido | Corrígelo |
| «Tu cuenta no tiene ficha de cliente» | La cuenta no está vinculada a una ficha de cliente | Pide a amaSón que la vincule |
| Al pulsar «Continuar con la compra» vuelves a tu panel | Tu cuenta no es de cliente (por ejemplo, eres trabajador) | Entra con una cuenta de cliente |

## Preguntas frecuentes

**¿Se cobra algo?** No. De momento el pago es simulado (PI-112), también si pasa por la página de
pruebas de Redsys. La factura se emite igualmente para la demostración.

**¿Qué pasa con las unidades que compro?** Quedan reservadas en el almacén en cuanto confirmas, así
nadie más puede comprarlas. Se descuentan del almacén cuando el pedido sale y, si se cancela antes,
vuelven a estar a la venta [PROVISIONAL · PI-120].

**¿El pedido y el envío son lo mismo?** No (RN-22). El **pedido** recoge lo que compras y su precio;
la **orden de envío** es el trabajo de Logística para llevártelo. Por eso la confirmación enseña los
dos números.

**¿Se pierde el carrito si cierro la página?** No: se guarda en el navegador de ese equipo hasta que
confirmas la compra o lo vacías.

**¿Cuándo cambia el estado del envío?** Cada vez que Logística mueve la orden de envío en su
bandeja. El aviso por correo de cada cambio es provisional (PI-122).

**¿Y el estado del pedido?** Va con el del envío, a los pocos segundos: «Preparado» cuando sale
del almacén, «En reparto» cuando va en la furgoneta o espera en el punto de recogida, «Recibido»
al entregarlo, «Problema» si hay una incidencia y «Cancelado» si se cancela (PI-12). La ficha del
pedido se pone al día sola cada 30 segundos mientras la tienes abierta.

**¿Puedo devolver una compra?** Sí, durante 14 días desde la entrega (provisional, PI-112). Mira
[Devolver una compra](devolver.md).

**¿Por qué un artículo dice que lo envía el vendedor?** Porque no está en un almacén de amaSón:
Logística lo recoge en el vendedor y por eso tarda un poco más.

**¿Cómo llego al Marketplace?** Desde la primera pantalla de la aplicación («¿Quieres comprar? Entra
en el Marketplace») o, con tu cuenta, desde la opción «Marketplace» de tu panel.

**¿Cómo vuelvo a mi panel desde el escaparate?** Si has iniciado sesión, pulsa «Mi panel» en la barra
de arriba del Marketplace o del seguimiento. Sin sesión no aparece, porque el panel es solo para cuentas.
En esa misma barra ves con qué cuenta has entrado y puedes «Cerrar sesión». En el ordenador, con la
sesión iniciada, el menú de la izquierda sigue a la vista mientras compras, para ir a cualquier otra
opción sin volver al panel; en el móvil se usa la barra de arriba.

**¿Y desde el seguimiento?** Con la sesión iniciada, el seguimiento ofrece volver a «Mis pedidos», a
«Mi panel» o al Marketplace.
