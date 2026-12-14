# QA de amaSón · contexto y pendiente (14 dic 2026)

Resumen de la sesión de QA sobre el repositorio **amaSón** (`DeiwiX/amaSon`), para retomarla en otra
sesión o pasársela a Claude Code.

## 1. El proyecto en dos líneas

- **Qué es:** el ERP de una empresa de dropshipping, paquetería y logística. El backend es un
  monolito modular en **Rust** (Axum, sqlx y MariaDB) y el frontend usa **Angular 22** con
  **Tauri 2**. Se gestiona con Scrum y todo está en español.
- **Fuente de verdad:** `docs/requisitos/requisitos.md` (v0.4).
- **Normas:** las de `CLAUDE.md`. Todo entra por PR contra `main`, desde ramas
  `feature/HU-xx-...`, y los commits citan los IDs (RF, RNF, RN, PI).
- **Módulos con rutas hoy:**
  - `ident`: completo.
  - `terceros`: clientes, proveedores y solicitudes.
  - `correo`: buzón y entrada pública, simulado (PI-86).
  - `docs` y `puntos` solo tienen tablas y permisos.

## 2. Qué se ha hecho

1. **Prompt de QA Senior** con tres fases: análisis y plan, pruebas e informe.
2. **Fase 1, análisis:**
   - Lectura de los requisitos (§4, §5, §6, §8.1, §9 y §10), de los ADR 0009 a 0011, de la matriz
     de permisos y de `openapi.json`.
   - Inventario de las pruebas existentes: 87 en el backend (15 escenarios largos `*_real.rs`) y
     36 en el frontend.
   - Ejecución con una MariaDB de pruebas: todo en verde.
   - Comprobaciones de coherencia, todas correctas:
     - `openapi.json` está al día.
     - `matriz-permisos.ts` está al día con el CSV.
     - Las concesiones de la BD coinciden con la matriz.
     - El backend simulado no entra en producción.
3. **Fase 2, pruebas nuevas** (puntos 1 a 3 del plan: permisos, sesiones y correo público).
   Están subidas en la rama **`feature/HU-qa-pruebas`**, en la **PR #32**:
   https://github.com/DeiwiX/amaSon/pull/32 (commit `a6459d7`). No hay cambios en código de
   producción.

## 3. Ficheros añadidos

| Fichero | Contenido |
|---|---|
| `backend/crates/api/tests/qa_comun/mod.rs` | Utilidades: montar la API con los 5 módulos, altas, sesiones y lectura del contrato |
| `backend/crates/api/tests/qa_permisos_real.rs` | (1) La BD coincide con la matriz, rol a rol. (2) Toda ruta protegida devuelve 401 sin sesión. (3) Los 11 perfiles en cada listado: entran con el permiso y reciben 403 sin él. (4) Altas sin permiso dan 403. (5) Aislamiento entre buzones (404). (6) Retirar un rol tiene efecto inmediato (P-21). (7) Un rol vencido no da permisos (P-19). (8) Límites del administrador (P-07). (9) Altas de los jefes (P-12) |
| `backend/crates/api/tests/qa_sesiones_real.rs` | Contraseña inicial obligatoria. Política de 10 a 128 caracteres con Unicode. Cambiar la contraseña cierra las demás sesiones. Tokens manipulados. Cierre de sesión. Rotación del token con revocación si se reutiliza. Una sesión web no se renueva. Bloqueo sin revelar si la cuenta existe. La baja cierra las sesiones |
| `backend/crates/api/tests/qa_correo_entrada_real.rs` | Validaciones de la ruta pública. JSON mal formado y otros tipos de contenido (4xx, nunca 500). HTML, SQL y Unicode guardados como texto. Una sola solicitud por remitente, también con mayúsculas |
| `backend/crates/api/tests/qa_defectos_real.rs` | Defectos QA-01 a QA-04, con `#[ignore]` para no romper CI |
| `docs/qa/informe-qa.md` | Informe completo: resultados, defectos, observaciones, lo que falta y recomendaciones |
| `README.md`, `backend/README.md` | Enlace al informe y cómo ejecutar las pruebas de QA |

## 4. Resultados

- `cargo fmt` y `clippy -D warnings`: pasan.
- `cargo test --workspace` con BD: **90 pasan, 0 fallan, 4 ignoradas**.
- `cargo test -p api --test qa_defectos_real -- --ignored`: **fallan las 4**, como se espera.
- **El control de acceso y las sesiones no tienen defectos.**

## 5. Defectos abiertos

| ID | Gravedad | Defecto | Requisito |
|---|---|---|---|
| QA-01 | Alta | El inicio de sesión no tiene límite de peticiones: 50 intentos seguidos sin ningún 429. Cualquiera puede bloquear cuentas ajenas | ADR-0009, RNF-05 |
| QA-02 | Media-Alta | `POST /api/v1/correo/entrada` no tiene límite: 50 remitentes seguidos abren 50 solicitudes. Tampoco hay filtro de spam | RF-98, RF-99 |
| QA-03 | Media | La ruta pública revela si un correo es de un trabajador: 422 «esa dirección es de un trabajador» frente a 202 | ADR-0009, RNF-05 |
| QA-04 | Baja | Faltan las cabeceras `X-Content-Type-Options: nosniff` y `X-Frame-Options`/`frame-ancestors` | RNF-05 |
| QA-05 | Media | El frontend carga Inter desde Google Fonts: `npm run build` falla sin red y cada visita envía la IP a Google. No tiene prueba automática | RNF-03, RNF-07 |

**Observaciones** (no son defectos):
- `/api/v1/modulos` sigue siendo pública aunque el código dice que exigiría sesión en la fase 1.
- Un correo de fuera a una dirección que no existe responde 202 y abre una solicitud; hay que
  confirmarlo con el Product Owner.
- El frontend no tiene CI.
- La protección CSRF se apoya solo en `SameSite=Strict`, en cuerpos solo JSON y en no habilitar
  CORS.

## 6. Cómo ejecutar

Desde `backend/`, con `AMASON_BD_URL_PRUEBAS` apuntando a una **BD de pruebas** (nunca la
proporcionada):

```
cargo test --workspace                                   # 90 pasan, 4 ignoradas
cargo test -p api --test qa_defectos_real -- --ignored   # 4 fallan mientras los defectos sigan abiertos
```

Al corregir un defecto, quita su `#[ignore]` en la misma PR para que quede como regresión.

## 7. Pendiente

- **Corregir QA-01 y QA-02:** un límite de peticiones por IP con una capa de `tower`, justificando
  la dependencia por RNF-03.
- **Corregir QA-03:** responder igual cuando el remitente es un trabajador.
- **Corregir QA-04:** las cabeceras con `tower-http`, que ya es dependencia.
- **QA-05:** servir Inter desde el proyecto y añadir CI al frontend.
- **Puntos 4 a 7 del plan:**
  - Contrato frente al esquema de `openapi.json`, con paginación y filtros en sus límites.
  - Integridad: migraciones repetidas y auditoría que no se pueda alterar.
  - Pruebas de las páginas del frontend.
  - Medir rendimiento. RNF-03 y RNF-04 no tienen criterios medibles, así que solo se mide.
- **Fuera de alcance:** `docs` y `puntos` (sin rutas), los módulos por hacer, el seguimiento
  simulado, los datos sensibles de RR. HH., DNI y firma (PI-112), y Android y Tauri.

## 8. Notas

- La PR #32 está pendiente de revisión y fusión en GitHub.

## 9. Prompt para continuar con lo pendiente

Para retomar la QA, pega esto en Claude Code desde la raíz del repo:

```text
Actúa como Ingeniero de QA Senior en amaSón. Continúas un trabajo de QA ya empezado. Antes de nada, lee:
- CLAUDE.md (obligatorio: trabaja en español, cita los IDs, todo entra por PR contra main).
- docs/qa/informe-qa.md: lo hecho, los defectos QA-01 a QA-05 y lo que falta.
- backend/crates/api/tests/qa_comun/mod.rs: utilidades que debes reutilizar (preparar, alta, entrar, pedir, contrato, permiso_de).

## Ya está hecho (no lo repitas)
- Área A, permisos: qa_permisos_real.rs.
- Área B, sesiones: qa_sesiones_real.rs.
- Área D, correo público: qa_correo_entrada_real.rs. Las transiciones de las solicitudes ya están en correo_real.rs.
- Defectos QA-01 a QA-04 demostrados en qa_defectos_real.rs, con #[ignore].

## Reglas
- No modifiques código de producción. Si una prueba descubre un defecto, va a qa_defectos_real.rs (o a un spec del frontend) con #[ignore] o skip, más el ID QA-xx siguiente, y se anota en el informe.
- Usa solo una BD de pruebas, a través de AMASON_BD_URL_PRUEBAS. Nunca la proporcionada. Datos ficticios con el prefijo `prueba-qa-<tema>-`, que se borran al empezar y al terminar.
- No añadas dependencias sin justificarlas por RNF-03.
- No inventes el comportamiento esperado: si depende de un PI Pendiente o Parcial o de una cuestión de §10, anótalo como hueco y cita el ID.
- Rama nueva desde main actualizado: `feature/HU-qa-pruebas-2`. Si la PR #32 no está fusionada, sal de `feature/HU-qa-pruebas`.

## Lo que falta

### C. Contrato de la API (ADR-0003, ADR-0010) → backend/crates/api/tests/qa_contrato_real.rs
1. Recorre los GET del contrato con el superadministrador y valida cada respuesta 200 contra su esquema de `openapi.json`: campos obligatorios, tipos y enums. Hazlo con un validador mínimo escrito en la prueba; no añadas un crate de JSON Schema sin justificarlo.
2. Todo error es `application/problem+json`, con `type`, `title`, `status` y `codigo`, y no filtra SQL, trazas ni rutas de ficheros.
3. Paginación en los listados de usuarios, clientes, proveedores, solicitudes, correo y auditoría:
   - `tam` igual a 0, 201 o -1, y `pagina` igual a 0 o -1 → 422 con `campo`.
   - `tam=200` → 200.
   - La forma de la respuesta es `{datos, pagina, tam, total}`.
4. Filtros `buscar` con `%`, `_`, `'`, `\` y Unicode: no dan 500, `%` no devuelve todo y `_` no actúa como comodín.
5. IDs no numéricos o enormes en rutas `{id}` (`abc`, `-1`, `99999999999999999999`) → 4xx, nunca 500.
6. Toda respuesta lleva `x-request-id`, y se respeta el que envía el cliente.

### E. Integridad (RNF-08, RNF-13, PI-93, PI-94, PI-98) → qa_integridad_real.rs
1. Aplicar las migraciones dos veces seguidas no da error ni duplica datos de siembra.
2. Una baja seguida de reactivación de cliente, proveedor y usuario conserva todos los datos de la ficha.
3. La eliminación definitiva de un usuario: qué pasa con su auditoría y su buzón. La auditoría debe conservarse.
4. La auditoría no se puede crear, modificar ni borrar desde ninguna ruta de la API.
5. Cada operación sensible deja apunte de auditoría, con quién, qué, cuándo y resultado: alta, baja, cambio de permisos, restablecer contraseña y aprobar o rechazar una solicitud. Comprueba también que una operación denegada queda como Denegado.
6. Fallos a medias: provoca un error en mitad de una operación compuesta (por ejemplo, aprobar una solicitud con un CIF duplicado) y comprueba que no quedan datos huérfanos.

### F. Seguridad general (lo que no cubren QA-01 a QA-04)
1. Cuerpo de 10 MiB + 1 en cualquier POST → 413, nunca 500.
2. Sin CORS: una petición con `Origin: https://evil.example` no recibe `Access-Control-Allow-Origin`.
3. `/api/v1/modulos` sigue siendo pública. Anótalo como observación (ver informe) y no lo conviertas en defecto sin que lo decida el equipo.
4. Revisa que los logs (`tracing`) no escriben contraseñas, tokens ni cuerpos con datos personales. Arranca el servidor, inicia sesión y busca la contraseña y el token en la salida.

### G. Frontend (RNF-01, RNF-05) → specs en frontend/src/app/**
1. Prueba las páginas que no tienen spec: login-page, change-password-page, users-page y panel-page. Revisa que se muestren bien, los errores de validación y la llamada al servicio.
2. Ocultación por permisos: con cada perfil, el menú lateral y las acciones solo muestran lo que permite `matriz-permisos.ts`. Recuerda que solo se oculta; quien protege es el servidor.
3. Manejo de errores: un 401 lleva al login, un 403 muestra un mensaje sin romper la página, y un 422 marca el campo de `campo`.
4. Accesibilidad básica: formularios con etiqueta, se pueden usar con el teclado y los botones tienen texto accesible.
5. QA-05: documenta cómo servir Inter desde el proyecto. No lo cambies tú: es código de producción.
6. Propón un `.github/workflows/frontend.yml` con `npm ci`, `npm test` y `npm run build` (configuración de producción). Esto sí puedes añadirlo, porque no es código de la app.
7. Pasa `npm test` y `npm run build` al terminar.

### H. Rendimiento ligero (RNF-03, RNF-04)
RNF-03 y RNF-04 no tienen criterios medibles (el §5 lo deja pendiente): solo mide y señala, sin aprobar ni suspender.
1. Siembra unos 5.000 clientes, 1.000 usuarios y 10.000 correos ficticios en la BD de pruebas y mide el p50 y el p95 de los listados con filtros (compilación release).
2. Simula unos 50 usuarios simultáneos (RNF-04) haciendo login y listados, y mide el tiempo y los errores.
3. Mide el arranque en frío del servidor y su memoria.
4. Pon el script en `tools/` o en una prueba con `#[ignore]`, nunca en CI.

## Entregables
1. Pruebas nuevas en commits pequeños (uno por área), en español y citando los IDs.
2. Actualiza `docs/qa/informe-qa.md` con:
   - Las áreas C, E, F, G y H en la tabla de lo hecho.
   - Los resultados nuevos.
   - Los defectos nuevos (QA-06 en adelante), con gravedad, requisito, pasos para reproducirlos y la prueba que lo demuestra.
   - Las mediciones de rendimiento.
   - Lo que queda fuera.
3. Antes de abrir la PR, pasa:
   - `cargo fmt --all`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo test --workspace`, con y sin BD
   - `npm test` y `npm run build`
4. PR contra main con la plantilla `.github/pull_request_template.md` rellena. No hagas push a main ni force-push.
5. Al terminar, resume en pocas líneas: las pruebas añadidas por área, los defectos nuevos, las mediciones y el enlace a la PR.

Empieza por el área C. Si algo no está claro en los requisitos, pregúntame antes de suponer.
```
