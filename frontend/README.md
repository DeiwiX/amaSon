# amaSón · frontend

Aplicación Angular 22 del ERP de amaSón: web y, con Tauri 2 (`src-tauri/`), escritorio, Android e iOS (ADR-0004; plataformas definitivas pendientes de PI-72). La aplicación habla con el backend Rust **solo por la API HTTP** (`/api/v1`) y nunca accede a la base de datos.

> **Cómo leer este documento.** Se distingue entre:
> - lo **verificado en el repositorio** (código, contrato `backend/openapi/openapi.json`, ADR);
> - lo **confirmado en los requisitos** (`docs/requisitos/requisitos.md`, v0.4);
> - lo **PROVISIONAL** o **[PROPUESTA]**, que depende de un PI abierto o de una decisión sin validar.

---

## 1. Arranque rápido

```powershell
npm ci
npm start                # todo simulado en el navegador → http://localhost:4200
npm run start:servidor   # servidor real del equipo (backend/, 127.0.0.1:8080) por proxy
npm run start:demo       # servidor real + módulos que aún no existen, simulados
npm test                 # pruebas (Vitest)
npm run build            # compilación de producción → dist/amason-frontend
npm run permisos         # regenera los permisos desde la matriz aprobada
```

| Comando | Entorno (`src/environments/`) | Qué es real y qué es simulado |
|---|---|---|
| `npm start` | `environment.development.ts` | Todo simulado en memoria, con datos ficticios. No necesita servidor |
| `npm run start:servidor` | `environment.servidor.ts` | Todo contra el servidor Rust. `proxy.conf.json` lleva `/api` a `localhost:8080` |
| `npm run start:demo` | `environment.demo.ts` | Acceso, usuarios y roles contra el servidor real. Correo, reparto, pedidos (con sus clientes), terceros y documentos simulados mientras el servidor no tenga esos módulos activos |
| `npm run build` | `environment.ts` | Producción: sin simulado; la API se sirve en el mismo dominio |
| `npm run build:conectado` | `environment.conectado.ts` | Ejecutables conectados (ADR-0014): todo contra el servidor real, sesión por token y dirección del servidor buscada al arrancar |

El simulado solo se incluye en los entornos de desarrollo y demo; **nunca llega a producción**. Para arrancar el backend, ver [`../backend/README.md`](../backend/README.md).

- Conexión con el backend, qué es real y qué es propuesta: [`docs/INTEGRACION.md`](docs/INTEGRACION.md).
- Contrato real: [`../backend/openapi/openapi.json`](../backend/openapi/openapi.json) (acceso, usuarios, roles y correo). Propuesta para el seguimiento público: [`docs/api/openapi.yaml`](docs/api/openapi.yaml).
- Permisos por rol (matriz aprobada el 13 dic 2026, PI-67): `npm run permisos` los genera desde [`../docs/requisitos/permisos/matriz-permisos.csv`](../docs/requisitos/permisos/matriz-permisos.csv).
- Requisitos que cubre: RF-14, RF-16 y RNF-05 (acceso por rol y departamento), RF-95 y RF-100 (correo), RF-26 (seguimiento sin cuenta, simulado), RNF-01 y RNF-03 (interfaz ligera).

### Logotipo

- Original (2048 px, tal como lo entregó el Product Owner el 14 dic 2026): [`src-tauri/logo-original.png`](src-tauri/logo-original.png). No se edita: las demás copias salen de él.
- En la interfaz se usa siempre el componente `<app-logo [size]="…">` (`src/app/shared/logo.ts`), que pinta `public/marca/logo.png`, una versión compacta (sin el margen naranja) para que se lea a 30–45 px. **[PROVISIONAL]** RF-139, RN-27, ADR-0012: es el contenido `comun.logotipo`, que el servidor ya sirve desde la base de datos (`GET /api/v1/contenidos?pantalla=comun`, ver `docs/INTEGRACION.md` §7); el componente lo lee de ahí (`core/contenidos/`) y el fichero queda como copia de respaldo, si el servidor no responde o no tiene la imagen.
- Icono de pestaña (`public/favicon.ico`) e iconos de escritorio y Android (`src-tauri/icons/`, generados desde `src-tauri/icono.png`). El fondo del icono adaptable de Android es el naranja de la marca, `#FF9C55`.
- Para regenerarlo todo tras cambiar el original: `python scripts/logo-desde-original.py` (necesita Pillow) y `npx tauri icon src-tauri/icono.png -o src-tauri/icons`; el script explica qué ficheros sobran.

### Ruta con tráfico real (TomTom) **[PROVISIONAL · PI-72]**

En el seguimiento simulado, la furgoneta va a velocidad real (x1). Si existe `public/tomtom.local.json` con `{"key": "…"}` (copia `public/tomtom.example.json`), la ruta va por calles y la velocidad y el tiempo estimado salen de TomTom con tráfico real (una consulta cada 5 min), y al acercar el mapa (zoom 15+) se ven los nombres de las calles (capa de etiquetas de TomTom). Sin ese archivo, línea entre paradas a 30 km/h. La furgoneta sigue siendo simulada (RF-40, RF-48).

- La clave **nunca** va al repositorio: el archivo está en `.gitignore`.
- Ojo: si el archivo existe al compilar, la clave entra en la app. Bórralo antes de generar ejecutables que se vayan a subir a `ejecutables/`.

### Ejecutables **[PROVISIONAL · PI-72]**

Hablan con el servidor real en la red local, sin túnel ni servicios en la nube (requisito del
cliente, RNF-18). Decisiones en [ADR-0014](../docs/adr/0014-aplicaciones-conectadas.md),
[ADR-0016](../docs/adr/0016-servidor-en-red-local.md) y
[ADR-0019](../docs/adr/0019-actualizacion-del-escritorio.md). Desde el 16 dic 2026 no hay
ejecutables de demostración (el modo demo sigue en el código: `npm run start:demo`,
`npm run build:demo-local`).

```powershell
npm run ejecutables                # los tres; también: -- escritorio, -- web, -- android
npm run ejecutables -- escritorio -SinPublicar   # sin dejarlo en el servidor
```

| Fichero en [`../ejecutables/`](../ejecutables/LEEME.md) (se sube al repositorio) | Qué es |
|---|---|
| `escritorio/amaSon-escritorio-instalador.exe` | Instalador de Windows (NSIS, por usuario) de la aplicación Tauri 2 (`src-tauri/`); se actualiza sola desde el servidor. Necesita WebView2, incluido en Windows 11 |
| `web/amaSon-web.exe` | Sirve la web en `127.0.0.1:4300` y abre el navegador (`ejecutable-web/`). Ya no hace falta: el servidor sirve la web (ADR-0026) |
| `android/amaSon-android.apk` | La misma aplicación Tauri para Android 8 o posterior, con firma de pruebas |

1. Compila los ejecutables en el equipo del servidor (con `backend/.env` ya configurado): `npm run ejecutables`. Escribe el nombre (también `NOMBRE.local`) y las IP del equipo en `public/conexion.local.json` (fuera del repositorio), compila el servidor en release (`cargo build --release -p servidor`) y lo mete en el instalador de escritorio (`src-tauri/binaries/`, fuera del repositorio; `bundle.externalBin`). En Android se permite HTTP (`usesCleartextTraffic`).
2. **El servidor lo arranca la app (ADR-0021).** En el equipo del servidor, una vez, pantalla **Servidor** → «Este equipo es el servidor» con la carpeta del `.env` (`src-tauri/src/servidor_propio.rs`, `core/api/servidor-propio.ts`). Abre el cortafuegos solo a la red local (pide administrador una vez). Desde entonces, al abrirse, la app de ese equipo arranca el servidor si no responde, sin ventana, en esa carpeta y escuchando en la red local (pasa a `0.0.0.0` por variables de entorno lo que el `.env` tenga en `127.0.0.1`), con el registro en `datos/servidor.log`. Sigue en marcha al cerrar la app; se cierra para instalar una versión nueva.
3. Al abrirse, la app prueba la dirección escrita a mano en la pantalla **Servidor** (`/servidor`, enlazada desde el inicio de sesión), las del equipo del servidor, la última que funcionó y `127.0.0.1:8080`, y se queda con la primera que responde. Si ninguna responde (por ejemplo, el servidor ha pasado al punto de acceso de otro móvil y tiene otra IP), la de escritorio y la de Android recorren su propia subred /24 y lo encuentran solas en unos segundos; en la web hay que escribir la dirección en esa pantalla.

**La web la sirve el servidor (ADR-0026).** `npm run ejecutables -- escritorio` (y `-- web`) copia la web conectada (`dist/conectado/browser`, la misma del instalador) a `backend/datos/actualizaciones/web/`, salvo con `-SinPublicar`. Se abre en `http://<servidor>:8080` desde cualquier equipo de la red local y, al arrancar, la web usa antes que nada el servidor que la ha servido (`origenDeLaPagina` en `core/api/servidor-conectado.ts`).

**El escritorio se actualiza solo (ADR-0019).** Solo el de escritorio: Android e iOS tardan demasiado en compilarse.

- `npm run ejecutables -- escritorio` compila con `--features conectado` (actualizador de Tauri) un instalador NSIS firmado, con versión `0.1.<commits de main>`, y lo deja en el directorio de actualizaciones del servidor (`backend/datos/actualizaciones/`, `AMASON_ACTUALIZACIONES_DIRECTORIO`). La clave de firma se crea la primera vez en `%USERPROFILE%\.amason\actualizador.key`: **no la subas a ningún sitio ni la pierdas** (sin ella las apps instaladas no aceptan versiones nuevas).
- Para publicar una versión nueva sin tocar `ejecutables/`: `npm run ejecutables -- escritorio -SoloPublicar`. No hay recompilado automático.
- La app pregunta al servidor una sola vez, al arrancar (`GET /api/v1/app/escritorio`, en `core/api/actualizacion.ts`) y, si hay versión nueva, la descarga, comprueba la firma, la instala y se vuelve a abrir, como cualquier otro programa. Mientras tanto tapa la pantalla con `shared/aviso-actualizacion.ts`; si falla, deja seguir con la versión instalada.
- Primera instalación: el instalador del repositorio o `http://<servidor>:8080/api/v1/app/escritorio/instalador` en el navegador.

- Sesión por token (`Authorization: Bearer`), porque la cookie no viaja a otro origen. El servidor les permite el CORS sin credenciales (`AMASON_CORS_ORIGENES`, ver `backend/README.md`).
- Sin nada simulado: los módulos que el servidor aún no tiene no aparecen.
- No cierran la decisión de plataformas (PI-72 y §10 de los requisitos). Al regenerarlos a mano, actualiza la tabla de [`../ejecutables/LEEME.md`](../ejecutables/LEEME.md) y súbelos en una PR propia.
- Requisitos para compilar: Rust (con los destinos `aarch64-linux-android` y `armv7-linux-androideabi`), C++ de Visual Studio y, para la APK, Android SDK con NDK. La primera vez, Tauri descarga NSIS para el instalador.
- iOS y macOS se compilan igual en un Mac (`npm run tauri -- build|ios build --config src-tauri/tauri.conectado.conf.json`); la de macOS conecta por HTTP con el servidor de la red local; en iOS no se ha probado. iOS pide la versión 15 como mínimo (lo exige Xcode 27). Para abrir el proyecto en Xcode: `npm run tauri -- ios build --open --config src-tauri/tauri.conectado.conf.json`, y elegir el equipo de firma en «Signing & Capabilities»; no cierres esa terminal mientras compilas, porque Xcode la necesita. El proyecto de Xcode para iOS (`src-tauri/gen/apple/`, generado con `tauri ios init`) sí se sube al repositorio; el de Android (`gen/android/`) no. **[PROVISIONAL]** hasta cerrar la elección de plataformas (PI-72).

---

## 2. Tecnologías usadas y por qué

| Tecnología | Para qué | Por qué esta |
|---|---|---|
| **Angular 22** (componentes *standalone*, *signals*, `OnPush`, control de flujo `@if`/`@for`/`@let`) | Toda la interfaz | Estructura clara y homogénea para un equipo que rota. Las *signals* con `OnPush` solo repintan lo que cambia, algo importante en portátiles modestos (RNF-03). Sin NgModules ni Zone.js |
| **TypeScript 6** | Lenguaje | Los tipos del contrato (pedidos, usuarios, importes) detectan al compilar los desajustes con la API |
| **RxJS 7.8** | Peticiones HTTP | Lo usa `HttpClient`. Solo se emplea en la frontera con la API; el estado de pantalla va en *signals* |
| **Angular Router** con carga diferida (`loadComponent`) | Navegación y guardas por permiso | Cada pantalla se descarga cuando se abre: arranque más rápido (RNF-03) |
| **Leaflet 1.9** | Mapa del seguimiento | Unos 40 kB, sin claves ni cuentas de pago. Alternativas como Google Maps o Mapbox piden clave y son más pesadas |
| **OpenStreetMap** | Cartografía | Datos abiertos. En `public/mapa/teselas` hay un mapa 2D propio de Sevilla, generado a partir de OSM con la paleta de amaSón; fuera de esa zona se usan las teselas públicas de OSM |
| **OSRM** | Ruta por calles del mapa | La ruta llega ya calculada en la respuesta (`source: 'osrm' \| 'linea'`). Si no hay ruta, se dibuja una línea recta. **El GPS es simulado** (RF-40, RF-48) |
| **Vitest 5 + jsdom** (`ng test`) | Pruebas unitarias y de integración con el simulado | Más rápido y ligero que Karma; no necesita abrir un navegador |
| **Prettier** | Formato | Un único estilo de código sin discusiones |
| **CSS propio** (sin librería de componentes) | Estilos | Angular Material o Bootstrap añadirían cientos de kB. Con variables CSS en `styles.css` y CSS por componente se mantiene el peso bajo |

**Controles comunes** (`src/app/shared/controles.css`): el botón principal (`.primary`, naranja con texto blanco; `.primary.sm` en tablas) y las pestañas de los subapartados de un módulo (`<nav class="tabs">` con botones `.tab-btn`, la actual con `.current`) tienen un solo estilo para todos los módulos. Las pantallas del panel lo cargan el primero en `styleUrls` y no redefinen `.primary` ni `.tabs`; solo ajustan tamaños si hace falta.

**Presupuesto de tamaño** (`angular.json`): aviso a partir de 500 kB iniciales y error a partir de 1 MB; cada hoja de estilos de componente, máximo 20 kB. Una dependencia nueva hay que justificarla en la PR, igual que en el backend.

---

## 3. Estructura del código

```text
frontend/
├── proxy.conf.json          /api → servidor Rust (127.0.0.1:8080) en desarrollo
├── public/mapa/teselas/     mapa 2D propio de Sevilla (WebP, datos de OpenStreetMap)
├── scripts/
│   └── permisos-desde-matriz.mjs   genera matriz-permisos.ts desde el CSV aprobado
├── docs/
│   ├── INTEGRACION.md       qué del backend es real, qué es propuesta y cómo se conecta
│   └── api/openapi.yaml     [PROPUESTA] contrato de correo y seguimiento
└── src/
    ├── environments/        un fichero por modo de arranque (ver §1)
    ├── styles.css           variables de color, tipografía y utilidades comunes
    └── app/
        ├── app.routes.ts    todas las rutas, con su guarda y carga diferida
        ├── app.config.ts    proveedores globales (router, HTTP, interceptores)
        ├── core/            infraestructura, sin pantallas
        │   ├── api/         URL base, interceptor de errores, formato de error RFC 9457
        │   ├── auth/        sesión, guardas, permisos, catálogo de módulos del menú
        │   ├── avisos/      canal en tiempo real /api/v1/eventos y avisos del usuario (campana)
        │   ├── contenidos/  textos e imágenes de /api/v1/contenidos, con copia de respaldo (RF-139)
        │   └── mock/        backend simulado en memoria (solo desarrollo y demo)
        ├── features/        una carpeta por área funcional
        │   ├── auth/        inicio de sesión y cambio de contraseña obligatorio
        │   ├── panel/       panel de inicio por permisos y gestión de cuentas, roles y permisos
        │   ├── mail/        correo interno (bandeja, lectura, redacción, no leídos)
        │   ├── package/     entrada pública: «introduce tu número de pedido»
        │   ├── tracking/    seguimiento público, mapa en directo, autorizar a otra persona
        │   ├── reparto/     «Mi reparto» del repartidor (paradas, entrega, firma) y escaneo de bultos
        │   ├── pedidos/     listado, detalle y alta de pedidos comerciales
        │   ├── marketplace/ escaparate, ficha, carrito y confirmar compra [PROPUESTA · RL2]
        │   ├── logistica/   bandeja de órdenes de envío y su ficha con cambio de estado [PROPUESTA · RL2]
        │   ├── solicitudes/ cola de solicitudes de colaboración: responder, aceptar, rechazar
        │   ├── terceros/    clientes y proveedores: listado con filtros, ficha, alta, baja
        │   ├── flota/       «Flota» (vehículos, mantenimiento, asignaciones, talleres) y «Mi vehículo»
        │   ├── almacen/     «Almacén» (existencias, movimientos, alertas de existencias bajas, almacenes y ubicaciones)
        │   ├── puntos/      «Puntos de recogida», «Mi punto» del comercio y la consulta pública de puntos con su selector
        │   ├── compras/     «Compras»: pedidos a proveedor, recepción, facturas de proveedor, pagos e IVA soportado
        │   ├── facturacion/ «Facturación» (facturas, albaranes, cobros, IVA) y «Mis facturas» del cliente
        │   ├── rrhh/        «Plantilla» (empleados, horarios, ausencias, calendario, documentos) y «Mi ficha» [PROVISIONAL · PI-112]
        │   └── docs/        gestión documental: carpetas, versiones, búsqueda y papelera
        └── shared/          piezas reutilizables: menú lateral, barra superior, campana y avisos, iconos, Viewport
```

### Cómo se organiza cada área (`features/<área>/`)

- **`<área>.api.ts`**: tipos del contrato y un servicio que solo hace peticiones HTTP, sin lógica de pantalla. Ejemplo: `pedidos.api.ts`, con `list`, `get`, `create`, `setEstado`, `cancel` y `mine`.
- **`<nombre>.page.ts/.html/.css`**: una pantalla enrutada. Guarda su estado en *signals*, deriva con `computed` y llama a la API.
- **`components/`** (si los hay): piezas internas de esa pantalla, que reciben datos por `input()` y avisan con `output()`.
- **`data/`** (en correo): estado compartido de la bandeja (`mail.store.ts`) y el contador global de no leídos (`unread.service.ts`).

### Barra superior común **[PROPUESTA]**

`shared/barra-superior.ts` va arriba del contenido en las pantallas con sesión (escritorio; en el móvil no): atajos de la pantalla actual según los permisos y los módulos activos (`ATAJOS_POR_PANTALLA`, por prefijo de ruta), «Mi panel», el nombre y «Cerrar sesión». Textos en `shared/barra-superior.textos.ts` **[PROVISIONAL · RF-139]**. Para añadir una pantalla nueva, pon `@if (!viewport.mobile()) { <app-barra-superior (salir)="logout()" /> }` al principio de su `.content` y su línea en `ATAJOS_POR_PANTALLA`. Las pantallas públicas y las del Marketplace tienen su propia barra; las del comprador (escaparate, ficha, carrito y confirmar) van dentro de `<app-marketplace-marco>`, que con sesión y en escritorio añade el menú lateral y deja su barra como la superior (con la campana de avisos).

### Piezas de `core/` que conviene conocer

| Fichero | Qué hace |
|---|---|
| `core/auth/auth.service.ts` | Usuario en sesión, módulos activos del servidor y `hasPermission()`. También los atajos `canUseMail()`, `canUseReparto()`, `canUsePedidos()` y `homeUrl()` (al entrar, todos van a «Mi panel» salvo que tengan que cambiar la contraseña) |
| `core/auth/auth.guard.ts` | `authGuard` (pide sesión) y `permissionGuard('permiso' \| ['p1','p2'])` (basta con tener uno) |
| `core/auth/auth.interceptor.ts` | Envía la cookie de sesión. Con un 401 lleva al login; con un 409 por contraseña inicial, a cambiarla |
| `core/auth/app-modules.ts` | Catálogo de opciones del menú: permiso necesario, módulo del backend, ruta y, para quien solo ve «lo suyo», su nombre y ruta (`suyo`) |
| `core/auth/matriz-permisos.ts` | **Generado** desde `docs/requisitos/permisos/matriz-permisos.csv`; no se edita a mano |
| `core/contenidos/contenidos.ts` | `texto(clave, respaldo, datos?)` e `imagen(clave)`: lo que mande el servidor o la copia del código. Cada pantalla tiene su `*.textos.ts` con las claves y su función corta (`tb`, `tc`, `tal`…). `ContenidosService` lo carga al arrancar y apunta las claves que faltan |
| `core/avisos/avisos.service.ts` | Canal WebSocket `/api/v1/eventos`: globo de la campana (`notif/resumen`), avisos nuevos (`notif/aviso`), reconexión con espera creciente y cierre 4401. Con `notif` simulado, consulta el resumen cada 30 s |
| `core/api/api-error.ts` | `toApiError()` convierte cualquier error en `{ title, fieldErrors }` para mostrarlo |
| `core/mock/mock-backend.ts` | Simula la API: sesión, usuarios, correo, reparto y seguimiento, más `mock-pedidos.ts` para pedidos y catálogo, `mock-terceros.ts` para clientes, proveedores y solicitudes de colaboración, `mock-docs.ts` para la gestión documental, `mock-almacen.ts` para el almacén, `mock-notif.ts` para los avisos y `mock-ident.ts` para cuentas, roles, permisos y asignaciones (con las reglas del servidor) |
| `core/mock/demo-backend.ts` | Modo demo: deja pasar al servidor real todo lo que ya existe y simula solo los módulos de `SIMULATED` |

### Pantallas y rutas

| Ruta | Pantalla | Acceso | HU / requisitos |
|---|---|---|---|
| `/paquete`, `/seguimiento/:id` | Seguimiento por número de pedido, con mapa | Público, sin cuenta | RF-26, PI-70, PI-71, PI-49, PI-51 |
| `/login`, `/cambiar-contrasena` | Acceso | Público / sesión | RF-14, ADR-0009 |
| `/panel` | Panel con las opciones del rol | Sesión | RF-14, RF-16, RNF-05 |
| `/panel/usuarios` | Usuarios y roles: alta de cuentas (`ident.usuarios_crear`), datos, contraseña, baja, reactivación y eliminación (`ident.usuarios_modificar`, `ident.contrasenas_restablecer`, `ident.usuarios_dar_baja`, `ident.usuarios_eliminar`), asignar y retirar roles (`ident.roles_asignar`), conceder y retirar permisos (`ident.permisos_gestionar`), crear roles (`ident.roles_gestionar`) | `ident.usuarios_ver` | RF-04, RF-14, RF-16, RN-17, §8.1 |
| `/auditoria` | Auditoría: quién hizo qué y cuándo, con filtros por empleado, fechas, acción, módulo y resultado, y el detalle de antes y después (`?usuario=<id>` abre la actividad de una persona; enlace «Actividad» en Usuarios y roles). Administración ve todo y un jefe lo de su departamento: lo decide el servidor | `ident.auditoria_ver` | RF-106, RNF-13, PI-94, P-05, P-11; **[PROVISIONAL, PI-112]** |
| `/clientes` | Clientes: listado con filtros, ficha, alta, modificación, baja con motivo y reactivación (`terceros.clientes_*`) | `terceros.clientes_ver` | RF-03, RF-114, PI-97, PI-98 |
| `/proveedores` | Proveedores (los «distribuidores» del dropshipping), en la misma pantalla (`terceros.proveedores_*`) | `terceros.proveedores_ver` | RF-112, RF-114, PI-97, PI-98 |
| `/solicitudes` | Solicitudes de colaboración: correo de remitentes no registrados y peticiones de alta; responder, aceptar (empresa cliente, proveedor o punto de recogida) y rechazar con motivo (`terceros.solicitudes_resolver`) | `terceros.solicitudes_ver` | RF-98, RN-13, RN-16, PI-89 |
| `/correo` | Correo interno y contador de no leídos | Permisos de correo | HU-08, RF-100, RNF-12 |
| `/reparto` | Mi reparto (repartidor). **[PROVISIONAL]** Solo se ofrece con el reparto simulado: el servidor real aún no tiene sus rutas (PR 8 del plan de reparto, ADR-0023) | `reparto.mis_rutas_ver` | Vista repartidor, PI-49, PI-51, PI-52 |
| `/reparto/escanear` | Escanear bultos con lector, a mano o con la cámara; ficha del bulto y entrega con documento y firma. **[PROVISIONAL]** Igual que `/reparto`, solo con el reparto simulado | `reparto.mis_entregas_registrar` | RF-21, RF-25, RF-49, PI-50, PI-53; DNI y firma **[PROVISIONAL, PI-112]** |
| `/pedidos` | Listado: gestión (todos) o cliente (los suyos) | `pedidos.pedidos_ver` o `pedidos.mis_pedidos_ver` | HU-10, HU-12, RF-26, RF-70 |
| `/pedidos/:id` | Detalle con estados, importes y acciones | Igual que el listado | HU-11, RF-18 |
| `/pedidos/nuevo` | Alta de pedido comercial | `pedidos.pedidos_crear` | HU-09, RF-18, RN-22 |
| `/marketplace`, `/marketplace/articulo/:id`, `/marketplace/carrito` | Escaparate del Marketplace, ficha del artículo y carrito (en el navegador) | Público, sin cuenta | RF-142, HU-18, RL2 §3; **[PROPUESTA · RL2]** |
| `/marketplace/confirmar` | Confirmar la compra (pago ficticio; crea pedido y orden de envío), a domicilio o en un punto de recogida (`punto_recogida`, RF-64). Lo comprado se ve en «Mis pedidos» (`/pedidos`, con «Seguir el envío» en cada uno); `/mis-compras` redirige allí | `marketplace.comprar` | RF-143, RF-144, RF-26, HU-18, HU-20; **[PROPUESTA · RL2]** |
| `/logistica/ordenes`, `/logistica/ordenes/:id` | Bandeja de órdenes de envío con filtro por estado y búsqueda; ficha con historial y cambio de estado | `envios.ordenes_ver` (cambiar estado: `envios.ordenes_gestionar`) | RF-143, HU-17, PI-120, PI-122; **[PROPUESTA · RL2]** |
| `/plantilla` | Plantilla en cuatro pestañas (`?pestana=empleados\|horarios\|ausencias\|calendario`): fichas de empleados con alta, modificación, baja, reactivación, eliminación y contratos y nóminas; horarios semanales con fecha de vigencia; ausencias (aprobar, rechazar, registrar, anular); calendario del mes sin el motivo de la ausencia | `rrhh.empleados_ver`, `rrhh.horarios_ver` o `rrhh.ausencias_ver` (cada pestaña con el suyo) | RF-04, RF-118, PI-101, PI-03; **[PROVISIONAL · PI-112]** |
| `/flota` | Flota en cuatro pestañas (`?pestana=vehiculos\|mantenimiento\|asignaciones\|talleres`): vehículos con alta, modificación, baja, reactivación, eliminación e historial del taller; entradas en el taller con salida, próximas revisión e ITV y factura; asignaciones a repartidores (aviso si está ausente) y talleres | `flota.vehiculos_ver` (cada acción con su permiso) | PI-24 a PI-26, RF-36, RF-137, RN-01 |
| `/mi-vehiculo` | La furgoneta que lleva ahora el repartidor y sus asignaciones en curso o previstas | `flota.mi_vehiculo_ver` | RF-36 |
| `/almacen` | Almacén en cuatro pestañas (`?pestana=existencias\|movimientos\|alertas\|almacenes`): existencias con filtros combinables y panel lateral para registrar entradas, salidas, ajustes, devoluciones, recuentos y mermas (con ubicación opcional) y cambiar el mínimo del artículo; historial de movimientos (solo lectura); alertas de existencias bajas que se marcan como atendidas; almacenes con su dirección, baja y reactivación, y sus ubicaciones | `almacen.existencias_ver` (registrar: `almacen.movimientos_crear`; alertas y mínimo: `almacen.alertas_gestionar`; almacenes y ubicaciones: `almacen.ubicaciones_gestionar`) | RF-30, RF-31, RF-114, RF-117, PI-17, PI-18, PI-19, PI-22, PI-100 |
| `/puntos` | Puntos de recogida con filtros (`?buscar=`); ficha con datos, condiciones, horario por turnos y cuenta del comercio; activar o desactivar, baja, reactivación y eliminación con confirmación. El alta sale de «Solicitudes» (RN-13) | `puntos.puntos_ver` (cada acción con su permiso) | RF-58, RF-17, RN-13, PI-43 a PI-47 |
| `/mi-punto` | Lo que ve el comercio de su punto: estado, horario y condiciones, sin editar, y sus paquetes (ocupación, «Ha llegado» por número o en la fila, entrega con nombre, DNI/NIE y firma, plazo de custodia vencido) | `puntos.mi_punto_gestionar` | P-14, RF-64, PI-45, PI-48; **[PROVISIONAL · PI-112]** |
| `/puntos-disponibles` | Pública, sin sesión: puntos de alta y activos por código postal o localidad, con horario. `<app-selector-punto>` es también el que usa `/marketplace/confirmar` para recoger en un punto | — | RF-63 [PROPUESTA] |
| `/facturacion` | Facturas con ficha (líneas, albaranes, cobros), PDF, cobro de lo pendiente, rectificativa y cierre de periodos vencidos; pestañas `?pestana=facturas\|albaranes\|cobros\|iva`. El cliente ve «Mis facturas» con PDF y pago de prueba | `facturacion.facturas_ver` o `facturacion.mis_facturas_ver` (cada acción con su permiso) | RF-07, RF-123, PI-66, PI-102 a PI-104 |
| `/compras`, `/compras/nuevo`, `/compras/:id` | Compras a proveedores: listado con filtros, alta de borrador, ficha con enviar, confirmar, cancelar, reactivar y eliminar, registro de lo que llega con el albarán del proveedor y «Revisar pedidos sin existencias» (pedido automático) | `compras.pedidos_ver` (cada acción con su permiso) | HU-49, RF-113, RF-114, PI-16, PI-99; **[PROVISIONAL · PI-113, PI-120, D-01, D-02]** |
| `/compras/facturas`, `/compras/facturas/:id` | Facturas de proveedor con filtros, alta con desglose de IVA (avisa si no cuadra con lo recibido), ficha con pagos y registro de pagos, e IVA soportado del trimestre | `compras.facturas_ver` (pagos: `compras.pagos_ver` y `compras.pagos_registrar`) | HU-49, PI-101; **[PROVISIONAL · PI-112]** |
| `/mi-ficha` | Datos, horario y vacaciones del propio empleado; pedir vacaciones o un permiso y retirar la solicitud pendiente | `rrhh.mi_ficha_ver` (pedir: `rrhh.mis_ausencias_solicitar`) | RF-04, RF-118; **[PROVISIONAL · PI-112]** |
| `/configuracion` | Configuración: parámetros del sistema agrupados por módulo, con el valor editable en la fila (control según el tipo; los decimales admiten coma) y la fecha del último cambio. Moneda e idioma salen bloqueados | `ident.parametros_gestionar` (solo el superadministrador) | §8.1 regla 7 (P-07), RNF-05, RF-106; **[PROVISIONAL · PI-113]** |
| `/catalogo/impuestos` | Tipos de impuesto: lista con vigente, cerrado o futuro; alta, cambio de nombre o de fin de vigencia y «Cerrar hoy». El código y el porcentaje no cambian. En el menú solo para quien los gestiona | `catalogo.articulos_ver` (gestionar: `catalogo.impuestos_gestionar`) | PI-104, RF-126, HU-99, RN-22 |
| `/documentos` | Gestión documental: carpetas con privilegios por usuario y rol (panel «Privilegios» de cada carpeta), subir (también arrastrando) y descargar, versiones, vínculos, búsqueda y papelera (`?carpeta=<id>` abre una carpeta). Las carpetas de las zonas de clientes llevan etiqueta y no se renombran ni van a la papelera; «Documentos del cliente» en la ficha del cliente abre la suya. Visor y editor sencillo dentro de la app (`features/docs/visor/`): imágenes, PDF, texto; Word por párrafos y Excel celda a celda, sin dependencias (ZIP con `CompressionStream`); guardar sube una versión nueva | `docs.documentos_ver`; los botones según el `nivel` (oculto, leer, escribir, gestionar) que manda el servidor con cada carpeta y documento, y eliminar además con `docs.documentos_eliminar` | RF-02, RF-149, RF-102, RF-103, RF-106, RF-108, RN-24, PI-92, PI-93, ADR-0024 |
| `/mis-documentos` | «Mis documentos» del cliente: sube a la parte pública de su zona, ve solo lo que ha subido y lo cambia, sustituye o borra durante 30 minutos | `docs.mi_zona_usar` | RF-150, RN-28 |

---

## 4. Proceso de trabajo

1. **Requisitos primero.** Cada tarea parte de una HU del tablero de Trello y de sus RF, RNF, RN y PI en `docs/requisitos/requisitos.md`. Los IDs se citan en el código, en los commits y en este README.
2. **Contrato antes que pantalla.** Si el backend ya tiene el contrato (`backend/openapi/openapi.json`, o la rama del módulo correspondiente), los tipos del `*.api.ts` se copian de ahí. Si todavía no existe, se escribe una **[PROPUESTA]** en `docs/api/openapi.yaml` y se avisa en `docs/INTEGRACION.md`.
3. **Simulado con el mismo contrato.** El simulado responde con las mismas rutas, códigos de estado y formato de error que el servidor real: listados `{datos, pagina, tam, total}`, errores RFC 9457 e importes en céntimos. Así el front avanza sin esperar al backend, y al llegar el módulo real solo se quita de `SIMULATED`.
4. **Pruebas.** Cada servicio o simulado nuevo lleva su `*.spec.ts`: permisos, validaciones, transiciones de estado y que el cliente solo vea lo suyo.
5. **Comprobación en el navegador.** Antes de subir, se recorre el flujo con los usuarios ficticios de cada rol, en escritorio y en móvil.
6. **Entrega.** `npm test` y `npm run build` sin errores. Después, commit en español citando los IDs, en una rama propia (`feature/...`), y PR contra `main`. Nunca se sube directamente a `main`.

---

## 5. Decisiones y su justificación

| Decisión | Justificación |
|---|---|
| **Signals y `OnPush` en todas las pantallas**, RxJS solo en HTTP | Menos código, menos repintados y estado fácil de seguir. Encaja con RNF-03 (equipos modestos) |
| **Componentes *standalone* y rutas con carga diferida** | Cada pantalla es independiente; el arranque solo descarga lo imprescindible |
| **Sesión por cookie `HttpOnly`** (ADR-0009), sin tokens en `localStorage` | Un script malicioso no puede robar la sesión. Por eso la API se sirve en el mismo origen, con proxy en desarrollo y proxy inverso en producción |
| **El menú y las rutas dependen de permisos y de módulos activos** (`app-modules.ts`) | RF-14, RF-16 y RNF-05: cada persona ve solo lo suyo. Un módulo que el servidor no tiene activo no aparece. **El backend vuelve a comprobar cada permiso**; el front solo oculta |
| **Permisos del servidor; la matriz, solo para lo simulado** (`npm run permisos`) | `GET /ident/sesion` envía los permisos vigentes, así que un permiso concedido a mano cambia el menú al momento (P-21). La matriz aprobada (el CSV de requisitos) se usa para los módulos simulados y como catálogo del simulado |
| **Backend simulado por interceptor HTTP** en vez de un servidor falso aparte | No hay que instalar nada más; el simulado se queda fuera de producción gracias a los ficheros de entorno; las pantallas no saben si hablan con el real o con el simulado |
| **Modo demo mixto** (servidor real + módulos simulados) | Permite enseñar al Product Owner funciones completas sin esperar a todos los módulos del backend, usando el acceso real |
| **Sin librería de componentes; CSS propio con variables** | Peso mínimo (RNF-03) y aspecto sencillo, parecido a una hoja de cálculo, para usuarios acostumbrados a Excel (RNF-01): tablas con filtros arriba y acciones claras |
| **Diseño adaptable**: tablas en escritorio, tarjetas y pestañas inferiores en móvil (`shared/viewport.ts`) | El repartidor y el cliente usan el móvil; gestión, el portátil. Es la misma aplicación que luego irá en Tauri |
| **Pedido, envío, albarán, factura y pago son cosas distintas** | RF-18 y RN-22. La pantalla de pedido no crea envíos; el seguimiento muestra el envío asociado al pedido |
| **Importes en céntimos** (`{centimos, moneda}`) y formato `es-ES` solo al mostrar | ADR-0007: sin errores de redondeo. El total del alta es solo una **estimación**; el válido es el que calcula el servidor |
| **Leaflet + OpenStreetMap + mapa 2D propio** | Sin claves ni costes y ligero. El mapa propio da la identidad visual de amaSón en la zona de trabajo |
| **Contador de no leídos cada 30 s, en pausa con la pestaña oculta** | HU-08 por consulta periódica; el backend ya tiene el canal WebSocket `/api/v1/eventos` (RNF-12), pendiente de conectar aquí. No gasta red ni batería si nadie mira |
| **Rutas, permisos y tipos del contrato en español, igual que el backend** (ADR-0006) | Rutas (`/pedidos`), permisos (`pedidos.pedidos_ver`) y campos (`cliente_id`, `importes`) coinciden con la API y la matriz, sin traducciones intermedias. **Incoherencia pendiente:** parte del código del front (por ejemplo `hasPermission` o `MailApi`) usa nombres en inglés, cuando ADR-0006 pide español; hay que decidir si se alinea o se registra una excepción para el front |

---

## 6. Estado actual: qué es real y qué es provisional

- **Real contra el servidor:** acceso, sesión, cambio de contraseña, módulos activos, usuarios y roles (módulo `ident`) y gestión documental (módulo `docs`; si el servidor no lo tiene activo, la demo lo simula).
- **Real contra el servidor:** también clientes y proveedores (módulo `terceros`), salvo en la demo mientras los pedidos sean simulados (ver `docs/INTEGRACION.md`).
- **Contrato tomado del backend, pero simulado** porque el servidor arrancado aún no tiene el módulo: **pedidos**, junto con el catálogo de artículos.
- **Real contra el servidor (16 dic):** textos e imágenes (`/contenidos`, con copia de respaldo; **[PROVISIONAL · RF-139]** faltan pantallas por pasar y sembrar las claves nuevas), y avisos en tiempo real (`/eventos` y `/notif/avisos`). En la demo los avisos se simulan si el servidor no tiene `notif`. Los avisos de cambio de estado del envío al comprador (RF-144, HU-20) siguen **[PROVISIONAL · PI-122]**, y los de existencias bajas aún no los envía el servidor **[PROVISIONAL · PI-100]**.
- **Real contra el servidor [PROPUESTA · RL2]:** Marketplace (módulo `marketplace`), bandeja de Logística y seguimiento público por número de pedido (módulo `envios`, `GET /api/v1/envios/seguimiento/{numero}`); en la demo se simulan con `core/mock/mock-marketplace.ts` y `core/mock/mock-envios.ts`. El mapa en directo y la autorización a otra persona siguen solo en el simulado.
- **[PROPUESTA], simulado:** correo interno; reparto, escaneo de bultos y autorización a otra persona (PI-49, PI-51, PI-52, `/reparto/mi-ruta` y `/reparto/lecturas`).
  - El correo simulado tiene un buzón por cuenta, como el módulo `correo` del servidor: lo que se envía queda en «Enviados» del remitente y llega a «Recibidos» de cada destinatario. Solo Ernesto Cazzo empieza con correos de ejemplo. Vive en memoria: se pierde al cerrar la aplicación o recargar la página.
- **PROVISIONAL:**
  - Los estados del pedido dependen de **PI-12**. El detalle todavía no muestra la fecha de cada cambio de estado.
  - En los módulos simulados (correo, reparto, pedidos…) los permisos salen de la matriz aprobada, no de lo concedido en el servidor: retirar uno de esos permisos no oculta la opción hasta que el módulo exista en el servidor.
  - Los datos de DNI y firma en la entrega tienen la **validación normativa pendiente** (PI-112); solo se guardan iniciales y el documento enmascarado.
  - Documentos: cada carpeta y documento llega con el `nivel` de privilegio de quien consulta (RF-149, ADR-0024) y `features/docs/docs-permisos.ts` decide con él qué botones enseñar (leer: ver; escribir: subir, cambiar, papelera; gestionar: carpetas y privilegios). Las carpetas principales solo las crea administración. El simulado (`core/mock/mock-docs.ts`) calcula el nivel con la misma regla que el servidor. Solo oculta botones: decide el servidor. Los documentos sensibles siguen la regla provisional del servidor (PI-112).
- **Bloqueado o pendiente:** HU-13, HU-14 y HU-15; vincular el envío al pedido, hasta que exista el módulo `envios`; GPS real, porque ahora es simulación (RF-40, RF-48).

Más detalle de la conexión con el backend: [`docs/INTEGRACION.md`](docs/INTEGRACION.md).

---

## 7. Requisitos que cubre

RF-14, RF-16 y RNF-05 (acceso por rol y departamento) · RF-139 (textos e imágenes desde la base de datos, en parte) · RF-144 y HU-20 (avisos del envío, provisional) · RNF-01 y RNF-03 (interfaz sencilla y ligera) · RF-18 y RN-22 (pedido ≠ envío) · RF-26 y RF-70 (consulta y seguimiento de pedidos) · RF-100 (correo interno) y RNF-12 (rendimiento: el aviso de no leídos no consulta con la pestaña oculta) · HU-08 a HU-12 · vista repartidor.
