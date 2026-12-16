# ADR-0017 · El correo entre trabajadores viaja por el SMTP propio

**Estado:** Aceptado (16 dic 2026). Decisión del Product Owner («el correo viaja por SMTP» y «el
correo debe poder hablar con el exterior»). Amplía ADR-0013 (protocolos de red) y cierra el punto
del correo con el exterior que ADR-0016 dejaba como **[PROVISIONAL · PI-86]**.

## Contexto

RNF-17 pide un uso real de SMTP y RNF-18, que el correo entre trabajadores sea interno, sin
servicios externos ni de pago. Hasta ahora el servidor SMTP propio (`crates/pop3imap`, puerto
`AMASON_BUZON_SMTP`) solo lo usaban los programas de correo (Thunderbird) de administración,
superadministración y jefes. El correo que un trabajador escribía en la aplicación se copiaba
directamente en la base de datos, en el buzón de cada destinatario, sin pasar por ningún protocolo
de correo.

El correo con el exterior sale y entra por una cuenta gratuita de Gmail (`despliegue/correo-exterior-gmail.md`),
que ADR-0016 dejaba como provisional por ser un servicio externo.

## Decisión

1. **Cola de entrega interna.** Al enviar desde la aplicación (o al enviar un borrador), la copia de
   «enviados» se guarda al momento y los destinatarios de dentro (trabajadores y buzones de
   departamento) quedan en la tabla `correo_entrega`, en la misma transacción.
2. **Entrega por socket SMTP.** El servidor arma el correo estándar (MIME, con adjuntos, como el de
   fuera) y lo entrega por SMTP a su propio servidor SMTP (`correo::interna`). Lo intenta nada más
   enviarse y, lo que quede, cada 30 segundos. Si el SMTP no responde, el correo espera en la cola
   y se reintenta con espera creciente (RNF-08).
3. **Cuenta de servicio solo local.** La aplicación entra en el SMTP con la cuenta
   `amason-entrega-interna`, que no existe en `ident`: su clave es aleatoria, se genera en cada
   arranque y solo vive en memoria. El SMTP solo la admite desde 127.0.0.1 o ::1. Con ella se puede
   entregar un correo que esté en la cola, desde su remitente y a los destinatarios que figuran en
   ella; nada más.
4. **El SMTP deja las copias.** Al recibir el correo (`DATA`), el SMTP deja la copia en la bandeja
   de entrada de cada destinatario y marca la entrega como hecha, en una transacción. Asunto y
   texto son los del correo recibido; los adjuntos se enlazan al mismo documento de la gestión
   documental en lugar de guardarse otra vez. Una entrega repetida no duplica copias.
5. **Sin SMTP, entrega directa.** Con `AMASON_BUZON_SMTP=no` (o si el puerto no se puede abrir) el
   servidor lo avisa en el registro y deja las copias directamente en los buzones, como antes. Lo
   que llega desde un programa de correo ya viene por SMTP y se entrega al recibirlo.
6. **Correo con el exterior.** Se mantiene la cuenta de Gmail para el correo con el exterior: deja
   de ser provisional (PI-86). El correo entre trabajadores no pasa por ella. El Product Owner
   precisó el mismo 16 dic que Gmail vale para el exterior **si el de fuera está dado de alta**:
   solo se escribe a colaboradores validados o a contactos del círculo de confianza (RF-96,
   RN-20), y el correo de quien no está dado de alta no se entrega a su destinatario, sino que
   abre una solicitud de colaboración (RF-98), como ya hace el módulo `correo`.

## Alternativas

- **Entrar en el SMTP con la cuenta del trabajador.** La aplicación no guarda la contraseña de nadie
  y el SMTP de envío está limitado a `correo.programa_enviar`.
- **Un segundo puerto SMTP solo para la entrega.** Un puerto más que abrir y vigilar (RNF-03); el
  mismo puerto con una cuenta de servicio local basta.
- **Que el SMTP guarde los adjuntos otra vez.** Duplicaría los ficheros en la gestión documental.

## Consecuencias

- El correo interno tiene un uso real de SMTP (RNF-17) sin salir del equipo ni de la red local
  (RNF-18).
- La copia del destinatario aparece un instante después del envío, no en la misma petición
  (anotado en `frontend/docs/INTEGRACION.md`).
- Una tabla nueva, `correo_entrega` (migración `20261216120000`, añadida al modelo de datos).
- Prueba contra MariaDB real: `backend/crates/api/tests/correo_entrega_smtp_real.rs`.
