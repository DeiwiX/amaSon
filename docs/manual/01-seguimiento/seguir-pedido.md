---
id: seguimiento.seguir
titulo: Seguir un pedido sin cuenta
roles: [cualquier persona con el número de pedido]
requisitos: [RF-26, RN-11, RF-135, RN-26, RF-144, RF-145]
pi_abiertos: [PI-109, PI-122]
pantallas: [seguimiento, comun]
estado: borrador
version_erp: "2026-12-15 (demostración, datos ficticios)"
---

# Seguir un pedido sin cuenta

**Para qué sirve.** Saber dónde está un pedido y cuándo llega, sin registrarse (RN-11).

**Antes de empezar.** Ten a mano el **número de pedido**, que viene en el correo de confirmación
(por ejemplo, PED-2041). No hace falta ningún código ni contraseña (PI-71). Sirve también para las
compras hechas en el Marketplace. Para un envío directo (RF-145), usa el número del envío.

## Pasos

1. Abre la página de amaSón. Verás la pantalla «Número de pedido».
2. Escribe el número en el campo «Número de pedido» y pulsa «Continuar».

   ![Pantalla para escribir el número de pedido](../capturas/seguimiento/01-numero-de-pedido.jpg)

3. Verás el **estado** del pedido (arriba a la derecha), el código de su **envío** (ENV-AAAA-NNNNNN), el
   **recorrido del paquete** (Registrado, En almacén, En reparto, Entregado) con la fecha de cada paso,
   el plazo de entrega y, si está en reparto, cuánto falta. El destino se muestra solo con el código
   postal y la localidad: la dirección exacta no se enseña sin iniciar sesión.

   ![Estado y recorrido del pedido](../capturas/seguimiento/02-estado-del-pedido.jpg)

   El estado es el de la **orden de envío** que mueve Logística desde su bandeja (ver
   [Gestionar las órdenes de envío](../10-logistica/ordenes-de-envio.md)): en cuanto Logística la cambia,
   se ve aquí al volver a consultar (RF-144). Las notas internas de Logística no aparecen. Mientras
   el envío está «En transporte», el recorrido sigue marcando la etapa «En almacén» y la etiqueta de
   arriba dice «En transporte».

4. **[PROPUESTA · RF-135, RN-26]** Por defecto, desde que sale a reparto puedes ver en el
   **seguimiento en directo** la posición del repartidor y el número de paradas que faltan. En esta
   versión el recorrido es simulado. Antes de que salga, el mapa depende de dónde está el paquete.

   - Si sale del **almacén**, verás el almacén mientras el pedido esté recibido, en preparación o
     asignado a una ruta que aún no ha salido.
   - Si la entrega quedó **con incidencia** porque la dirección era incorrecta, no había nadie, se
     rechazó el paquete o faltó la firma, el mapa indica que ha vuelto al almacén.
   - Si la mercancía espera en el **vendedor** o en el origen de un **envío directo**, verás la
     localidad y el centro aproximado del código postal de la primera recogida. Ese punto desaparece
     cuando se recoge el paquete.

   En los demás casos el punto de espera queda oculto, incluido el estado «En centro» de una
   devolución.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| El campo se marca en rojo | El número no tiene el formato letras, guion y número | Revísalo en el correo de confirmación |
| «No encontramos ningún pedido…» | El número no existe o tiene un error | Comprueba el número; si sigue, contacta con amaSón |
| «Con incidencia» | Logística ha encontrado un problema con el envío | Espera a que se resuelva o contacta con amaSón |
| «Demasiadas consultas: espera un minuto» | Se han hecho muchas consultas seguidas desde la página | Espera un minuto y vuelve a probar |

## Preguntas frecuentes

**¿Tengo cuenta y quiero ver todos mis pedidos?** Pulsa «¿Trabajas en amaSón o tienes cuenta? Inicia
sesión». Si ya has iniciado sesión, tu sesión sigue abierta y «Mi panel» (arriba a la derecha) te devuelve a tu panel.

**¿Por qué tarda en cambiar el estado?** El estado cambia cuando Logística mueve la orden. **[PROVISIONAL
· PI-122]** el aviso al comprador en cada cambio está pendiente de decidir; mientras, vuelve a consultar
la página.

**¿Qué es el «Modo simulado»?** Solo aparece en las versiones de demostración, con pedidos de prueba.
