# Backend de amaSón

Servidor del ERP: un monolito modular en Rust (Axum + sqlx) sobre MariaDB. Las decisiones están en
[`docs/adr/`](../docs/adr/README.md) y los requisitos en
[`docs/requisitos/requisitos.md`](../docs/requisitos/requisitos.md).

Los listados paginados admiten `orden=campo,-otro` (ADR-0010, RF-114, RNF-01). Al añadir uno,
declara `orden: Option<String>` en la consulta OpenAPI con los campos admitidos y el orden por
defecto. Define en el repositorio la lista blanca `ORDEN_…` con `nucleo::orden::CampoOrden` y
valida la petición con `Orden::analizar` antes de acceder a la BD. Un valor no válido da 422 con
`campo: orden`. Pasa el `Orden` validado a la consulta y usa `Orden::sql` con el orden habitual
como desempate antes de `LIMIT/OFFSET`. Si el listado se pagina en memoria, aplica
`Orden::ordenar` sobre las filas en su orden habitual antes de seleccionar la página. Los
importes se ordenan por su columna en céntimos (ADR-0007).

Estado: **fase 1 en curso**. Hay cimientos (fase 0) y el módulo `ident` (identidad y acceso) con
sus tablas y sus casos de uso: inicio, renovación y cierre de sesión, bloqueo por intentos, alta,
listado, modificación, baja, reactivación y eliminación definitiva de usuarios, asignación de
roles con fecha de fin, creación de roles, concesión y retirada de permisos, contraseñas, permisos
por rol y departamento (ADR-0011) y los permisos vigentes de quien ha entrado en `GET /ident/sesion`, consulta y exportación de la auditoría (solo administración, con filtro por `tipo` y `resultado=fallido`; P-11 cambiada el 21 dic 2026) y parámetros del
sistema (`nucleo::parametros`), todo con auditoría. Una cuenta solo puede estar abierta en un equipo a la vez (RF-151): el
segundo inicio de sesión responde 409 `sesion_en_uso` mientras la otra sesión se haya usado en los últimos
`ident.sesion_minutos_inactividad` minutos (5 por defecto; las más viejas se cierran y se entra). La regla la enciende el
servidor al arrancar (`ident::servicio::encender_sesion_unica`), se apaga con el parámetro `ident.sesion_unica` y no
afecta a SFTP, POP3, IMAP ni SMTP (`iniciar_sesion_protocolo`); las pruebas trabajan sin ella salvo `qa_sesion_unica_real.rs`.
«Mantener la sesión iniciada» (RF-152): `POST /ident/sesion` admite `mantener` (en web, sin él la cookie no lleva
`Max-Age` y dura 8 h; con él, 30 días) y `equipo` (identificador al azar del equipo; se guarda su huella en
`ident_sesion.equipo_hash` y, al volver a entrar desde el mismo equipo, la sesión anterior se sustituye en vez de dar 409).
Ojo con `tools/poblar_modulos.py` y `tools/qa_rendimiento.py`: si la cuenta que usan está abierta en la app, reciben 409. Las lecturas denegadas (403) de cualquier módulo las apunta la capa
`crates/api/src/denegados.rs` **[PROPUESTA]**. Sus rutas HTTP
(`/api/v1/ident/...`, en `crates/api/src/ident.rs` y `crates/api/src/ident/`) son una propuesta pendiente de acordar con API y
frontend (ADR-0010); el contrato está en `openapi/openapi.json`. Las tablas salen del modelo de datos
de referencia ([`docs/bd/modelo`](../docs/bd/modelo)): el esquema se cambia primero allí y después
se añade una migración.

Los **textos e imágenes de la aplicación** (RF-139, RF-140, RN-27; ADR-0012) están en tablas del
núcleo (`nucleo_contenido_*`, lógica en `crates/nucleo/src/contenidos.rs`). La lectura es pública
(`GET /api/v1/contenidos`, con `ETag`, y `GET /api/v1/contenidos/imagenes/{clave}`); la gestión
(listados del editor, cambios con control de versión, historial y restauración, todo auditado) la
decide `ident::contenidos` con el permiso `ident.contenidos_gestionar`. Cada módulo siembra en sus
migraciones los textos de sus pantallas; resumen de las rutas para el frontend en
[`frontend/docs/INTEGRACION.md`](../frontend/docs/INTEGRACION.md), §7.

El módulo `docs` (gestión documental: RF-02, RF-102, RF-103, RF-106) tiene sus casos de uso en
`/api/v1/docs/...`: carpetas con privilegios por rama para usuarios y roles (oculto, leer,
escribir, gestionar; se heredan y manda la asignación más cercana; quien no tiene ninguno no ve la
rama; `/api/v1/docs/carpetas/{id}/privilegios`; RF-149, ADR-0024, sustituye P-16), documentos de cualquier formato con versiones, propiedades libres y vínculos con registros
de otros módulos, búsqueda combinando esos filtros, descarga con comprobación de huella, papelera de
7 días (`docs.papelera_dias`, PI-93) y eliminación definitiva manual (P-08, RN-18): la papelera se
vacía a mano con `POST /api/v1/docs/papelera/vaciar`, nada se borra solo (decisión del 16 dic 2026). Los ficheros se
suben tal cual en el cuerpo de la petición (hasta 100 MiB) y se guardan en el directorio
`AMASON_DOCS_DIRECTORIO` (por defecto `datos/documentos`) del disco del servidor, sin MinIO
(decisión del 16 dic 2026, ADR-0020); la copia diaria debe incluir ese directorio (PI-74, RNF-08). Otros módulos guardan y leen sus ficheros (los adjuntos del correo) con `docs::interfaz`. Cada cliente tiene su zona de documentos (RF-150, RN-28): la gente de amaSón la abre con `POST /api/v1/docs/clientes/{id}/zona` y el cliente usa `/api/v1/docs/mi-zona` (permiso `docs.mi_zona_usar`): sube a la parte pública, ve solo lo suyo y lo cambia o lo borra durante 30 minutos; esas rutas solo están si `terceros` está activo.

**Acceso SFTP a los documentos** (`crates/sftp`, RF-141, PI-117, ADR-0013). Cuando `docs`
está activo, `amason` abre también un servidor SSH que solo ofrece SFTP, en
`AMASON_SFTP_DIRECCION` (por defecto `127.0.0.1:2222`; `0.0.0.0:2222` en la red local, ADR-0016; `no` lo apaga). Se entra con el correo
corporativo y la contraseña de la aplicación (sesión de tipo aplicación, con el mismo bloqueo por
intentos fallidos; con la contraseña inicial sin cambiar no se entra) y se ve un árbol
`/<DEPARTAMENTO>/<carpeta>/.../<documento>` con solo lo que dejan ver sus privilegios (RF-149); las carpetas de primer
nivel sin departamento, como «Clientes y empresas» (RF-150), salen en `/` junto a los departamentos. Cada operación
pasa por los casos de uso de `docs`, así que los permisos, los sensibles y la auditoría son los
mismos que en la API: subir un fichero con un nombre que ya existe crea una versión nueva, borrar
manda a la papelera y `mkdir` directamente bajo un departamento crea una carpeta raíz suya (solo la administración).
Con «escribir» no se renombra ni se borra lo ajeno (solo el propietario, quien gestiona la carpeta o la administración;
el `uid` del fichero es el del propietario). Además de lo que apunta `docs`, el SFTP deja en la auditoría (módulo `sftp`)
cada subida, descarga, carpeta nueva, renombrado y borrado con su ruta y su resultado, y la entrada y la salida con
`canal: sftp` (hoja del cliente, 21 dic 2026). No hay
FTP sin cifrar (la contraseña viajaría en claro). La clave de host se genera la primera vez en
`AMASON_SFTP_CLAVE_HOST` (por defecto `datos/sftp_clave_host`, fuera del repositorio). Para
probarlo: `sftp -P 2222 correo@amason.example@127.0.0.1` o FileZilla/WinSCP con protocolo SFTP.

**Consola Telnet de diagnóstico** (RNF-17, PI-118, ADR-0013). Con
`AMASON_CONSOLA_TELNET=127.0.0.1:2323`, `amason servir` abre una consola de solo lectura a la que se
entra con `telnet 127.0.0.1 2323` desde el mismo equipo: órdenes `estado`, `modulos`, `bd` (si la
base de datos responde), `ayuda` y `salir`. Está desactivada por defecto, solo admite direcciones
del propio equipo porque Telnet no cifra, no pide contraseñas, no muestra datos personales ni de
negocio y ninguna orden cambia nada. El código está en `crates/servidor/src/consola.rs`.

**CORS para las aplicaciones conectadas** (ADR-0014, **[PROVISIONAL]** por PI-72). Los ejecutables
conectados (Tauri y el ejecutable web) llaman a la API desde otro origen y se identifican con
`Authorization: Bearer`. El servidor les permite el CORS **sin credenciales** (la cookie nunca viaja
desde otro origen) y solo a la lista de `AMASON_CORS_ORIGENES`; por defecto, `tauri://localhost`,
`http(s)://tauri.localhost` y `http://127.0.0.1:4300`–`4320` (y `localhost`). `no` lo apaga; `*` no
se admite. Para usar el servidor en la red local, sin servicios en la nube (RNF-18, ADR-0016), y que
las aplicaciones lo encuentren solas, el instalador de escritorio lleva el servidor y lo arranca en el equipo marcado como servidor (ADR-0021, ver `frontend/README.md`). El código está en
`crates/api/src/cors.rs`.

**La web, servida por el propio servidor** (ADR-0026, **[PROVISIONAL]** por PI-72). Fuera de
`/api`, el servidor sirve la web publicada en la carpeta `web/` del directorio de actualizaciones
(`crates/api/src/web.rs`): solo `GET`/`HEAD`, las rutas de Angular devuelven `index.html`, nada sale
de esa carpeta y `/api/...` sigue dando el 404 de la API. Sin web publicada, todo es 404 como antes.
La publica `npm run ejecutables` junto al instalador de escritorio.

**Versión nueva de la app de escritorio** (ADR-0019, **[PROVISIONAL]** por PI-72). El servidor
reparte la última versión publicada del instalador de escritorio: `GET /api/v1/app/escritorio` (en el
formato del actualizador de Tauri 2; 204 si no hay ninguna) y `GET /api/v1/app/escritorio/instalador`.
Sin sesión y sin reglas de negocio. Los ficheros están en `AMASON_ACTUALIZACIONES_DIRECTORIO`
(`datos/actualizaciones`, fuera del repositorio), que rellena `frontend/scripts/ejecutables.ps1`
(`npm run ejecutables -- escritorio` en el equipo del servidor). La app comprueba la firma antes de instalar. El
código está en `crates/api/src/actualizaciones.rs`.

El módulo `terceros` (clientes, proveedores y solicitudes de colaboración) tiene las fichas de
clientes y de proveedores (alta, consulta, modificación, baja y reactivación, en
`/api/v1/terceros/clientes` y `/api/v1/terceros/proveedores`). Se activan con
`AMASON_MODULOS=ident,docs,terceros`.

El módulo `correo` (correo corporativo y mensajería interna, RF-95 y RF-100) da a cada trabajador
su buzón: enviar a otros trabajadores y a colaboradores validados, carpetas de entrada, enviados,
borradores, archivo, spam y papelera con sus totales, leído, destacado y conversaciones, en
`/api/v1/correo/...`. Depende de `puntos` (puntos de recogida). El correo de fuera entra por la ruta pública
`POST /api/v1/correo/entrada` o por POP3 (ver más abajo): el de un colaborador validado se entrega y el de un remitente no
registrado abre una solicitud de colaboración (RF-98), que administración y los jefes consultan,
responden, aceptan o rechazan en `/api/v1/terceros/solicitudes`. Los clientes no se registran
ellos mismos (PI-68, 17 dic 2026): piden el alta sin sesión en
`POST /api/v1/terceros/solicitudes/alta-cliente` (con límite por IP y la contraseña que eligen,
guardada solo como hash hasta resolverla) y `POST /api/v1/terceros/solicitudes/{id}/aprobar-alta`
crea su ficha de cliente y su cuenta `CLIENTE` ya vinculadas. Antes pasa el filtro de spam
(RF-99, `modulos/correo/src/filtro.rs`): reglas que gestiona administración en
`/api/v1/correo/reglas` y una puntuación **[PROVISIONAL]** con umbral en el parámetro
`correo.umbral_spam`; el spam de un colaborador va a su carpeta de spam y el de un desconocido no
abre solicitud. El buzón personal se crea la primera vez que hace falta (RF-95) o, desde la hoja
del cliente (21 dic 2026), lo crea administración (`correo.cuentas_gestionar`) al dar de alta la
cuenta (`crear_buzon` en `POST /api/v1/ident/usuarios`) o después con
`POST /api/v1/correo/buzones/personales`; un buzón vacío no impide eliminar la cuenta. Los buzones
de departamento (RF-93) los crea administración en `/api/v1/correo/buzones` y los usan los trabajadores del departamento con el parámetro `buzon`
(o `desde` al escribir). Los adjuntos se suben a un borrador
(`POST /api/v1/correo/borradores/{id}/adjuntos`) y se guardan en la gestión documental
(`correo_adjunto` → `docs_documento`); hasta 20 por correo y 25 MB en total
(PI-88, validado por el Product Owner el 16 dic 2026). Se activan con
`AMASON_MODULOS=ident,docs,terceros,puntos,correo`.

**Correo con el exterior por SMTP, POP3 e IMAP** (`modulos/correo/src/salida.rs`, `entrada.rs`,
`pop3.rs` e `imap.rs`). Lo pidió el usuario el 14 dic 2026 y el Product Owner decidió el 16 dic
2026 que el correo debe poder hablar con el exterior (PI-86, RNF-18). Es opcional: sin configurar,
el correo de fuera se simula con el formulario público.

- *Salida (SMTP).* Lo que se escribe a un colaborador validado o a un contacto de confianza deja
  una fila en la cola `correo_salida` en la misma transacción del envío. El servidor la vacía cada
  `AMASON_CORREO_INTERVALO` segundos (30 por defecto): arma el correo estándar (MIME, con los
  adjuntos y el mismo `Message-ID` que en amaSón) y lo entrega a `AMASON_SMTP_SERVIDOR`. El sobre
  solo lleva las direcciones de fuera; a los trabajadores se les entrega por el SMTP propio (ver
  más abajo). Si falla se
  reintenta con espera creciente (1, 2, 4… minutos, hasta una hora; 10 intentos
  **[PROVISIONAL]**); una respuesta 5xx lo deja en `error`. La copia de «enviados» trae
  `envio_externo` (`pendiente`, `enviado` o `error`).
- *Entrada (POP3 o IMAP).* Con `AMASON_POP3_SERVIDOR` o `AMASON_IMAP_SERVIDOR` (o los dos), el
  servidor lee esa cuenta cada intervalo (en IMAP, la carpeta `AMASON_IMAP_CARPETA`, `INBOX` por
  defecto) y cada correo dirigido a un trabajador o a un buzón de departamento pasa por la misma
  entrada que el formulario público: filtro de spam y reglas, buzón del trabajador si es de un
  colaborador y cola de solicitudes si es de un desconocido. Si responde a un correo enviado desde
  amaSón entra en su conversación; si llega dos veces no se repite. Lo recogido se borra del
  servidor; lo que no es para amaSón, lo enviado por el propio amaSón (`Message-ID` `…@amason>`) y
  lo ilegible se deja allí. Máximo 30 MB por correo.
- *Adjuntos de fuera.* Los de un colaborador validado se guardan en la gestión documental como los
  de un borrador (hasta 20 y 25 MB en total, PI-88; lo que sobra se avisa en el
  texto). Los de un remitente desconocido no se guardan mientras no se valide:
  la solicitud lleva un aviso de cuántos traía (RNF-05, no meter ficheros de cualquiera).
- *Servidores.* `AMASON_SMTP_*`, `AMASON_POP3_*` y `AMASON_IMAP_*`: `SERVIDOR`, `PUERTO`, `SEGURIDAD`
  (`ninguna`, `starttls` o `tls`), `USUARIO` y `CLAVE` (ver `despliegue/.env.example`). Sin
  cifrar (`ninguna`) solo se admite un servidor del propio equipo: la configuración lo rechaza si
  no (RNF-17, ADR-0013). En local,
  Mailpit (`docker compose`) hace de los dos: SMTP en el 1025, POP3 en el 1110 y bandeja web en
  http://localhost:8025, donde se ve lo que sale y desde donde se puede simular lo que entra
  enviándole un correo por SMTP a una dirección de amaSón. `cargo run -p servidor -- correo` hace
  una pasada y termina, para probar la configuración.
- *Una sola cuenta real* (`modulos/correo/src/publica.rs`, 15 dic 2026; se mantiene por decisión
  del 16 dic 2026, PI-86). Sin dominio propio, con `AMASON_CORREO_CUENTA` (por ejemplo una cuenta de Gmail) cada
  buzón tiene una dirección pública `cuenta+etiqueta@…`, donde la etiqueta es lo que va antes de
  la arroba en su dirección interna (`ana.lopez@amason.example` → `cuenta+ana.lopez@gmail.com`).
  Lo que sale va «De:» la cuenta con el nombre de quien escribe y «Responder a:» su dirección
  pública; lo que entra se reparte por la etiqueta. `AMASON_CORREO_GENERAL` (opcional) recibe lo
  que llega a la cuenta sin «+». `GET /correo/buzon` devuelve la dirección pública en
  `direccion_externa`. Guía para ponerlo en marcha con Gmail: `despliegue/correo-exterior-gmail.md`. Con un
  dominio propio que reenvíe todo a la cuenta no hace falta: basta con que los nombres de acceso
  sean de ese dominio; la entrada también mira `X-Forwarded-For` y `Envelope-To`.
- *Rangos superiores* (15 dic 2026, pedido del usuario). El correo de un remitente no registrado
  abre la solicitud (RF-98) y además deja una copia en la bandeja de entrada de quien tiene
  `terceros.solicitudes_ver` (administración y jefes) y de los superadministradores
  (**[PROPUESTA]**: en `notif` no reciben avisos de grupo), con «[Solicitud nº N]» en el asunto.
  Lo mismo, con «[Sin destinatario]», el de un colaborador que no va a ningún buzón y el que llega
  a la cuenta pública con una etiqueta que no es de nadie. `AMASON_IMAP_CARPETA` admite varias
  carpetas separadas por comas (con Gmail, `INBOX,[Gmail]/Spam`).
- *Filtro (RF-99, PI-88, validado el 16 dic 2026).* Puntuación al estilo de Gmail con umbral 4
  (parámetro `correo.umbral_spam`) y reglas de `/api/v1/correo/reglas`. El spam de un desconocido
  y el correo de un remitente automático (`no-reply@`, `noreply@`, `do-not-reply@`,
  `mailer-daemon@`, `postmaster@`, `bounce…@`) que no es colaborador se descartan sin abrir
  solicitud; solo queda un apunte en la auditoría, sin el texto.

**El correo entre trabajadores viaja por SMTP** (`modulos/correo/src/interna.rs`, ADR-0017, decisión del
Product Owner del 16 dic 2026, RNF-17, RNF-18). Al enviar desde la aplicación (o al enviar un
borrador), la copia de «enviados» se guarda al momento y los destinatarios de dentro quedan en la
cola `correo_entrega` (migración `20261216120000`). Enseguida, y cada 30 segundos lo que quede,
el servidor arma el correo estándar y lo entrega por un socket SMTP a su propio SMTP
(`AMASON_BUZON_SMTP`), entrando con la cuenta de servicio `amason-entrega-interna`, cuya clave se
genera en cada arranque, solo vive en memoria y solo se admite desde 127.0.0.1 o ::1. Al recibirlo
(`DATA`), el SMTP deja la copia en el buzón de cada destinatario y marca la entrega como hecha.
Los adjuntos viajan en el correo, pero cada copia enlaza el mismo documento (no se guardan dos
veces). Si el SMTP no responde, el correo espera en la cola y se reintenta (RNF-08); una entrega
repetida no duplica copias. Con `AMASON_BUZON_SMTP=no` el servidor lo avisa en el registro y deja
las copias directamente en los buzones. Lo que llega desde un programa de correo ya viene por SMTP
y se entrega al recibirlo. Prueba: `crates/api/tests/correo_entrega_smtp_real.rs`.

**Usar el buzón con un programa de correo (POP3, IMAP y SMTP de envío)** (`crates/pop3imap`,
RNF-17). El servidor abre un servidor POP3 (`AMASON_BUZON_POP3`, `127.0.0.1:1100` por defecto),
uno IMAP (`AMASON_BUZON_IMAP`, `127.0.0.1:1430`) y uno SMTP de envío (`AMASON_BUZON_SMTP`,
`127.0.0.1:1587`); `no` los apaga. Se entra con el correo y la contraseña de
amaSón (la misma sesión que la web, con el permiso `correo.mi_buzon_usar`; quien debe cambiar la
contraseña no entra). Con `AMASON_BUZON_CERTIFICADO` y `AMASON_BUZON_CLAVE_TLS` (PEM) se ofrecen
STLS/STARTTLS y, si se configuran, POP3S, IMAPS y SMTPS con TLS directo (`AMASON_BUZON_POP3S`,
`AMASON_BUZON_IMAPS`, `AMASON_BUZON_SMTPS`). Sin certificado solo se admite escuchar en el propio equipo, y la contraseña
nunca se acepta en claro desde otra máquina (RNF-05, ADR-0013).
- IMAP muestra Entrada, Enviados, Borradores, Archivo, Spam y Papelera; marcar leído o destacado y
  mover entre carpetas se guarda en amaSón. Borrar manda a la papelera; la papelera del correo no
  se vacía desde el programa (RNF-08).
- POP3 da la entrada; `DELE` la manda a la papelera al salir.
- *Enviar desde el programa* (`smtp.rs`): solo con el permiso `correo.programa_enviar`
  (administración, superadministración y jefes de departamento, pedido del usuario el 14 dic 2026); los demás escriben
  desde la aplicación. Se entra con `AUTH PLAIN` o `AUTH LOGIN`, solo se envía desde la propia
  dirección y valen las mismas reglas de destinatarios que en la aplicación (RF-95, RF-96): el
  correo queda en «enviados» y, si va fuera, sale por `AMASON_SMTP_*`. La copia que el programa
  guarda después en «Enviados» por IMAP no se duplica. No se admite copia oculta (CCO): se
  rechaza en lugar de enviarla como copia visible (validado el 16 dic 2026).
- Solo el buzón personal, los de departamento siguen en la web (validado el 16 dic 2026).
  **[PROPUESTA]** No se admiten
  `APPEND` (salvo esa copia en «Enviados») ni `COPY`. Los UID de IMAP salen de las columnas `correo_buzon.siguiente_uid` y
  `correo_mensaje.uid_imap` (migración `20261214200000`).
- Para probar: Thunderbird u otro programa con servidor `127.0.0.1`, puerto 1430 (IMAP) o 1100
  (POP3), y SMTP 1587 con contraseña normal, sin cifrar en local; o
  `curl imap://127.0.0.1:1430/INBOX -u correo:clave`.

**Límite de peticiones por IP** (`crates/api/src/limite.rs`, QA-01 y QA-02). El inicio de sesión
(`POST /api/v1/ident/sesion`, ADR-0009), la entrada pública de correo
(`POST /api/v1/correo/entrada`, RF-98 y RF-99), el seguimiento público de envíos
(`GET /api/v1/envios/seguimiento/{numero_pedido}`, RF-26 y PI-71) y las rutas del comprador en el
Marketplace (`/api/v1/marketplace/escaparate`, `mis-compras`, `compras` y la devolución, RF-142 a
RF-144) admiten un número máximo de peticiones por IP; al
pasarse responden `429` en formato de problema (`codigo` `demasiadas_peticiones`) con la cabecera
`Retry-After` en segundos. **[PROVISIONAL]** Ningún requisito fija las cifras; por defecto, 10
inicios de sesión por minuto, 5 correos por minuto y 30 por hora, 30 consultas del seguimiento
por minuto, 60 lecturas del Marketplace por minuto (escaparate, ficha de artículo y «Mis compras»,
con un mismo recuento), 10 compras o devoluciones del Marketplace por minuto y 60 por hora, y 60
avisos de claves que faltan (`POST /contenidos/fallos`, QA-60) por minuto. Se
cambian con `AMASON_LIMITE_SESION_MINUTO`, `AMASON_LIMITE_CORREO_ENTRADA_MINUTO`,
`AMASON_LIMITE_CORREO_ENTRADA_HORA`, `AMASON_LIMITE_SEGUIMIENTO_MINUTO`,
`AMASON_LIMITE_MARKETPLACE_MINUTO`, `AMASON_LIMITE_MARKETPLACE_COMPRAS_MINUTO`,
`AMASON_LIMITE_MARKETPLACE_COMPRAS_HORA` y `AMASON_LIMITE_CONTENIDOS_FALLOS_MINUTO` (`0` desactiva
esa regla). El aviso firmado de Logística
(`POST /marketplace/logistica/avisos`) no tiene límite de peticiones, pero su cuerpo no pasa de
64 KiB. Los contadores están en memoria: se reinician al reiniciar el servidor. La IP es la de la conexión (no se lee `X-Forwarded-For`), así
que detrás de un proxy inverso todos los clientes compartirían cupo: habrá que configurarlo cuando
se decida el despliegue. Las pruebas que montan el router sin servidor no tienen IP y comparten la
clave «desconocida»; las que entran muchas veces usan `router_con_limites` con
`LimitesPeticiones::sin_limite()`.

El módulo `notif` (avisos del propio ERP, PI-77) guarda los avisos que le dejan otros módulos con
`notif::interfaz` (a un usuario, a una dirección de quien no tiene cuenta o a quien tenga un
permiso sobre un departamento) dentro de su propia transacción, y cada usuario consulta, marca
como leídos y confirma los suyos en `/api/v1/notif/avisos` (permiso `notif.mis_avisos_ver`). Los
críticos que piden confirmación (cancelaciones y cambios de ruta, RF-55 y PI-107) no se marcan
con «leer todos» y su confirmación queda en la auditoría. El tiempo real (RNF-12) va por el canal
WebSocket `/api/v1/eventos` (ADR-0010): envía cada aviso nuevo y el resumen cuando cambia. Los
avisos llegan al momento si el módulo que los crea llama a `notif::interfaz::anunciar` después de
confirmar su transacción, y si no, en la comprobación del canal cada 5 segundos.
Los avisos a clientes y comercios dados de alta pueden ir también por correo real
(`NuevoAviso::tambien_por_correo()` o `con_adjunto(...)`; ADR-0025, PI-86 y RN-20, 17 dic 2026): se
guardan en la cola `notif_correo` dentro de la misma transacción y el servidor la vacía cada
`AMASON_CORREO_INTERVALO` segundos (y con `amason correo`) por el SMTP del correo con el exterior
(`AMASON_SMTP_*`, remitente `AMASON_CORREO_CUENTA`). Hoy lo usa `marketplace` para la confirmación de
compra con la factura en PDF y para los momentos clave del envío. A trabajadores y a direcciones sin
cuenta no se les escribe. Provisional: el saludo y el pie del correo, y los textos que pasa el
módulo que avisa, están en el código hasta que haya contenidos en la BD (RF-139).
Solo depende de `ident`: `AMASON_MODULOS=ident,notif`.

El módulo `puntos` (puntos físicos de recogida, RF-58) tiene sus casos de uso en
`/api/v1/puntos/...`: administración acepta la solicitud de un comercio y lo da de alta como punto
en la misma operación (RN-13), con su dirección, capacidad, días de custodia, comisión y horario
con turnos partidos (PI-41 a PI-47); logística lo consulta, lo modifica, lo activa o lo desactiva y
le vincula la cuenta del comercio; administración lo da de baja, lo reactiva o lo elimina (PI-98).
El comercio ve su punto en `GET /api/v1/puntos/mi-punto` (P-14) y cualquiera puede consultar los
puntos disponibles en la ruta pública `GET /api/v1/puntos/disponibles` (RF-63, **[PROPUESTA]**).
Los paquetes del punto (RF-64) los lleva `envios` (ver más abajo). La ficha trae los contadores del
punto (servicios, entregados y recogidos), que son columnas de `puntos_punto` que solo escriben
disparadores de `envios` y `reparto` (ADR-0027). `puntos::interfaz` da a otros
módulos el punto por código, por id o por la cuenta del comercio. Se activa con
`AMASON_MODULOS=ident,docs,terceros,puntos`.

El módulo `catalogo` (RF-05, RF-113, RF-114) lleva las fichas de artículos con su precio de venta,
su impuesto, su peso y medidas y su umbral de existencias bajas; los proveedores de cada artículo
con su precio de compra y el preferente (PI-99), y los tipos de impuesto (PI-104). Alta, consulta,
listado con filtros combinables, modificación (los cambios de precio quedan en la auditoría), baja,
reactivación y eliminación definitiva, en `/api/v1/catalogo/articulos` y
`/api/v1/catalogo/impuestos`. Ofrece a pedidos, almacén y compras su interfaz pública
(`catalogo::interfaz`), y `terceros` ofrece la suya (`terceros::interfaz`) para clientes,
proveedores y direcciones. Se activa con `AMASON_MODULOS=ident,docs,terceros,catalogo`.

El módulo `pedidos` (RF-18, RF-26, RF-70, RF-74, RN-22) lleva los pedidos comerciales: cliente,
canal (portal, teléfono, correo; PI-10), dirección de entrega y líneas con el precio y el impuesto
copiados del catálogo al pedir, con sus totales. Ventas los registra, modifica mientras están en
preparación, cambia de estado (PI-12, a mano mientras no lleguen `envios` y `reparto`), cancela,
reactiva y elimina (solo cancelados) en `/api/v1/pedidos/pedidos`; el cliente consulta los suyos
desde su panel en `/api/v1/pedidos/mis-pedidos`. Se activa con
`AMASON_MODULOS=ident,docs,terceros,catalogo,pedidos`.

El módulo `almacen` (RF-114, RF-117; PI-17 a PI-19, PI-22, PI-100) lleva los almacenes con su
dirección y sus ubicaciones, las existencias por artículo y almacén calculadas con los movimientos
(entrada, salida, ajuste, devolución, recuento y merma; solo se añaden, nunca se cambian, y las
existencias no quedan en negativo) y las alertas de existencias bajas con umbral por artículo o
general (`stock.minimo_defecto`, 50). Rutas en `/api/v1/almacen` (`almacenes`, `existencias`,
`movimientos`, `alertas`, `umbrales`). Compras, facturación y envíos registrarán sus movimientos
por `almacen::interfaz`. Se activa con `AMASON_MODULOS=ident,docs,terceros,catalogo,almacen`.

El módulo `compras` (HU-49; RF-113, RF-114, RN-22; PI-16, PI-97, PI-98, PI-99) lleva por ahora los
**pedidos de compra a mano**: un proveedor de alta, un almacén destino al que el proveedor manda la
mercancía y, si lo hay, el pedido de venta que lo origina (dropshipping, PI-99); sin él, es una
compra de existencias propias (PI-16). Cada línea copia el precio de compra de ese proveedor
(`catalogo::interfaz::condiciones_de_compra`) y el IVA del artículo, o lleva el precio acordado.
Código `COM-2026-000001`. Compras lo crea y lo modifica mientras es un borrador, lo marca como
enviado y confirmado a mano, lo cancela (la baja, PI-98) si no ha llegado nada y lo reactiva; su
jefe lo elimina (solo borradores o cancelados). Almacén y Contabilidad lo consultan. La
**recepción** (`POST /api/v1/compras/pedidos/{id}/recepciones`, con el número de albarán del
proveedor y lo que llega de cada línea) suma lo recibido, mete la mercancía en el almacén destino
con `almacen::interfaz::registrar_movimiento` y pasa el pedido a `recibido_parcial` o `recibido`,
todo en una transacción; no deja recibir más de lo pedido. El historial de recepciones son esas
entradas del almacén (`almacen::interfaz::entradas_de_compra`), sin tablas propias. La registra
Compras con `compras.pedidos_modificar` **[PROVISIONAL · D-01]**. Rutas en
`/api/v1/compras/pedidos`. Solo en euros **[PROVISIONAL · PI-113]** y sin artículos cuya mercancía
guarda el vendedor **[PROVISIONAL · PI-120]**. Las **facturas de proveedor**
(`/api/v1/compras/facturas`) las registra y corrige Contabilidad con `compras.facturas_gestionar`:
número del proveedor (único por proveedor), fechas, total y desglose de IVA por tipo, que tiene que
cuadrar con el total (±1 céntimo); si citan un pedido, devuelven la diferencia con lo recibido
valorado a precio de compra (PI-99). El PDF se sube antes a `docs` y se cita con `documento_id`. Los
**pagos** (`/facturas/{id}/pagos`, permisos sensibles `compras.pagos_*`, cada consulta queda en la
auditoría) no pueden superar el total; el estado de pago (`pendiente`, `parcial`, `pagada`,
`vencida`) se calcula. Ni facturas ni pagos se borran, y una factura con pagos ya no se corrige
**[PROVISIONAL · PI-112]**. `GET /api/v1/compras/iva?anio=&trimestre=` da el IVA soportado por tipo
(PI-101), complemento del repercutido de facturación. El **pedido de compra automático** (PI-99)
lee por `pedidos::interfaz::lineas_pendientes_de_servir` los pedidos de venta en preparación,
reparte por antigüedad lo que hay en el almacén destino sin reservar más lo que falta por recibir
de compras de existencias, y crea un borrador por pedido de venta y proveedor preferente con el
precio del catálogo; un pedido que ya tiene compra abierta de ese artículo no se repite. Avisa por
`notif` a quien tiene `compras.pedidos_crear` de cada borrador y, una vez por artículo, de los que
no tienen proveedor preferente. Lo lanza una tarea del servidor cada
`compras.reposicion_intervalo_min` minutos si `compras.reposicion_activa = si`, o
`POST /api/v1/compras/reposicion` («Revisar ahora»); el almacén destino es el de código
`compras.almacen_destino_defecto` o el primero de alta. Los borradores no se mandan al proveedor
**[PROVISIONAL · D-02]** y el cálculo es aproximado mientras no haya reservas de existencias
**[PROVISIONAL]**. `GET /api/v1/compras/margen?desde=&hasta=` da el margen venta − compra sin IVA
por pedido de venta (base de la venta por `pedidos::interfaz` menos lo pedido al proveedor a precio
de compra; pide `compras.pedidos_ver` y `compras.facturas_ver`) **[PROVISIONAL · PI-99]**, y
`GET /api/v1/compras/exportar/{facturas|pagos|iva}` baja para la gestoría un CSV que abre Excel
(UTF-8 con BOM, `;`, importes `1234,56`, fechas `dd/mm/aaaa`; exportar pagos queda en la auditoría)
**[PROVISIONAL · D-06]**. Se activa con
`AMASON_MODULOS=ident,docs,terceros,catalogo,almacen,pedidos,notif,compras`.

El módulo `envios` (HU-17, HU-20, RF-25, RF-26, RF-73, RF-75; **[PROPUESTA · RL2]**, provisional
por PI-112, PI-120 y PI-122) lleva por ahora las **órdenes de envío** que Logística recibe del
Marketplace: al confirmar una compra, `marketplace` llama a `envios::interfaz::crear_orden` en su
misma transacción y la orden nace `recibida`, con el origen de la mercancía, una copia de la
dirección de entrega y el plazo. **El origen decide el recorrido**: desde un almacén propio,
`recibida` → `en_preparacion` → `en_transito` → `en_reparto` → `entregada`; desde el vendedor,
`recibida` → `recogida_pendiente` → `recogida` → `en_transito` → `en_reparto` → `entregada`, con
dónde recoger (`envios_orden_recogida`: el domicilio del proveedor preferente, PI-119). Además
`incidencia` (nota obligatoria; desde ahí, vuelta a cualquier paso intermedio) y `cancelada`
mientras la mercancía no ha salido. Las **devoluciones** son órdenes de tipo `devolucion`
(`DEV-…`, `envios::interfaz::crear_devolucion`): se recogen donde se entregó y siguen `recibida` →
`recogida_pendiente` → `recogida` → `en_transito` → `en_centro` → `devuelta` (RN-07, RN-08), con el
envío de vuelta marcado como pagado sin cobro real (`pago_vuelta = simulado`, RN-03, RF-57, PI-112).
Logística las gestiona en `/api/v1/envios/ordenes` (filtro por tipo y estado, búsqueda, ficha con
`recogidas`, `siguientes`, `preparada_en` e historial, y `POST …/{id}/estado`); Almacén deja listos
los paquetes de una orden en preparación con `POST …/{id}/preparada` (RF-51, ADR-0023: la orden
sigue en preparación y, si el día ya está planificado, el servidor la mete en las rutas en marcha
al oír `envios.orden_preparada`), y el cliente cancela su propio envío, también en reparto, con
`POST /api/v1/envios/mis-envios/{pedido_id}/cancelacion` (`envios.mis_envios_cancelar_devolver`,
RF-74, origen `cliente` en el historial, **[PROVISIONAL · PI-112]**: sin coste ni reembolso
automático); cada cambio queda en el historial y
la auditoría y deja un aviso en `envios_aviso` (bandeja de salida) que el servidor manda por HTTP
firmado al Marketplace (ADR-0018, variables `AMASON_AVISOS_LOGISTICA_*`). `envios` ya no avisa al
comprador: lo hace el Marketplace. Cualquiera con el número de pedido ve la entrega en
`GET /api/v1/envios/seguimiento/{numero_pedido}` (sin sesión, con límite de peticiones y sin datos
personales). Permisos `envios.ordenes_ver` y `envios.ordenes_gestionar`. Cada orden tiene su
envío (`envios_envio`, código de seguimiento = número de la orden, PI-14) y sus paquetes
(`envios_paquete`, `ENV-…-1`, `-2`…): uno del tipo más pequeño que admite el peso o varios si pesa
más que el mayor (RN-01). El peso lo da el Marketplace con el de los artículos; sin él, cada unidad
pesa lo del parámetro `envios.peso_defecto_g` (1000). Envío y paquetes siguen a la orden en cada
cambio y cada paquete apunta su evento de trazabilidad (`envios_evento`, RF-25); el historial de la
orden guarda quién lo provocó (`origen`: panel, app del repartidor, sistema, punto de recogida o cliente). Una entrega se puede
cancelar también en tránsito o en reparto (RF-74, RN-10): queda en `envios_cancelacion` con
`durante_reparto`, y la API publica el suceso `envios.orden_cancelada` en el bus para que el
reparto anule la parada y avise al repartidor (RF-55). Para el reparto automático y el simulador
(ADR-0023), `envios::interfaz` ofrece `paquetes_listos`, `avanzar` (el mismo camino que el cambio
manual, sin comprobar permisos), `marcar_preparada`, `registrar_entrada_centro` y
`destino_de_orden`. **Tipos de paquete y tarifas por tramos (RF-23, RF-24, PI-15, rescatado de la
PR 100)**: `GET /api/v1/envios/tipos-paquete` es pública (para cotizar); con
`envios.tarifas_gestionar` (ámbito que cubra Logística) se dan de alta tipos
(`POST …/tipos-paquete`), se dan de baja con motivo y se reactivan (`…/{codigo}/baja`,
`…/{codigo}/reactivacion`, PI-98), y se mantienen los tramos (`GET`/`POST /api/v1/envios/tarifas`,
`POST …/tarifas/{id}/cierre`). Un tramo no se borra ni cambia de precio: se cierra y se da de alta
otro (RNF-08); los vigentes del mismo tipo y modalidad no se solapan en peso (409). Consultar los
tramos basta con tener el permiso con cualquier ámbito. Los precios de partida son ficticios y los
«extras» de PI-15 aún no tienen tabla (**[PROVISIONAL · PI-15]**).
**Envíos directos de particulares y empresas (RF-145, PI-124; [PROPUESTA · RL2], rescatado de la
PR 100)**: `POST /api/v1/envios/cotizacion` es pública (con el límite de peticiones del
seguimiento) y da precio y fecha estimada con el tramo vigente del tipo de paquete (días de
transporte por provincia **[PROVISIONAL · PI-31]**). Un cliente dado de alta con
`envios.mis_envios_contratar` (ámbito `propio`) contrata con `POST /api/v1/envios/directos`
(recogida en su dirección preferida si no da otra), los ve con `GET …/directos` y
`…/directos/{id}`, los paga con `POST …/{id}/pago` (pago ficticio) y los cancela con
`POST …/{id}/cancelacion` mientras no se hayan recogido. Es una orden de tipo `directo`, sin pedido
comercial (`pedido_id` nulo; el código de seguimiento es el número de la orden), con origen
`cliente` y el recorrido de recogida en el vendedor, así que reparto y simulador la tratan igual;
no sale en `ordenes_por_recoger` hasta que se paga (`pago_vuelta`). Logística la ve en
`/api/v1/envios/ordenes?tipo=directo`. Los cambios de estado no se avisan al Marketplace: el
cliente recibe un aviso de `notif` (y correo al salir a reparto, al entregarse, con incidencia o al
cancelarse), por lo que `envios` depende ahora también de `notif`. Las tarifas por tramo (y no el
peso real) fijan el precio; los extras de PI-15 siguen pendientes.
**API para empresas (RF-147; [PROPUESTA · RL2], [PROVISIONAL · PI-121, PI-123], rescatado de la
PR 100)**: con `envios.credenciales_api_gestionar` (ADMIN, o JEFE_DEPTO de Logística) se emiten
claves a una empresa cliente de alta con cuenta del portal (`POST /api/v1/envios/credenciales-api`,
la clave sale solo en esa respuesta; como mucho 5 activas), se listan (`GET …/credenciales-api`,
sin la clave) y se revocan (`POST …/credenciales-api/{id}/revocacion`; no se borran). De la clave
solo se guarda el SHA-256 (`envios_credencial_api`) y nunca va a la auditoría. La empresa usa la
cabecera `X-Api-Key` en `/api/v1/envios/externo/envios` (contratar y listar), `…/{id}` (consultar),
`…/{id}/pago` y `…/{id}/cancelacion`, con el límite de peticiones del seguimiento: son sus envíos
directos, con su cuenta del portal (`ident::interfaz::sujeto_de_usuario`), así que valen sus mismos
permisos y la auditoría los apunta a esa cuenta. Solo en la red local (RNF-18).
**Entrega en un punto de recogida (RF-64, PI-45 a PI-48; [PROPUESTA])**: la compra puede llevar
`punto_recogida` (código `PUN-…`); el punto debe estar de alta y activo y con hueco (órdenes vivas <
`capacidad_maxima`, si no 409). La orden copia la dirección del punto (el comercio en `linea2`),
guarda `punto_destino_id` y usa los recorridos `desde_almacen_a_punto` / `desde_vendedor_a_punto`,
que añaden el estado `en_punto` entre `en_reparto` y `entregada`; reparto y simulador no cambian,
porque `avanzar(entregada)` sobre una orden a punto la deja `en_punto`. El comercio usa
`/api/v1/envios/mi-punto/paquetes` (lista de solo código, destinatario, estado, bultos y fechas,
P-14), `…/{codigo}/llegada` y `…/{codigo}/entrega` (nombre, DNI/NIE con letra válida y firma PNG,
guardados en `envios_entrega_punto`, **[PROVISIONAL · PI-112]**; el DNI no va a la auditoría), con
el permiso `puntos.mi_punto_gestionar`. El plazo de custodia es la llegada + `dias_custodia` (0 =
3) y sale en el seguimiento; la vuelta al almacén al vencer la gestiona Logística con una
incidencia (**[PROVISIONAL · PI-46]**). Incidencias y el resto llegan con sus historias. Depende de
`puntos` por las claves foráneas y por `puntos::interfaz`. Se activa con
`AMASON_MODULOS=ident,docs,notif,terceros,puntos,catalogo,almacen,pedidos,envios`.

El módulo `marketplace` (RF-142, RF-143, RF-144; HU-18) **[PROPUESTA · RL2]** es el escaparate
público y la compra del cliente. `GET /api/v1/marketplace/escaparate` y `/escaparate/{articulo_id}`
no necesitan sesión y muestran los artículos de alta con precio, disponibilidad y origen. Las dos
rutas solo admiten IP de red local, según la dirección de la conexión (`ConnectInfo`), y devuelven
403 `fuera_de_red_local` a las demás (RNF-18, ADR-0016, decisión del Product Owner del 18 dic 2026).
`POST /api/v1/marketplace/compras` (permiso `marketplace.comprar`, pago ficticio) registra en la
misma transacción el pedido comercial con canal `marketplace` (`pedidos::interfaz`) y la orden de
envío de Logística (`envios::interfaz`). Si algún artículo es «del vendedor»
(`catalogo_articulo.origen_stock`, editable en el catálogo), la orden sale entera desde el vendedor
con una recogida por proveedor preferente; sin proveedor, 409. `GET /mis-compras` enseña el estado
de la entrega y de la devolución, el último día para devolver y si se puede.
`POST /compras/{pedido_id}/devolucion` pide la devolución de una compra entregada dentro de los días
del parámetro `marketplace.plazo_devolucion_dias` (14 por defecto, **[PROVISIONAL · PI-112]**: RN-09
dice 3; PI-55). La mercancía devuelta no vuelve a sumar existencias: la compra tampoco las descuenta
todavía (HU-19). `POST /logistica/avisos` recibe los avisos firmados de Logística (sin sesión; 401 con
firma mala), los apunta en `marketplace_aviso_logistica` para no repetirlos y avisa al comprador por
`notif`. El almacén de salida, el plazo y el recorrido son **[PROVISIONAL · PI-120]**. Se activa con
`AMASON_MODULOS=ident,docs,notif,terceros,puntos,catalogo,almacen,pedidos,envios,marketplace`.

La tarjeta se puede pagar en el entorno de **pruebas** de Redsys (PI-59, ADR-0028, **[PROVISIONAL ·
PI-112]**) si el parámetro `marketplace.redsys_pruebas` vale `true` (por defecto, `false`).
`POST /marketplace/pagos` comprueba la compra y da la `url` que se abre en el navegador
(`/pagos/{referencia}/pasarela`), Redsys devuelve al cliente a `/pagos/vuelta` con el resultado firmado y
ahí se crea el pedido; `GET /pagos/{referencia}` dice cómo va. No cobra dinero real.

Los clientes venden en el Marketplace (RF-146, **[PROPUESTA]**): con `marketplace.mis_productos_proponer`
(rol CLIENTE) el cliente propone productos en `/marketplace/mis-productos` (`GET`, `POST`, `PUT /{id}`,
`POST /{id}/retirar`) y los sigue; con `marketplace.productos_publicar` (administración) se revisan en
`/marketplace/productos` (`GET`, `GET /{id}`, `POST /{id}/publicar`, `/rechazar` y `/retirar`, estos dos
con motivo obligatorio). Al publicar, en la misma transacción, `catalogo::interfaz::crear_articulo_de_vendedor`
crea el artículo con origen `vendedor` y `terceros::interfaz::proveedor_de_cliente` busca (por documento
fiscal) o crea la ficha de proveedor del cliente, que queda como proveedor preferente: de su domicilio
recoge Logística la mercancía al venderse **[PROVISIONAL · PI-119]**. Se guarda en `marketplace_producto`
y cada paso avisa por `notif` a la otra parte.

El módulo `rrhh` (RF-04, RF-118, PI-101, PI-03; **[PROVISIONAL · PI-112]**: datos de RR. HH.
pendientes de validación legal, solo datos ficticios) lleva la plantilla en `/api/v1/rrhh`:
fichas de empleados (`/empleados`, código `EMP-000001`, DNI o NIE con letra, permiso de conducir
obligatorio para un repartidor, enlace opcional a una cuenta; baja con motivo, reactivación y
eliminación solo de una ficha de baja sin documentos, RNF-08), horarios semanales con fecha de
vigencia (`/empleados/{id}/horario`, `/horarios`), ausencias (`/ausencias`: lo que registra
administración queda aprobado; las solicitudes se aprueban o rechazan), calendario de vacaciones y
ausencias aprobadas (`/calendario`, sin el motivo de la ausencia) y contratos y nóminas
(`/empleados/{id}/documentos`, cuerpo binario como en `docs`, que los guarda en la carpeta de
Administración). Cada empleado ve lo suyo en `/mi-ficha` y pide vacaciones o permisos en
`/mi-ficha/ausencias` con el permiso `rrhh.mis_ausencias_solicitar` (decisión del Product Owner del
16 dic 2026); el aviso `rrhh.ausencia_solicitada` llega por `notif` a quien puede aprobarla y
`rrhh.ausencia_resuelta` al empleado. Los permisos de fichas y ausencias son sensibles: la consulta
de una ficha y la descarga de un documento quedan en la auditoría con el DNI enmascarado.
Administración tiene todo; un jefe de departamento ve y cambia los horarios de su departamento.
`rrhh::interfaz` da a `flota` y `reparto` el empleado, el de una cuenta, los repartidores de alta
y si alguien está ausente un día. Se activa con `AMASON_MODULOS=ident,docs,notif,terceros,rrhh`.

El módulo `flota` (PI-24 a PI-26, RF-36, RF-137, RN-01) lleva los vehículos en `/api/v1/flota`:
vehículos (`/vehiculos`, matrícula sin espacios ni guiones, capacidad por defecto del parámetro
`flota.capacidad_kg_defecto` (500 kg, PI-25), características refrigerado, rampa e isotermo; baja con
motivo, reactivación y eliminación solo de un vehículo de baja sin historial), talleres
(`/talleres`), entradas en el taller (`/mantenimientos`: sin fecha de salida el vehículo pasa a
«en el taller»; la salida lo devuelve a «disponible» y guarda la próxima revisión e ITV; la factura se
sube a `/mantenimientos/{id}/factura` y queda en `docs`, carpeta de Logística), asignaciones a
repartidores (`/asignaciones`, `/repartidores`: solo repartidores de alta con permiso de conducir y
vehículos que no estén en el taller, sin solapes; avisa al repartidor con `flota.vehiculo_asignado` y
dice si ese día está ausente) y `/mi-vehiculo` para el repartidor. El servidor revisa cada hora las
fechas de revisión e ITV y, cuando faltan `flota.dias_aviso_mantenimiento` días (15 por defecto), avisa
una sola vez por fecha a quien tiene `flota.mantenimientos_gestionar` en Logística
(`flota.revision_proxima`, `flota.itv_proxima`; decisión del Product Owner del 16 dic 2026). Los
listados con un ámbito que no llega a Logística salen vacíos. `flota::interfaz` da a `reparto` el
vehículo de un empleado y las furgonetas con repartidor de un día. Desde la hoja del cliente
(21 dic 2026, ADR-0027) cada vehículo es de una base (`flota_base`, código único; la del vehículo
tiene que existir y estar de alta) y puede cubrir una ruta fija (`flota_ruta_fija`, con sus puntos
de entrega en `flota_ruta_fija_punto`), así que `flota` depende de `puntos`. Se activa con
`AMASON_MODULOS=ident,docs,notif,terceros,rrhh,puntos,flota`.

El módulo `reparto` (RF-37, RF-38, RF-44, RF-47, RF-49, RN-01, RN-15, PI-28, PI-29, PI-31, PI-49,
PI-50; ADR-0023) lleva zonas y rutas en `/api/v1/reparto`. **Zonas** (`/zonas`): grupos de códigos
postales; se siembran seis de Málaga y el centro aproximado de cada código postal
(`reparto_codigo_postal`, datos de prueba), que da coordenadas a las direcciones sin servicios
externos (RNF-18). **Planificar** (`POST /planificar`, `reparto.rutas_crear`): con las furgonetas
de alta, fuera del taller y con un repartidor asignado que no esté ausente, reparte los paquetes
listos del centro y las recogidas pendientes (vendedor y devoluciones con la vuelta pagada) por
capacidad y zona, ordena cada ruta (inserción más barata y 2-opt con distancia en línea recta × 1,3
y 25 km/h; parámetros `reparto.factor_rodeo` y `reparto.velocidad_media_kmh`) y pone la hora
estimada de cada parada desde `reparto.hora_salida` (hora peninsular). Un día se planifica una vez.
**Rutas** (`/rutas?fecha=`, `/rutas/{id}`, `/mis-rutas`) y sus acciones, iguales para el panel
(`reparto.rutas_modificar`) y para el repartidor de la ruta (`reparto.mis_entregas_registrar`):
`/rutas/{id}/iniciar`, `/paradas/{id}/intentos` (entregado, ausente…; ausente con intentos por
gastar: otro al final de la ruta; `reparto.intentos_max` = 2) y `/rutas/{id}/cerrar` (lo no
entregado vuelve al centro con incidencia; lo recogido y lo cancelado entra en el almacén). Cada
cambio sube la versión de la ruta y recalcula las horas pendientes. Una entrega hecha necesita la
**prueba de entrega** (RN-02, PI-53): quién recibe, su documento y su firma en PNG; la firma se
guarda en la gestión documental (ADR-0020) y el documento **solo enmascarado** (`****678Z`) hasta
acordar el cifrado **[PROVISIONAL · PI-112]**; sin firma, el intento queda como `sin_firma` con el
motivo. Una **entrega fallida** puede llevar la foto del justificante (`justificante`, data URL de
hasta 5 MB), que se guarda en la gestión documental con el intento; las paradas traen
`justificante: true` y la foto se abre con `GET /paradas/{id}/justificante`, solo con
`reparto.pruebas_entrega_ver` (a los demás, 403 apuntado en la auditoría; abrirla también se
apunta). El aviso a Flota sale como correo del buzón de quien registra el intento, por el SMTP
propio cuando está en marcha (`correo::ServicioCorreo::enviar_aviso_por_smtp`), sin la foto
adjunta (hoja del cliente, 21 dic 2026). **Escaneo de bultos** (RF-21, RF-25, RF-49): `GET /mi-ruta` (`reparto.mis_rutas_ver`) da
la ruta en curso, la de hoy o la próxima, con los bultos de cada parada y su estado deducido, y
`POST /lecturas` (`reparto.mis_entregas_registrar`) apunta cada lectura del QR en
`reparto_lectura`: cargar y vuelta al almacén solo quedan en la trazabilidad; entregar, recoger y
no entregado registran el intento de toda la parada. Al oír
`envios.orden_cancelada` en el bus, el servidor anula la parada y avisa al repartidor con un aviso
que debe confirmar (RF-55). **Seguimiento** (`/seguimiento/{numero}`, `reparto.mi_seguimiento_ver`):
el comprador con sesión ve estado, paradas que quedan y hora estimada, sin posición (D-05).
**Mapa en el seguimiento público** **[PROPUESTA · RF-135, RN-26]** (PI-34, PI-109, PI-110;
`reparto::directo`): con `reparto` activo, `GET /api/v1/envios/seguimiento/{numero_pedido}` añade
`directo` si el envío tiene una entrega pendiente en una ruta planificada o en curso. Incluye
`en_curso` (si la ruta ya salió), las paradas de antes, el umbral y la hora estimada. El parámetro
`reparto.paradas_ver_posicion` vale 0 por defecto y permite ver la furgoneta durante todo el reparto.
Con un valor positivo, solo se ve cuando quedan menos paradas antes que el umbral. El mapa muestra
la última posición de la ruta (o la del centro si aún no hay ninguna) y el destino, redondeados a
unos 100 m **[PROVISIONAL · PI-112]**, y los minutos en línea recta. Lo ve cualquiera con el número,
sin sesión. **[PROPUESTA · RF-135, RN-26]** La furgoneta tiene prioridad en el mapa. El campo
`ubicacion` muestra el almacén, con su nombre y el centro de su código postal (PI-34), para las
órdenes sin recogidas en `recibida`, `en_preparacion` o con ruta pendiente de salir. En
`incidencia` también lo muestra si el último intento de entrega de sus paquetes fue
`direccion_erronea`, `ausente`, `rechazado` o `sin_firma` (PI-49, PI-50). En pedidos con stock
del vendedor (PI-120) y envíos directos (RF-145) muestra la localidad de la primera recogida y el
centro de su código postal redondeado a tres decimales (PI-110) en `recibida` y `recogida_pendiente`.
El resto de estados, incluido `en_centro`, y las ubicaciones que no se pueden situar dan
`ubicacion: null`.
**Envíos a mitad de ruta** (§2.4 del plan; `reparto::interfaz::insertar_orden`, que usará el
simulador): la orden lista entra en la ruta en marcha que menos se alarga; si queda fuera de ruta en
todas (otra zona, o más de `reparto.fuera_ruta_pct` % o `reparto.fuera_ruta_km` km, PI-108) o no hay
rutas, queda una **decisión** pendiente (`/decisiones`, aceptar en una ruta aunque quede fuera de
ruta, RN-25, o posponer). A mano: `POST /rutas/{id}/paradas` y `PATCH /paradas/{id}` (mover),
avisando al repartidor (PI-107). **Alertas** (`/alertas`, `reparto.alertas_gestionar`): desvío
respecto al tramo que toca de más de `reparto.alerta_desvio_km` km (1, provisional, PI-36), una por
episodio, y paradas fuera de ruta; avisan a quien tiene ese permiso en Logística (PI-38).
**Posiciones** (`POST /posiciones`): las del móvil del repartidor de su ruta en curso, preparadas
para el GPS (PI-33) y provisionales por PI-112. Se activa con `AMASON_MODULOS=ident,docs,terceros,puntos,notif,rrhh,flota,catalogo,almacen,pedidos,envios,reparto`.

**Simulador del reparto** (`crates/simulador`, ADR-0023; RF-40, RF-48, PI-34, PI-35). Mueve el mundo
físico con la lógica real de `envios` y `reparto`: prepara en el almacén las órdenes recibidas
(`simulador.minutos_preparacion`), planifica el día a `reparto.hora_planificacion`, saca las rutas a
`reparto.hora_salida`, mueve cada furgoneta en línea recta a la velocidad media, espera
`reparto.minutos_servicio` en cada puerta y registra el intento (ausente con probabilidad
`simulador.prob_ausente`; sin DNI ni firma, **[PROVISIONAL · PI-112]**), vuelve al centro y cierra
la ruta. Un solo reloj (la hora real) con multiplicador `simulador.velocidad` (1 a 1000): divide las
esperas y acelera el movimiento; a x>1, la planificación y la salida llegan a «la siguiente hora»
con la espera dividida (D-10). Da un paso cada 2 s; la posición vive en memoria, se empuja por
`/api/v1/eventos` (`reparto/posicion`) y se guarda al salir, en cada parada y cada
`max(5, reparto.intervalo_posicion_s ÷ velocidad)` s. Cada paso es una transacción y tras un corte
se rehace desde la BD (RNF-08). **Seguridad de los datos (D-08):** el servidor lo trae solo con
`AMASON_SIMULADOR=si` y `reparto` activo, arranca **apagado**, solo toca órdenes creadas después de
`simulador.desde` (se fija al encenderlo la primera vez) y solo mueve rutas que planificó el sistema;
si el repartidor inicia su ruta desde la app (`reparto_ruta.iniciada_desde`), no registra sus
resultados. Se consulta con `GET /api/v1/reparto/simulador` (`reparto.rutas_ver`) y se enciende,
apaga o acelera con `PUT` (`ident.parametros_gestionar`, cada cambio en la auditoría). La pantalla
«Tráfico» del frontend llega en la PR 7 del plan.

El módulo `facturacion` (RF-07, RF-71, RF-122, RF-123, PI-66, PI-102 a PI-104) lleva albaranes,
facturas y cobros en `/api/v1/facturacion`. Al cobrar un **pedido al contado** (`POST /pedidos/{id}/cobro`
o la compra con tarjeta del Marketplace por `facturacion::interfaz`), la factura se emite
automáticamente, ligada al pedido y a sus albaranes (PI-66, PI-102). Para los clientes con pagos
acumulados o a plazos, el cobro se registra a cuenta (decisión del Product Owner, PI-66, RN-12,
17 dic 2026). El servidor comprueba cada hora qué periodos han vencido (mes por defecto, bimestre o
trimestre, PI-103), factura los albaranes pendientes y aplica los cobros de sus pedidos. También se
puede lanzar el cierre a mano (`POST /facturas/cierre`). Las series son por tipo y año
(`A2026` ordinarias, `R2026` rectificativas), correlativas y sin huecos (`A2026-000123`). Una factura
emitida no se toca: se corrige con una rectificativa total (`/facturas/{id}/rectificar`, con motivo).
Al reembolsar un cobro (`/pagos/{id}/reembolsos`), si la factura queda devuelta entera pasa a
`reembolsada`; si no, sale sola una rectificativa parcial por lo devuelto (PI-104, 18 dic 2026).
Además: albaranes de cada salida (`/albaranes`, líneas por número de línea del pedido; no se puede
servir más de lo pedido), cobros de facturas y reembolsos (`/pagos`), condiciones de cobro del cliente
(`/clientes/{id}/condiciones`; modificarlas exige `terceros.clientes_condiciones_modificar`, PI-103,
y cambiar la modalidad a plazos o acumulado exige además `facturacion.pagos_aplazados_autorizar`,
PI-64), reclamaciones, resumen de IVA por trimestre (`/iva`), PDF de cada factura generado al
vuelo y, para el cliente, `/mis-facturas` (ver, descargar el PDF y pagar con pago ficticio). Los
pagos y las reclamaciones son de Contabilidad: con un ámbito que no llega ahí, los listados salen
vacíos. **[PROVISIONAL]**: el PDF no se guarda en `docs` todavía (PI-112, PI-116), no se avisa del
impago (PI-65) y los servicios de envío no se facturan hasta que exista `envios` con envíos (las
claves ajenas a sus tablas no están). Se activa con
`AMASON_MODULOS=ident,docs,terceros,catalogo,almacen,pedidos,envios,facturacion`; **`marketplace`
ahora depende de `facturacion`**, así que donde esté activo hay que añadirlo también.

## Estructura

| Ruta | Qué es |
|------|--------|
| `crates/nucleo` | Configuración, errores, BD y migraciones, contrato y registro de módulos, permisos, eventos e importes |
| `crates/api` | Capa HTTP: rutas `/api/v1`, errores RFC 9457 y contrato OpenAPI |
| `crates/sftp` | Servidor SSH/SFTP de la gestión documental (RF-141) |
| `crates/simulador` | Simulador del mundo físico del reparto (ADR-0023); sin tablas ni rutas propias |
| `crates/servidor` | Binario `amason` |
| `modulos/<codigo>` | Un crate por módulo funcional, todos con la misma estructura |
| `xtask` | Tareas de desarrollo: `cargo xtask nuevo-modulo` |
| `openapi/openapi.json` | Contrato generado; CI comprueba que está al día |

## Puesta en marcha

Necesitas Rust estable ([rustup](https://rustup.rs)) y, para los servicios auxiliares, Docker.

1. Copia `despliegue/.env.example` a `despliegue/.env` y a `backend/.env`, y rellena
   `AMASON_BD_URL` con los datos de la MariaDB. **No subas `.env` al repositorio.**
2. Servicios auxiliares (servidor de correo de pruebas Mailpit y almacenamiento de documentos):
   `docker compose -f ../despliegue/docker-compose.yml --env-file ../despliegue/.env up -d`.
   Añade `--profile bd` si quieres una MariaDB local en lugar de la proporcionada.
3. Desde `backend/`:

| Orden | Qué hace |
|-------|----------|
| `cargo run -p servidor` | Arranca el servidor en `AMASON_DIRECCION` (por defecto `127.0.0.1:8080`) |
| `cargo run -p servidor -- migrar` | Aplica las migraciones pendientes y termina |
| `cargo run -p servidor -- openapi > openapi/openapi.json` | Regenera el contrato |
| `cargo run -p servidor -- alta-superadmin <correo> "<Nombre>"` | Crea el primer superadministrador; pide la contraseña por la entrada estándar |
| `cargo run -p servidor -- correo` | Una pasada de envío por SMTP y recogida por POP3 o IMAP (con `AMASON_SMTP_*`, `AMASON_POP3_*` o `AMASON_IMAP_*`) |
| `cargo test --workspace` | Pruebas |
| `cargo fmt --all` y `cargo clippy --workspace --all-targets -- -D warnings` | Formato y lint, como en CI |

Comprueba que funciona con `curl http://127.0.0.1:8080/api/v1/salud` (con `?bd=no` responde sin consultar la base de datos; es lo que usan las apps para encontrar el servidor, ADR-0022).

Las pruebas de integración con BD real solo se ejecutan si defines `AMASON_BD_URL_PRUEBAS`. Usa una
base de datos de pruebas, nunca la proporcionada.

Las pruebas de QA (`crates/api/tests/qa_*_real.rs`) recorren la API con todos los módulos: permisos
frente a la matriz aprobada, sesiones y la ruta pública de correo. Las de
`qa_defectos_real.rs` demuestran defectos abiertos y llevan `#[ignore]` para no romper CI; se
ejecutan con `cargo test -p api --test qa_defectos_real -- --ignored`. Al corregir un defecto, quita
su `#[ignore]`. Detalle en [`docs/qa/informe-qa.md`](../docs/qa/informe-qa.md).

## Cómo añadir un módulo

Guía completa para el equipo (y para pedírselo a Claude, con plantilla de prompt):
[`docs/guia-modulos.md`](../docs/guia-modulos.md).

Todos los módulos tienen la misma estructura y se crean con una orden, desde `backend/`:

```text
cargo xtask nuevo-modulo <codigo> "<Nombre visible>" [prefijo_tablas]
```

Por ejemplo, `cargo xtask nuevo-modulo correo "Correo interno"` crea:

| Fichero | Contenido |
|---------|-----------|
| `modulos/correo/Cargo.toml` | Crate del módulo, con las versiones y lints del workspace |
| `modulos/correo/src/lib.rs` | Descriptor: código, versión, dependencias, permisos `correo.dato_accion` y migraciones |
| `modulos/correo/src/dominio.rs` | Tipos y reglas de negocio puras |
| `modulos/correo/src/servicio.rs` | Casos de uso (permisos, transacción, eventos) |
| `modulos/correo/src/repositorio.rs` | Único sitio con SQL del módulo |
| `modulos/correo/migraciones/LEEME.md` | Normas de las migraciones del módulo |

Además lo añade al workspace y lo registra en el servidor (líneas marcadas con `xtask:modulos`; no
borres esas marcas). El módulo queda compilado pero **inactivo**. Después:

1. Define en `lib.rs` sus permisos y de qué módulos depende. Los permisos se llaman
   `modulo.dato_accion` (ver, crear, modificar, dar_baja, eliminar y las acciones propias) y sus
   concesiones salen de la matriz de `docs/requisitos/permisos` (ADR-0011).
2. Añade sus migraciones (tablas con el prefijo del módulo, ficheros con fecha y hora).
3. Monta sus rutas en `crates/api/src/rutas.rs` solo si está activo.
4. Actívalo con `AMASON_MODULOS=<codigo>`, regenera el contrato y añade pruebas.

El código va en minúsculas ASCII, dígitos y guion bajo, y no puede coincidir con una dependencia
existente. Usa el mismo nombre que el módulo tiene en el modelo de datos (`ident`, `docs`,
`pedidos`…): código del módulo, prefijo de tablas y prefijo de permisos coinciden. Para cambiar la estructura común de los módulos se edita `xtask/src/plantilla.rs`.

Reglas: los módulos no saben nada de HTTP, no leen tablas de otros módulos y las reglas de negocio
van en `servicio`, nunca en `api`. Convenciones de nombres en [ADR-0006](../docs/adr/0006-codigo-en-espanol.md).
