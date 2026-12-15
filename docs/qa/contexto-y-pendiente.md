# QA de amaSón · contexto y pendiente (14 dic 2026)

Resumen para retomar el trabajo de QA, o para pasárselo a Claude Code. El detalle completo está en
[`informe-qa.md`](informe-qa.md).

## 1. El proyecto en dos líneas

- **Qué es:** el ERP de una empresa de dropshipping, paquetería y logística. El backend es un
  monolito modular en **Rust** (Axum, sqlx y MariaDB) y el frontend usa **Angular 22** con
  **Tauri 2**.
- **Fuente de verdad:** `docs/requisitos/requisitos.md` (v0.4).
- **Normas:** las de `CLAUDE.md`. Todo entra por PR contra `main`, desde ramas
  `feature/HU-xx-...`, y los commits citan los IDs.
- **Módulos con rutas hoy:**
  - `ident`: completo.
  - `terceros`: clientes, proveedores y solicitudes.
  - `correo`: buzón y entrada pública, simulado (PI-86).
  - `docs` y `puntos` solo tienen tablas y permisos.

## 2. Qué se ha hecho

| Fase | Qué | Dónde |
|---|---|---|
| 1. Análisis | Requisitos, ADR, matriz y contrato; inventario y ejecución de las pruebas existentes; comprobaciones de coherencia | `informe-qa.md` §2 |
| 2a. Pruebas (PR #32, fusionada) | Permisos, sesiones y correo público. Defectos QA-01 a QA-04 | `backend/crates/api/tests/qa_{permisos,sesiones,correo_entrada,defectos}_real.rs` |
| 2b. Pruebas (rama `feature/HU-qa-pruebas-2`) | Contrato de la API, integridad, seguridad general, pruebas del frontend, CI del frontend y medición de rendimiento. Defectos QA-06 a QA-09 | `qa_{contrato,integridad,seguridad}_real.rs`, `*.spec.ts` del frontend, `.github/workflows/frontend.yml`, `tools/qa_rendimiento.py` |

**Resultado:**
- Backend: 93 pruebas pasan y 7 están ignoradas (los defectos).
- Frontend: 60 pruebas pasan y 1 se salta (QA-09).
- Sin defectos en permisos, sesiones, integridad, CORS, cookie y registros.

## 3. Defectos abiertos

| ID | Gravedad | Defecto | Prueba |
|---|---|---|---|
| QA-01 | Alta | El inicio de sesión no tiene límite de peticiones | `qa_defectos_real.rs` |
| QA-02 | Media-Alta | `POST /correo/entrada` no tiene límite de peticiones ni filtro de spam | `qa_defectos_real.rs` |
| QA-03 | Media | La ruta pública revela si un correo es de un trabajador | `qa_defectos_real.rs` |
| QA-04 | Baja | Faltan las cabeceras `nosniff` y `X-Frame-Options` | `qa_defectos_real.rs` |
| QA-05 | Media | El frontend depende de Google Fonts: no compila sin red y envía la IP a Google | manual |
| QA-06 | Baja | Parámetros de consulta mal formados dan 400 sin `campo` y con texto en inglés | `qa_defectos_real.rs` |
| QA-07 | Baja | El 405 llega sin cuerpo de problema | `qa_defectos_real.rs` |
| QA-08 | Media | `openapi.json` tiene 5 referencias a esquemas que no existen | `qa_defectos_real.rs` (sin BD) |
| QA-09 | Media | **Corregido** (15 dic): la interfaz mostraba «Unauthorized» y otros títulos en inglés con el backend real | `api-error.spec.ts` |

## 4. Cómo ejecutar

**Backend**, desde `backend/`, con `AMASON_BD_URL_PRUEBAS` apuntando a una **BD de pruebas**:

```
cargo test --workspace                                   # 93 pasan, 7 ignoradas
cargo test -p api --test qa_defectos_real -- --ignored   # 7 fallan mientras los defectos sigan abiertos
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

## 5. Pendiente

1. **Corregir los defectos.** Es trabajo de desarrollo, no de QA: va en PR aparte y cada
   corrección quita el `#[ignore]` o el `.skip` de su prueba. Orden recomendado: QA-01 y QA-02,
   QA-08, QA-09, QA-03, después QA-04, QA-06 y QA-07, y QA-05.
2. **Memoria con inicios de sesión simultáneos:** limitar los cálculos de Argon2 en paralelo
   (`informe-qa.md` §6).
3. **Decisiones del equipo o del Product Owner:**
   - Si `/api/v1/modulos` deja de ser pública.
   - Si el correo de fuera a una dirección que no existe debe abrir una solicitud.
   - Recoger en ADR-0009 cómo se protege frente a CSRF.
4. **Cobertura que falta:**
   - Panel, correo y seguimiento del frontend con el backend real.
   - Accesibilidad completa.
   - Rendimiento en un portátil de gama media-baja cuando RNF-03 tenga criterios.
5. **Cuando haya módulos nuevos** (`docs`, `puntos`, pedidos…): ampliar `qa_permisos_real.rs`
   (lee la matriz y el contrato, así que cubre rutas nuevas sin tocarlo) y `qa_contrato_real.rs`
   (recorre el contrato entero), y añadir sus pruebas de integridad.

## 6. Prompt para corregir los defectos

Pega esto en Claude Code desde la raíz del repo:

```text
Trabaja en amaSón siguiendo CLAUDE.md (en español, citando los IDs, todo por PR contra main).
Lee docs/qa/informe-qa.md: hay 9 defectos abiertos (QA-01 a QA-09), cada uno con una prueba que lo demuestra (#[ignore] en backend/crates/api/tests/qa_defectos_real.rs, o it.skip en frontend/src/app/core/api/api-error.spec.ts).

Corrige UN defecto por PR, en una rama feature/HU-xx-qa-NN-descripcion, empezando por el que te diga (por defecto, QA-08, el más pequeño):
1. Lee la prueba del defecto y el requisito o ADR que cita.
2. Haz el cambio mínimo en el código de producción. Si necesitas una dependencia nueva, justifícala por RNF-03 en la PR.
3. Quita el #[ignore] o el .skip de esa prueba para que quede como regresión.
4. Si cambia la API, regenera backend/openapi/openapi.json.
5. Pasa cargo fmt, clippy -D warnings y cargo test --workspace (con BD de pruebas en AMASON_BD_URL_PRUEBAS), y npx ng test y npm run build si tocas el frontend.
6. Marca el defecto como corregido en docs/qa/informe-qa.md y abre la PR con la plantilla.

Antes de cambiar algo que dependa de una decisión (por ejemplo, cómo responder en QA-03 o qué límites poner en QA-01 y QA-02), propónmelo y espera mi respuesta.
```
