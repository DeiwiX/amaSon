# ADR-0016 · Servidor en la red local, sin servicios en la nube

**Estado:** Aceptado como **[PROVISIONAL]** (16 dic 2026), por PI-72 (plataformas). Recoge RNF-18,
requisito del cliente que trasladó el Product Owner el 16 dic 2026, y resuelve PI-117. Sustituye
el punto 3 de ADR-0014 (túnel de Cloudflare y gist) y amplía ADR-0013 (protocolos de red). El
arranque con `arrancar-servidor.bat` y `arrancar-conectado.ps1` lo sustituye ADR-0021.

## Contexto

El cliente exige que la aplicación sea de uso interno: SFTP obligatorio con un servidor propio en
marcha, sin nube, y correo interno sin servicios externos ni de pago (RNF-18). La única conexión a
Internet que se mantiene es la de la base de datos MariaDB proporcionada.

Hasta ese día:

- Las aplicaciones conectadas llegaban al servidor del equipo del Product Owner por un túnel rápido
  de Cloudflare, cuya dirección se publicaba en un gist secreto de GitHub (ADR-0014).
- El SFTP (`crates/sftp`) y los servidores POP3/IMAP/SMTP de los programas de correo
  (`crates/pop3imap`) solo escuchaban en `127.0.0.1`.
- El correo con el exterior se había probado con una cuenta de Gmail (`despliegue/correo-exterior-gmail.md`).

No se puede tocar el router de la red, así que no hay acceso desde fuera: el uso queda dentro de la
red local, que es lo que pide el cliente.

## Decisión

1. **Todo escucha en la red local.** `despliegue/arrancar-conectado.ps1` (el `.bat` de doble clic
   no cambia) pone en `backend/.env` la API en `0.0.0.0:8080`, el SFTP en `0.0.0.0:2222` y POP3,
   IMAP y SMTP de envío en `0.0.0.0:1100`, `1430` y `1587`. Solo toca lo que esté en `127.0.0.1` o
   falte. Por defecto el servidor sigue escuchando solo en `127.0.0.1`: nadie lo expone sin querer.
2. **Cortafuegos solo para la red local.** El script crea una vez, con permiso de administrador, la
   regla de entrada «amaSon (red local)» de Windows para esos puertos con `RemoteAddress
   LocalSubnet`: los equipos de otras redes no llegan aunque la regla valga para cualquier perfil.
3. **Sin túnel ni gist.** El script ya no descarga `cloudflared` ni usa el token de GitHub. Escribe
   en `frontend/public/conexion.local.json` (fuera del repositorio) el nombre y las IP del equipo:
   `{"servidores": ["http://equipo:8080", "http://192.168.1.20:8080"]}`. La aplicación conectada
   prueba, en orden, la dirección escrita a mano en la pantalla «Servidor», las del fichero, la
   última que funcionó y `127.0.0.1:8080`, y se queda con la primera que responde a
   `GET /api/v1/salud`. Siguen la sesión por token y el CORS sin credenciales de ADR-0014.
4. **Correo interno cifrado con certificado propio.** Los servidores de correo solo aceptan la
   contraseña por conexión cifrada fuera del propio equipo (RNF-05). Si `AMASON_BUZON_CERTIFICADO` y
   `AMASON_BUZON_CLAVE_TLS` apuntan a ficheros que no existen, el servidor crea un certificado
   autofirmado con el nombre y la IP del equipo (`rcgen`, sobre `ring`, que ya estaba) y cada
   programa de correo lo acepta una vez. Sin autoridades de fuera. El correo entre trabajadores
   no sale del servidor. El correo con el exterior sigue por la cuenta gratuita de Gmail
   (`despliegue/correo-exterior-gmail.md`): el Product Owner decidió mantenerla el 16 dic 2026, aunque sea
   un servicio externo, solo con quien esté dado de alta (decisión cerrada en ADR-0017, PI-86). Si el cliente no la acepta, basta con
   quitar `AMASON_CORREO_CUENTA`, `AMASON_SMTP_*` y `AMASON_IMAP_*` del `.env`.
5. **SFTP integrado y sin FTP** (PI-117). El SFTP ya iba cifrado con su clave de host; no se
   ofrece FTP ni FTPS.
6. **Android permite HTTP** solo en los ejecutables conectados (`usesCleartextTraffic`), y la CSP
   de `tauri.conectado.conf.json` deja conectar por `http:` a cualquier dirección: la CSP no sabe
   limitar a rangos privados.
7. **La app encuentra el servidor en cualquier red** (16 dic 2026). La red del instituto no deja
   que los equipos se vean, así que se usa el punto de acceso de un móvil, con otro de reserva; la
   IP del servidor cambia con cada red. Por eso: `conexion.local.json` lleva también
   `http://NOMBRE.local:8080` (Windows lo anuncia por mDNS; lo resuelven Windows, macOS e iOS) y, si
   nada responde, la app de escritorio y la de Android recorren su propia subred /24 en el puerto
   del servidor (32 a la vez, 1,2 s cada una; unos 10 s como mucho) y se quedan con la primera que
   responde a `GET /api/v1/salud`. La IP propia la da la orden nativa `direcciones_locales` de
   Tauri, sin dependencias nuevas. La web no puede saber su IP: allí queda la dirección a mano. Con
   `AMASON_REDES_WIFI` el script deja las wifi del servidor por orden de preferencia y en conexión
   automática (`netsh wlan`). Los demás aparatos tienen que estar en la misma red que el servidor.

## Alternativas descartadas

- **Tailscale, playit.gg, túneles de Cloudflare con dominio u Oracle Cloud:** son servicios en la
  nube; además playit.gg pide pago para TCP genérico y el túnel con nombre, un dominio.
- **WireGuard propio o abrir puertos en el router:** sin acceso al router no es posible.
- **Un servidor FTP aparte (FileZilla Server, SFTPGo):** duplica cuentas, permisos y auditoría
  (RF-141, RF-106) y ADR-0013 ya lo descartó.
- **HTTPS también para la aplicación con certificado propio:** obliga a instalar el certificado en
  cada equipo y móvil; queda como siguiente paso si se exige (§10).

## Consecuencias

- **[PROVISIONAL]** La aplicación va por HTTP dentro de la red local: la contraseña de inicio de
  sesión cruza la red sin cifrar, frente a RNF-05. El SFTP y el correo sí van cifrados. Señalado en
  §10 de los requisitos.
- Sin túnel, el límite de intentos y la auditoría ven la IP real de cada equipo (desaparece el
  problema de ADR-0014 de que todo llegaba desde `127.0.0.1`).
- Si la IP del equipo del servidor cambia, las aplicaciones la encuentran por el nombre del equipo
  (si la red lo resuelve), por la escrita a mano o al compilarlas otra vez. Si la red no deja que
  los equipos se vean entre sí, el equipo del servidor puede crear su propia wifi con la «Zona con
  cobertura inalámbrica móvil» de Windows.
- Hay que recompilar los ejecutables conectados para que dejen de buscar el gist; mientras tanto
  funcionan escribiendo la dirección en la pantalla «Servidor». El gist secreto ya no se usa y lo
  puede borrar su dueño.
- Fuera de la red local la aplicación conectada no funciona: es lo que pide el cliente.
