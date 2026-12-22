---
id: marketplace.enviar-paquete
titulo: Enviar un paquete sin comprar en el Marketplace
roles: [cliente registrado]
requisitos: [RF-145, RF-23, RF-24, RF-26, RF-135, RN-22]
pi_abiertos: [PI-15, PI-31, PI-112]
pantallas: [mis-envios, mis-envios/nuevo, mis-envios/:id]
estado: provisional
version_erp: "2026-12-18 (datos ficticios)"
---

# Enviar un paquete sin comprar en el Marketplace

> **[PROPUESTA · RL2] [PROVISIONAL · PI-112, PI-31, PI-15]** El pago no cobra nada de verdad; la
> fecha de llegada es orientativa y no cuenta festivos; los precios son los tramos de partida, sin
> extras (seguro, urgente…).

**Para qué sirve.** Para que amaSón recoja un paquete tuyo (de particular o de tu empresa) y lo
lleve a quien tú digas, aunque no hayas comprado nada en el Marketplace.

**Antes de empezar.** Necesitas tu cuenta de cliente (si no la tienes, ver «Solicitar el alta como
cliente»). Ten a mano el peso aproximado y las medidas del paquete, y la dirección de destino.

## Pasos

1. En el menú, entra en **«Mis envíos»**. Ahí ves los paquetes que ya has mandado, su precio, si
   están pagados y por dónde van.

   ![Lista de «Mis envíos»](../capturas/envios-directos/01-mis-envios.jpg)

2. Pulsa **«Enviar un paquete»**. Elige el tipo de paquete y escribe el peso en gramos.
   En **«Dimensiones del paquete»** escribe el largo, el ancho y el alto en centímetros, medidos con
   el paquete ya cerrado. Son obligatorios; el precio depende del tipo y del peso, no de las medidas.
3. En **«Dónde lo recogemos»** deja «En mi dirección de cliente» y escribe su código postal, o
   elige «En otra dirección» y rellénala.
4. En **«A quién va»** escribe el nombre y la dirección del destinatario. El teléfono y el correo
   son opcionales.
5. Pulsa **«Calcular el precio»**. Verás el precio y el día aproximado en que llegará.

   ![Precio y fecha estimada](../capturas/envios-directos/02-precio.jpg)

6. Si te parece bien, pulsa **«Contratar el envío»**. Se abre la ficha del envío.
7. Pulsa **«Pagar el envío»**. Hasta que no lo pagues no pasamos a recogerlo.

   ![Ficha del envío pendiente de pago](../capturas/envios-directos/03-ficha-sin-pagar.jpg)

El **código de seguimiento** de la ficha (ENV-…) sirve para que cualquiera siga el paquete sin
cuenta, en «Seguir un pedido». Recibirás avisos en la campana y, cuando sale a reparto, se entrega,
tiene una incidencia o se cancela, también por correo.

## Cancelar un envío

En la ficha, mientras no lo hayamos recogido, escribe el motivo si quieres y pulsa **«Cancelar el
envío»**. Después de la recogida ya no se puede cancelar desde aquí: habla con Logística.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «este tipo admite hasta … g» | El peso supera el máximo del tipo elegido | Elige un tipo de paquete mayor |
| «este tipo admite hasta … cm» | El paquete no cabe en el tipo elegido, ni girándolo | Elige un tipo de paquete mayor |
| «no hay tarifa vigente para ese tipo y peso» | Logística no tiene precio para ese caso | Avisa a amaSón |
| «solo se cancela antes de la recogida» | El paquete ya está en camino | Habla con Logística |
| No ves «Mis envíos» en el menú | Tu cuenta no es de cliente | Pide el alta como cliente |

## Para Logística

Los envíos directos llegan a la bandeja **«Envíos»** con el tipo «Envío directo» (puedes filtrar por
él), sin número de pedido. No aparecen para recoger hasta que el cliente los paga.
