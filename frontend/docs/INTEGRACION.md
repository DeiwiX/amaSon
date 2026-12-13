# Integración frontend ↔ backend · amaSón

> Estado: **PROPUESTA pendiente de validar con el responsable del backend.**
> Nada de este documento es una decisión definitiva de arquitectura.

## 1. Qué es verificado y qué es propuesta

| Tipo | Contenido |
|---|---|
| **Confirmado** (contexto del proyecto) | Backend en Rust con API REST · MariaDB · frontend Angular · clientes Tauri 2 (escritorio y móvil) · los clientes **nunca** acceden a la base de datos · la mensajería es **correo interno estilo Gmail/Hotmail** · solo datos ficticios (RF-06) · mensajería solo interna (RN-19) |
| **Propuesta** | Todo el contrato `docs/api/openapi.yaml`, el formato de errores, el esquema de tokens y los puertos |
| **Pendiente del backlog** | PI-86 (¿correo propio, proveedor o simulado?), PI-90 (grupos, adjuntos), PI-68 (alta de usuarios), PI-69 (recuperación de contraseña). HU-13 (buzón corporativo) estaba bloqueada por PI-86 |

## 2. Cómo arrancar

```powershell
npm install
npm start          # ng serve → http://localhost:4200
npm test           # pruebas (Vitest)
```

- Angular **22** (`@angular/core` 22.3.x, CLI 22.3.x).
- Con `ng serve` se usa `src/environments/environment.development.ts`.

### Backend simulado o real

Cada entorno de `src/environments/` dice si hay simulado con `mockBackend`:

| Comando | Entorno | Backend |
|---|---|---|
| `npm start` (`ng serve`) | `environment.development.ts` | **Simulado**, en memoria (`mockBackend: MOCK_SETUP`) |
| `npm run start:db` | `environment.localdb.ts` | **Real**: API local por `proxy.conf.json` (`http://localhost:8080`) |
| `ng build` (producción) | `environment.ts` | **Real**, en el mismo dominio bajo `/api/v1` |

- Usuario de prueba del simulado: `ernesto.cazzo@amason.es`, tipo *Trabajador*; contraseña en la constante `MOCK_PASSWORD` de `src/app/core/mock/mock-data.ts`. En la pantalla de login hay un botón que lo rellena.
- **El simulado no entra en producción ni en `localdb`**: solo lo importa `environment.development.ts` (a través de `src/app/core/mock/mock-setup.ts`), y Angular cambia ese fichero según la configuración. Ningún componente ni servicio importa `core/mock/` (solo los tests). Si añades algo del modo demo, añádelo a `MOCK_SETUP`, no lo importes directamente.

## 3. Estructura de la capa de conexión

```
src/app/core/api/
  api-config.ts          URL base de la API (InjectionToken)
  api-error.ts           ApiError: errores normalizados (RFC 9457)
  error.interceptor.ts   Convierte cualquier fallo HTTP en ApiError
  provide-api.ts         provideApi(environment): todo en una llamada
src/app/core/auth/
  auth.models.ts         Tipos del contrato (User, AuthSession…)
  token.store.ts         Token de acceso solo en memoria
  auth.service.ts        login, logout, refresh, me, requestAccess, recoverPassword
  auth.interceptor.ts    Añade Bearer; ante 401 renueva una vez y repite
  auth.guard.ts          authGuard y permissionGuard para las rutas
src/app/core/mock/       Backend simulado que cumple el contrato
src/app/features/mail/data/
  mail.models.ts         Tipos del correo
  mail.api.ts            Carpetas, listado, lectura, hilos, envío, borradores, adjuntos…
```

Orden de los interceptores: `errorInterceptor → authInterceptor → [mockBackendInterceptor] → servidor`.

**Uso desde un componente:**

```ts
private readonly mail = inject(MailApi);
readonly inbox = toSignal(this.mail.list({ folder: 'inbox', pageSize: 50 }));
```

Los errores llegan siempre como `ApiError`:

- `err.title` es un texto listo para mostrar.
- `err.fieldErrors` contiene los errores de cada campo del formulario.

## 4. Lo que el frontend espera del backend (resumen del contrato)

- Base `/api/v1`, JSON en camelCase, fechas ISO 8601 en UTC.
- Errores con `Content-Type: application/problem+json`. Ejemplo:
  ```json
  { "title": "...", "status": 422, "code": "VALIDATION_FAILED", "errors": { "campo": ["mensaje"] } }
  ```
- **Autenticación:**
  - `POST /auth/login` devuelve `{ accessToken, expiresIn, user }` y además establece una cookie `HttpOnly; Secure; SameSite=Strict` de refresco.
  - Las peticiones llevan la cabecera `Authorization: Bearer <accessToken>`.
  - Con un token caducado el servidor responde **401**. El frontend entonces llama a `POST /auth/refresh` (con la cookie) y repite la petición.
- **Correo:**
  - Carpetas de sistema: `inbox`, `sent`, `drafts`, `starred`, `archive` y `trash`.
  - `DELETE` solo funciona desde la papelera.
  - El servidor debe rechazar destinatarios externos a amaSón (RN-19) con un **422**.
- El detalle completo está en `docs/api/openapi.yaml`: se puede abrir en https://editor.swagger.io.

## 5. Preguntas para el compañero del backend [VALIDAR]

1. **Tokens en Tauri 2.** La cookie HttpOnly funciona en web. En Tauri, el origen es `tauri://localhost` o `http://tauri.localhost`, así que habría que:
   - devolver también el `refreshToken` en el cuerpo de la respuesta cuando el cliente sea nativo, y
   - guardarlo en el almacén seguro del sistema.

   ¿Te parece bien? Solo cambiaría `TokenStore`.
2. **CORS:** ¿qué orígenes se permitirán? Como mínimo:
   - web, con el dominio real;
   - `http://localhost:4200` en desarrollo;
   - los orígenes de Tauri.
3. **Puerto y URL** del servidor en desarrollo (propuesto: `8080`) y en producción.
4. **Formato de los ID:** ¿UUID o enteros? (El frontend los trata siempre como `string`.)
5. **HTML del correo:** ¿se permite `bodyHtml`? Si sí, el servidor debe sanearlo antes de guardarlo.
6. **Correo nuevo en tiempo real:** ¿SSE, WebSocket o consulta periódica a `/mail/unread-count`? Se propone consulta periódica para la primera versión.
7. **Adjuntos:** tamaño máximo y tipos permitidos (PI-90).
8. **Paginación:** ¿`page/pageSize` (propuesto) o cursor?
9. ¿Será obligatorio **publicar el OpenAPI** desde el backend (p. ej. con `utoipa` en Rust)? Así el cliente Angular se puede generar y no se descuadra nunca.

## 6. Siguiente paso recomendado

1. Revisar `openapi.yaml` con el responsable del backend y cerrar las preguntas de la sección 5.
2. Que el backend implemente primero `/auth/login`, `/auth/refresh`, `/auth/me` y `/mail/folders`. Con eso ya se puede probar con `npm run start:db` (o cualquier entorno con `mockBackend: null`).
3. Las pruebas de `src/app/core/api/api-integration.spec.ts` describen el comportamiento esperado: sirven como lista de comprobación para ambos lados.

## Flujo de entrada: ID del paquete → usuario  [VALIDAR con backend]

1. `/paquete` es la primera pantalla. El front llama a `GET /packages/{packageId}/exists`
   (público, sin token): `204` si existe, `404` (`PACKAGE_NOT_FOUND`) si no.
   Propuesta: limitar intentos (`429`) para que no se puedan enumerar IDs.
2. `/login` solo se muestra con un paquete válido (guard `packageGuard`). El ID se
   envía como `packageId` en `POST /auth/login` por si el backend quiere asociarlo
   a la sesión. Se guarda en `sessionStorage` y se borra al cerrar sesión.
3. Formato propuesto del ID: `^[A-Z]{2,4}-?\d{4,10}$` (ej. `AMS-2041`).

En modo simulado existen `AMS-2041`, `AMS-2038` y `AMS-2017`.

## Versión móvil y animaciones

- Por debajo de 720 px (`Viewport.mobile`) el correo cambia a la versión móvil:
  cabecera con buscador, lista con avatares, lectura a pantalla completa,
  redactar a pantalla completa, botón flotante y menú de carpetas lateral.
- Las animaciones respetan `prefers-reduced-motion`.

## Base de datos local (XAMPP/phpMyAdmin), API local y roles  [PROPUESTA · VALIDAR con backend]

**Qué hay**
- `../amason-db/`: base de datos `amason_erp` generada a partir del modelo de datos v0.2 (63 tablas, claves ajenas, auditoría de solo inserción) y datos ficticios (RF-06). Instrucciones en `amason-db/LEEME.md`.
- `../amason-api/`: API local de desarrollo (Node + Express + mysql2) que cumple este contrato contra esa base de datos. **No es el backend definitivo** (que será el del compañero, en Rust): sirve para probar el front con datos de verdad. El navegador nunca accede a la base de datos; solo la API.
- `npm run start:db` arranca el front en http://localhost:4300 sin simulador, usando el proxy hacia la API (puerto 8080). `npm start` sigue usando el simulador en memoria.

**Roles y opciones de la interfaz**
- Los permisos llegan con el formato del modelo (`permiso.codigo = recurso.accion`, p. ej. `correo.crear`). Antes el front usaba `mail:read`; se ha cambiado para coincidir con el modelo de datos.
- [PROPUESTA] Se añade `rol.nivel` (0-100) para ordenar la jerarquía: SUPERADMIN 100, ADMIN 90, JEFE_DEPTO 70, CONTABILIDAD/COMPRAS/VENTAS 50, ADMINISTRATIVO/LOGISTICA 40, ALMACEN 30, REPARTIDOR 20, COMERCIO/CLIENTE 10. La matriz rol-permiso está en `amason-db/datos.py` (`MATRIZ`) y sigue pendiente de PI-67.
- El menú lateral (`shared/side-nav.ts`), «Mi panel» (`/panel`) y las acciones del correo se muestran según los permisos: un repartidor ve 3 módulos y no puede borrar correos; un jefe de departamento ve informes y usuarios; el superadministrador ve los 15. La API vuelve a comprobar cada permiso (403 `PERMISSION_DENIED` y evento en `auditoria_evento`).
- Rutas nuevas: `/panel` (cualquier usuario) y `/panel/usuarios` (`usuario.consultar`). Sin el permiso de una ruta se vuelve a `/panel`. Tras el login, quien tiene `correo.consultar` va al correo; los demás, a su panel.
- Endpoints nuevos, marcados [PROPUESTA] en `openapi.yaml`: `GET /me/dashboard`, `GET /admin/users`, `GET /admin/roles`.

**Columnas que no están en el modelo v0.2** [VALIDAR]: `rol.nivel`; en `correo_mensaje`, `destacado`, `cuerpo_texto` (el cuerpo va en la BD mientras no haya almacenamiento de ficheros) y el valor `archivo` en `bandeja`.

## Seguimiento público del paquete y mapas (OpenStreetMap)  [PROPUESTA · VALIDAR con backend]

**Flujo:** `/paquete` → **`/seguimiento/:id`** (público, sin cuenta) → opcionalmente «Iniciar sesión» (`/login`; el ID del paquete ya está guardado).

**Regla de las 7 paradas:** si el paquete va en una ruta de hoy y quedan **menos de 7 paradas pendientes** hasta la suya (incluida), se activa el **seguimiento en directo** y **se envía el aviso** con el enlace al destinatario. El umbral está en `parametro.seguimiento.umbral_paradas`. El aviso se registra una sola vez por envío en `notificacion` (`evento = 'seguimiento_en_directo'`, `canal = 'correo'`, `destino_externo` = email del destinatario).
- [VALIDAR] El envío real del correo externo no está hecho: el correo de la plataforma es solo interno (RN-19), así que hace falta decidir con qué servicio salen los avisos a clientes.
- Con 7 o más paradas, la página muestra cuántas quedan y una barra de progreso, y vuelve a consultar cada 30 s hasta que se activa. En directo refresca cada 4 s y, entre actualizaciones, la furgoneta se anima de forma continua por las calles del recorrido (sin saltos).

**Mapas y rutas:**
- Mapa: **Leaflet** con las teselas de **OpenStreetMap** (`tile.openstreetmap.org`), con su atribución obligatoria.
- Rutas por calles: **OSRM** (`router.project-osrm.org`), que calcula sobre datos de OpenStreetMap. La API local las pide y las guarda en memoria; si OSRM no responde, dibuja líneas rectas (`live.source = 'linea'`).
- Los servidores públicos de OSM y OSRM solo valen para desarrollo y demos, porque tienen límites de uso. En producción habría que montar OSRM propio o contratar un proveedor de teselas.

**Endpoint:** `GET /tracking/{id}` (sin sesión, máximo 120 consultas por minuto por IP). Devuelve el estado, el historial visible para el cliente, el destino solo con CP y localidad, y `live` (paradas restantes, furgoneta, destino aproximado a ~100 m, recorrido pendiente y minutos estimados).
- [VALIDAR privacidad] Cualquiera con el ID ve la posición de la furgoneta y el recorrido. Se ocultan las demás paradas y la dirección exacta.

**Simulador (solo la API local):** mueve la furgoneta de la ruta de hoy por las calles (geometría OSRM), guarda `posicion_vehiculo` y entrega los paquetes en cada parada. Al terminar la ruta, vuelve a empezar. Se ajusta con `SIM_FACTOR` (velocidad) y se desactiva con `SIMULAR_RUTA=0`.

**Paquetes de prueba:** AMS-2038 (parada 5: en directo desde el inicio), AMS-2017 (parada 12: se activa al bajar de 7) y AMS-2041 (en almacén, sin ruta).
