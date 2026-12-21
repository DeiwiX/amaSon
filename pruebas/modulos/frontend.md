# Catálogo de pruebas · Frontend

**Responsable:** Juanjo (núcleo y las pantallas de esta lista). Las pantallas de logística las
prueba Kenneth, las de almacén, catálogo y compras Pablo, y la capa `*.api.ts` Carlos (cada uno
en su catálogo). **Revisa:** David · **Requisitos:** RNF-01, RNF-05, RNF-09, RNF-11, RNF-16,
RN-27, RF-139, RF-140, QA-05

## Lo que ya hay

37 ficheros `.spec.ts` (≈ 240 casos) con Vitest. Sin pruebas: catálogo, facturación y pedidos.
El backend simulado (`core/mock/`) comparte datos entre pruebas (observación del informe de QA):
arreglarlo es lo primero (T-FE-N06).

## Reglas para **todas** las pantallas (las aplica cada responsable)

Cada pantalla tiene, como mínimo, estos casos:

| Regla | Caso |
|---|---|
| R1 · Carga | Muestra el indicador de carga y luego los datos del simulado |
| R2 · Vacío | Sin datos muestra el mensaje de vacío (texto por clave), no una tabla en blanco |
| R3 · Error | Con 4xx/5xx muestra el `detail` en castellano y deja reintentar |
| R4 · Permisos | Con un rol sin permiso, oculta botones y opciones (la protección real es del servidor, RNF-05) |
| R5 · Validación | Formulario inválido no envía y marca el campo; el 422 del servidor se pinta en su `campo` |
| R6 · Textos | Ningún texto visible fijo: todo por clave `pantalla.elemento` (RN-27) |
| R7 · Filtros | Filtros combinables y que se pueden limpiar (RNF-01, RF-114) |
| R8 · Móvil | Si la pantalla se usa en móvil (reparto, mi vehículo, seguimiento), funciona a 360 px (RNF-11) |
| R9 · Teclado | Se puede usar con teclado y los controles tienen nombre accesible |

## Casos

### N. Núcleo

| ID | Requisito | Caso |
|---|---|---|
| T-FE-N01 | ADR-0009 | `auth.guard`: sin sesión redirige al acceso y vuelve a la página pedida (hay) |
| T-FE-N02 | — | `auth.interceptor` añade el token y, con 401, cierra sesión (hay) |
| T-FE-N03 | QA-09 | `toApiError` en castellano con el servidor real (hay) |
| T-FE-N04 | ADR-0019 | Aviso de actualización del escritorio |
| T-FE-N05 | ADR-0021 | Pantalla «Servidor»: busca el servidor en la red y guarda la dirección |
| T-FE-N06 | — | El simulado trabaja sobre una copia de los datos en cada prueba |
| T-FE-N07 | — | Menú lateral: solo los módulos activos (`/modulos`) y permitidos (`matriz-permisos.ts`) |
| T-FE-N08 | — | `matriz-permisos.ts` está al día con el CSV (ya en CI) |
| T-FE-N09 | — | El simulado no entra en la compilación de producción ni en `servidor` (comprobar el paquete) |

### P. Pantallas de Juanjo

| ID | Pantalla | Requisito | Casos además de R1–R9 |
|---|---|---|---|
| T-FE-P01 | Acceso y cambio de contraseña | ADR-0009, PI-69 | Bloqueo tras intentos; obligación de cambiar la inicial; política de contraseña |
| T-FE-P02 | Panel principal | RF-129, RF-09 | Tarjetas según permisos; resumen de avisos; informes disponibles |
| T-FE-P03 | Usuarios, roles y permisos | RF-11, RF-14 | Alta, roles con fecha de fin, concesiones por departamento; jefe solo su departamento |
| T-FE-P04 | Correo | RF-93, RF-100 | Redactar, responder, adjuntar, carpetas, buzones de departamento, reglas, aviso de correo nuevo |
| T-FE-P05 | Documentos y visor | RF-02, RF-102, RF-103 | Subir, arrastrar, versiones, papelera, vínculos, editar Excel y Word, búsqueda |
| T-FE-P06 | Auditoría | RF-106, P-11 | Filtros; jefe ve solo su departamento |
| T-FE-P07 | Clientes, proveedores y solicitudes | RF-03, RF-112, RF-98 | Fichas, aprobar y rechazar solicitudes |
| T-FE-P08 | Pedidos | RF-18, RF-74 | Lista, nuevo con varias líneas y totales, cancelar (**hoy sin pruebas**) |
| T-FE-P09 | Facturación y «Mis facturas» | RF-07, RF-71, RF-85 | Albaranes, facturas, cobros, PDF, filtro pagadas/pendientes (**hoy sin pruebas**) |
| T-FE-P10 | Marketplace [R] | RF-142–RF-144 | Escaparate, carrito, confirmar, mis compras, devolución |
| T-FE-P11 | RR. HH. | RF-04, RF-118 | Fichas, horarios, ausencias, mi ficha; datos sensibles ocultos sin permiso [P · PI-112] |
| T-FE-P12 | Configuración | P-07, PI-104 | Parámetros (PR 122); el administrador no ve los del sistema |
| T-FE-P13 | Gestión de contenidos | RF-140 | Ver [contenidos.md](contenidos.md), T-CONT-H04 y H05 |
| T-FE-P14 | Seguimiento por número (público) | RF-26, RN-11 | Con Kenneth: número válido, inválido, sin conexión |

### T. Transversal frontend

| ID | Requisito | Caso |
|---|---|---|
| T-FE-T01 | RN-27 | Recorrido de todas las plantillas buscando texto fijo (ver T-CONT-H01) |
| T-FE-T02 | RNF-01, RNF-09 | Revisión de accesibilidad: contraste AA y etiquetas, con una lista manual por pantalla en `pruebas/informes/` |
| T-FE-T03 | QA-05 | La fuente se sirve desde el proyecto; `npm run build` funciona sin internet |
| T-FE-T04 | RNF-03 | El paquete inicial no crece más de un 10 % sin justificar (hoy 334 kB, 89 kB comprimidos) |
| T-FE-T05 | RNF-16 | Importes y fechas con formato español |
