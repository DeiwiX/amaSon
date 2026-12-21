# ADR-0025 · Avisos por correo real a los clientes dados de alta

**Estado:** Aceptado (17 dic 2026). Decisión del Product Owner: amplía PI-86 y la excepción de
RN-20, y responde a PI-65 en lo que toca a la factura. Momentos clave elegidos por tarjeta el
mismo día («Momentos clave, como Amazon»).

## Contexto

Hasta ahora un cliente que compraba en el Marketplace no recibía nada por correo:

- la factura se emitía sola al pagar (PI-66), pero su envío por correo quedaba «para más
  adelante» (PI-65);
- los cambios de estado de su envío solo dejaban un aviso en la campana de la aplicación;
- el canal `correo` de `notif` era simulado (PI-86): apuntaba el aviso como enviado sin que
  saliera del sistema;
- RN-20 solo dejaba escribir por la cuenta de Gmail a colaboradores validados y contactos de
  confianza, con una excepción para los avisos de seguimiento de RF-135, sin programar todavía.

El Product Owner quiere que el cliente reciba los correos que espera de cualquier tienda en
línea.

## Decisión

1. **Quién recibe correo.** Solo las cuentas activas de tipo cliente o comercio, es decir, gente
   de fuera dada de alta (RN-20). Los trabajadores reciben los avisos solo en la aplicación, y a
   quien no tiene cuenta (`Destino::Externo`) no se le escribe de verdad.
2. **Qué se envía.** El módulo que avisa decide qué aviso va también por correo con
   `NuevoAviso::tambien_por_correo()` o `con_adjunto(...)`. Hoy:
   - `marketplace` confirma cada compra (`marketplace.compra_confirmada`) con la factura en PDF
     adjunta, en la misma transacción que la compra;
   - `marketplace` manda por correo los momentos clave del envío: `en_transito`, `en_reparto`,
     `en_punto`, `entregada`, `incidencia` y `cancelada`; y de la devolución: `recibida`,
     `devuelta`, `incidencia` y `cancelada`. El resto de cambios solo van a la campana.
   - `notif` da la bienvenida (`ident.bienvenida`) al cliente o comercio que cambia por primera
     vez su contraseña inicial (ampliación del 18 dic 2026, abajo).
3. **Cómo sale.** `notif` deja el correo en la tabla `notif_correo` dentro de la transacción del
   aviso, con una copia del adjunto (RNF-08: queda lo que se envió). El servidor vacía la cola cada
   `AMASON_CORREO_INTERVALO` segundos (y en `amason correo`) por el SMTP del correo con el
   exterior (`AMASON_SMTP_*`), desde la cuenta `AMASON_CORREO_CUENTA` y con el nombre «amaSón».
   Reintenta con espera creciente hasta 10 veces y, si el servidor lo rechaza del todo (5xx),
   deja el correo en `error` con el motivo.
4. **Sin SMTP configurado** no sale nada: el aviso llega a la campana y su correo espera en la
   cola en `pendiente`.
5. `notif` lleva su propio envío SMTP (con `lettre`, que ya usa `correo`) en lugar de depender de
   `correo`: así no arrastra `docs` ni `terceros` y los avisos no ocupan buzones de nadie.

## Consecuencias

- Los clientes reciben la factura y el seguimiento por correo sin hacer nada; si escriben a la
  dirección de la cuenta, su respuesta entra por el correo con el exterior como cualquier otra.
- La cuenta de Gmail tiene un límite de envíos diario (unos 500 al día en cuentas gratuitas): de
  sobra para la demostración, no para un uso real con muchos clientes.
- **[PROVISIONAL · RF-139]** El saludo y el pie del correo están en el código hasta que los
  contenidos se sirvan desde la base de datos; el título y el texto los pone quien avisa.
- **[PROVISIONAL]** No hay preferencia del cliente para dejar de recibir estos correos; si hace
  falta, será un parámetro de su cuenta.
- Quedan por programar el correo de «quedan menos de N paradas» de RF-135 (lo dará `reparto`
  cuando calcule las paradas que faltan) y el aviso de impago de PI-65.

## Ampliación (18 dic 2026): correo de bienvenida

El Product Owner pide que, al entrar por primera vez después de cambiar la contraseña, llegue un
correo de bienvenida, y elige por tarjeta que llegue «a todos»:

- **Clientes y comercios:** aviso `ident.bienvenida` en la campana y, por la cola `notif_correo`,
  en su correo por la cuenta de Gmail (`notif::bienvenida`). Amplía otra vez la excepción de RN-20.
- **Trabajadores:** un correo en su buzón corporativo, que deja el sistema sin pasar por Gmail
  ni por la cola del SMTP propio, porque no lo envía ningún trabajador (`correo::bienvenida`).
  Sigue siendo cierto que a un trabajador no se le escribe por Gmail.
- **Cuándo:** al cambiar con éxito una contraseña que había que cambiar
  (`POST /ident/sesion/cambiar-contrasena` con `debe_cambiar_contrasena`). Llega **una sola vez
  por cuenta**: si luego le restablecen la contraseña, no se repite (lo marca el propio aviso o el
  `Message-ID` fijo `<bienvenida-ID@amason>` del correo). Si falla, la contraseña queda cambiada
  igual y el fallo va al registro del servidor.
- **[PROVISIONAL · RF-139]** Asunto y texto en el código. **[PROPUESTA]** Remitente
  `no-responder@amason.es` en el buzón del trabajador.
