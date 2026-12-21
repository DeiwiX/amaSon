# Informe de QA · 14 dic 2026

Al final están [cómo ejecutar las pruebas](#9-cómo-ejecutar-las-pruebas) y el [prompt para corregir los defectos](#10-prompt-para-corregir-los-defectos) que siguen abiertos.

> **Estado a 21 dic 2026:** corregidos QA-01 a QA-04, QA-06 a QA-16, QA-18 a QA-52, QA-54 y QA-56 a QA-64 (QA-64 solo en el servidor: falta que las pantallas lean `/contenidos`). QA-53 y QA-55 pasaron a observaciones. QA-17 corregido el 21 dic 2026. Siguen abiertos QA-05 y QA-65.

Revisión de calidad del backend y del frontend en dos pasadas del 14 dic 2026:

- **Primera pasada** sobre el commit `802f1e5`: permisos, sesiones y correo público (PR #32).
- **Segunda pasada** sobre `88f9e3b`: contrato de la API, integridad, seguridad general, frontend
  y rendimiento.

Requisitos de referencia: [`requisitos.md`](../requisitos/requisitos.md) v0.4,
[ADR-0009](../adr/0009-autenticacion-y-sesiones.md), [ADR-0010](../adr/0010-convenciones-api.md)
y [ADR-0011](../adr/0011-modelo-de-permisos.md).

## 1. Resumen

- **Sin defectos** en:
  - Control de acceso (la matriz aprobada en todas las rutas y para los 11 perfiles).
  - Sesiones y contraseñas.
  - Aislamiento entre buzones.
  - Integridad: migraciones repetibles, baja y reactivación sin pérdida, auditoría conservada y no
    modificable, y operaciones compuestas sin datos a medias.
  - Tamaño máximo del cuerpo, CORS, cookie de sesión y registros sin contraseñas ni tokens.
- **Defectos detectados en las dos pasadas iniciales**
  - Protección frente a abuso: QA-01 a QA-04, corregidos.
  - Fuente externa en el frontend: QA-05, abierto.
  - Convenciones de errores: QA-06 y QA-07, corregidos.
  - Contrato OpenAPI: QA-08, corregido en el generador.
  - Mensajes de error en inglés en la interfaz: QA-09, corregido el 15 dic 2026 (PR 78).
- **Rendimiento:** con 5.000 clientes y 10.000 correos, los listados responden en menos de 15 ms.
  Con 50 usuarios a la vez no hay errores, pero la memoria llega a unos 250 MB durante los inicios
  de sesión simultáneos (§6). RNF-03 y RNF-04 no tienen criterios medibles: solo se mide.

## 2. Qué se hizo

1. **Análisis.** Lectura de los requisitos (§4, §5, §6, §8.1, §9 y §10), de los ADR 0009 a 0011,
   de la matriz de permisos y del contrato `openapi.json`. Inventario y ejecución de las pruebas
   existentes.
2. **Comprobaciones de coherencia.**
   - `openapi.json` está al día con el código.
   - `matriz-permisos.ts` está al día con el CSV.
   - Las concesiones sembradas en BD coinciden con la matriz.
   - El backend simulado no entra en la compilación de producción.
3. **Pruebas nuevas.**
   - **Backend**, en `backend/crates/api/tests/`. Siguen el patrón `*_real.rs`: solo se ejecutan
     con `AMASON_BD_URL_PRUEBAS`, usan datos ficticios con el prefijo `prueba-qa-<tema>-` y los
     borran al terminar.
   - **Frontend**, en `*.spec.ts` junto al código.
4. **CI del frontend:** `.github/workflows/frontend.yml` comprueba que la matriz generada está al
   día y ejecuta las pruebas y la compilación de producción.
5. **Medición de rendimiento** con `tools/qa_rendimiento.py`, que solo usa la biblioteca estándar
   de Python.
6. **Revisión de registros:** con el servidor en el nivel `trace`
   (`AMASON_REGISTRO_NIVEL=trace`), se inició sesión con aciertos y fallos y se buscaron en la
   salida las contraseñas, el token y la cabecera `Authorization`. No apareció ninguno.

### Backend

| Fichero | Qué comprueba | Requisitos |
|---|---|---|
| `qa_comun/mod.rs` | Utilidades compartidas: montar la API con todos los módulos, altas de usuarios y clientes, sesiones y lectura del contrato | — |
| `qa_permisos_real.rs` | (1) La BD coincide con la matriz, rol a rol. (2) Toda ruta protegida responde 401 sin sesión. (3) Los 11 perfiles en cada listado: entran con el permiso y reciben 403 sin él. (4) Las altas sin permiso dan 403. (5) Aislamiento entre buzones (404). (6) Retirar un rol tiene efecto inmediato. (7) Un rol vencido no da permisos. (8) Límites del administrador. (9) Altas de los jefes | RNF-05, RF-14, RF-16, RN-17, P-07, P-12, P-19, P-21 |
| `qa_sesiones_real.rs` | Contraseña inicial obligatoria. Política de 10 a 128 caracteres con Unicode. Cambiar la contraseña cierra las demás sesiones. Tokens manipulados. Cierre de sesión. Rotación del token con revocación si se reutiliza. Una sesión web no se renueva. Bloqueo sin revelar si la cuenta existe. La baja cierra las sesiones | RF-94, RNF-05, PI-68, PI-69, ADR-0009 |
| `qa_correo_entrada_real.rs` | Validaciones de la ruta pública. Cuerpos mal formados (4xx, nunca 500). Unicode, HTML y SQL guardados como texto. Una sola solicitud por remitente, también con mayúsculas. Un no registrado no llega al buzón | RF-95, RF-96, RF-98, RN-20 |
| `qa_contrato_real.rs` | (1) Cada GET del contrato responde 200 con el esquema declarado. Lo valida un validador mínimo escrito en la propia prueba, sin dependencias. (2) Paginación: `tam` de 1 a 200 y `pagina` desde 1; fuera de rango, 422 con `campo`. (3) `buscar` con `%`, `_`, `'`, `\`, `"`, `;`, Unicode y `\0`: nunca 500, y `%` y `_` no actúan como comodines. (4) IDs no válidos en la ruta: 404 o 422, nunca 500. (5) Errores comunes en RFC 9457 sin detalles internos (SQL, trazas, rutas de código). (6) `x-request-id` en cada respuesta, y se respeta el del cliente | ADR-0003, ADR-0010, RF-114, RNF-05 |
| `qa_integridad_real.rs` | (1) Repetir las migraciones no cambia la siembra. (2) Baja y reactivación de cliente sin pérdida en la ficha. (3) Baja y reactivación de usuario conservan los roles. (4) Eliminar un usuario con buzón y correo da 204 o 409, nunca 500, y conserva su auditoría y el correo del destinatario. (5) Alta, restablecer contraseña (que cierra sus sesiones) y alta denegada quedan en la auditoría con quién y resultado, sin contraseñas en claro. (6) La auditoría no se puede crear, cambiar ni borrar desde la API. (7) Aceptar una solicitud con un documento fiscal repetido no deja datos a medias | RNF-08, RNF-13, RF-106, PI-93, PI-94, PI-98 |
| `qa_seguridad_real.rs` | Un cuerpo de más de 10 MiB da 413. Un origen ajeno no recibe CORS, ni en la petición ni en la previa. La cookie web lleva `HttpOnly`, `Secure`, `SameSite=Strict` y `Path=/`, y el token no va en el cuerpo. Cerrar sesión borra la cookie | RNF-05, ADR-0009 |
| `qa_defectos_real.rs` | Regresiones de QA-01 a QA-04 y QA-06 a QA-08 (ver §4) | ver §4 |

### Frontend

| Fichero | Qué comprueba | Requisitos |
|---|---|---|
| `core/api/api-error.spec.ts` | Errores del servidor con el formato real: el `campo` se marca en el formulario, distingue sin conexión, 401 y 403, títulos por defecto, y QA-09 (sin `.skip` desde la PR 78) | RNF-01, ADR-0010 |
| `core/auth/auth.guard.spec.ts` | Sin sesión manda al login con `returnUrl`. Sin el permiso de la ruta manda a «Mi panel» | RNF-05 |
| `features/auth/login.page.spec.ts` | Campos vacíos (no llama al servidor), contraseña mal, contraseña inicial que obliga a cambiarla, vuelta a `returnUrl`, y etiquetas y nombres accesibles | RF-94, RNF-01 |
| `features/auth/change-password.page.spec.ts` | Aviso de primer acceso. La política de contraseñas se comprueba antes de llamar al servidor. Las dos nuevas no coinciden. Error del servidor. Cambio correcto. Etiquetas | ADR-0009, PI-69, RNF-01 |
| `features/panel/users.page.spec.ts` | Cuentas y roles para el superadministrador, filtro en el cliente y etiqueta del filtro | RF-11, RF-14, RNF-01 |

El menú según el rol ya lo cubría `shared/side-nav.spec.ts`.

## 3. Resultados

| Comprobación | Resultado |
|---|---|
| `cargo fmt --check` y `cargo clippy -D warnings` | Pasan |
| `cargo test --workspace` con BD de pruebas | 93 pasan, 0 fallan, 7 ignoradas (los defectos) |
| `cargo test -p api --test qa_defectos_real -- --ignored` | 7 fallan, como se espera mientras los defectos sigan abiertos |
| `npx ng test --watch=false` (frontend) | 60 pasan y 1 se salta (QA-09), en 14 ficheros |
| `npm run build` (frontend) | Compila con 334 kB iniciales (89 kB comprimidos). Sin acceso a internet falla (QA-05) |

Entorno: MariaDB 10.11 local (en CI se usa `mariadb:lts`), Rust estable, Node 22 y 2 núcleos.

## 4. Defectos

Ordenados por el bloque de cada persona y, dentro, por módulo. Los IDs no cambian.

### 4.1 Revisión inicial (14 dic 2026)

#### Transversal

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-01 | Alta | **Corregido:** límite de peticiones por IP en el inicio de sesión, 429 con `Retry-After` (`crates/api/src/limite.rs`; la prueba ya no lleva `#[ignore]`). Era: el inicio de sesión no tenía límite de peticiones: 50 intentos seguidos no daban ningún 429. El bloqueo por cuenta no frena probar muchas cuentas y deja bloquear la de cualquiera con 5 intentos. | ADR-0009, RNF-05 | `qa01_limita_los_intentos_de_inicio_de_sesion` |
| QA-02 | Media-Alta | **Corregido** el límite: `POST /api/v1/correo/entrada` limita las peticiones por IP, 429 con `Retry-After` (`crates/api/src/limite.rs`; la prueba ya no lleva `#[ignore]`). El filtro de spam (RF-99) llegó con la PR 47. Era: la ruta pública no tenía límite: 50 remitentes seguidos abrían 50 solicitudes. | RF-98, RF-99 | `qa02_limita_la_entrada_publica_de_correo` |
| QA-03 | Media | **Corregido:** la ruta pública responde 202 también cuando el remitente es un trabajador; el correo se descarta y queda apuntado en la auditoría (la prueba ya no lleva `#[ignore]`). Era: la ruta pública revelaba qué correos son de trabajadores: con el correo de un trabajador como remitente respondía 422 («esa dirección es de un trabajador de amaSón»); con cualquier otro, 202. | ADR-0009 («la respuesta no revela si el correo existe»), RNF-05 | `qa03_la_entrada_no_revela_si_un_correo_es_de_un_trabajador` |
| QA-04 | Baja | **Corregido:** El router añade las cabeceras `X-Content-Type-Options: nosniff` y `X-Frame-Options: DENY`. Era: Ninguna respuesta lleva `X-Content-Type-Options: nosniff` ni protección contra el enmarcado (`X-Frame-Options` o `frame-ancestors`). | RNF-05 | `qa04_las_respuestas_llevan_cabeceras_de_seguridad` |
| QA-05 | Media | `frontend/src/index.html` carga la fuente Inter desde Google Fonts. Sin red, `npm run build` falla al incrustarla, y en uso cada visita envía la IP del usuario a Google. Propuesta: servir la fuente desde el propio proyecto. | RNF-03, RNF-07 | Sin prueba automática: se reproduce con `npm run build` sin acceso a internet |
| QA-06 | Baja | **Corregido:** Los parámetros mal formados devuelven 422 `consulta_no_valida` con detalle en castellano y `campo` si se identifica el parámetro. Era: Un parámetro de consulta mal formado (`?tam=abc`, `?pagina=-1`) da 400 `consulta_no_valida`, sin `campo` y con el texto interno en inglés «Failed to deserialize query string: …». Lo esperado según ADR-0010: 422 con `campo` y detalle en castellano. | ADR-0010, RNF-01 | `qa06_parametros_mal_formados_dan_422_con_campo` |
| QA-07 | Baja | **Corregido:** Una ruta que no admite el método devuelve 405 `metodo_no_permitido` como problema RFC 9457, con detalle en castellano y cabecera `Allow`. Era: Un método no permitido (por ejemplo `PUT /api/v1/ident/usuarios`) responde 405 sin cuerpo, en lugar de un problema RFC 9457. | ADR-0010 | `qa07_el_405_es_un_problema_rfc9457` |
| QA-08 | Media | **Corregido:** Los 13 esquemas están registrados en el generador y la prueba valida el contrato generado en memoria. Queda pendiente actualizar el JSON versionado. Era: `openapi.json` tiene referencias a esquemas que no existen, que son los filtros de estado y tipo. Eran 5; a 17 dic 2026 son 13: `EstadoAlertaApi`, `EstadoAltaApi`, `EstadoApi`, `EstadoAusenciaApi`, `EstadoCompraApi`, `EstadoEmpleadoApi`, `EstadoFichaApi`, `EstadoFlotaApi`, `EstadoPagoApi`, `EstadoPuntoApi`, `EstadoSolicitudApi`, `EstadoUsuarioApi` y `TipoDocumentoApi`. Un cliente generado a partir del contrato falla, y el contrato no dice qué valores admiten esos filtros. Arreglo probable: registrarlos en `components(schemas(…))` de `openapi.rs`. | ADR-0003 | `qa08_el_contrato_no_tiene_referencias_colgantes` (no necesita BD) |
| QA-09 | Media | **Corregido:** `toApiError` usa el `detail` en castellano cuando la respuesta viene del backend real (trae `codigo`); la prueba ya no lleva `.skip`. Era: con el backend real, la interfaz mostraba «Unauthorized», «Forbidden» o «Unprocessable Entity». El servidor pone en `title` la frase HTTP en inglés y `toApiError` usa `title` antes que sus textos en castellano; el login y la lista de usuarios lo muestran tal cual. El simulado manda castellano, así que no se ve en desarrollo. | RNF-01 | `QA-09` en `core/api/api-error.spec.ts` |

### 4.2 Bloque de Carlos

#### Terceros

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-10 | Baja | **Corregido:** `FiltroListado` y `GET /api/v1/terceros/clientes` admiten `poblacion` (localidad de alguna dirección del cliente); la prueba ya no lleva `#[ignore]`. Era: El listado de clientes (`GET /api/v1/terceros/clientes`) no admite filtrar por población: `FiltroListado` solo tiene estado, tipo, texto, página y tamaño. El catálogo de pruebas (T-TERC-B03) pide filtros combinables por estado, tipo, texto y población. | RF-114 | `rf114_combina_filtros_de_clientes_y_pagina_sin_perder_filas` (`modulos/terceros/tests/casos_repositorio_real.rs`) |
| QA-11 | Baja | **Corregido:** cambiar las condiciones exige `terceros.clientes_condiciones_modificar`, y pasar a plazos o acumulado exige además `facturacion.pagos_aplazados_autorizar`; la prueba ya no lleva `#[ignore]`. Era: `PATCH /api/v1/facturacion/clientes/{id}/condiciones` exige `facturacion.pagos_aplazados_autorizar`; el permiso `terceros.clientes_condiciones_modificar` de la matriz («cambiar el periodo de facturación y el vencimiento») está sembrado pero ningún código lo comprueba. Hoy los dos los tienen los mismos jefes (CONT y VENT), así que no abre acceso, pero conceder uno sin el otro no hace lo que dice la matriz. | PI-103, P-17, RNF-05 | `p05_leer_y_cambiar_condiciones_exige_el_permiso_de_cada_accion` (`crates/api/tests/terceros_casos_real.rs`) |

#### Facturación

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-12 | Media | **Corregido:** por la PR 164 (decisión del PO del 18 dic sobre PI-104): reembolso total → factura reembolsada; parcial → rectificativa automática. Era: Los reembolsos no cuentan en el saldo de la factura: la vista `facturacion_v_saldo` solo suma los cobros, así que una factura reembolsada entera sigue «pagada», con todo cobrado, y el detalle no muestra el reembolso. A decidir si el reembolso total va siempre con rectificativa (PI-104). | RF-85, RF-124 | `rf85_la_factura_refleja_el_reembolso_del_cobro` (`crates/api/tests/facturacion_casos_real.rs`) |
| QA-13 | Media | **Corregido:** el permiso `facturacion.pagos_ver` reserva los cobros, los reembolsos y sus rectificativas parciales en el detalle. La consulta queda auditada y el PDF prescinde de estos datos. Era: `GET /api/v1/facturacion/facturas/{id}` devuelve los cobros (importe, modalidad y momento) con solo `facturacion.facturas_ver`; consultar pagos exige `facturacion.pagos_ver`, que es sensible y deja auditoría. | P-05, RNF-05 | `p05_el_detalle_de_factura_reserva_datos_de_pago_al_permiso_sensible` |
| QA-14 | Baja | **Corregido:** un albarán ligado a una factura o con líneas facturadas devuelve 409 al intentar anularlo. Era: Se puede anular un albarán de un pedido ya cobrado y facturado (su factura automática, PI-66): la comprobación solo mira si hay líneas de factura del albarán, no si el albarán apunta a una factura. Lo esperado: 409 y corregir con rectificativa. | RF-07, PI-66 | `rf07_impide_anular_el_albaran_del_pedido_ya_facturado` |
| QA-19 | Media | **Corregido.** El Product Owner decidió el 17 dic 2026 que al pagar un pedido de un cliente con cobro acumulado se registre el cobro a cuenta y se difiera la factura al cierre. El cierre ya trata igual los pagos a plazos. La API devuelve 201 con `factura: null`, rechaza el segundo cobro con 409 y aplica el adelanto al facturar los albaranes del pedido. | PI-66, RN-12 | `pi66_el_cobro_de_un_cliente_acumulado_espera_al_cierre` |
| QA-65 | Media | Abierto (21 dic 2026, al fusionar la PR 201): dos emisiones de factura a la vez en la misma serie chocan a veces con un interbloqueo de MariaDB (`1213 Deadlock found`) y una de las dos acaba en error 500. `siguiente_numero` hace `SELECT MAX(numero) … FOR UPDATE` y los bloqueos de hueco de las dos transacciones se cruzan al insertar. Falló 2 de cada 4 ejecuciones. Hay que numerar sin interbloqueo (fila contador por serie bloqueada con `FOR UPDATE`, o reintentar la transacción ante el error 1213). | PI-66, RNF-08 | `pi66_dos_emisiones_simultaneas_reciben_numeros_correlativos` (`facturacion/tests/casos_real.rs`, marcada `#[ignore = "QA-65"]`) |

#### Pedidos

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-15 | Media | **Corregido:** Pedidos cancela la orden de entrega en la misma transacción por `envios::interfaz`, que registra la cancelación. Si Envíos rechaza el cambio, se revierte la baja del pedido. Tras confirmar, se publica el aviso para que Reparto anule la parada. Era: cancelar un pedido en reparto (`POST /api/v1/pedidos/pedidos/{id}/cancelar`) dejaba su envío «en reparto» y sin registro en `envios_cancelacion`, por lo que no se avisaba al repartidor (RF-55) ni se tramitaba la vuelta al almacén (RN-10). | RF-74, RF-55, RN-10, RNF-08 | `rf74_cancelar_un_pedido_en_reparto_registra_la_cancelacion_en_envios` (`crates/api/tests/pedidos_casos_real.rs`) |

#### Marketplace

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-16 | Baja-Media | **Corregido:** el listado y la ficha del escaparate admiten solo IP de red local. Las conexiones externas reciben 403 `fuera_de_red_local` (`crates/api/src/red_local.rs`). El PO decidió el 18 dic 2026 restringir el acceso por red y prescindir del límite de peticiones. Era: 50 consultas seguidas desde la misma IP no daban ningún 429 y se propuso añadir un límite por IP. | RNF-18, ADR-0016, RF-142 [PROPUESTA · RL2] | `rnf18_el_escaparate_publico_solo_responde_en_la_red_local` en `crates/api/tests/marketplace_casos_real.rs` |

#### Contrato de la API

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-17 | Baja | **Corregido:** los 41 listados admiten `?orden=campo,-otro` con una lista blanca de campos por listado, declarada en el contrato (`nucleo::orden`). Un campo no admitido, repetido o vacío da 422 con `campo: orden` y la lista de campos admitidos; el orden de siempre queda detrás como desempate, y se ordena antes de paginar. El historial de versiones de `/contenidos` no lleva `orden` (no es una tabla). La prueba ya no lleva `#[ignore]`. Era: ningún listado admitía el parámetro `orden` que fija ADR-0010: no estaba en el contrato y el servidor lo ignoraba. | ADR-0010, RNF-01, RF-114 | `adr0010_los_listados_admiten_el_parametro_orden` en `crates/api/tests/api_contrato_casos_real.rs`, `crates/api/tests/orden_real.rs` y pruebas de `crates/nucleo/src/orden.rs` |
| QA-18 | Baja-Media | **Corregido:** Los rechazos de JSON devuelven 422 `cuerpo_no_valido` con detalle en castellano y `campo` cuando se identifica. Se conserva el 413 del límite de tamaño. Era: Un cuerpo JSON no válido no sigue ADR-0010: con JSON mal formado responde 400, y sin `Content-Type: application/json` responde 415, en lugar de 422. Además, el `detail` añade el texto de la librería en inglés («Failed to deserialize the JSON body…», «missing field `correo` at line 1 column 2»), también en el inicio de sesión y en la entrada pública de correo. Arreglo probable: en `cuerpo_no_valido` (`crates/api/src/ident.rs`), responder 422 con un texto en castellano y, si se puede, el `campo`. | ADR-0010, RNF-01 | `adr0010_un_cuerpo_json_no_valido_da_422_en_castellano` en `crates/api/tests/api_contrato_casos_real.rs` |

QA-04, QA-06, QA-07 y QA-08 (ver 4.1) también se corrigieron en este bloque.

### 4.3 Bloque de Pablo

#### Catálogo

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-20 | Media | **Corregido:** el listado admite `con_existencias=true|false`; la API pide a `almacen` los artículos con unidades libres (`articulos_con_existencias`) y el catálogo filtra con esa lista, sin leer tablas de otro módulo. Era: el catálogo carece de un filtro por unidades reales de almacén. Al filtrar por gestión de stock aparecen juntos dos artículos aunque solo uno tenga unidades. | RF-114 | T-CAT-B02 · `rf114_el_filtro_de_existencias_distingue_articulos_con_unidades_y_sin_ellas` |
| QA-21 | Media-Alta | **Corregido:** el precio de compra de los proveedores solo va a quien tiene `catalogo.articulos_modificar` [PROPUESTA: la matriz no tiene un permiso propio]. Era: la ficha entrega los precios de compra a cualquier rol con permiso de consulta de catálogo, incluidos Ventas y Almacén. El caso pide reservar esos importes a quienes tienen permiso de compras. | RF-14, RF-16, RNF-05 | T-CAT-E02 · `rnf05_el_precio_de_compra_exige_permiso_de_compras` |
| QA-22 | Media | **Corregido:** filtros de existencias y de precio mínimo y máximo, y orden por Código, Artículo y Precio sobre la página (el servidor ya admite `orden` desde QA-17; la pantalla aún ordena sobre la página). Era: la pantalla de artículos permite buscar por texto. Faltan los filtros combinables de existencias y precio y el orden por columna. | RF-114, RNF-01 | T-CAT-H01 · `articulos.page.spec.ts` |
| QA-23 | Media | **Corregido:** «Nuevo artículo» y «Editar» con validación en castellano y coma decimal; la edición solo envía lo que cambia. Era: la pantalla de artículos permite cambiar el origen de la mercancía. Faltan los formularios de alta y edición, incluida la validación del precio de venta en castellano y la entrada con coma decimal. | RF-05, RNF-01 | T-CAT-H02 · `articulos.page.spec.ts` |
| QA-24 | Media | **Corregido:** «Ver ficha» enseña los proveedores con el preferente marcado. Era: la pantalla de artículos carece de una ficha que muestre los proveedores y señale el preferente. | RF-113, PI-99 | T-CAT-H03 · `articulos.page.spec.ts` |

#### Almacén

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-25 | Media | **Corregido:** el albarán descuenta lo que aún no ha salido y el envío en tránsito lo que quede reservado, con el que llegue antes y nunca dos veces (decisión de Carlos, 18 dic); la salida cita la línea del albarán. Sin existencias libres el albarán da 409. Era: Emitir un albarán registra lo servido en facturación sin descontar las unidades en almacén ni guardar la línea de albarán como origen de una salida. | RF-31 | `T-ALM-C01` · `rf31_facturacion_registra_la_salida_con_su_albaran` |
| QA-26 | Media | **Corregido:** recibir la devolución en el centro suma las unidades salidas del pedido con un movimiento de devolución que cita la orden [PROVISIONAL · PI-120: se repone el pedido entero]. Era: Al recibir una devolución en el centro logístico, Envíos coloca el paquete en su almacén y cambia la orden a «en el centro», pero el inventario del artículo no aumenta ni queda un movimiento que cite la orden de devolución. | RF-32, RN-08 | `T-ALM-C02` · `rf32_recibir_la_devolucion_suma_existencias_con_su_orden` |
| QA-27 | Media | **Corregido:** cerrar la ruta con un paquete devuelto repone sus unidades con una entrada que cita el pedido. Era: Al cerrar la ruta, Reparto devuelve al centro el paquete de un pedido cancelado durante la entrega, pero el inventario del artículo sigue sin las unidades devueltas y falta el movimiento de entrada. | RF-31, RN-10 | `T-ALM-C03` · `rn10_cerrar_la_ruta_repone_lo_no_entregado_con_su_pedido` |
| QA-28 | Baja | **Corregido:** `con_alerta=true` devuelve solo las existencias que están ahora bajo su umbral. Era: El filtro `con_alerta=true` selecciona alertas abiertas y devuelve existencias que ya se han repuesto por encima del umbral. La API carece del filtro por existencias actualmente bajas que pide el catálogo. | RF-114, RF-117 | `T-ALM-D02` · `rf114_el_filtro_de_stock_bajo_excluye_existencias_recuperadas` |
| QA-29 | Media | **Corregido:** la alerta nueva avisa por `notif` a quien puede gestionar alertas en el departamento de almacén. Era: La primera bajada de existencias por debajo del umbral abre una alerta, pero no genera el aviso de `notif` para el departamento de almacén. | RF-117, PI-100 | `T-ALM-G01` · `pi100_una_alerta_nueva_avisa_una_vez_al_departamento` |

#### Compras

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-30 | Baja | **Corregido:** cada alerta tiene «Pedir al proveedor» (con `compras.pedidos_crear`), que abre el pedido nuevo con el artículo y el almacén de la alerta; la prueba ya no lleva `.skip`. Era: Compras: en la pestaña «Alertas» de Almacén no está el botón «Pedir al proveedor». En `almacen.page.html` solo hay un comentario («Hueco para compras… plan de compras, PR 4»), así que desde una alerta de bajo mínimo no se puede abrir el pedido de compra con el artículo ya puesto, y hay que buscarlo a mano en «Nuevo pedido de compra». | RF-114, PI-99 | `QA-30` (`it.skip`) en `features/compras/compras.page.spec.ts` (T-COMP-H05) |

### 4.4 Bloque de Kenneth

#### Envíos

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-31 | Media | **Corregido:** los días de transporte son tres parámetros de «Configuración» (`envios.dias_misma_provincia`, `envios.dias_otra_provincia`, `envios.dias_extranjero`; 2, 3 y 5 por defecto) y la cotización los lee. Era: Envíos: el plazo estimado no se puede configurar. `directos::dias_de_transporte` tiene los días fijos en el código (2 en la misma provincia, 3 en otra, 5 fuera de España) y no hay ningún parámetro `envios.*` de plazos. Cambiar la configuración no cambia la fecha de una cotización. La fórmula y el calendario siguen [PROVISIONAL · PI-31]. | RF-28, PI-31 | `rf28_el_plazo_responde_a_la_configuracion` en `crates/api/tests/envios_casos_real.rs` (T-ENV-A04) |
| QA-32 | Media | **Corregido:** Logística mantiene un catálogo de extras con precio fijo (`/envios/extras`, permiso `envios.tarifas_gestionar`); la cotización y la contratación los suman y el envío guarda el precio de cada extra contratado. Un extra desconocido o de baja da 422 en `extras`. Era: Envíos: las tarifas no tienen extras. El alta de tramos solo admite tipo, modalidad, peso, precio, moneda y vigencia, y la cotización del envío directo (`POST /envios/cotizacion`, [PROPUESTA · RL2]) ignora un extra: mismo precio con y sin él. | RF-24, PI-15 | `rf24_la_cotizacion_incorpora_los_extras_configurados` en `crates/api/tests/envios_casos_real.rs` (T-ENV-D12) |
| QA-33 | Media | **Corregido y cerrado** (21 dic 2026: Carlos decide dejar la nota en el aviso al cliente)**:** el aviso lleva `nota` con la nota del cambio (o `null`), como pide PI-122. Era: Envíos: el aviso de retorno al Marketplace no lleva la nota del cambio. Al abrir una incidencia con nota, `envios_aviso` guarda el estado y el plazo, pero no el detalle que Logística decidió devolver «con su fecha y su nota». La fecha sí viaja en `momento`. [PROPUESTA · RL2] | RF-144, PI-122 | `rf144_el_aviso_devuelve_fecha_y_detalle_comunicable` en `crates/api/tests/envios_casos_real.rs` (T-ENV-G04) |
| QA-34 | Media | **Corregido:** la ruta anuncia el aviso al cliente del envío directo en cuanto se confirma el cambio. Era: Envíos: cuando Logística cambia a mano el estado de un envío directo, el aviso al cliente se guarda, pero la campana no se entera al momento. `ordenes::cambiar_estado_orden` descarta `CambioAplicado.avisado` y la ruta no llama a `notif::interfaz::anunciar`. [PROPUESTA · RL2] | RF-88, RF-145, RNF-12 | `rf145_el_cambio_manual_del_directo_actualiza_la_campana` en `crates/api/tests/envios_casos_real.rs` (T-ENV-G05) |
| QA-35 | Media | **Corregido:** solo un cliente `empresa` recibe claves; a un particular, 422 en `cliente_id`. Era: Envíos: se emiten claves de la API para empresas a un cliente **particular**. `api_empresas::emitir_credencial` solo mira que esté de alta y tenga cuenta; `terceros::interfaz::ClienteBreve` no trae el tipo. [PROPUESTA · RL2] [PROVISIONAL · PI-121, PI-123] | RF-147 | `rf147_solo_una_empresa_puede_recibir_claves` en `crates/api/tests/envios_casos_real.rs` (T-ENV-D14) |
| QA-36 | Media | **Corregido:** la emisión bloquea la ficha del cliente y cuenta sus claves con lectura bloqueante; dos a la vez dan 201 y 409. Era: Envíos: dos emisiones de clave a la vez para la misma empresa superan el máximo de cinco activas (se reproduce: quedan 6). `credenciales_activas` cuenta sin bloquear y `crear_credencial` inserta después. [PROPUESTA · RL2] [PROVISIONAL · PI-121, PI-123] | RF-147, RNF-08 | `rf147_dos_emisiones_no_superan_el_maximo_de_claves` en `crates/api/tests/envios_casos_real.rs` (T-ENV-D14) |
| QA-37 | Baja | **Corregido:** las rutas y el menú de «Mis envíos» piden `envios.mis_envios_ver`; «Enviar un paquete» y «Pagar» siguen pidiendo contratar y «Cancelar» su permiso. Era: Envíos: las rutas `mis-envios` y `mis-envios/:id` del portal piden `envios.mis_envios_contratar`, pero el servidor las sirve con `envios.mis_envios_ver`. El menú (`app-modules.ts`) también pide contratar. Una cuenta que solo puede consultar no entra en sus envíos. [PROPUESTA · RL2] | RF-14, RF-70, RF-145, RNF-05 | `QA-37` (`it.skip`) en `features/envios-directos/envios-directos.routes.spec.ts` (T-ENV-H06) |

#### Reparto

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-38 | Media | **Corregido:** `firma_png` exige un PNG entero (IHDR primero, al menos un IDAT, IEND al final y el CRC de cada trozo), sin dependencias nuevas. Era: Reparto: la firma de una entrega se da por buena si el base64 empieza por la cabecera PNG, aunque no haya imagen detrás (solo los 8 bytes de cabecera, o el PNG cortado tras `IHDR`). `firma_png` comprueba la firma del formato, no que sea un PNG que se pueda leer, así que la prueba de entrega puede quedar sin firma real. [PROVISIONAL · PI-112] | RF-52, RN-02 (RNF-08 como contexto) | `T-REP-A10` · `rn02_una_firma_png_truncada_no_vale` (`#[ignore]`, `reparto/src/dominio.rs`) |
| QA-39 | Media | **Corregido:** crear, modificar o reactivar una zona con un código postal de otra zona de alta da 409 y no lo mueve [PROPUESTA · PI-28]. Era: Reparto: dos zonas de alta pueden declarar el mismo código postal. Crear la zona B con un CP de la zona A da 201; el CP pasa a B en la tabla que sitúa las direcciones y la lista de zonas lo muestra en las dos, así que la ficha de A ya no dice la verdad. Debería dar 409 y dejar el CP en A. [PROPUESTA · PI-28] (PI-28 solo dice que las zonas son simuladas; la unicidad entre zonas de alta y el 409 hay que acordarlos) | RNF-08, PI-28 | `T-REP-B01` · `pi28_un_codigo_postal_no_esta_en_dos_zonas` (`#[ignore]`, `reparto_casos_real.rs`) |
| QA-40 | Baja | **Corregido:** «Mi reparto» pide `reparto.mis_rutas_ver`; empezar o terminar la ruta y confirmar paradas solo salen con `reparto.mis_entregas_registrar`. Era: Reparto: la ruta `/reparto` («Mi reparto») y `canUseReparto()` piden `reparto.mis_entregas_registrar`, pero lo que muestra son sus rutas, que el servidor sirve con `reparto.mis_rutas_ver` (`GET /reparto/mis-rutas`). Quien tenga concedido solo ver sus rutas (RF-16) no entra. | RF-49, §8.1 P-15, RF-14, RF-16, RNF-05 | `QA-40` (`it.skip`) en `features/reparto/reparto.routes.spec.ts` (T-REP-H07) |
| QA-41 | Media | **Corregido:** nueva pantalla «Tráfico» (`/trafico`, `reparto.rutas_ver`) con el estado del simulador; encender, apagar y la velocidad solo para quien tiene `ident.parametros_gestionar`. Ficha del manual en `docs/manual/10-logistica/trafico.md`. Era: Reparto: no existe la pantalla «Tráfico». Según PI-34 (resuelto) y ADR-0023, el simulador «se enciende y apaga desde la pantalla Tráfico». La API `/reparto/simulador` existe, pero no hay ruta ni entrada de menú. El superadministrador puede tocar `simulador.activo` en «Configuración», pero así no se ejecuta lo que hace `PUT /reparto/simulador` (fijar `simulador.desde`). | PI-34, ADR-0023, RF-40, RF-48 | `QA-41` (`it.skip`) en `features/reparto/reparto.routes.spec.ts` (T-REP-H05) |

#### Flota

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-42 | Media | **Corregido:** `carga_kg` y `volumen_m3` redondean primero a dos decimales y luego exigen que el valor sea mayor que 0; 0,004 da 422 en su campo y el parámetro de capacidad vuelve al valor por defecto. Flota: una capacidad positiva que se redondea a cero pasa la validación. `carga_kg` y `volumen_m3` comprueban que el valor es mayor que 0 antes de redondear a dos decimales, así que `0,004` se queda en 0: la carga llega a la base de datos y da 500, y el volumen se guarda como 0. El parámetro de capacidad por defecto tiene el mismo hueco. | RF-35, PI-25 | `T-FLO-A02` · `pi25_la_capacidad_sigue_siendo_positiva_tras_redondear` (`#[ignore]`, `flota/src/dominio.rs`) y `T-FLO-D01` · `pi25_una_carga_que_redondea_a_cero_da_422` (`flota_casos_real.rs`) |
| QA-43 | Media | **Corregido:** la vigente se busca con su propio filtro (empezada y sin terminar) en el selector de repartidores y en la interfaz de reparto, y «Mi vehículo» ordena de la más antigua a la más reciente, así que la vigente sale siempre antes que las futuras. Flota: las asignaciones futuras ocultan la vigente. `listar_asignaciones` ordena por `desde DESC` y limita (5 en el selector de repartidores, 20 en «Mi vehículo» y en la hoja de bultos) antes de buscar la vigente. Con una vigente y 20 futuras, el selector y «Mi vehículo» dicen que el repartidor no tiene vehículo. | RF-36, PI-26 | `T-FLO-C03` · `rf36_las_asignaciones_futuras_no_ocultan_el_vehiculo_vigente` (`flota_casos_real.rs`) |
| QA-44 | Baja | **Corregido:** `vehiculo_id` del cuerpo se lee como `empleado_id`: si no es un número da 422 con `campo: vehiculo_id`; uno numérico que no existe sigue dando 404. Flota: un `vehiculo_id` que no es un número en el cuerpo de `POST /asignaciones` y `POST /mantenimientos` da 404 («no encontrado: vehículo») en vez de 422 con `campo: vehiculo_id`, como ya hace `empleado_id`. | RF-36, RF-137, ADR-0010 | `T-FLO-D07` · `rf36_un_identificador_invalido_en_el_cuerpo_senala_su_campo` (`flota_casos_real.rs`) |
| QA-45 | Media | **Corregido:** en vehículos, talleres, mantenimientos y terminar asignación se comprueba el permiso antes de buscar el registro; sin permiso la respuesta es 403 exista o no. Flota: sin permisos de flota, modificar, dar de baja o eliminar un vehículo que existe da 403 y uno que no existe da 404, así que la respuesta revela si el registro existe. Esas operaciones buscan el registro antes de comprobar el permiso (asignar ya lo hace bien). | RF-16, RNF-05, PI-67 | `T-FLO-E06` · `rnf05_una_escritura_denegada_no_revela_si_existe_el_registro` (`flota_casos_real.rs`) |
| QA-46 | Media | **Corregido:** al cambiar la próxima ITV o revisión desde un mantenimiento, `valores_antes` guarda la fecha que tenía el vehículo. Flota: al cambiar la próxima ITV o revisión desde un mantenimiento, la auditoría guarda la fecha nueva pero no la anterior (`valores_antes` solo lleva los datos del mantenimiento), así que no se puede reconstruir el cambio. | RF-106, RF-137, RNF-08 | `T-FLO-F02` · `rf106_la_auditoria_identifica_el_cambio_de_fecha_de_itv` (`flota_casos_real.rs`) |

#### Puntos de recogida

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-47 | Media | **Corregido:** el borrado definitivo convierte el error 1451 en un 409 que indica que el punto tiene historial de paquetes y debe quedarse de baja. Era: Puntos: eliminar un punto dado de baja que tiene paquetes en su historial (órdenes de `envios` con `punto_destino_id`) da 500. `eliminar_punto` solo mira que esté de baja; el `DELETE` choca con la clave ajena `fk_envios_orden_punto_destino_id` (RESTRICT) y el error de la base de datos sale como «error interno». Debe ser 409 explicando que el punto tiene paquetes y que basta con dejarlo de baja (la ficha sí se conserva). | RF-58, PI-98, RNF-08 | `T-PUN-A01` · `pi98_eliminar_un_punto_con_paquetes_da_409` (`puntos_casos_real.rs`) |
| QA-48 | Media | **Corregido:** el alta, la edición de la ficha y la vinculación de cuenta traducen las colisiones de los índices únicos de documento fiscal, solicitud y cuenta al mismo 409 que la comprobación previa. Era: Puntos: dos altas a la vez con el mismo documento fiscal (dos solicitudes distintas) dan 201 y 500. `repo::duplicado` comprueba sin bloquear, las dos pasan y la segunda choca con el índice único `uk_puntos_punto_documento_fiscal`. Debe ser 409 («ya existe un punto con ese documento fiscal»), como cuando no van a la vez. Lo mismo puede pasar con la cuenta vinculada (`uk_puntos_punto_usuario_id`). | RN-13, PI-98 | `T-PUN-A02` · `rn13_dos_altas_simultaneas_con_el_mismo_documento_dan_409` (`puntos_casos_real.rs`) |
| QA-49 | Baja | **Corregido:** la búsqueda pública compara la localidad y el filtro en minúsculas, sin tildes ni diéresis en las vocales y conservando la eñe. Era: Puntos: la consulta pública de puntos disponibles (`GET /puntos/disponibles?localidad=`) distingue tildes: «malaga» o «MALAGA» no encuentran los puntos de «Málaga». El filtro se hace en Rust con `to_lowercase().contains()`, mientras que la búsqueda del listado interno va por SQL con `utf8mb4_spanish_ci` y sí las ignora. | RF-63, RNF-01 | `T-PUN-B02` · `rf63_la_busqueda_por_localidad_no_distingue_tildes` (`puntos_casos_real.rs`) |

### 4.5 Bloque de David

#### Correo

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-50 | Baja | **Corregido:** `asunto` y `direccion` solo recortan espacios; un salto de línea o cualquier carácter de control se rechaza también en los extremos (422 con su campo). Era: Correo: `dominio::asunto` y `dominio::direccion` aplican `trim()` antes de validar. Un CRLF al principio o al final de la cabecera se recorta y se admite. El catálogo exige un error de dominio y un 422 con el campo por HTTP. | RF-95, T-CORREO-A04 | `rf95_rechaza_crlf_en_los_extremos_de_una_cabecera` (`correo/src/dominio.rs`) y `rf95_la_api_rechaza_crlf_en_los_extremos_de_las_cabeceras` (`correo_casos_real.rs`) |
| QA-51 | Media | **Corregido:** al ir a la papelera la copia guarda su carpeta en `carpeta_anterior` (migración nueva, [PROPUESTA]) y al restaurarla vuelve a ella si le corresponde por su sentido; lo que ya estaba en la papelera se restaura como antes. Era: Correo: al restaurar un mensaje archivado o enviado a spam, la aplicación lo devuelve a entrada si era entrante y a enviados si era saliente. `ServicioCorreo::mover` decide por el tipo de mensaje y el catálogo pide la carpeta que ocupaba antes de ir a papelera. | RF-93, RNF-08 | `T-CORREO-B03` · `rnf08_restaura_un_correo_a_su_carpeta_original` (`correo/tests/casos_real.rs`) |
| QA-52 | Media | **Corregido:** si el remitente no es colaborador y su dirección es la de una cuenta de cliente del portal, el correo se descarta con un apunte en la auditoría (`cliente_del_portal`) y no abre solicitud. Era: Correo: un remitente con cuenta de cliente del portal entra por la rama de remitentes sin validar y crea una solicitud. La recepción consulta si la dirección es de un trabajador o colaborador validado y no distingue la cuenta del portal en esa rama. | RN-21 | `T-CORREO-C05` · `rn21_el_correo_de_un_cliente_del_portal_no_abre_solicitud` (`correo/tests/casos_real.rs`) |

#### Documentos

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-54 | Baja | **Corregido:** los nombres de carpeta y documento reservados en Windows (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`, `LPT1`–`LPT9`, con o sin extensión) dan 422; lo que llega de otros módulos (adjuntos de fuera) se guarda con un guion bajo delante para no perderlo. Era: Docs: la validación admite nombres reservados de Windows como `CON`, `LPT1` y `con.txt` tanto para carpetas como para documentos. El nombre visible puede fallar al guardarse en un equipo Windows. | RF-102 | `T-DOCS-A01` · `rf102_rechaza_nombres_reservados_de_windows` (`docs/src/dominio.rs`) |
| QA-56 | Baja | **Corregido:** el nombre solo recorta espacios; un tabulador o un salto de línea en los extremos da 422. Era: Docs: `dominio::nombre` recorta los extremos antes de validar. Por eso admite tabuladores y saltos de línea al principio o al final de nombres de carpeta y documento, aunque el catálogo exige rechazarlos. | RF-102 | `T-DOCS-A01` · `rf102_rechaza_controles_en_los_extremos_del_nombre` (`docs/src/dominio.rs`) |

#### Identidad

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-57 | Baja | **Corregido:** Ident: el alta de usuario (`POST /ident/usuarios`) devuelve los errores de validación con el nombre interno del campo: un correo mal formado da `campo: login` y una contraseña inicial que no cumple la política, `campo: contrasena`. La petición los llama `correo` y `contrasena_inicial` (ADR-0010: `campo` es el de la petición), así que la pantalla no puede señalar el campo. `PATCH /ident/usuarios/{id}` sí traduce `login` a `correo`. | RF-11, ADR-0010 | `T-IDENT-D07` · `rf11_un_alta_no_valida_nombra_el_campo_de_la_peticion` (`ident_casos_real.rs`) |
| QA-58 | Baja | **Corregido:** Ident: el listado de usuarios (`GET /ident/usuarios`) no filtra por rol. El catálogo pide combinar estado, departamento, rol y texto; `?rol=` se ignora y devuelve todos. | RF-11 | `T-IDENT-D06` · `rf11_el_listado_filtra_por_rol` (`ident_casos_real.rs`) |

#### Contenidos

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-59 | Baja | **Corregido** [PROVISIONAL · PI-113]**:** Contenidos: si un texto no existe en el idioma pedido (`GET /contenidos?pantalla=…&idioma=ca`) no se sirve en castellano; la clave sale vacía y la pantalla enseña la clave técnica. RNF-16 pide el castellano como idioma de respaldo. [PROVISIONAL · PI-113] (idiomas y monedas sin cerrar). | RNF-16, RF-139, PI-113 | `T-CONT-A02` · `rnf16_si_falta_el_idioma_pedido_se_usa_el_castellano` (`contenidos_casos_real.rs`) |
| QA-60 | Baja | **Corregido:** Contenidos: `POST /contenidos/fallos` (avisos de claves que faltan, sin sesión) no tiene límite de peticiones: 300 avisos seguidos dan 2xx y solo dejan un `tracing::warn` cada uno; cualquiera en la red local puede llenar el registro. Debe responder 429 pasado un límite. | RN-27, RNF-05, RNF-08 | `T-CONT-D05` · `rn27_los_avisos_de_claves_que_faltan_tienen_limite` (`contenidos_casos_real.rs`) |

#### Avisos

Sin defectos.

#### RR. HH.

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-61 | Media | **Corregido:** RR. HH.: quien tiene `rrhh.ausencias_gestionar` y una ficha enlazada puede aprobar o rechazar sus propias peticiones de ausencia (`POST /rrhh/ausencias/{id}/aprobar` da 204). `resolver_ausencia` no compara la cuenta que resuelve con la del empleado; al pedirla ya se excluye a la propia persona de los avisos. Debe responder 403 o 409 y dejarla pendiente para otra persona. | RF-118, RNF-05 | `T-RRHH-E04` · `rf118_nadie_aprueba_sus_propias_ausencias` (`rrhh_casos_real.rs`) |
| QA-62 | Media | **Corregido:** RR. HH.: dos peticiones de ausencia a la vez del mismo empleado para las mismas fechas dan 201 las dos. `solicitar_ausencia` lee la ficha sin bloquearla y comprueba el solape sin bloqueo, así que las dos transacciones pasan. Debe guardarse una y la otra dar 409 («se solapa con otra ausencia»), como cuando no van a la vez (en `registrar_ausencia` la ficha sí se bloquea). | RF-118, RNF-08 | `T-RRHH-A02` · `rf118_dos_peticiones_a_la_vez_no_se_solapan` (`rrhh_casos_real.rs`) |

#### Núcleo y consola Telnet

Sin defectos.

#### Transversal

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-63 | Baja | **Corregido:** Permisos: sin el permiso, un registro que no existe da 404 en lugar de 403 en 10 operaciones (`ident/usuarios/{id}` baja, cambio, eliminar, reactivar y retirar rol; `facturacion/albaranes/{id}/anular` y `/entregar`; `facturacion/clientes/{id}/condiciones`; `reparto/rutas/{id}/iniciar`; `rrhh/empleados/{id}/horario`). El servicio busca el registro antes de mirar el permiso, así que quien no tiene permiso puede saber qué identificadores existen. Debe responder 403 exista o no, como se corrigió en flota (QA-45). Los documentos quedan fuera: ahí lo que no se puede ver no existe (RF-149, PI-96). | RF-14, RF-16, RNF-05, ADR-0010 | §8 · `sin_el_permiso_cada_operacion_responde_403` (`qa_permisos_rutas_real.rs`) |
| QA-64 | Media | **Corregido** (servidor: 966 claves sembradas, PR 215; pantallas: leen `/contenidos` al arrancar con respaldo en castellano, `core/contenidos/contenidos.ts`)**:** Textos: el servidor ya sirve `/contenidos` (RF-139, RF-140), pero el frontend seguía con sus textos en el código (`*.textos.ts`) y no los pedía al servidor. | RF-139, RN-27, ADR-0012 | §8 · `rn27_cada_clave_del_frontend_existe_en_el_servidor` (`qa_textos_real.rs`) · `contenidos.spec.ts` |

### 4.6 Bloque de Juanjo (frontend)

Catálogo: `pruebas/modulos/frontend.md` (PR 135). Cada módulo va en su rama `feature/HU-qa-fe-<módulo>`.

#### Núcleo

Sin defectos. Casos T-FE-N01 a T-FE-N09 (21 dic 2026):

| Caso | Resultado | Prueba |
|---|---|---|
| T-FE-N01 · guarda: sin sesión al acceso y vuelta a la página pedida | Pasa | `core/auth/auth.guard.spec.ts` (3), `features/auth/login.page.spec.ts` («returnUrl») |
| T-FE-N02 · token en las peticiones y cierre de sesión con 401 | Pasa (1 nueva) | `core/auth/auth.interceptor.spec.ts` (4), `core/api/servidor-conectado.spec.ts` (token) |
| T-FE-N03 · `toApiError` en castellano | Pasa | `core/api/api-error.spec.ts` (5) |
| T-FE-N04 · aviso de actualización del escritorio | Pasa (3 nuevas) | `shared/aviso-actualizacion.spec.ts`; la lógica, en `core/api/actualizacion.spec.ts` |
| T-FE-N05 · pantalla «Servidor» | Pasa (12 nuevas) | `features/auth/servidor.page.spec.ts` |
| T-FE-N06 · el simulado trabaja sobre una copia en cada prueba | **Corregido** en esta PR (5 nuevas) | `core/mock/mock-aislamiento.spec.ts` |
| T-FE-N07 · menú: solo módulos activos y permitidos | Pasa | `shared/side-nav.spec.ts` (4) |
| T-FE-N08 · `matriz-permisos.ts` al día con el CSV | Pasa | `npm run permisos` no cambia nada (comprobado en local; el paso de la CI que lo hace está parado con GitHub Actions) |
| T-FE-N09 · el simulado no entra en producción, conectado ni `servidor` | Pasa | `npm run comprobar:sin-simulado` (la compilación de demostración sí lo lleva, como control) |

T-FE-N02: la prueba que ya había del 401 solo miraba que se fuera al acceso; la nueva abre sesión
y comprueba además que la sesión se cierra en la aplicación.

T-FE-N06 era la observación de §5.1. `mock-aislamiento.spec.ts`, con el reloj parado, toma una foto
de referencia de un simulado recién creado antes de que ninguna prueba toque nada; después cambia
todo lo que alcanza de un simulado (textos, números, sí/no, listas y mapas) y compara dato a dato
con la referencia un simulado nuevo, el mismo tras `reset()` y el que TestBed da a la prueba
siguiente. Dos casos de control comprueban que la comparación funciona (dos simulados nuevos son
iguales; sin `reset()` se ven los cambios). Encontró cuatro sitios que compartían objetos con los
datos de partida: los roles de las cuentas (`mock-ident.ts`), el precio de las líneas de pedido
(`mock-pedidos.ts`), los valores de la auditoría sembrada (`mock-auditoria.ts`) y los pasos del
recorrido de las órdenes (`mock-envios.ts`). Ahora se copian; quitando cualquiera de los cuatro
arreglos fallan tres de sus cinco pruebas. No compara `latencyMs` (configuración que fija cada
prueba) ni `reparto.seq` (§5.4). Tampoco alcanza `vanState` (`mock-backend.ts`), estado de módulo
de la furgoneta que solo cambia con una clave de TomTom, que las pruebas no tienen.

T-FE-N09: `comprobar:sin-simulado` compila cada configuración con mapas de código y mira si alguno
de los ficheros fuente del paquete es de `src/app/core/mock/`; así detecta también un trozo suelto
del simulado, no solo sus datos.

**Pruebas que fallaban o fallaban a ratos (21 dic 2026).** Se buscó la causa y se corrigió:

- **«la papelera deja recuperar…» (`features/docs/docs.page.spec.ts`)** fallaba siempre desde el
  19 dic: el documento de la papelera del simulado tenía fecha fija (12 dic) y el plazo de 7 días
  (PI-93) venció con el calendario. Ahora entra en la papelera «hace dos días», contados desde hoy
  (`mock-docs.ts`).
- **Una factura de compras habría hecho lo mismo el 5 ene 2027:** vencía el 4 ene y dos pruebas
  (T-COMP-H04) esperan «Pagada en parte». Ahora vence a 14 días de hoy (`mock-compras.ts`, bloque de
  Pablo). Para encontrar estas fechas, `npm run test:reloj-adelantado` pasa todas las pruebas como si
  fuera dentro de 400 días (`src/testing/reloj-adelantado.ts`); pasan las 415. Con el reloj
  adelantado 0, 5 y 10 días no fallaba nada, y con 15, 30, 200 y 1100 caía la de compras.
- **«si el cliente no firma…» (`features/reparto/escaneo.page.spec.ts`, bloque de Kenneth)** fallaba
  a ratos: esperaba 30 ms fijos a que contestara el simulado. Ahora espera a que la pantalla termine
  (`fixture.whenStable()`). La misma espera fija tenían `mail.page.spec.ts`,
  `mail/data/unread.service.spec.ts` y `tracking.page.spec.ts` (20 y 10 ms); ahora esperan a que
  la aplicación termine (`ApplicationRef.whenStable()`). Con el simulado tardando 60 ms en cada
  respuesta, las versiones anteriores fallaban siempre (escaneo 5 de 5, correo 2 de 3, sin leer 1
  de 1, seguimiento 4 de 12) y las nuevas pasan con 0, 60 y 500 ms; con 60 ms en todo el simulado
  pasan las 415 pruebas.

**Vuelta de revisión de toda la batería (21 dic 2026).** Con los arreglos anteriores, las 415
pruebas pasan también:

- **En orden aleatorio**, con 5 semillas distintas (configuración de Vitest con
  `sequence.shuffle`; la opción `--runner-args=--sequence.shuffle` no cambiaba el orden, se
  comprobó con dos semillas).
- **En 5 zonas horarias:** UTC, Los Ángeles (UTC−8), Kiritimati (UTC+14), Pago Pago (UTC−11) y
  Madrid. En Git Bash la variable `TZ` no llega a Node, así que se fijó dentro del proceso y cada
  ejecución comprobaba su desfase (con un desfase equivocado la ejecución falla).
- **Cada fichero por separado:** los 67 ficheros de pruebas pasan solos y suman las 415, así que
  ninguna prueba depende de lo que deja otra.

Además, ninguna prueba está desactivada (`skip`, `only`, `todo`) ni se queda sin comprobaciones
(`expect`), y la matriz de permisos generada está al día (`npm run permisos`, como en la CI).

**Con Node 22, el de la CI (21 dic 2026).** En local hay Node 24, así que se repitió todo con
Node 22.24.0 (portable, oficial de nodejs.org, con su SHA-256 comprobado) sobre una copia limpia del
commit y `npm ci`, como hace la CI: matriz de permisos al día, las 415 pruebas tres veces seguidas,
con el reloj adelantado 400 días, en orden aleatorio (3 semillas), en Kiritimati y Pago Pago, y los
67 ficheros por separado; compilación de producción (385,42 kB, igual que con Node 24), `tsc` sin
errores y `npm run comprobar:sin-simulado` correcto. No falló nada.

Las pruebas se han comprobado estropeando a propósito el código que prueban: las 12 de «Servidor»
detectan las 9 averías probadas, las 3 del aviso detectan las 4, la nueva de N02 detecta que el 401
no cierre la sesión, y `comprobar:sin-simulado` sale con error si el simulado, o una sola de sus
funciones, entra en producción.

**Cómo reproducirlos:**
- **Backend:** con `AMASON_BD_URL_PRUEBAS` definida, desde `backend/`, ejecuta
  `cargo test -p api --test qa_defectos_real` y
  `cargo test -p api --test api_contrato_casos_real adr0010_un_cuerpo_json_no_valido_da_422_en_castellano`.
- **QA-57 y QA-58:** con `AMASON_BD_URL_PRUEBAS` definida, desde `backend/`, ejecuta
  `cargo test -p api --test ident_casos_real -- --ignored --test-threads=1`.
- **QA-54 y QA-56:** desde `backend/`, ejecuta
  `cargo test -p docs --lib rf102_rechaza -- --ignored`.
- **QA-55:** con `AMASON_BD_URL_PRUEBAS` definida, desde `backend/`, ejecuta
  `cargo test -p api --test docs_casos_real -- --ignored`.
- **QA-09** (corregido): `npx ng test --watch=false` desde `frontend/`.
- **QA-38** (sin base de datos): desde `backend/`,
  `cargo test -p reparto --lib rn02_una_firma_png_truncada_no_vale -- --ignored`.
- **QA-39** (con `AMASON_BD_URL_PRUEBAS`): desde `backend/`,
  `cargo test -p api --test reparto_casos_real -- --ignored`.
- **QA-63 y QA-64** (con `AMASON_BD_URL_PRUEBAS`): desde `backend/`,
  `cargo test -p api --test qa_permisos_rutas_real --test qa_textos_real -- --ignored`.
- **QA-61 y QA-62** (con `AMASON_BD_URL_PRUEBAS`): desde `backend/`,
  `cargo test -p api --test rrhh_casos_real -- --ignored --test-threads=1`.
- **QA-59 y QA-60** (con `AMASON_BD_URL_PRUEBAS`): desde `backend/`,
  `cargo test -p api --test contenidos_casos_real -- --ignored --test-threads=1`.
- **QA-40 y QA-41:** quita el `.skip` de su caso en `features/reparto/reparto.routes.spec.ts` y
  ejecuta `npx ng test --watch=false --include src/app/features/reparto/reparto.routes.spec.ts`
  desde `frontend/`.

Al corregir un defecto, quita su `#[ignore]` o su `.skip` en la misma PR para que la prueba quede
como regresión.

## 5. Observaciones (no son defectos)

### 5.1 Generales

- **`/api/v1/modulos` sigue siendo pública.** El código dice «en la fase 1 esta ruta exigirá
  sesión iniciada», y la fase 1 está terminada. Hay que decidir si se cierra.
- **`DELETE /api/v1/ident/sesion` sin sesión devuelve 204.** Es intencionado y está documentado:
  cerrar sesión no falla si ya estaba cerrada.
- **Protección CSRF.** ADR-0009 pide «protección CSRF». Hoy se apoya en `SameSite=Strict`, cuerpos
  solo JSON y sin CORS, sin token anti-CSRF. Es razonable, pero conviene recogerlo en el ADR.
- **Resuelta (T-FE-N06, §4.6): los datos del backend simulado se compartían entre pruebas.**
  `MockBackend` modificaba objetos de los datos de partida (cuentas, líneas de pedido, auditoría y
  órdenes de envío). Ahora cada simulado, y cada `reset()`, trabaja sobre su copia.
- **El administrador recibe 409 al dar altas hasta cambiar su contraseña inicial.** Es lo
  esperado (PI-69), pero el mensaje «conflicto: antes de continuar…» se ve sin contexto en una
  herramienta o script.

### 5.2 Bloque de Kenneth

#### Envíos

- **Los textos de Logística salen de `logistica.textos.ts`, no de `/contenidos`.** Pasa igual en todas
  las pantallas y está marcado [PROVISIONAL · RF-139] hasta que se conecten a `/contenidos`. No se
  apunta como defecto del bloque de envíos (T-ENV-H09).

### 5.3 Bloque de David

#### Correo

- **Adjuntos `.exe` y `.js` en el correo (antes QA-53).** Se admiten: PI-96 acepta todos los
  formatos y PI-88 no prohíbe ejecutables. Lo decidió Carlos el 20 dic 2026; la prueba
  `pi96_los_adjuntos_ejecutables_y_scripts_se_admiten` lo comprueba.
- **Un correo de fuera a una dirección que no existe responde 202 y abre una solicitud.** Así no
  revela qué direcciones existen, lo cual es coherente con QA-03. Hay que confirmar con el Product
  Owner que es lo deseado (RF-98).
- **Docs no enseña por su API los adjuntos del correo.** `GET /api/v1/docs/documentos/{id}` da 404
  a los documentos sin carpeta a propósito: los consulta el módulo que los tiene (correo). El
  adjunto sí existe y se lee por la interfaz de docs (T-CORREO-C03). Decisión de Carlos, 20 dic 2026.
- **Un adjunto demasiado grande da 413, no 422.** Es el código HTTP de un cuerpo demasiado grande y
  lleva `campo: adjunto`; se da por bueno (T-CORREO-D07). Decisión de Carlos, 20 dic 2026.

#### Documentos

- **Vínculos de documentos a registros que no existen (antes QA-55).** Se admiten: `docs` no lee
  tablas de otros módulos (ADR-0004). Lo decidió Carlos el 20 dic 2026; la prueba
  `adr0004_un_vinculo_a_un_registro_inexistente_se_admite` lo comprueba.
- **El catálogo de docs es anterior a RF-149 y a PI-96.** Sin privilegio en una rama, la API
  responde 404 (la rama no existe para quien no la ve) y, al subir o crear una subcarpeta en ella,
  422 en el campo de la carpeta, no 403. El jefe también necesita un privilegio en una rama ajena
  (P-16 sustituida el 17 dic 2026), y se admite cualquier formato de fichero (PI-96). Las pruebas
  siguen las reglas vigentes (T-DOCS-D06, T-DOCS-E01 a T-DOCS-E04).
- **Los archivos de RR. HH. no salen en la API de docs.** Los contratos y nóminas se guardan sin
  carpeta y se consultan desde la ficha del empleado, como los adjuntos del correo (T-DOCS-C02,
  T-DOCS-E05).

### 5.4 Bloque de Juanjo

#### Núcleo

- **La pantalla «Servidor» y el aviso de actualización llevan sus textos en el código.** Están
  marcados [PROVISIONAL · RF-139] (claves `servidor.*` y `actualizacion.*`); se ven antes de
  conectar con el servidor, así que no pueden depender solo de `/contenidos`.
- **`reset()` del simulado de reparto no vuelve a poner a 0 su contador (`reparto.seq`).** Los
  códigos de las autorizaciones siguen creciendo tras `reset()`; no hace que una prueba vea datos
  de otra (TestBed crea un simulado nuevo en cada una). Se deja al responsable del simulado de
  reparto (Kenneth).
- **Con el plazo de la papelera cumplido, la pantalla de documentos sigue ofreciendo «Recuperar».**
  Enseña «Plazo cumplido», pero el botón está y el servidor responde «ha vencido el plazo para
  restaurar». El mensaje es claro y no se pierde nada; queda para decidir con el módulo de
  documentos (T-FE-P05) si el botón debe ocultarse.

## 6. Rendimiento (RNF-03, RNF-04)

RNF-03 y RNF-04 no tienen criterios medibles (el §5 de los requisitos lo deja pendiente), así que
estos datos **solo se señalan, sin aprobar ni suspender**.

**Condiciones de la medición:**
- Servidor compilado en release, en un entorno de 2 núcleos con MariaDB 10.11 en la misma máquina
  y el pool por defecto (`AMASON_BD_MAX_CONEXIONES=10`).
- Datos sembrados con `tools/qa_rendimiento.py`: 5.000 clientes, 50 usuarios y 9.800 correos.

**Servidor:**
- Binario de 15 MB.
- Arranque en frío hasta que responde `/salud`: 13 ms, con las migraciones ya aplicadas.
- Memoria en reposo: 9 MB.

**Listados**, 30 repeticiones cada uno, en serie:

| Listado | p50 | p95 | Total |
|---|---|---|---|
| `clientes?pagina=1&tam=50` | 4,1 ms | 4,4 ms | 5.000 |
| `clientes?pagina=50&tam=50` | 6,8 ms | 7,0 ms | 5.000 |
| `clientes?buscar=Cliente 499` | 11,0 ms | 13,7 ms | 11 |
| `clientes?estado&tipo&buscar&tam=200` | 8,9 ms | 13,1 ms | 5.000 |
| `usuarios?pagina=1&tam=50` | 2,4 ms | 2,9 ms | 51 |
| `auditoria?pagina=1&tam=50` | 4,2 ms | 4,6 ms | 5.238 |
| `auditoria?accion=alta&tam=200` | 5,7 ms | 8,3 ms | 5.051 |

**50 usuarios simultáneos** (RNF-04), cada uno inicia sesión y hace 5 consultas:

| Medida | p50 | p95 | Máximo |
|---|---|---|---|
| Inicio de sesión (50 peticiones) | 347 ms | 602 ms | 612 ms |
| Consultas (250 peticiones) | 53 ms | 415 ms | 546 ms |

No hubo ningún error y la prueba duró 0,9 s en total.

**A vigilar:**
- **Memoria.** Durante los inicios de sesión simultáneos, la memoria del servidor llega a unos
  250 MB (frente a 9 MB en reposo). Argon2id con los parámetros por defecto (ADR-0009) reserva unos
  19 MiB por cálculo. En un servidor modesto, con varios inicios de sesión a la vez, conviene
  limitar cuántos cálculos de contraseña se hacen en paralelo.
- **Búsqueda de texto.** `buscar` es lo más lento: unos 11 ms con 5.000 clientes. Crece con el
  volumen, porque no hay índice de texto. Hoy es irrelevante a esta escala (unos 300-500 clientes
  al mes, PI-76).

### Repetición con los 16 módulos (20 dic 2026, bloque de David, T-NUC-E01 a E03)

Misma herramienta (`tools/qa_rendimiento.py`, ajustada a la sesión única de RF-152: cierra la
sesión de cada cuenta sembrada) con los 16 módulos activos, en un entorno de 4 núcleos, MariaDB en
la misma máquina, 2.000 clientes, 50 usuarios y 1.000 correos. Solo se informa.

| Medida | Antes (pocos módulos) | Ahora (16 módulos) |
|---|---|---|
| Binario | 15 MB | 48 MB |
| Arranque hasta `/salud` (migraciones aplicadas) | 13 ms | 29 ms |
| Memoria en reposo | 9 MB | 23 MB |
| Memoria tras 50 inicios de sesión a la vez | ~250 MB | ~244 MB |
| Listados (p95, el más lento) | 13,7 ms | 8,5 ms (`buscar` en clientes) |
| Inicio de sesión, 50 a la vez (p50 / p95) | 347 / 602 ms | 341 / 373 ms |
| Consultas, 250 a la vez (p50 / p95) | 53 / 415 ms | 26 / 50 ms |
| Errores | 0 | 0 |

Sigue valiendo lo de «A vigilar»: la memoria de Argon2 con inicios de sesión simultáneos.

## 7. Qué falta por cubrir

- **Frontend:** panel principal, correo y seguimiento con el backend real (hoy solo con el
  simulado). Accesibilidad completa (contraste, lector de pantalla).
- **Rendimiento en un portátil de gama media-baja de verdad**, cuando RNF-03 tenga criterios.
- **Fuera de alcance:**
  - `docs` y `puntos`, porque aún no tienen rutas.
  - Los módulos que aún no existen.
  - El seguimiento por número de pedido, porque es simulado.
  - Los datos sensibles de RR. HH., DNI y firma, pendientes de validación legal (PI-112).
  - Android, iOS y Tauri.
  - Los textos en BD (RF-139 y RF-140), que aún no tienen backend.

## 8. Recomendaciones, por prioridad

Queda pendiente, por orden:
Ya corregidos: QA-01 y QA-02 (límite de peticiones por IP, `crates/api/src/limite.rs`), QA-03
(la ruta pública responde igual), QA-09 (la interfaz usa `detail`, PR 78) y QA-16 (escaparate
solo en la red local). Queda, por orden:

1. **QA-08:** actualizar el contrato JSON versionado a partir del generador.
2. **QA-05:** servir la fuente Inter desde el proyecto.
3. **Memoria con inicios de sesión simultáneos (§6):** limitar los cálculos de Argon2 en paralelo.
4. **Decisiones del equipo o del Product Owner:** si `/api/v1/modulos` deja de ser pública, si el
   correo de fuera a una dirección que no existe debe abrir una solicitud y recoger en ADR-0009 cómo
   se protege frente a CSRF.
5. **Cuando haya módulos nuevos:** ampliar `qa_permisos_real.rs` (lee la matriz y el contrato, así
   que cubre rutas nuevas sin tocarlo) y `qa_contrato_real.rs` (recorre el contrato entero), y
   añadir sus pruebas de integridad.

## 9. Cómo ejecutar las pruebas

**Backend**, desde `backend/`, con `AMASON_BD_URL_PRUEBAS` apuntando a una **BD de pruebas**:

```
cargo test --workspace
cargo test -p api --test qa_defectos_real
```

**Frontend**, desde `frontend/`:

```
npx ng test --watch=false
npm run build
```

**Rendimiento**, con el servidor en release contra una BD de pruebas que puedas vaciar:

```
python3 tools/qa_rendimiento.py --url http://127.0.0.1:8080 --correo super@amason.example
```

**De extremo a extremo** (todo el sistema con un perfil de cada rol, protocolos y pantallas), contra
un servidor de pruebas; deja un informe HTML y un `fallos.md` con prompt para corregir. Ver
[`pruebas/e2e/README.md`](../../pruebas/e2e/README.md):

```
python3 pruebas/e2e/ejecutar.py --servidor http://127.0.0.1:8090 --correo super@amason.example --entorno pruebas --escritura
```

## 10. Prompt para corregir los defectos

Pega esto en Claude Code desde la raíz del repo:

```text
Trabaja en amaSón siguiendo CLAUDE.md (en español, citando los IDs, todo por PR contra main).
Lee en docs/qa/informe-qa.md el estado actual y la prueba o los pasos de reproducción del defecto.

Corrige UN defecto por PR, en una rama feature/HU-xx-qa-NN-descripcion, empezando por el que te diga (por defecto, QA-05):
1. Lee la prueba del defecto y el requisito o ADR que cita.
2. Haz el cambio mínimo en el código de producción. Si necesitas una dependencia nueva, justifícala por RNF-03 en la PR.
3. Quita el #[ignore] de esa prueba para que quede como regresión.
4. Si cambia la API, regenera backend/openapi/openapi.json.
5. Pasa cargo fmt, clippy -D warnings y cargo test --workspace (con BD de pruebas en AMASON_BD_URL_PRUEBAS), y npx ng test y npm run build si tocas el frontend.
6. Marca el defecto como corregido en docs/qa/informe-qa.md y abre la PR con la plantilla.

Antes de cambiar algo que dependa de una decisión (por ejemplo, qué cabeceras o qué códigos de error usar), propónmelo y espera mi respuesta.
```
