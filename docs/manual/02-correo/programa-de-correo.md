---
id: correo.programa
titulo: Leer el correo con Thunderbird u otro programa
roles: [trabajadores con buzón corporativo]
requisitos: [RNF-17, RF-93, RF-95, RF-96, RNF-05, RNF-08]
pi_abiertos: [PI-86]
pantallas: []
estado: provisional
version_erp: "2026-12-14"
---

# Leer el correo con Thunderbird u otro programa

**Para qué sirve.** Para leer tu correo corporativo de amaSón con el programa de correo que ya usas
(Thunderbird, Outlook, el correo del móvil…), sin abrir la aplicación. Lo que marques o muevas en
el programa se ve igual en amaSón.

**Antes de empezar.** Necesitas:

- Tu correo corporativo y tu contraseña de amaSón. Si es la primera vez que entras, cambia antes la
  contraseña en la aplicación: con la contraseña inicial el programa no te deja entrar.
- Los datos que te dé el administrador: **servidor**, **puerto** y si la conexión va **cifrada**
  (SSL/TLS o STARTTLS). En el equipo de pruebas: servidor `127.0.0.1`, IMAP en el 1430 o POP3 en el
  1100, sin cifrar.

## Pasos

1. En tu programa, añade una cuenta de correo nueva y elige la configuración manual.
2. Para recibir, elige **IMAP** (recomendado: ves todas tus carpetas) o **POP3** (solo la entrada).
   Escribe el servidor y el puerto que te han dado.
3. En «Usuario» escribe tu correo corporativo y en «Contraseña», tu contraseña de amaSón.
4. Servidor de **salida (SMTP)**:
   - Si eres de **administración**, superadministración o **jefe de departamento**, configúralo con el mismo servidor,
     el puerto que te den (en el equipo de pruebas, 1587), tu correo y tu contraseña de amaSón.
     Lo que envíes aparece en «Enviados» de amaSón y se aplican las mismas normas que en la
     aplicación (por ejemplo, a quién puedes escribir de fuera).
   - Si no, déjalo sin configurar: los correos se escriben desde la aplicación de amaSón.
5. Con IMAP verás las carpetas Entrada, Enviados, Borradores, Archivo, Spam y Papelera. Puedes
   marcar como leído o destacado y arrastrar correos entre Entrada, Archivo, Spam y Papelera.

## Qué puede salir mal

| Lo que ves | Qué significa | Qué hacer |
|---|---|---|
| «Usuario o contraseña incorrectos» | Contraseña mal escrita o contraseña inicial sin cambiar | Entra en la aplicación y cambia la contraseña; si sigue fallando, avisa al administrador |
| «Se necesita una conexión cifrada» | Te conectas desde otro equipo sin SSL/TLS | Activa SSL/TLS o STARTTLS en la cuenta |
| «Tu cuenta no puede enviar desde un programa de correo» | Solo administración y los jefes de departamento envían desde el programa | Escribe el correo en la aplicación |
| «No se admite copia oculta (CCO)» | amaSón no guarda copias ocultas | Pon a esa persona en Para o en CC, o envíale otro correo |
| «No puedes escribir a alguno de los destinatarios» | Es alguien de fuera que no es colaborador ni contacto de confianza | Pide que lo den de alta como colaborador o contacto |
| No ves el buzón de tu departamento | Por ahora solo se ofrece tu buzón personal | Usa la aplicación para el buzón del departamento |

## Preguntas frecuentes

**¿Si borro un correo desde el programa, se pierde?** No. Va a la papelera de amaSón, y la
papelera no se vacía desde el programa.

**¿Puedo copiar correos de otra cuenta a amaSón?** No: el programa no deja subir ni copiar correos
a las carpetas de amaSón.
