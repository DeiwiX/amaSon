---
id: seguimiento.seguir
titulo: Seguir un pedido sin cuenta
roles: [cualquier persona con el número de pedido]
requisitos: [RF-26, RN-11, RF-135, RN-26]
pi_abiertos: [PI-109]
pantallas: [seguimiento, comun]
estado: borrador
version_erp: "2026-12-13 (demostración, datos ficticios)"
---

# Seguir un pedido sin cuenta

**Para qué sirve.** Saber dónde está un pedido y cuándo llega, sin registrarse (RN-11).

**Antes de empezar.** Ten a mano el **número de pedido**, que viene en el correo de confirmación
(por ejemplo, PED-2041). No hace falta ningún código ni contraseña (PI-71).

## Pasos

1. Abre la página de amaSón. Verás la pantalla «Número de pedido».
2. Escribe el número en el campo «Número de pedido» y pulsa «Continuar».

   ![Pantalla para escribir el número de pedido](../capturas/seguimiento/01-numero-de-pedido.jpg)

3. Verás el **estado** del pedido (arriba a la derecha), el **recorrido del paquete** (Registrado, En
   almacén, En reparto, Entregado) con la fecha de cada paso y, si está en reparto, cuánto falta.

   ![Estado y recorrido del pedido](../capturas/seguimiento/02-estado-del-pedido.jpg)

4. Cuando quedan **menos de siete paradas** para tu entrega, aparece el **seguimiento en directo** con
   el mapa y el número de paradas que faltan (RF-135, RN-26). En esta versión el recorrido es simulado.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| El campo se marca en rojo | El número no tiene el formato letras, guion y número | Revísalo en el correo de confirmación |
| «No encontramos ningún pedido…» | El número no existe o tiene un error | Comprueba el número; si sigue, contacta con amaSón |
| No aparece el mapa | Todavía quedan siete paradas o más | Vuelve a mirar más tarde |

## Preguntas frecuentes

**¿Tengo cuenta y quiero ver todos mis pedidos?** Pulsa «¿Trabajas en amaSón o tienes cuenta? Inicia
sesión».

**¿Qué es el «Modo simulado»?** Solo aparece en las versiones de demostración, con pedidos de prueba.
