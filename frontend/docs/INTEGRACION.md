# Integración frontend ↔ backend · amaSón

> El acceso (sesión, usuarios, roles, módulos), el **correo** y los **textos e imágenes de la
> aplicación** (`/contenidos`) usan el **contrato real** del servidor: `backend/openapi/openapi.json`. Desde el 15 dic 2026 el seguimiento público
> sale del módulo `envios` (`GET /api/v1/envios/seguimiento/{numero}`); el mapa en directo y la autorización a otra persona siguen siendo **[PROPUESTA]**.
> Actualizado el 15 dic 2026.

## 1. Qué es verificado y qué es propuesta

| Tipo | Contenido |
|---|---|
| **Verificado en el repositorio** | Rutas, cuerpos y errores de `ident`, `correo` y del núcleo en `backend/openapi/openapi.json`; el correo va por `features/mail/data/correo-servidor.ts` a `/api/v1/correo/...` cuando `GET /modulos` trae `correo` sin la marca de simulado; sesión web por cookie `amason_sesion` (ADR-0009); listados `{datos, pagina, tam, total}` y errores RFC 9457 con `codigo` (ADR-0010); roles y departamentos de la migración inicial; matriz de permisos aprobada `docs/requisitos/permisos/matriz-permisos.csv` |
| **Verificado en el repositorio (14 dic, clientes, proveedores y cuentas)** | Pantallas `/clientes` y `/proveedores` contra `/api/v1/terceros/{clientes,proveedores}` y alta, datos, contraseña, baja, reactivación y eliminación de cuentas en «Usuarios y roles» contra `/api/v1/ident/usuarios/...`. En la demo, si el servidor no tiene `terceros`, se simulan; los clientes se simulan también mientras los pedidos sean simulados, para que un pedido encuentre a su cliente **[PROVISIONAL]** |
| **Verificado en el repositorio (14 dic)** | `GET /ident/sesion` devuelve `permisos`: los vigentes del usuario (ver §4). La matriz solo se usa para los módulos simulados |
| **Nuevo en el backend (Marketplace → Logística, 15 dic 2026, [PROPUESTA · RL2], ADR-0015)** | Módulo `marketplace`: `GET /api/v1/marketplace/escaparate` y `/escaparate/{articulo_id}` públicos; `POST /api/v1/marketplace/compras` (cliente con `marketplace.comprar`) crea el pedido (canal `marketplace`) y la orden de envío; `GET /api/v1/marketplace/mis-compras`. Módulo `envios`: `GET /api/v1/envios/ordenes`, `GET /ordenes/{id}`, `POST /ordenes/{id}/estado` (`envios.ordenes_ver` y `envios.ordenes_gestionar`) y seguimiento público `GET /api/v1/envios/seguimiento/{numero}` con límite de peticiones. Pantallas en `features/marketplace/` y `features/logistica/` |
| **Nuevo en el backend (vendedor, avisos y devoluciones, 16 dic 2026, [PROVISIONAL · PI-112, PI-119, PI-120, PI-122], ADR-0018)** | `origen_stock` en `GET/PATCH /api/v1/catalogo/articulos` (pantalla `features/catalogo/`, `/catalogo/articulos`). Órdenes con `tipo` (`entrega`/`devolucion`), `recorrido`, `pasos`, `motivo`, `pago_vuelta`, y en la ficha `recogidas` y `siguientes` (la pantalla usa los del servidor); estados nuevos `recogida_pendiente`, `recogida`, `en_centro` y `devuelta`; filtro `tipo` en `GET /envios/ordenes`; `pasos` en el seguimiento público. `GET /marketplace/mis-compras` añade `devolucion_codigo`, `estado_devolucion`, `devolver_hasta` y `puede_devolver`; `POST /marketplace/compras/{pedido_id}/devolucion` (`{ motivo }`, 201 con `devolucion_codigo`; 409 si no está entregado, fuera de plazo o ya devuelto). El botón está en la ficha del pedido del cliente (`/pedidos/:id`). Los avisos al comprador los manda ahora el Marketplace al recibir los de Logística por HTTP firmado (no cambia nada en el frontend) |
| **Nuevo en el backend (preparar y cancelar, 18 dic 2026, [PROVISIONAL · PI-112], ADR-0023)** | `POST /api/v1/envios/ordenes/{id}/preparada` (`envios.ordenes_gestionar`, Almacén y Logística): deja preparados los paquetes de una orden en preparación; la ficha trae `preparada_en` (botón en `/logistica/ordenes/:id`). `POST /api/v1/envios/mis-envios/{pedido_id}/cancelacion` (`{ motivo }`, `envios.mis_envios_cancelar_devolver`, solo el cliente y solo lo suyo): cancela el envío también en reparto y devuelve `anterior` y `durante_reparto`; 404 si no es suyo, 409 si ya no se puede (botón en la ficha del pedido del cliente, `/pedidos/:id`). Los errores traen ahora `title` en castellano («Sin permiso», «No encontrado»…); el texto para el usuario sigue en `detail` |
| **Nuevo en el backend y hecho en el frontend (RR. HH., 16 dic 2026, [PROVISIONAL · PI-112])** | Módulo `rrhh` en `/api/v1/rrhh`: `empleados` (listado, ficha, alta, `PATCH`, baja con `?motivo`, `reactivar`, `eliminar`), `empleados/{id}/horario` (`GET`, `PUT` con `vigente_desde` y `turnos`), `horarios`, `calendario?desde&hasta` (93 días como mucho), `ausencias` (listado, alta aprobada, `aprobar`, `rechazar`, `DELETE`), `empleados/{id}/documentos` (cuerpo binario con `tipo`, `nombre`, `periodo` y `descripcion` en la URL; `…/{documento}/contenido`) y `mi-ficha` (`GET`, `POST /mi-ficha/ausencias`, `DELETE /mi-ficha/ausencias/{id}`). Pantallas `/plantilla` y `/mi-ficha` en `features/rrhh/`; simulado en `core/mock/mock-rrhh.ts` con las fichas 1 a 5 enlazadas a las cuentas de la demo |
| **Nuevo en el backend y hecho en el frontend (Flota, 16 dic 2026)** | Módulo `flota` en `/api/v1/flota`: `vehiculos` (listado con `estado`, `situacion` y `buscar`; ficha, alta, `PATCH`, baja con `?motivo`, `reactivar`, `eliminar`), `talleres` (listado, alta, `PATCH`, `DELETE` para la baja, `reactivar`, `eliminar`), `mantenimientos` (listado con `vehiculo_id` y `abiertos`, alta, `PATCH`; `…/{id}/factura` con el fichero en el cuerpo y `?nombre`, y `GET` para descargarla), `asignaciones` (listado con `sin_terminar`, alta con `desde` y `hasta` en RFC 3339, `…/{id}/terminar`), `repartidores` (con `ausente_hoy` y `vehiculo_actual`) y `mi-vehiculo`. Pantallas `/flota` y `/mi-vehiculo` en `features/flota/`; simulado en `core/mock/mock-flota.ts`, con los repartidores de `mock-rrhh.ts` |
| **Hecho en el frontend (Almacén, 17 dic 2026)** | Módulo `almacen` en `/api/v1/almacen` (ya estaba en el backend desde el 14 dic): `existencias` (`buscar`, `almacen_id`, `articulo_id`, `con_alerta`), `movimientos` (listado con `articulo_id`, `tipo`, `desde`, `hasta`; alta: 201 con movimiento o 200 sin él si el recuento coincide, 409 si quedaría en negativo; la `cantidad` de cada movimiento es la variación con signo), `alertas` (`estado`) y `…/{id}/atender`, `PUT umbrales/{articulo_id}` (`null` vuelve al general) y `almacenes` (ficha con `ubicaciones` y `unidades`, alta, `PATCH`, baja con `?motivo` y 409 si guarda existencias, `reactivar`; `…/{id}/ubicaciones` con alta, `PATCH` (`capacidad: null` la quita) y `DELETE` con 409 si un movimiento la cita). El movimiento admite `ubicacion_id`. Pantalla `/almacen` en `features/almacen/` (basada en la de la PR 101 de juanjito05; la pestaña «Almacenes» es `almacenes-gestion.ts`); simulado en `core/mock/mock-almacen.ts` |
| **Hecho en el frontend (Configuración e impuestos, 17 dic 2026)** | `GET /ident/parametros` (`{ datos }`) y `PATCH /ident/parametros/{clave}` con `{ valor }` (422 con `campo: valor` si no casa con el tipo); `GET /catalogo/impuestos?vigentes`, `POST /catalogo/impuestos` (409 si el código existe) y `PATCH /catalogo/impuestos/{id}` con `nombre` y `vigente_hasta` (o `null`). Pantallas `/configuracion` (`features/configuracion/`) y `/catalogo/impuestos` (`features/catalogo/impuestos.*`, con su propia `ImpuestosApi` hasta unificarla con la `CatalogoApi` de la PR 101); simulados en `core/mock/mock-parametros.ts` y `core/mock/mock-impuestos.ts`. `mensajeSinCampo()` (`core/api/api-error.ts`) quita el «dato no válido en «campo»:» de los 422 para enseñarlos junto al campo |
| **Hecho en el frontend (Puntos de recogida, 17 dic 2026)** | Módulo `puntos` en `/api/v1/puntos` (PR 43): `puntos` (listado con `estado`, `activo` y `buscar`; ficha, `PATCH` solo con lo cambiado, `DELETE` para la baja con `?motivo`, `reactivar`, `activar`, `desactivar`, `cuenta` con `POST`/`DELETE`, `eliminar`), `mi-punto` y `disponibles` (pública). El alta (`POST /puntos/puntos`) la hace «Solicitudes». La cuenta del comercio se busca en `GET /ident/usuarios?buscar=` y se filtra por `tipo = comercio` en la pantalla, porque el servidor no filtra por tipo. Pantallas `/puntos`, `/mi-punto` y `/puntos-disponibles` en `features/puntos/`; simulado en `core/mock/mock-puntos.ts`, con la cuenta de comercio `comercio@ejemplo.test`. Paquetes del punto (RF-64): `GET /envios/mi-punto/paquetes`, `POST /envios/mi-punto/paquetes/{codigo}/llegada` y `…/entrega` (`nombre`, `documento`, `firma` en data-URL PNG); la compra admite `punto_recogida` y el seguimiento trae `punto_recogida` y `recoger_antes_de`; estado nuevo `en_punto`. El simulado siembra cuatro paquetes (PED-2051 a PED-2054) en el punto PUN-000001 la primera vez que se piden |
| **Nuevo en el backend y hecho en el frontend (Facturación, 16 dic 2026)** | Módulo `facturacion` en `/api/v1/facturacion`: `facturas` (listado con `estado_pago`, `tipo`, `desde`, `hasta`, `cliente_id`, `pedido_id`; ficha con líneas, albaranes y cobros; `…/pdf`, `…/rectificar` con `motivo`, `…/cobros`), `facturas/cierre`, `iva?anio`, `pedidos/{id}/cobro` (la factura sale sola, PI-66), `albaranes` (alta con líneas por número de línea del pedido, `entregar`, `anular`), `pagos` y `…/reembolsos` (responde con la factura afectada, `factura_reembolsada` y la `rectificativa` parcial si la hay; estado de cobro `reembolsada` y `rectificativas_parciales` en la ficha, 18 dic 2026), `clientes/{id}/condiciones`, `reclamaciones` y, para el cliente, `mis-facturas` (ficha, `pdf`, `pagar`). Pantalla `/facturacion` en `features/facturacion/`; simulado en `core/mock/mock-facturacion.ts` |
| **Nuevo en el backend y en pantalla (Compras, 17 dic 2026, HU-49, [PROVISIONAL · PI-113, PI-120])** | Módulo `compras` en `/api/v1/compras`: `pedidos` (listado con `estado`, `proveedor_id`, `almacen_id`, `pedido_venta_id`, `articulo` (texto), `buscar`, `desde` y `hasta`; ficha con líneas, unidades recibidas y totales; alta en borrador con `proveedor_id`, `almacen_destino_id`, `pedido_venta_id` opcional y `lineas` `{ articulo_id, cantidad, precio_unitario? }`; `PATCH` solo en borrador), `POST /pedidos/{id}/enviar`, `/confirmar`, `/cancelar?motivo=`, `/reactivar` y `/eliminar` (permisos `compras.pedidos_*`). Recepción (17 dic): `POST /pedidos/{id}/recepciones` con `{ albaran_proveedor, lineas: [{ linea, cantidad, ubicacion_id? }] }` → 201 `{ estado, movimientos }` (409 si no está enviado o llega de más); la ficha trae `recepciones` (`movimiento_id`, `linea`, `cantidad`, `momento`, `observaciones` con el albarán) [PROVISIONAL · D-01: la registra Compras]. Facturas de proveedor (17 dic, [PROVISIONAL · PI-112]): `GET/POST /facturas` (filtros `proveedor_id`, `pedido_id`, `estado_pago`, `numero`, `desde`, `hasta`), `GET/PUT /facturas/{id}` con `{ proveedor_id, numero_proveedor, pedido_id?, fecha, vencimiento?, total, impuestos: [{ porcentaje, base_cent, cuota_cent }], documento_id? }` → `{ id, diferencia_cent }` (PUT solo sin pagos, 409); `GET/POST /facturas/{id}/pagos` (`{ fecha?, importe, metodo, referencia? }`, sensibles, 409 si supera el total); `GET /iva?anio=&trimestre=` (sin ellos, el trimestre actual). Pedido automático (17 dic, [PROVISIONAL · PI-99, D-02]): `POST /reposicion` («Revisar ahora», `compras.pedidos_crear`) → `{ almacen_destino_id, creados: [{ id, codigo, pedido_venta_id, proveedor_id, lineas }], sin_proveedor }`; avisos `compras.borrador_automatico` y `compras.sin_proveedor`. Margen y exportación (17 dic, [PROVISIONAL · PI-99, D-06]): `GET /margen?desde=&hasta=` → `{ desde, hasta, pedidos: [{ pedido_venta_id, pedido_codigo, estado_venta, compras, fecha, venta, compra, margen }], venta, compra, margen }` (bases sin IVA; `compras.pedidos_ver` y `compras.facturas_ver`); `GET /exportar/{facturas|pagos|iva}?desde=&hasta=&anio=` devuelve `text/csv` (UTF-8 con BOM, `;`) con `Content-Disposition` para descargar; aún sin botón en pantalla. Pantallas en `features/compras/` (`/compras`, `/compras/nuevo`, `/compras/:id`, `/compras/facturas`, `/compras/facturas/:id`), con simulado en `core/mock/mock-compras.ts`; el destino se elige con `GET /almacen/almacenes` |
| **[PROPUESTA]** | `/mail/*` y `/directory/*` (solo los atiende el simulado, en desarrollo y en la demo) y seguimiento público por número de pedido, sin cuenta ni código (`/seguimiento/pedidos/{numero}`; decisión del 13 dic 2026 sobre el PI-71), y hoja de ruta y escaneo de bultos del repartidor (`/reparto/mi-ruta`, `/reparto/lecturas`, con la prueba de entrega —documento y firma— marcada **[PROVISIONAL, PI-112]**; solo en el simulado de desarrollo) |
| **Nuevo en el backend (correo)** | `GET /api/v1/correo/carpetas` (totales y no leídos de las 6 carpetas, sin pedir página); carpetas `borradores`, `archivo` y `spam` en `GET /mensajes?carpeta=`; `POST /mensajes/{id}/mover` con `{carpeta}` (archivar, desarchivar, «no es spam»); borradores en `POST /borradores`, `PUT /borradores/{id}` y `POST /borradores/{id}/enviar` (descartar = `DELETE /mensajes/{id}`, a la papelera); los mensajes traen `borrador`; reglas del filtro de spam en `/api/v1/correo/reglas` (permiso `correo.reglas_gestionar`, RF-99). `POST /correo/entrada` responde 202 en todos los casos válidos. Detalle en `backend/openapi/openapi.json` |
| **Nuevo en el backend (correo real con una cuenta, 15 dic 2026; decidido el 16 dic, PI-86)** | `GET /api/v1/correo/buzon` trae `direccion_externa` cuando el servidor sale al exterior por una sola cuenta real (`AMASON_CORREO_CUENTA`): es la dirección que el trabajador tiene que dar a los de fuera (por ejemplo `amason.erp+ana.lopez@gmail.com`). Si no viene, se usa `direccion`. Conviene mostrarla en la cabecera del correo, con una clave de contenidos nueva |
| **Nuevo en el backend (buzones de departamento, RF-93)** | `GET /api/v1/correo/buzones` lista el buzón propio y los de departamento a los que tiene acceso el usuario (con `id`, `direccion`, `departamento` y `no_leidos`). Para trabajar en uno de departamento se añade `?buzon=<id>` a `GET /mensajes`, `GET/PATCH/DELETE /mensajes/{id}`, `/hilo`, `/restaurar`, `/mover`, `GET /carpetas` y `POST /borradores/{id}/enviar`, y `"desde": "<id>"` en el cuerpo de `POST /mensajes`, `POST /borradores` y `PUT /borradores/{id}`. Sin ellos, el buzón propio, como hasta ahora. Administración los crea con `POST /correo/buzones` y los suspende o da de baja con `PATCH /correo/buzones/{id}` (`correo.cuentas_gestionar`) |
| **Nuevo en el backend (adjuntos del correo)** | Se adjunta a un borrador: `POST /api/v1/correo/borradores/{id}/adjuntos?nombre=<fichero>` con el fichero tal cual en el cuerpo y su tipo en `Content-Type` (responde `{id}` del documento); se quita con `DELETE /borradores/{id}/adjuntos/{documento}`. Los mensajes traen `adjuntos: [{id, nombre, tipo_mime, tamano_bytes}]` y se descargan con `GET /correo/mensajes/{id}/adjuntos/{documento}`. Admiten `?buzon=` como el resto. Hasta 20 adjuntos y 25 MB por correo (validado el 16 dic 2026); si se pasa, 413 o 422 con `campo` `adjunto`. `POST /mensajes` no lleva adjuntos: para enviar con adjuntos se usa un borrador |
| **Nuevo en el backend (correo de fuera y programas de correo)** | Los correos que llegan de un colaborador validado (formulario, POP3 o IMAP) ya traen sus `adjuntos` como los internos, y se descargan igual. Cada trabajador puede leer su buzón con Thunderbird u otro programa por IMAP o POP3 (ver `backend/README.md`); lo que marque o mueva allí se ve en la web. Administración, superadministración y jefes de departamento pueden además enviar desde el programa (permiso nuevo `correo.programa_enviar`, ya en `matriz-permisos.ts`); lo enviado aparece en «enviados» como si se hubiera escrito en la web |
| **Nuevo en el backend (correo interno por SMTP, 16 dic 2026)** | El correo entre trabajadores que se envía con `POST /api/v1/correo/mensajes` o `POST /borradores/{id}/enviar` viaja por el SMTP propio del servidor (decisión del Product Owner, RNF-17). La respuesta y la copia de «enviados» no cambian, pero la copia del destinatario aparece un instante después (normalmente menos de un segundo), no en la misma petición. Al refrescar la bandeja conviene no dar por hecho que ya está. El correo de remitentes automáticos (`no-reply@`…) ya no abre solicitudes de colaboración |
| **Nuevo en el backend (correo con el exterior por SMTP y POP3)** | Lo que se escribe a un colaborador o a un contacto de confianza sale por SMTP desde una cola con reintentos; la copia de «enviados» trae `envio_externo`: `pendiente`, `enviado` o `error` (no viene en los correos internos). Sería útil mostrarlo junto al correo enviado («Pendiente de salir», «Enviado», «No se pudo entregar»). El correo de fuera puede llegar también por POP3 y aparece en el buzón como cualquier otro, dentro de su conversación si es una respuesta. Sin servidores configurados todo sigue simulado (PI-86) y `envio_externo` se queda en `pendiente` **[PROPUESTA]** |
| **Nuevo en el backend (avisos por correo a clientes, 17 dic 2026, ADR-0025)** | Sin rutas nuevas. Al comprar en el Marketplace, el cliente recibe en la campana el aviso `marketplace.compra_confirmada` (entidad `pedidos_pedido`, con el código de pedido, el total, la factura y el código de seguimiento en el texto) y, si el servidor tiene SMTP, el mismo aviso por correo con la factura en PDF. Los cambios de estado (`envios.estado_cambiado`) siguen llegando todos a la campana; por correo solo los momentos clave. La campana puede abrir el pedido desde la referencia del aviso; no hace falta mostrar si el correo salió |
| **Nuevo en el backend y en el frontend (productos de clientes, 18 dic 2026, RF-146, [PROPUESTA])** | El cliente propone productos en `/mis-productos` (`features/marketplace/productos/`, permiso `marketplace.mis_productos_proponer`) contra `GET/POST /api/v1/marketplace/mis-productos`, `PUT /mis-productos/{id}` y `POST /mis-productos/{id}/retirar`. Administración los revisa en `/marketplace/productos` (`marketplace.productos_publicar`) contra `GET /api/v1/marketplace/productos?estado=`, `POST /productos/{id}/publicar` (`{ impuesto, precio_venta_centimos?, codigo_articulo? }`), `/rechazar` y `/retirar` (`{ motivo }`, obligatorio). Al publicar aparece en el escaparate como artículo «del vendedor». Simulado en `core/mock/mock-productos.ts` (no añade el artículo al escaparate simulado). Avisos `marketplace.producto_propuesto` (a administración) y `marketplace.producto_revisado` (al cliente) |
| **Hecho en el frontend (campana de avisos, 18 dic 2026, RF-55, RNF-12)** | La campana de la barra superior (`shared/campana-avisos.ts`) usa `GET /api/v1/notif/avisos/resumen` para el número sin leer, `GET /api/v1/notif/avisos?tam=20` al abrirla, `POST /notif/avisos/{id}/leer` al pulsar un aviso, `POST /notif/avisos/{id}/confirmar` en los que piden confirmación y `POST /notif/avisos/leer-todos`. Solo aparece con `notif.mis_avisos_ver` y el módulo `notif` activo. [PROVISIONAL · RNF-12] De momento pregunta el resumen cada 30 s; falta engancharla al canal `/api/v1/eventos` y abrir el pedido desde la referencia. Sustituye a la campana de la pantalla de correo, que no hacía nada |
| **Hecho en el frontend (gestión documental, 14 dic)** | Pantalla `/documentos` contra `/api/v1/docs/...` (contrato de `backend/crates/api/src/docs.rs`): carpetas, subidas con el fichero tal cual en el cuerpo, versiones, vínculos, búsqueda y papelera. Probada contra el servidor Rust con MariaDB. Avisos para el backend: en `openapi.json` el esquema `CarpetaApi` de docs queda tapado por el del correo (se llaman igual); la carpeta trae `estado` `activa` y el documento `activo`; `creado_por` y `subido_por` son el id del usuario, no su nombre, así que la pantalla aún no enseña quién subió cada versión |
| **Hecho en el frontend (auditoría, 14 dic)** | Pantalla `/auditoria` contra `GET /api/v1/ident/auditoria` con los filtros `usuario`, `desde`, `hasta`, `accion`, `modulo` y `resultado`. Como cada consulta añade un apunte (P-05), la pantalla fija `hasta` al instante en que empieza cada búsqueda y pagina con ese corte. El desplegable de empleados sale de `GET /ident/usuarios` (si no hay `ident.usuarios_ver`, se filtra pulsando el nombre en una fila). Probada contra el servidor Rust con MariaDB (administración y jefa de Almacén). En el simulado de desarrollo hay actividad ficticia y se apunta lo que se hace en él. El servidor apunta además las lecturas denegadas de cualquier módulo (`entidad` = la ruta pedida, `valores_despues` = `{ruta, permiso}`), la consulta de fichas de clientes y proveedores (`accion` `consulta`, sin contenido) y el cierre de sesión como `acceso` con `evento: cierre_sesion`; la pantalla los nombra «Consulta de /ruta» y «Cierre de sesión». La auditoría de la actividad de los trabajadores sigue **[PROVISIONAL, PI-112]** |
| **Hecho en el frontend (solicitudes de colaboración, 15 dic)** | Pantalla `/solicitudes` (menú «Solicitudes», permiso `terceros.solicitudes_ver`) contra `/api/v1/terceros/solicitudes`: cola con filtro de estado y buscador, ficha con el correo recibido y la conversación, y con `terceros.solicitudes_resolver` responder, aceptar (`/aprobar` como empresa cliente o proveedor; como punto de recogida, `POST /api/v1/puntos/puntos` con `solicitud_id`, si el usuario tiene `puntos.puntos_crear`) y rechazar con motivo. Desde una aceptada, «Escribirle un correo» abre `/correo?para=<dirección>` con la ventana de redactar rellena. El servidor manda además por correo al solicitante la respuesta y el resultado (desde el buzón de quien resuelve, con copia en «enviados») **[PROPUESTA]**. La ventana de redactar ya no rechaza las direcciones que no son @amason.es: a quién se puede escribir lo decide el servidor (RN-19) |
| **Pendiente en el frontend** | Pasar las pantallas a claves y leer los textos e imágenes de `/api/v1/contenidos`, con su copia de respaldo y la pantalla «Contenidos» (RF-139, RF-140; el backend ya lo tiene, ver §7); formulario público «Escribir a amaSón» (`POST /api/v1/correo/entrada`, PI-86); adjuntos del correo (PI-90; el backend ya los tiene); recuperar contraseña (PI-69) |

Probado contra el servidor Rust en marcha (acceso, usuarios y correo) el 13 dic 2026, además de con el contrato, las pruebas y el simulado.

## 2. Cómo arrancar

```powershell
npm ci
npm start                # simulado en memoria → http://localhost:4200
npm run start:servidor   # servidor real por proxy → http://localhost:4200
npm run start:demo       # servidor real + correo y seguimiento simulados → http://localhost:4200
npm test                 # pruebas (Vitest)
npm run permisos         # regenera los permisos desde la matriz aprobada
```

| Comando | Entorno | Backend |
|---|---|---|
| `npm start` | `environment.development.ts` | **Simulado**, en memoria (`mockBackend: MOCK_SETUP`) |
| `npm run start:servidor` | `environment.servidor.ts` | **Real**: `/api` por `proxy.conf.json` a `http://localhost:8080` |
| `npm run start:demo` | `environment.demo.ts` | **Real** para `ident` (como `servidor`); correo y seguimiento por número de pedido **simulados** en el navegador (`core/mock/demo-backend.ts`). Solo para demostraciones **[PROVISIONAL]** |
| `ng build` (producción) | `environment.ts` | **Real**, mismo dominio bajo `/api/v1` |
| `npm run build:conectado` | `environment.conectado.ts` | **Real** desde otro origen (ejecutables conectados, ADR-0014): sesión por token y servidor buscado al arrancar (`core/api/servidor-conectado.ts`) **[PROVISIONAL · PI-72]** |

- Para el servidor real, en `backend/` (detalles en `backend/README.md`): `.env` con `AMASON_BD_URL` y `AMASON_MODULOS=ident,docs,terceros,puntos,correo,catalogo,pedidos,almacen`; `cargo run -p servidor -- migrar`; la primera vez, `cargo run -p servidor -- alta-superadmin <correo> "<Nombre>"`; y `cargo run -p servidor`. El proxy hace que la cookie (`SameSite=Strict`, `Path=/api`) funcione en desarrollo.
- Usuarios de prueba del simulado: en `src/app/core/mock/mock-data.ts` (`MOCK_USERS`); la contraseña es la constante `MOCK_PASSWORD`. El botón del login rellena la cuenta del administrador. `nerea.castro@amason.es` tiene que cambiar la contraseña inicial. Para probar el escaneo de bultos (`/reparto/escanear`) entra como el repartidor `sergio.pardo@amason.es`; los códigos de su ruta son `AMS-2038-01`, `AMS-2038-02`, `AMS-2041-01` y `AMS-2017-01` (recogida).
- **El simulado no entra en producción ni en `servidor`**: solo lo importa `environment.development.ts` (vía `core/mock/mock-setup.ts`).
- El simulado guarda la sesión en memoria: al recargar la página hay que volver a entrar.

## 3. Estructura de la capa de conexión

| Fichero | Qué hace |
|---|---|
| `core/auth/ident.models.ts` | Tipos del contrato real (`RespuestaSesionActual`, `Pagina<T>`, `Problema`…) |
| `core/auth/auth.service.ts` | `POST/GET/DELETE /ident/sesion`, `cambiar-contrasena`, `GET /modulos`; usuario en una señal. Al entrar usa la `sesion` que trae la respuesta del `POST` (si no viene, hace el `GET`); al arrancar pide `/modulos` y la sesión a la vez (ADR-0022) |
| `core/auth/auth.interceptor.ts` | `withCredentials` en nuestra API (en los ejecutables conectados, `Authorization: Bearer` sin cookie); 401 → login; 409 con contraseña inicial → `/cambiar-contrasena` |
| `core/api/servidor-conectado.ts` | Solo ejecutables conectados (ADR-0014, ADR-0016): busca el servidor de la red local al arrancar (manual, las del equipo del servidor en `conexion.local.json`, última buena, `127.0.0.1:8080`, todas a la vez con `GET /salud?bd=no`, que no consulta la BD, y, si nada responde, su propia subred con la orden nativa `direcciones_locales` de `src-tauri`; ADR-0022) y guarda el token. Mientras tanto `index.html` muestra «Conectando…» |
| `core/auth/app-modules.ts` | Opciones del menú por permiso y `IdentApi` (`/ident/usuarios`, `/ident/roles`) |
| `core/auth/matriz-permisos.ts` | **Generado** por `npm run permisos` desde la matriz aprobada. No se edita a mano |
| `core/api/api-error.ts` | Traduce el `Problema` del servidor (`codigo`, `campo`) a mensajes |
| `features/solicitudes/solicitudes.api.ts` | Solicitudes de colaboración: `/terceros/solicitudes` (cola, ficha, responder, aprobar, rechazar) y `POST /puntos/puntos` para aceptar un punto de recogida |
| `features/terceros/terceros.api.ts` | Clientes y proveedores: `/terceros/clientes` y `/terceros/proveedores` (listar con filtros, ficha, alta, `PATCH` solo con lo que cambia, baja con `?motivo=` y reactivar) |
| `core/mock/` | Simulado (solo desarrollo y pruebas) |

## 4. Cómo se decide lo que ve cada usuario

1. Al entrar, la respuesta de `POST /api/v1/ident/sesion` trae en `sesion` lo mismo que `GET /api/v1/ident/sesion` (ADR-0022): los roles (`rol` + `departamento`), `es_superadministrador`, `debe_cambiar_contrasena` y `permisos`: los códigos que el usuario tiene **ahora**, leídos de las concesiones vigentes (P-21). Al superadministrador le llega el catálogo entero.
2. El front usa esos permisos. Para los módulos que responde el simulado (versión «simulado» en `GET /modulos`), que el servidor no conoce, añade los de la matriz aprobada (`PERMISOS_POR_ROL`); el superadministrador tiene todos (`toUser` en `auth.service.ts`). Si un servidor antiguo no envía `permisos`, se deducen de la matriz como antes.
3. La pantalla «Usuarios y roles» da de alta cuentas con su rol inicial (`POST /ident/usuarios`), cambia su nombre o correo (`PATCH /ident/usuarios/{id}`), restablece su contraseña (`POST /ident/usuarios/{id}/restablecer-contrasena`), las da de baja, las reactiva y las elimina (`DELETE /ident/usuarios/{id}`, `POST …/reactivar`, `POST …/eliminar`), asigna y retira roles (`POST/DELETE /ident/usuarios/{id}/roles`), crea, renombra, da de baja y reactiva roles (`/ident/roles`) y concede y retira permisos (`/ident/roles/{codigo}/permisos`). Tras cada cambio vuelve a pedir `GET /ident/sesion`, para que el menú propio cambie sin cerrar sesión; los demás usuarios lo ven al recargar o entrar.
4. `GET /api/v1/modulos` dice qué módulos están activos. Una opción con permiso cuyo módulo no está activo aparece en el panel como «Pendiente en el servidor». El correo solo se ofrece si el módulo `correo` está activo y se tiene `correo.mi_buzon_usar`.
5. El servidor vuelve a comprobar cada permiso (403 `prohibido`): la interfaz solo oculta, no protege.

## Avisos en tiempo real: canal WebSocket `/api/v1/eventos` (RNF-12, ADR-0010)

Verificado en el backend (prueba `backend/crates/api/tests/eventos_real.rs`). Un único canal por pantalla abierta que envía los avisos de `notif` en cuanto se crean; sustituye a preguntar por `GET /api/v1/notif/avisos/resumen` cada pocos segundos, que queda solo como respaldo.

**Abrir el canal** (misma máquina y puerto que la API, `ws://` o `wss://` según sea `http` o `https`):

- Web, con la cookie de sesión: `new WebSocket("wss://<servidor>/api/v1/eventos")`; la cookie `amason_sesion` va sola.
- Aplicación (Tauri) o cualquier cliente con token, como el navegador no deja poner `Authorization` en un WebSocket, se pasa en los subprotocolos: `new WebSocket(url, ["amason", "amason.token." + token])`. El servidor acepta el subprotocolo `amason`.
- Sin sesión válida, la apertura falla con 401 (el navegador solo verá el evento `error` y un cierre 1006). Si falta cambiar la contraseña inicial, 409.

**Mensajes** (texto JSON, del servidor al cliente; lo que envíe el cliente se ignora):

```json
{"modulo": "nucleo", "tipo": "conectado", "datos": {"usuario_id": "12"}, "momento": "2026-12-14T12:00:00.000Z"}
{"modulo": "notif", "tipo": "resumen", "datos": {"no_leidos": 3, "criticos_no_leidos": 1, "sin_confirmar": 1, "ultimo_id": "88"}, "momento": "…"}
{"modulo": "notif", "tipo": "aviso", "datos": { …mismo objeto que en GET /api/v1/notif/avisos… }, "momento": "…"}
```

- `resumen` llega al abrir y cada vez que cambia (aviso nuevo, leído o confirmado, también desde otra pantalla): sirve para el globo de la campana.
- `aviso` llega por cada aviso nuevo, del más antiguo al más reciente. Si `prioridad` es `critica`, se muestra al momento aunque el usuario esté en otra pantalla; si `requiere_confirmacion`, con el botón de confirmar (`POST /api/v1/notif/avisos/{id}/confirmar`).
- Los avisos anteriores a abrir el canal no se reenvían: se piden con `GET /api/v1/notif/avisos`.
- Puede haber más `modulo`/`tipo` en el futuro: lo que no se conozca se ignora.
- `reparto`/`posicion` (simulador del reparto, ADR-0023): posición de una furgoneta en ruta cada 2 s. Con `reparto.posiciones_ver` (pantalla «Tráfico») llega completa: `{"ruta_id": "3", "vehiculo_id": "5", "latitud": 36.7213, "longitud": -4.4214}`. El cliente dueño de una entrega a la que le quedan menos de 7 paradas (RN-26) la recibe sin `vehiculo_id` y redondeada a 3 decimales **[PROVISIONAL · PI-110]**. Solo llega con el simulador encendido (`GET/PUT /api/v1/reparto/simulador`); la posición de partida de la pantalla «Tráfico» llegará con la PR 7 del plan.

**Cierre y reconexión:** si la sesión caduca, se cierra o la cuenta se bloquea, el servidor cierra con el código **4401** (se comprueba cada minuto): hay que volver a entrar o renovar la sesión y abrir otro canal. Con cualquier otro cierre (red, reinicio del servidor), reconectar con espera creciente (1 s, 2 s, 4 s… hasta 30 s) y, al reconectar, pedir `GET /api/v1/notif/avisos?no_leidos=true` para no perder nada.

Los textos de los avisos (`titulo`, `cuerpo`) ya vienen resueltos del servidor; los de la interfaz alrededor (botones, rótulos) son claves de contenidos (RF-139).

## 5. Preguntas para el backend [VALIDAR]

1. ~~¿Podéis añadir `permisos` a `GET /ident/sesion`?~~ Hecho el 14 dic (§4).
2. CORS y orígenes de Tauri (`tauri://localhost`, `http://tauri.localhost`) para la aplicación, que usará `tipo: "aplicacion"` y Bearer.
3. Seguimiento público: ¿lo implementáis con la propuesta de `docs/api/openapi.yaml` adaptada a vuestras convenciones? (El correo ya está resuelto con `/api/v1/correo`.)
4. ¿Habrá protección CSRF además de `SameSite=Strict`? Si es con cabecera, el front la añadiría en el interceptor.

## 6. Flujo de entrada

1. `/paquete` es la primera pantalla pública (seguimiento sin cuenta, [PROPUESTA]). Si el módulo de envíos no está activo, lo avisa y ofrece iniciar sesión.
2. `/login` ya no exige un paquete: trabajadores, clientes y comercios entran con su correo.
3. Con la contraseña inicial, el servidor responde 409 a todo salvo la sesión: el front lleva a `/cambiar-contrasena` (10 a 128 caracteres, sin espacios al principio ni al final y distinta del correo; la contraseña nunca se recorta al entrar, el correo sí). Al cambiar la contraseña inicial, el servidor da la bienvenida una sola vez por cuenta (18 dic 2026, ADR-0025): el trabajador la encuentra en su bandeja de entrada del correo y el cliente o comercio, en la campana de avisos y en su correo. El front no tiene que hacer nada.
4. Tras entrar (o cambiar la contraseña), todos van a `/panel` («Mi panel»), salvo que el login se abriera desde otra pantalla (`returnUrl`, p. ej. el carrito del Marketplace).

## Versión móvil y animaciones

- Por debajo de 720 px (`Viewport.mobile`) el correo cambia a la versión móvil:
  cabecera con buscador, lista con avatares, lectura a pantalla completa,
  redactar a pantalla completa, botón flotante y menú de carpetas lateral.
- Las animaciones respetan `prefers-reduced-motion`.

## Seguimiento público del paquete y mapas (OpenStreetMap)  [PROPUESTA · VALIDAR con backend]

**Flujo:** `/paquete` → **`/seguimiento/:id`** (público, sin cuenta) → opcionalmente «Iniciar sesión» (`/login`; el ID del paquete ya está guardado).

**Regla de las 7 paradas:** si el paquete va en una ruta de hoy y quedan **menos de 7 paradas pendientes** hasta la suya (incluida), se activa el **seguimiento en directo** y **se envía el aviso** con el enlace al destinatario. El umbral está en `parametro.seguimiento.umbral_paradas`. El aviso se registra una sola vez por envío en `notif_notificacion` con `notif::interfaz::avisar` (`evento = 'envios.seguimiento_en_directo'`: los eventos llevan delante el módulo que avisa; `canal = 'correo'`, `destino_externo` = email del destinatario).
- [VALIDAR] El envío real del correo externo no está hecho: el correo de la plataforma es solo interno (RN-19), así que hace falta decidir con qué servicio salen los avisos a clientes.
- Con 7 o más paradas, la página muestra cuántas quedan y una barra de progreso, y vuelve a consultar cada 30 s hasta que se activa. En directo refresca cada 4 s y, entre actualizaciones, la furgoneta se anima de forma continua por las calles del recorrido (sin saltos).

**Mapas y rutas:**
- Mapa: **Leaflet** con las teselas de **OpenStreetMap** (`tile.openstreetmap.org`), con su atribución obligatoria.
- Rutas por calles: **OSRM** (`router.project-osrm.org`), que calcula sobre datos de OpenStreetMap. El servidor las pediría y guardaría; si OSRM no responde, se dibujan líneas rectas (`live.source = 'linea'`).
- Los servidores públicos de OSM y OSRM solo valen para desarrollo y demos, porque tienen límites de uso. En producción habría que montar OSRM propio o contratar un proveedor de teselas.

**Endpoint:** real en `GET /api/v1/envios/seguimiento/{numero}` desde el 15 dic 2026; el bloque `live` de abajo solo lo añade el simulado. Propuesta original: `GET /seguimiento/pedidos/{numero}` (sin sesión, máximo 120 consultas por minuto por IP). Devuelve el número de pedido, el código del envío que lo lleva, el estado, el historial visible para el cliente, el destino solo con CP y localidad, y `live` (paradas restantes, furgoneta, destino aproximado a ~100 m, recorrido pendiente y minutos estimados).
- [VALIDAR privacidad] Cualquiera con el ID ve la posición de la furgoneta y el recorrido. Se ocultan las demás paradas y la dirección exacta.

**Paquetes de prueba del simulado:** AMS-2038 (en directo), AMS-2017 y AMS-2041.

## 7. Textos e imágenes desde la base de datos (RF-139, RF-140, RN-27)

Requisito del 14 dic 2026: todo texto e imagen que ve el usuario se guarda en la base de datos y se
cambia sin tocar el código. Modelo en `docs/bd/modelo` (`nucleo_contenido_*`), decisión en
`docs/adr/0012-contenidos-en-base-de-datos.md`. **El backend ya lo sirve** (contrato real,
etiqueta `contenidos` de `backend/openapi/openapi.json`); falta que el frontend lo use.

**Rutas** (todas bajo `/api/v1/contenidos`; claves `pantalla.elemento`, idioma por defecto `es`):

| Ruta | Sesión | Para qué |
|---|---|---|
| `GET /contenidos?pantalla=comun,acceso` | No | Textos (`{clave: valor}`) e imágenes (`{clave: {url, huella, texto_alternativo, ancho, alto}}`) de esas pantallas; sin `pantalla`, todas. Responde con `ETag`; con `If-None-Match` igual, **304** sin cuerpo |
| `GET /contenidos/imagenes/{clave}?idioma=es&v=…` | No | La imagen. Usar tal cual la `url` del listado: lleva la huella en `v` y se guarda en caché un año (si la imagen cambia, cambia la `url`) |
| `POST /contenidos/fallos` | No | `{pantalla, claves: [...], motivo: "falta" \| "sin_conexion"}` cuando se usa la copia de respaldo (RN-27). Se apunta en el registro del servidor; responde 204 |
| `GET /contenidos/gestion/pantallas` | `ident.contenidos_gestionar` | Pantallas con cuántos textos e imágenes tiene cada una |
| `GET /contenidos/gestion/textos?pantalla=&buscar=` | idem | Textos para el editor: `valor`, `longitud_max`, `marcadores`, `descripcion`, `version`, último cambio |
| `GET /contenidos/gestion/imagenes?pantalla=&buscar=` | idem | Fichas de las imágenes (sin el fichero; `url` para verlo) |
| `PUT /contenidos/textos/{clave}` | idem | `{valor, version, motivo?}`. **409** si `version` ya no es la vigente (otra persona guardó antes); **422** si queda vacío, pasa de `longitud_max` o no conserva los `marcadores` |
| `PUT /contenidos/imagenes/{clave}?version=N&texto_alternativo=&motivo=` | idem | Sustituir la imagen: **el cuerpo es el fichero tal cual** (`fetch(url, {method: 'PUT', body: fichero, headers: {'Content-Type': fichero.type}})`), no multiparte. PNG, JPG, WebP o SVG de 2 MB como máximo; 415 si el tipo no es de imagen, 422 si no es válida |
| `PATCH /contenidos/imagenes/{clave}` | idem | `{texto_alternativo, version, motivo?}`: solo el texto alternativo |
| `GET /contenidos/{textos\|imagenes}/{clave}/versiones` | idem | Historial: `version_vigente` y `anteriores` (`{datos, pagina, tam, total}`, de la más reciente a la más antigua, con `sustituida_en`, `sustituida_por` y `motivo`); en imágenes, `url` de cada versión |
| `GET /contenidos/imagenes/{clave}/versiones/{n}` | idem | Imagen de una versión anterior, para la vista previa |
| `POST /contenidos/{textos\|imagenes}/{clave}/versiones/{n}/restaurar` | idem | `{version, motivo?}` (versión vigente que ve el editor). Es un cambio más: crea otra versión |

Cada cambio se publica al guardarlo, guarda la versión anterior y queda en la auditoría
(`GET /ident/auditoria`). Contenidos sembrados hoy: `comun.cargando`, `comun.logotipo` (el
logotipo de `public/marca/logo.png`) y los cinco de `acceso.*`. Cada pantalla nueva siembra sus
claves en la migración de su módulo (ver `docs/guia-modulos.md`, §7).

Cómo usarlo en el frontend:

- **Claves, no textos.** Las plantillas no llevan texto escrito: piden `pantalla.elemento`
  (`acceso.boton_entrar`) a un servicio de contenidos con señales, por ejemplo con una tubería
  `{{ 'acceso.titulo' | t }}` e imágenes con `[src]="img('comun.logotipo')"` y su texto alternativo.
- **Carga.** Al arrancar se piden las pantallas `comun` y la de la ruta; se guardan en caché local
  con su `ETag` y solo se vuelven a descargar si cambian (RNF-03). Los marcadores `{nombre}` los
  sustituye el cliente.
- **Respaldo (RN-27).** Si el servidor no responde o falta una clave, se usa una copia de respaldo
  incluida en la compilación, generada desde los datos iniciales de la base de datos, y se avisa
  con `POST /contenidos/fallos`; nunca se muestra la clave ni una pantalla vacía.
- **Simulado y ejecutables de demostración.** El simulado sirve los contenidos desde esa misma copia,
  porque los ejecutables de demostración no se conectan al servidor. Los ejecutables conectados
  (ADR-0014) los piden al servidor real, como la web.
- **Editor (RF-140).** Pantalla «Contenidos» por pantalla y clave, con vista previa, historial y
  restaurar; permiso `ident.contenidos_gestionar`, del administrador y el superadministrador
  (PI-115). Enviar siempre la `version` que se editó y, ante un 409, recargar y avisar.
- **Idiomas.** El parámetro `idioma` queda preparado para RNF-16; en la primera versión solo `es` (PI-113).
