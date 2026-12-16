# ADR-0013 · Protocolos de red

**Estado:** Aceptado (14 dic 2026). Recoge RNF-17 y RF-141; el uso de Telnet y SSH lo aceptó el
Product Owner el 14 dic 2026 (PI-118). La modalidad de SFTP (PI-117) y el uso solo en la red local, sin
servicios en la nube, los fija ADR-0016 (16 dic 2026, RNF-18). Amplía ADR-0003, ADR-0008 y ADR-0010.

## Contexto

El 14 dic 2026 el Product Owner pide que la aplicación dé un uso real a los protocolos de red de la
asignatura (HTTP/HTTPS, WebSocket, SMTP, POP3/IMAP, FTP/SFTP, SSH y Telnet), todos salvo DNS, y que
los documentos se suban y bajen por FTP/SFTP (RNF-17, RF-141). Hasta ese día solo se usaba HTTP:
los avisos preguntaban al servidor cada pocos segundos, el correo era interno y simulado (PI-86) y
los documentos iban por la API REST.

Restricciones que siguen vigentes: RNF-05 (proteger datos y aplicar permisos), RNF-03 (portátiles
de gama media-baja), RNF-01 (usuarios acostumbrados a Excel) y RNF-08 (no perder documentos).

## Decisión

Cada protocolo tiene un uso concreto y una sola puerta de entrada a las reglas de negocio: los casos
de uso de los módulos. Ningún protocolo nuevo se salta los permisos (RF-16) ni la auditoría
(RF-106).

| Protocolo | Uso en amaSón | Dónde | Cifrado |
|-----------|---------------|-------|---------|
| HTTP/HTTPS | API REST de todas las aplicaciones (ADR-0003, ADR-0010) | `crates/api` | HTTPS fuera del equipo de desarrollo |
| WebSocket | Avisos y seguimiento en tiempo real (RNF-12), canal `/api/v1/eventos` (ADR-0010) | `crates/api`, módulo `notif` | Sobre HTTPS (`wss://`) |
| SMTP | Envío de correo al exterior (módulo `correo`, cliente) y envío desde el programa de correo de administración (`crates/pop3imap`, servidor de envío) (RF-93) | módulo `correo`, `crates/pop3imap` | STARTTLS o TLS fuera del equipo de desarrollo |
| POP3/IMAP | Recepción del correo de fuera (módulo `correo`, cliente) y consulta del buzón con un programa de correo (`crates/pop3imap`, servidor) (RF-93) | módulo `correo`, `crates/pop3imap` | TLS fuera del equipo de desarrollo |
| SFTP | Subir y bajar documentos con un cliente SFTP (RF-141, PI-117) | `crates/sftp`, sobre los casos de uso de `docs` | Siempre (va sobre SSH) |
| FTP | No se ofrece sin cifrar: enviaría la contraseña en claro. Si se pide, solo FTPS | — | — |
| SSH | Transporte de SFTP y administración del servidor con claves (PI-118) | `crates/sftp`; sistema operativo | Siempre |
| Telnet | Consola de diagnóstico de solo lectura (PI-118) | `crates/servidor/src/consola.rs` | No cifra: solo escucha en 127.0.0.1 o ::1 |
| DNS | No forma parte de la aplicación (lo resuelve el sistema operativo) | — | — |

Reglas comunes:

- **Un solo sistema de cuentas.** SFTP y el correo usan la cuenta corporativa (RF-94) y el mismo
  bloqueo por intentos fallidos que la API (ADR-0009).
- **Sin contraseñas en claro fuera del equipo.** Lo que no cifra (Telnet, SMTP/POP3/IMAP sin TLS en
  desarrollo) solo escucha en el propio equipo o no lleva credenciales.
- **Todo apagable por configuración** (`AMASON_*`), para que un portátil modesto solo arranque lo que
  usa (RNF-03). Los servicios nuevos van en el mismo proceso que la API, sin contenedores extra
  salvo los de pruebas que ya había (Mailpit).
- **Telnet acotado.** La consola está desactivada por defecto (`AMASON_CONSOLA_TELNET`), rechaza en
  la configuración cualquier dirección que no sea del propio equipo, no pide contraseñas, no muestra
  datos personales ni de negocio (versión, entorno, módulos activos, tiempo en marcha y si la base
  de datos responde), ninguna orden cambia nada y limita conexiones, longitud de línea e inactividad.
- **La aplicación sigue siendo la vía principal.** Quien no use un cliente SFTP o de correo hace lo
  mismo desde las pantallas (RNF-01).

## Alternativas

- **Telnet como consola de administración con órdenes que cambian datos:** descartada; Telnet no
  cifra y obligaría a enviar una contraseña en claro (RNF-05).
- **Telnet abierto a la red local:** descartado por lo mismo; la consola solo escucha en el propio
  equipo.
- **SSH con un intérprete de órdenes propio para administrar la aplicación:** posible más adelante
  sobre el mismo servidor SSH de SFTP; de momento SSH se usa para SFTP y para administrar el
  servidor con las herramientas del sistema.
- **FTP sin cifrar para los documentos:** descartado por RNF-05; SFTP cumple la petición.
- **Guardar los ficheros en un servidor SFTP externo en lugar de ofrecer SFTP:** añade otro servicio
  que mantener (RNF-03) y no da al usuario la vía de subida y bajada que se pide.

## Consecuencias

- Choca con lo vigente y queda señalado en §10 de los requisitos: correo simulado (PI-86) frente a
  SMTP y POP3/IMAP reales, documentos solo por la API y en MinIO (D-08), protocolos sin cifrar
  frente a RNF-05 y más servicios en marcha frente a RNF-03.
- El almacenamiento de los ficheros (disco del servidor desde ADR-0020) no cambia: SFTP es otra puerta a los
  mismos casos de uso de `docs`.
- La implementación se reparte: WebSocket en `notif`, SMTP y POP3/IMAP en `correo` (el servidor POP3/IMAP
  para los programas de correo en `crates/pop3imap`), SFTP en `crates/sftp` y la consola Telnet en `servidor`.
- La consola no la usa ningún otro componente: si deja de hacer falta, se elimina sin tocar nada más.
