# Informe de pruebas · Hoja del cliente en seis bloques (21 dic 2026, tarde)

**Actividad:** completar lo que pide la hoja del cliente en seis bloques (modelo de datos, CRUD y
validaciones, FTP, auditoría, buzones y entrega fallida), con una PR y un bloque de pruebas por
bloque. Este informe es solo de esta actividad: qué se probó en cada bloque, qué errores salieron y
cómo quedaron. El de la mañana (cinco faltas, PR 227) está en
[`2026-12-21-hoja-cliente.md`](2026-12-21-hoja-cliente.md). **Requisitos:** v0.4.

| Bloque | PR | Estado |
|---|---|---|
| 1. Modelo de datos | PR 229 | Hecho |
| 2. CRUD y validaciones | PR 229 | Hecho |
| 3. FTP | PR 229 | Hecho |
| 4. Logs y auditoría | PR 229 | Hecho |
| 5. Correo: buzones al dar de alta | PR 229 | Hecho |
| 6. Entrega fallida | PR 229 | Hecho |

## Bloque 1 · Modelo de datos

**Qué pedía la hoja:** entidad Base; camión de tipo Furgoneta o Monovolumen (restringido en la BD)
vinculado a una base y a una ruta; ruta fija N:M con los puntos de entrega; servicio con clave
compuesta (punto, código) y numeración independiente por punto; pedido con punto de origen y de
destino; contadores por punto siempre consistentes; códigos únicos de ruta y punto; diagrama E-R.

**Qué se ha hecho** (ADR-0027; RF-44, RF-58, RF-64, RN-22, PI-24, PI-34):

| Pide | Dónde queda |
|---|---|
| Base | `flota_base`, código único con formato comprobado (`CHECK`); `MLG` sembrada |
| Camión con tipo restringido, de UNA base y UNA ruta | `flota_vehiculo`: `tipo` `ENUM` + `CHECK`; `base` clave ajena a `flota_base.codigo`; `ruta_fija_id` clave ajena a `flota_ruta_fija` |
| Ruta fija N:M con puntos | `flota_ruta_fija` (código único, de una base) y `flota_ruta_fija_punto` (clave (ruta, punto), orden único dentro de la ruta) |
| Servicio con clave (punto, código) | `reparto_servicio`, clave primaria (`punto_id`, `codigo`); la aplicación da el siguiente número del punto y, con código 0, lo da un disparador |
| Pedido con origen y destino | `envios_orden.punto_origen_id` (nueva) y `punto_destino_id` (ya estaba), las dos a `puntos_punto`; `CHECK` origen ≠ destino |
| Contadores siempre consistentes | `puntos_punto.contador_servicios`, `contador_entregados`, `contador_recogidos`, que solo escriben disparadores de `reparto` y `envios`; se recuentan al migrar |
| Códigos únicos de ruta y punto | `uk_flota_ruta_fija_codigo`, `uk_puntos_punto_codigo` (ya estaba), `uk_flota_base_codigo`, `uk_reparto_ruta_codigo_servicio` |
| Diagrama E-R | [`docs/bd/modelo/er/hoja-logistica.svg`](../../docs/bd/modelo/er/hoja-logistica.svg) y el modelo de referencia (`modelo.py` y SQL) |

La ruta del día que planifica el sistema (ADR-0023) no cambia. El código `MLG-F-000001` de la
mañana pasa a ser el número del viaje del día (en «Rutas» se lee «Viaje»).

### Pruebas

`backend/crates/api/tests/hoja_modelo_real.rs` comprueba en la propia base de datos, sin pasar
por la API, lo que tiene que garantizar el modelo:

| ID | Qué comprueba | Resultado |
|---|---|---|
| T-HOJA-M01 | La base `MLG` existe; un código de base repetido da 1062 y uno mal formado da 4025 (`CHECK`) | Correcta |
| T-HOJA-M02 | Un camión «camion» o «trailer» da 1265; una base que no existe da 1452; no se borra una base con camiones (1451) | Correcta |
| T-HOJA-M03 | Código de ruta y de punto repetidos dan 1062; un punto en dos rutas; el mismo punto dos veces en una ruta o dos puntos en la misma posición dan 1062; no se borra un punto que está en una ruta (1451) | Correcta |
| T-HOJA-M04 | El camión apunta a una ruta que existe (1452 si no); no se borra una ruta con camiones (1451); al borrar una ruta sin camiones se van sus puntos, sin huérfanos | Correcta |
| T-HOJA-M05 | Servicios 1 y 2 en el punto A y 1 en el B; código repetido en el mismo punto da 1062; camión que no existe da 1452 | Correcta |
| T-HOJA-M06 | Pedido del punto A al B; origen = destino da 4025; origen que no existe da 1452; no se borra un punto con pedidos o servicios (1451) | Correcta |
| T-HOJA-M07 | El contador de servicios suma al insertar y resta al borrar | Correcta |
| T-HOJA-M08 | Recogido en el origen, entregado en el destino una sola vez aunque el estado se repita, recogida del cliente que suma y resta | Correcta |
| T-HOJA-M09 | Los contadores de todos los puntos cuadran con un recuento desde cero | Correcta |

Además: las migraciones nuevas se aplican sobre una base de datos vacía y sobre la de pruebas que
ya tenía datos (camino de actualización del portátil); el esquema de referencia completo carga en
MariaDB (98 tablas y vistas, 10 disparadores).

| Comprobación | Resultado |
|---|---|
| `hoja_modelo_real` en BD vacía y en BD con datos | 1 de 1, las dos |
| `cargo fmt --check` y `cargo clippy --workspace --all-targets -D warnings` | Limpios |
| `cargo test --workspace` | 782 de 782 tras corregir B1-05 y B1-06 (la primera pasada dio 781 de 782) |
| `ng test` y `npm run build` (solo cambian tres textos) | 431 de 431; compila |

### Errores encontrados

| ID | Error | Cómo queda |
|---|---|---|
| B1-01 | Una sentencia que borra servicios leyendo `puntos_punto` (`DELETE s FROM reparto_servicio s JOIN puntos_punto …`) falla con el error 1442 de MariaDB: un disparador no puede escribir en una tabla que la sentencia ya está leyendo | Es una consecuencia del diseño con disparadores. Documentado en ADR-0027; la prueba borra por id. Ningún código de la aplicación hace eso hoy (revisado) |
| B1-02 | `docs/bd/modelo/sql/esquema_completo.sql` no coincidía con `03_docs.sql`: le faltaban `docs_privilegio` y la zona `facturas` | Corregido: se ha rehecho uniendo los ficheros por módulo |
| B1-03 | Las violaciones de clave ajena, de `CHECK` y de unicidad que llegan a la API sin validar antes salen como 500 (el núcleo las trata como error interno) | Se arregla en el bloque 2 (validaciones sin 500) |
| B1-04 | El escenario E2E HOJ-03 suponía que recogidos ≤ entregados ≤ servicios, que ya no se cumple con los contadores nuevos | Corregido: comprueba que son enteros no negativos |
| B1-05 | Ya en `main`: la prueba de contrato `la_api_cumple_su_contrato` fallaba al leer `GET /ident/auditoria/exportar` (de la PR 227): con la BD de pruebas reutilizada, el CSV de toda la auditoría pasa de 1 MiB, el límite del lector de respuestas de las pruebas | Corregido en las pruebas: el lector admite hasta 16 MiB. Los filtros de la exportación llegan en el bloque 4 |
| B1-06 | `qa_textos_real` decía que faltaban seis textos del seguimiento (de la PR 228) que sí tienen su migración. Causa: `sqlx::migrate!` mete las migraciones en el binario al compilar y una compilación incremental no ve los ficheros nuevos, así que el servidor salía sin ellas (es lo mismo que pasó al publicar la 0.1.339 en el portátil, que se sorteó tocando ficheros a mano) | Corregido: cada crate con migraciones tiene un `build.rs` con `cargo:rerun-if-changed=migraciones`, y el generador de módulos lo crea en los nuevos |

Por decisión del usuario (21 dic, 19:10), los seis bloques van en una sola PR (229), que se fusiona al
final; después se publica versión en el portátil.

## Bloque 2 · CRUD y validaciones

**Requisitos:** RF-44, RF-58, RF-64, RN-22, RNF-01, RNF-05, RNF-08, PI-24; ADR-0027 (punto 7).

| Pide | Dónde queda |
|---|---|
| CRUD de bases | `/flota/bases` (alta, listado, ficha, `PATCH`, baja con motivo, reactivar, eliminar); pestaña «Bases» de Flota |
| CRUD de camiones | Ya estaba (`/flota/vehiculos`); ahora con `ruta_fija_id` y la base elegida de la lista; el servidor exige que la ruta sea de la misma base |
| CRUD de rutas | `/flota/rutas-fijas` con sus puntos en orden; pestaña «Rutas fijas» (filtro por base y por punto: N:M) |
| CRUD de puntos de entrega | Ya estaba (`/puntos/puntos`); el borrado de un punto usado en pedidos, rutas o servicios da 409 con el motivo |
| CRUD de servicios | `/reparto/servicios` y `/reparto/servicios/{punto_id}/{codigo}`; pestaña «Servicios» de Flota. Al iniciar una ruta del día se apunta un servicio de entrega en cada punto |
| CRUD de pedidos | `POST`, `PATCH` y `DELETE /envios/ordenes` para el pedido entre puntos; «Nuevo pedido entre puntos» en Envíos y «Modificar» / «Eliminar» en su ficha |
| Sin 500 ni huérfanos | Cada servicio valida antes de escribir; `nucleo` traduce los errores de la BD (1062, 1451, 1452, 4025, 1265, 1048) a 409 o 422 |
| Móvil | Revisadas a 390 px las pestañas nuevas y el formulario del pedido: sin desborde horizontal |

### Pruebas

`backend/crates/api/tests/hoja_crud_real.rs` (prefijo `HJC`, datos ficticios que se borran al empezar
y al terminar), `nucleo::errores` (prueba unitaria de los mensajes) y `flota.page.spec.ts`.

| ID | Qué comprueba | Resultado |
|---|---|---|
| T-HOJA-C01 | Bases: alta, código repetido (409), código mal formado (422), el código no cambia (422), listado | Correcta |
| T-HOJA-C02 | Camión de tipo «camion» (422 en `tipo`), base que no existe (422), baja de una base con camiones (409), MLG no se da de baja (409) | Correcta |
| T-HOJA-C03 | Rutas fijas: alta con puntos en orden, código repetido (409), punto repetido o inexistente (422), un punto en dos rutas (filtro por punto), ruta de otra base para el camión (422), baja de una ruta con camión (409), cambio de puntos | Correcta |
| T-HOJA-C04 | Servicios: numeración 1, 2 en A y 1 en B; número repetido (409), número a mano, tipo no válido (422), ruta fija que no pasa por el punto (422), contador de servicios 3 → 2 al borrar, la clave no cambia (422), 404 tras borrar | Correcta |
| T-HOJA-C05 | Pedidos: origen = destino (422), falta el origen (422 en `punto_origen_id`), alta de A a B con la dirección de cada punto, cambio de destino y unidades, borrado sin huérfanos | Correcta |
| T-HOJA-C06 | Borrar un punto con pedidos (409), base con rutas (409), y después de quitarlas, 204 | Correcta |
| T-HOJA-C07 | Un usuario de Ventas recibe 403 en el alta de bases, rutas, servicios y pedidos y en el borrado de servicios | Correcta |
| Pantalla | La pestaña «Bases» da de alta una base y enseña el error del código repetido; reordenar puntos y cuerpo de los servicios | Correcta |

| Comprobación | Resultado |
|---|---|
| `cargo fmt --check` y `cargo clippy --workspace --all-targets -D warnings` | Limpios |
| `cargo test --workspace` | 783 de 788 en la primera pasada; los 5 fallos (B2-01 a B2-03) corregidos y vueltos a pasar |
| `ng test` y `npm run build` | 433 de 433; compila |

### Errores encontrados

| ID | Error | Cómo queda |
|---|---|---|
| B2-01 | El listado nuevo de servicios no admitía `orden` (ADR-0010; lo detectan `adr0010_…` y `orden_real`) | Corregido: `orden` por `fecha`, `punto`, `codigo`, `tipo` o `vehiculo` |
| B2-02 | `GET/PATCH/DELETE /reparto/servicios/{punto}/{codigo}` con un número no numérico daba 404 antes de mirar el permiso (lo detecta `qa_permisos_rutas_real`) | Corregido: 422 por formato |
| B2-03 | `docs_casos_real` esperaba un error interno al romper una clave ajena; con la traducción nueva es 422 en `referencia` | Prueba ajustada; lo que comprueba (no queda el fichero, RNF-08) sigue igual |
| B2-04 | `qa_textos_real`: faltaban en la BD los textos nuevos de las pantallas | Sembrados en `20261221190000_nucleo_contenidos_hoja_crud.sql` |
| B2-05 | En el móvil, el recorrido de la ruta fija se salía de la tarjeta y los filtros de Envíos asomaban por la derecha (este último ya pasaba antes) | Corregido en los estilos |
| B2-06 | Se llenó el disco del contenedor (59 GB de compilaciones incrementales) | Borrada la caché; no afecta al código |

## Bloque 3 · FTP: propietario y reglas por perfil y por usuario

**Qué pedía la hoja:** propietario por archivo; con permiso de escritura se crean carpetas y se sube,
pero no se renombra ni se borra lo de otro (solo el propietario o el administrador), comprobado en el
servidor SFTP; reglas configurables por perfil y por usuario desde el panel de administración.

**Qué se ha hecho** (RF-149, RF-141, RF-106, RNF-05, RNF-08; ADR-0024, apartado nuevo):

| Pide | Dónde queda |
|---|---|
| Propietario por archivo | `docs_documento.propietario_id` (migración `20261221190100_docs_propietario.sql`); al subir, quien sube; los documentos que ya había toman a quien los creó |
| Con escritura: crear carpeta y subir | Sin cambios: `escribir` crea subcarpetas, sube documentos y versiones nuevas |
| No renombrar, mover ni borrar lo ajeno | `ServicioDocs::modificar_documento` y el paso a la papelera: solo propietario, quien gestiona la carpeta (`gestionar`) o administración; si no, 403 y apunte `denegado` en la auditoría |
| Validado en el SFTP | El SFTP llama a los mismos métodos: `rename` y `rm` de lo ajeno fallan con «permiso denegado». `ls -l` y la columna «Propietario» de WinSCP enseñan al propietario (`uid` = su id) |
| Reglas por perfil y por usuario en el panel | `GET /docs/privilegios?usuario_id=…` o `?rol=…` (solo administración) y la sección «Documentos y FTP» en los editores de una cuenta y de un rol de «Usuarios y roles»: ver, dar, cambiar y retirar privilegios por carpeta |
| Pantalla de documentos | Ficha con «Propietario»; sin «Renombrar» ni «Papelera» si `puede_tocar` es `false` |

Lectura mía, avisada en la PR: «el administrador» de la hoja se lee como **administración** (rol
Administrador y superadministrador) y **quien gestiona la carpeta**, que ya podía borrar lo ajeno
(RF-149). Subir una versión nueva encima de un documento ajeno sigue permitido: no se pierde nada
(RNF-08) y es lo que hace el SFTP al sobrescribir. Cambiar el propietario (`propietario_id` en el
`PATCH`) lo hacen administración y quien gestiona la carpeta; de momento solo por la API.

### Pruebas

| Caso | Qué comprueba | Resultado |
|---|---|---|
| T-DOCS-G07 (SFTP) | Con «escribir», otro usuario crea carpeta y sube lo suyo, pero `rename` (en la misma carpeta y a otra) y `rm` del fichero ajeno fallan y quedan 3 denegaciones en la auditoría; el `uid` del fichero es el del propietario; el propietario renombra; administración y quien gestiona la carpeta borran | Correcta |
| T-DOCS-H01 (API) | Ficha con `propietario_id`, `propietario_nombre` y `puede_tocar`; con «escribir», subcarpeta y subida propia sí; renombrar, mover, cambiar el dueño y mandar a la papelera lo ajeno, 403 (4 denegaciones apuntadas); la propietaria renombra; administración cambia el dueño (422 si la cuenta no existe) y la antigua dueña ya no puede | Correcta |
| T-DOCS-H02 (API) | `GET /docs/privilegios` por cuenta y por rol + departamento, con la ruta «VENT / …»; 422 sin cuenta ni rol o con los dos; 403 a quien no es administración | Correcta |
| T-DOCS-E03 (ajustada) | Con «escribir» el jefe ya no renombra el documento del superadministrador (403); con «gestionar», sí | Correcta |
| Frontend | Simulado: lo ajeno da 403 y `puede_tocar` `false`; panel de privilegios por cuenta y rol. Panel: dar y retirar un privilegio desde «Roles» de una cuenta | Correctas |

Pasadas: `sftp` 7/7, `docs_casos_real` 20/20, `docs_real`, `docs_zonas_real`, módulo `docs`,
`qa_contrato_real`, `qa_permisos_rutas_real`, `qa_permisos_real`, `orden_real`, `rutas`,
`api_contrato_casos_real`; frontend de documentos, panel y simulado 50/50 + 19/19.

### Errores encontrados

| Id | Error | Estado |
|---|---|---|
| B3-01 | `rnf08_si_falla_la_version_en_bd_no_queda_el_fichero` forzaba el fallo con un autor inexistente; con la clave ajena del propietario falla antes de escribir el fichero y la prueba ya no llegaba al disco | Prueba ajustada: un disparador de la prueba hace fallar la versión después de escribir el fichero; comprueba lo mismo (RNF-08) |
| B3-02 | `qa_contrato_real` pedía `GET /docs/privilegios` sin parámetros y recibía 422 | La prueba pide `?rol=VENTAS` |
| B3-03 | Clippy: tipo de tupla demasiado complejo y ordenaciones mejorables | Corregido (`CarpetaConNombre`, `sort_by_key`) |

## Bloque 4 · Logs y auditoría

**Qué pedía la hoja:** registrar los correos enviados y recibidos con éxito (antes solo los
denegados), los inicios y cierres de sesión, los intentos fallidos y las operaciones FTP; filtro
combinado por tipo, usuario, fechas y resultado; exportar lo filtrado a CSV y PDF en la API y en la
pantalla; que solo el Administrador vea y exporte, también por la API (quitárselo a JEFE_DEPTO).

**Qué se ha hecho** (RF-106, RNF-13, RNF-05, RF-141, PI-94; P-11 cambiada):

| Pide | Dónde queda |
|---|---|
| Correos enviados | Acción nueva `envio` (módulo `correo`): al entregar desde la aplicación (`canal: aplicacion`, con remitente, destinatarios, número de externos y de adjuntos), al salir por SMTP al exterior (`smtp_exterior`) y, si la salida falla del todo, `envio` con resultado `error` |
| Correos recibidos | Acción nueva `recepcion`: los que llegan del exterior a un buzón (`exterior`), los que llegan por el SMTP interno (`smtp_interno`) y los de remitentes sin dar de alta que abren una solicitud; los descartados quedan como `recepcion` `denegado`. Nunca se guarda el asunto ni el cuerpo (PI-112) |
| Inicio, cierre y fallos de sesión | `cierre_sesion` es ahora una acción propia (antes `acceso` con `evento`); inicio, fallo y cierre llevan `canal` (aplicación, web, sftp…) |
| Operaciones FTP | El SFTP apunta en el módulo `sftp` cada subida, descarga, carpeta nueva, borrado y renombrado, con la ruta y el resultado (`ok`, `denegado` o `error`) |
| Filtro combinado | `tipo` (`sesion`, `correo`, `ftp`, `documentos`, `datos`, `permisos`, `consultas`) y `resultado=fallido` (denegado o error), combinables con `usuario`, `desde`, `hasta`, `modulo`, `accion` y `departamento`; índices nuevos por acción y por módulo (migración `20261221200000_nucleo_auditoria_tipos.sql`) |
| Exportar lo filtrado | `GET /ident/auditoria/exportar` acepta los mismos filtros, `tipo` incluido; en la pantalla, «Exportar a CSV» y «Exportar a PDF» exportan lo que hay filtrado |
| Solo administración | `ident::auditoria` rechaza con 403 a quien no es rol `ADMIN` ni superadministrador, aunque tenga `ident.auditoria_ver`; JEFE_DEPTO pierde el permiso (migración `20261221200100_ident_auditoria_solo_admin.sql`, `catalogo.rs` y matriz de permisos regenerada); requisitos §8.1, regla 11 reescrita |
| Pantalla | `/auditoria`: desplegable «Tipo», «Éxito» y «Fallido» en «Resultado», nombres de las acciones nuevas y aviso al día |

Lectura mía, avisada en la PR: el «tipo» de la hoja se hace con grupos (sesiones, correo, FTP,
documentos, datos, permisos y consultas), además del filtro por acción que ya había; «error» en el
resultado se entiende como «fallido» (lo denegado y los errores). Del correo se guardan remitente y
destinatarios, que la auditoría no guardaba antes: hace falta para saber qué correo se envió, pero
es un dato personal más en la auditoría (PI-112 sigue abierto).

### Pruebas

| Caso | Qué comprueba | Resultado |
|---|---|---|
| T-HOJA-A01 | Inicio, fallo y cierre de sesión con `tipo=sesion`; filtro combinado usuario + fechas + `resultado=fallido` | Correcta |
| T-HOJA-A02 | Correo entre empleados: `envio` con canal `aplicacion` y sin asunto; correo del exterior a `/correo/entrada`: `recepcion` `ok`; `tipo=correo` | Correcta |
| T-HOJA-A03 | 422 con `tipo=otra` y `resultado=regular`; la exportación CSV tiene tantas filas como la consulta filtrada; el PDF se genera | Correcta |
| T-HOJA-A04 | La descarga queda apuntada con el `tipo` pedido | Correcta |
| T-IDENT-E05 | Administración consulta y exporta; jefe, empleado y un rol hecho a mano con `ident.auditoria_ver` reciben 403 en la consulta, con `?departamento=` y en la exportación PDF | Correcta |
| T-DOCS-G08 (SFTP) | Subir, descargar y crear carpeta quedan `ok` en el módulo `sftp`; borrar lo ajeno, `denegado`; inicio, fallo y cierre de la sesión SFTP con `canal: sftp` | Correcta |
| `auditoria_real` (módulo `ident`, reescrita) | Los jefes reciben «prohibido» con y sin filtros, y cada intento queda apuntado | Correcta |
| Frontend | Filtro «Tipo» (sesiones, correo, FTP) combinado con «Fallido», exportación filtrada, 422 con un tipo desconocido, 403 a un jefe en consulta y exportación | Correctas |

Pasadas: `hoja_auditoria_real`, `ident_casos_real` 32/32, `ident_real`, `auditoria_real`, módulos
`ident`, `nucleo`, `correo` y `sftp` (con `casos_real` 8/8), las ocho baterías de correo,
`notif_correo_real`, `qa_correo_entrada_real`, `qa_contrato_real`, `qa_permisos_rutas_real`,
`orden_real`, `qa_textos_real`, `api_contrato_casos_real`, `catalogo_casos_real`,
`contenidos_real`, `contenidos_casos_real`, `facturacion_casos_real`, `qa_integridad_real` y
`terceros_casos_real`; clippy limpio; frontend de auditoría, panel y barra superior 32/32.

### Errores encontrados

| Id | Error | Estado |
|---|---|---|
| B4-01 | La migración de índices nuevos falló en la BD de pruebas: el nombre `ix_nucleo_auditoria_4` ya existía (es el de departamento) | Corregido: índices con nombre propio (`ix_nucleo_auditoria_accion` y `_modulo`); en la BD de pruebas hubo que borrar el intento fallido de `_sqlx_migrations` |
| B4-02 | En la prueba, las horas con `+00:00` en la URL llegaban al servidor con un espacio en lugar del `+` y daban 422 | Prueba corregida (horas con `Z`); no es un fallo del servidor: el `+` sin codificar en una URL es un espacio |
| B4-03 | `ident_real` y `auditoria_real` comprobaban que un jefe veía la auditoría de su departamento | Ajustadas a la regla nueva: 403 |
| B4-04 | El SFTP no podía apuntar: `serde_json` era solo dependencia de pruebas del crate | Pasada a dependencia normal (ya estaba en el espacio de trabajo; no añade nada al ejecutable) |

## Bloque 5 · Correo: buzones creados al dar de alta

**Qué pedía la hoja:** que el administrador cree los buzones al dar de alta un usuario (hasta ahora
se creaban al abrirlos por primera vez).

**Qué se ha hecho** (RF-95, RF-04, RF-14, RNF-05, PI-87):

| Pide | Dónde queda |
|---|---|
| Crear el buzón con el alta | `POST /ident/usuarios` admite `crear_buzon`; sin él, el buzón de una cuenta interna se crea si quien da el alta tiene `correo.cuentas_gestionar` (solo administración en la matriz). La respuesta trae `buzon` con su dirección o `aviso_buzon` si la cuenta se creó y el buzón no |
| Solo el administrador | Con `crear_buzon: true` y sin permiso, 403 y la cuenta no se crea (queda el intento en la auditoría); un jefe que da altas en su departamento las crea sin buzón, que se crea al abrirlo como antes |
| Para las cuentas que ya existen | `POST /correo/buzones/personales {usuario_id}`: 201 con la dirección, 409 si ya lo tiene, 422 si no es de empleado o está de baja |
| Pantallas | Casilla «Crear ya su buzón de correo» (marcada) en «Nueva cuenta» y botón «Crear su buzón de correo» en «Cuenta» de «Usuarios y roles» |
| Sin efectos colaterales | El buzón vacío que nace con la cuenta no impide eliminarla (P-08): al eliminar una cuenta de baja, si eso es lo único que la retiene, se quita y queda apuntado. Un buzón con correo nunca se borra (RNF-08) |

Lectura mía, avisada en la PR: «al dar de alta» se hace por defecto, sin preguntar, cuando da el
alta administración; la casilla deja no crearlo. RF-95 recoge el cambio.

### Pruebas

| Caso | Qué comprueba | Resultado |
|---|---|---|
| T-HOJA-B01 | El administrador da de alta y el buzón existe ya, con la dirección de la cuenta, y es el mismo que encuentra la persona al entrar; queda en la auditoría; con `crear_buzon: false` no se crea y se crea después (409 la segunda vez); el buzón vacío no impide eliminar la cuenta; 422 para un comercio (sin crear la cuenta) y para ids que no son de empleado; el jefe da altas sin buzón y recibe 403 si lo pide, sin crearse la cuenta | Correcta |
| Frontend | Alta con buzón (se enseña la dirección), alta sin buzón y creación desde «Cuenta», cuenta que ya lo tenía (enseña su dirección, sin error); el jefe no ve la casilla y recibe 403 | Correctas |

Pasadas: `hoja_buzones_real`, `ident_casos_real` 32/32, `ident_real`, las ocho baterías de correo,
`notif_correo_real`, `qa_correo_entrada_real`, `hoja_auditoria_real`, `qa_contrato_real`,
`qa_permisos_rutas_real`, `orden_real`, `qa_integridad_real`, RR. HH. y módulo `correo`; clippy
limpio; frontend de «Usuarios y roles» 21/21.

### Errores encontrados

| Id | Error | Estado |
|---|---|---|
| B5-01 | Con el buzón creado en el alta, `pi98_la_baja_conserva_al_usuario_y_solo_se_elimina_sin_historial` ya no podía eliminar una cuenta sin historial: la clave ajena del buzón la retenía (409) | Corregido en el servidor: al eliminar, un buzón sin ningún correo se quita (solo si la cuenta está de baja y después de comprobar el permiso) |
| B5-02 | La limpieza de la prueba nueva fallaba si un usuario de la prueba concedía roles a una cuenta con correo de fuera (la limpieza solo borra las cuentas con correo interno) | Prueba corregida: todas sus cuentas usan el correo interno de la prueba |

## Bloque 6 · Entrega fallida

**Qué pedía la hoja:** al marcar una entrega fallida, guardar una foto como justificante, mandar un
aviso automático por SMTP al departamento de Flota y que solo un usuario autorizado abra la foto (a
los demás, denegación).

**Qué se ha hecho** (RF-136, RN-02, RF-106, RNF-05, ADR-0017, PI-112):

| Pide | Dónde queda |
|---|---|
| Guardar la foto | Ya lo hacía la PR 227: `justificante` en `POST /reparto/paradas/{id}/intentos` y en `POST /reparto/lecturas` (no entregado), guardada en la gestión documental con el intento. Ahora cada parada dice si tiene foto (`justificante` en `ParadaApi`) |
| Aviso por SMTP a Flota | El aviso sale como un correo normal desde el buzón de quien registra el intento: copia en sus «enviados» y, con el SMTP propio en marcha, viaja por él (cola `correo_entrega`, ADR-0017) hasta el buzón de cada persona de Flota (`flota.vehiculos_modificar` en Logística). Antes se dejaba directamente en el buzón, sin pasar por SMTP. Si quien registra no tiene buzón, se deja como antes. La campana sigue avisando igual |
| Solo un usuario autorizado abre la foto | `GET /reparto/paradas/{id}/justificante` con `reparto.pruebas_entrega_ver` (el permiso de las pruebas de entrega: administración y jefe de Logística en la matriz, o quien lo reciba en el panel). Sin él, 403 y queda apuntado como `descarga` denegada; cada apertura autorizada también se apunta. La foto no va adjunta en el correo, para que no la vea quien no debe; el correo dice dónde abrirla |
| Pantalla | En «Rutas», «Ver paradas»: botón «Ver foto» en la parada fallida con foto (se abre debajo de la tabla, cabe en el móvil) o «Con foto» sin permiso |

Lecturas mías, avisadas en la PR: «usuario autorizado» = quien tiene `reparto.pruebas_entrega_ver`
(el permiso que ya protegía el DNI y la firma, RN-02) y se reparte desde el panel; el aviso se manda
desde el buzón de quien registra el intento, como los correos a solicitantes; la foto sigue siendo
opcional para el repartidor (la hoja dice «guarda una foto», no que sea obligatoria).

### Pruebas

| Caso | Qué comprueba | Resultado |
|---|---|---|
| T-HOJA-F01 | Tras un intento «ausente» con foto, la parada trae `justificante: true` y las demás `false`; Logística (Flota), el repartidor y Ventas reciben 403, sin sesión 401, administración 200 `image/png` con la foto; 404 para una parada sin foto; la auditoría tiene 3 denegadas y 1 apertura; el repartidor tiene el correo «Entrega fallida…» en «enviados» y Logística en «entrada», sin adjuntos y con «Foto del justificante: guardada» | Correcta |
| Frontend | Con el permiso se abre y se cierra la foto; sin él sale «Con foto», no hay botón y el simulado responde 403 | Correctas |

Pasadas: `reparto_real`, `reparto_casos_real`, `correo_entrega_smtp_real`, `notif_correo_real`,
`hoja_modelo_real`, `hoja_crud_real`, `qa_contrato_real`, `qa_permisos_rutas_real`, `orden_real`,
`qa_textos_real`, `contenidos_real`, módulos `reparto` y `correo`; clippy limpio; frontend de
«Rutas» y del reparto simulado 11/11.

### Errores encontrados

| Id | Error | Estado |
|---|---|---|
| B6-01 | Al añadir `con_justificante` a la consulta de paradas, la de paradas pendientes de una orden (que usa la misma fila sin esa columna) daba 500 en el seguimiento | Corregido: la columna tiene valor por defecto (`false`) en las consultas que no la piden |
| B6-02 | La limpieza de `reparto_real` no borraba la foto del justificante y, con el propietario por archivo del bloque 3 (clave ajena), no dejaba borrar al repartidor de la prueba | Prueba corregida: la limpieza borra también las fotos de los intentos |
| B6-03 | La prueba buscaba los apuntes con la entidad `reparto_parada`; el módulo apunta `parada` | Prueba corregida |

## Integración continua (GitHub Actions)

Las comprobaciones de GitHub volvieron a ejecutarse esa tarde (estaban paradas por la facturación de
la cuenta) y salieron en rojo. En local todo pasaba; las dos causas solo se ven con lo que usa la CI:

| Id | Error | Estado |
|---|---|---|
| CI-01 | Frontend: las 9 pruebas de `login.page.spec.ts` fallaban porque la prueba de aislamiento del simulado (T-FE-N06) ensucia los datos compartidos (`MOCK_USERS`) y, sin la caché de orden de Vitest, el inicio de sesión se ejecutaba justo después y buscaba a Nerea antes de que el simulado se restaurara. En `main` pasaba por el orden de los ficheros; esta PR, al añadir pruebas, lo cambió | Corregido: el inicio de sesión y el cambio de contraseña restauran el simulado (`reset()`) antes de tocar los datos compartidos. 441/441 también sin caché de orden |
| CI-02 | Backend: la CI usa `mariadb:lts`, que hoy es MariaDB 12.3 con `innodb_snapshot_isolation` activado. Dos operaciones simultáneas sobre la misma fila dan el error 1020 en vez de esperar: `rf31_solo_una_salida_concurrente…` (almacén) recibía un error interno en lugar de un conflicto y `rnf08_dos_subidas_simultaneas…` (documentos) perdía una de las dos subidas con 500 | Corregido: `nucleo` traduce 1020 y 1213 a 409 «vuelve a intentarlo», y la subida de versiones bloquea el documento antes de leer nada, así que la segunda espera y se guarda (RNF-08). Toda la batería pasa con MariaDB 12.3 (contenedor como el de la CI) y con la 10.11 local |

