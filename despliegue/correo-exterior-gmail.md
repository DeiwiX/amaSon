# Correo real con el exterior usando una cuenta de Gmail

> **Decidido (16 dic 2026, PI-86).** El correo debe poder hablar con el exterior: el Product Owner
> mantiene esta cuenta gratuita solo para el correo con el exterior. El cliente exige correo
> interno sin servicios externos ni de pago (RNF-18, ADR-0016): el correo entre trabajadores no
> pasa por Gmail y viaja por el SMTP propio del servidor. Si algún día hubiera que quitarla, basta
> con borrar `AMASON_CORREO_CUENTA`, `AMASON_SMTP_*` y `AMASON_IMAP_*` del `.env`: el correo de
> fuera vuelve a ser el formulario público.
>
> **Solo con quien está dado de alta (16 dic 2026, PI-86).** Gmail vale para el exterior siempre
> que el de fuera esté dado de alta: se escribe solo a colaboradores validados o a contactos del
> círculo de confianza (RF-96, RN-20). Lo que llega de alguien que no está dado de alta no va a
> su destinatario: abre una solicitud de colaboración que resuelven los rangos superiores (RF-98).

Guía para que el correo de amaSón entre y salga de verdad por Internet **sin pagar nada**
(RF-95, RF-96, RF-98, RNF-17). Sin esta configuración el correo con el exterior se simula con el
formulario público «Escribir a amaSón».

## Cómo funciona

amaSón usa **una sola cuenta de Gmail** para todos. Cada buzón tiene su propia dirección pública,
que añade una etiqueta con `+` a la cuenta (Gmail entrega en la cuenta todo lo que lleva `+algo`):

| Buzón en amaSón (nombre de acceso) | Dirección para los de fuera |
|---|---|
| `ana.lopez@amason.example` | `amason.erp+ana.lopez@gmail.com` |
| buzón de departamento `ventas@amason.example` | `amason.erp+ventas@gmail.com` |
| (sin etiqueta) | `amason.erp@gmail.com` → buzón general, si se configura |

- **Recibir.** Cada `AMASON_CORREO_INTERVALO` segundos amaSón lee la bandeja de entrada de la
  cuenta por IMAP, mira la etiqueta y lo entrega en ese buzón con las reglas de siempre: lo de un
  colaborador validado o contacto de confianza llega al trabajador; lo de un desconocido va a la
  cola de solicitudes (RF-98, RN-19, RN-20) y además llega en copia a la bandeja de entrada de
  los rangos superiores (administración, jefes de departamento y superadministración), con el
  número de solicitud en el asunto. Lo que va a una etiqueta que no es de nadie, o a la cuenta
  sin «+» sin buzón general, también les llega en copia («[Sin destinatario]»). Lo recogido sale
  de la bandeja de entrada de Gmail (queda en «Todos»). Cada trabajador solo ve su buzón.
- **Enviar.** Lo que un trabajador escribe a un colaborador sale por el SMTP de Gmail. Gmail no
  deja cambiar el remitente, así que va «De: Ana López `<amason.erp@gmail.com>`» con «Responder a:
  `amason.erp+ana.lopez@gmail.com`»: la respuesta vuelve al buzón de Ana.
- Cada trabajador ve su dirección para fuera en `GET /api/v1/correo/buzon` (`direccion_externa`).
- **Avisos a clientes (ADR-0025, 17 dic 2026).** Con el módulo `notif` activo, por la misma
  cuenta salen los avisos automáticos a los clientes y comercios dados de alta: la confirmación
  de cada compra del Marketplace con su factura en PDF y los momentos clave del envío (sale del
  almacén, sale a reparto, está en el punto de recogida, entregado, incidencia, cancelación) y de
  la devolución. Van «De: amaSón `<amason.erp@gmail.com>`» a la dirección con la que el cliente
  entra en la aplicación. A los trabajadores y a quien no está dado de alta no se les escribe
  (RN-20). Si el SMTP falla, se reintenta; mientras, el aviso está en la campana.

Gmail permite unos 500 envíos al día con una cuenta gratuita: de sobra para la demostración.

## Pasos (los hace quien vaya a ser dueño de la cuenta)

1. **Crea una cuenta de Gmail** para el proyecto, por ejemplo `amason.erp.2dam@gmail.com`. No uses
   la personal: amaSón vacía su bandeja de entrada.
2. **Activa la verificación en dos pasos** en <https://myaccount.google.com/security>.
3. **Crea una contraseña de aplicación** en <https://myaccount.google.com/apppasswords> (nombre:
   «amaSón»). Son 16 letras; cópialas sin espacios. Es la única contraseña que verá amaSón y se
   puede revocar cuando quieras. **No la subas al repositorio ni la pegues en issues o PR.**
4. **Que no se pierda lo que Gmail tome por spam**: con `AMASON_IMAP_CARPETA=INBOX,[Gmail]/Spam`
   amaSón recoge también la carpeta de spam de Gmail y decide con su propio filtro (RF-99).
   Además, en Gmail: Configuración → Filtros → Crear filtro, en «Contiene las palabras» pon
   `deliveredto:<la cuenta>`, y marca «No enviar nunca a Spam».
5. **Rellena tu `.env`** (el de `despliegue/`, que no se sube) con:

   ```dotenv
   AMASON_MODULOS=ident,docs,terceros,puntos,correo
   AMASON_CORREO_CUENTA=amason.erp.2dam@gmail.com
   # AMASON_CORREO_GENERAL=administracion@amason.example   # opcional

   AMASON_SMTP_SERVIDOR=smtp.gmail.com
   AMASON_SMTP_SEGURIDAD=tls          # puerto 465
   AMASON_SMTP_USUARIO=amason.erp.2dam@gmail.com
   AMASON_SMTP_CLAVE=<contraseña de aplicación>

   AMASON_IMAP_SERVIDOR=imap.gmail.com
   AMASON_IMAP_SEGURIDAD=tls          # puerto 993
   AMASON_IMAP_USUARIO=amason.erp.2dam@gmail.com
   AMASON_IMAP_CLAVE=<contraseña de aplicación>
   AMASON_IMAP_CARPETA=INBOX,[Gmail]/Spam   # también lo que Gmail tome por spam

   AMASON_CORREO_INTERVALO=30
   ```

   No configures `AMASON_POP3_*` a la vez que IMAP con Gmail: con IMAP basta.
6. **Prueba la configuración**: `cargo run -p servidor -- correo` (desde `backend/`) hace una
   pasada y termina; si la contraseña o el servidor fallan, lo dice.
7. **Arranca el servidor** como siempre (`cargo run -p servidor`). En el registro sale
   `correo con el exterior` con la cuenta.

## Probarlo de punta a punta

1. Da de alta como cliente o proveedor (o como contacto de confianza) a la empresa con la que
   vas a probar, con su correo real. Sin eso, su correo entra como **solicitud de colaboración**,
   no en el buzón del trabajador (RF-98).
2. Desde ese correo de fuera, escribe a `cuenta+<etiqueta>@gmail.com` del trabajador. En menos de
   un intervalo aparece en su bandeja de entrada en amaSón.
3. Contesta desde amaSón: llega al correo de fuera, y su respuesta vuelve a la misma
   conversación.
4. Para los avisos: da de alta un cliente del portal **con un correo tuyo** (nunca el de otra
   persona), entra con él en el Marketplace y haz una compra. En menos de un intervalo te llega
   «Pedido PED-… confirmado» con la factura adjunta. Al mover su orden de envío a «En tránsito»,
   «En reparto» o «Entregada» llega otro correo. Para forzar la pasada sin esperar:
   `amason correo`.

## Si algún día hay dominio propio

Con un dominio (por ejemplo `amason.es`) que reenvíe todo su correo a la cuenta (Cloudflare Email
Routing lo hace gratis), no hace falta `AMASON_CORREO_CUENTA`: los nombres de acceso pasan a ser
`nombre.apellido@amason.es`, amaSón reparte por la dirección original (`To`, `X-Forwarded-For`) y
se envía con un SMTP que admita ese dominio como remitente.
