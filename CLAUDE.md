# CLAUDE.md · Reglas de trabajo en amaSón

Este repositorio contiene la renovación del sistema de información de **amaSón** (comercio por dropshipping, paquetería y logística). Proyecto gestionado con Scrum. Se trabaja siempre **en español**.

## 1. Antes de hacer cualquier cosa: lee los requisitos

**Fuente de verdad:** [`docs/requisitos/requisitos.md`](docs/requisitos/requisitos.md) (versión vigente: **0.4**).

Antes de proponer, diseñar, programar, documentar o modificar nada en este repositorio:

1. Lee el documento de requisitos vigente completo, o como mínimo las secciones que afectan a la tarea: RF (§4), RNF (§5), reglas de negocio (§6), procesos (§7), roles (§8), pendientes de investigación (§9), contradicciones (§10) y priorización (§11).
2. Identifica qué identificadores (RF, RNF, RN, PI) cubren la tarea y cítalos en commits, PR y documentación.
3. Usa siempre los **identificadores activos**. Los IDs absorbidos (Anexo A) no se usan como elementos independientes; si aparece uno, tradúcelo a su ID activo.

## 2. Cuándo parar y avisar

Avisa a la persona **antes de seguir** si lo que se pide:

- Contradice un RF, RNF o RN vigente.
- Depende de un **PI en estado Pendiente o Parcial** (§9) o de una cuestión de §10. No inventes la respuesta: indica el PI afectado y, si hay que avanzar, propón una solución provisional marcada como tal.
- Se apoya en una propuesta no aprobada (RF-136, RF-138).
- Sale del alcance acordado. Ejemplos: tienda online propia (no hay; el Marketplace de RL2, RF-142 a RF-144, es una [PROPUESTA] que reabre PI-09 y deja fuera vendedores externos, API pública y pago real), migración real de datos (la hace amaSón; aquí se usan datos ficticios), seguimiento GPS real (de momento solo simulación, RF-40/RF-48), automatizaciones no acordadas (RN-16, RN-18).
- Toca cuestiones con validación normativa pendiente: DNI y firma, geolocalización o auditoría de trabajadores, datos de RR. HH., plazos de devolución y facturación.

## 3. Restricciones que hay que respetar siempre

- **RNF-03:** debe funcionar bien en portátiles de gama media-baja; evita dependencias y frontends pesados.
- **RNF-01:** interfaz intuitiva para usuarios acostumbrados a Excel.
- **RNF-05 / RF-14 / RF-16:** control de acceso por rol y departamento; permisos concedidos manualmente.
- **RNF-08:** no perder información ni documentos.
- Distingue siempre **pedido comercial**, **albarán**, **factura**, **pago** y **envío** (RF-18, RN-22).

## 4. Cómo se cambian los requisitos

- `docs/requisitos/requisitos.md` es el documento vivo. Los cambios se hacen ahí y entran **por PR contra `main`**, nunca directamente.
- Al recibir una nueva versión en .docx, guarda el original en `docs/requisitos/original/`, actualiza el Markdown y el encabezado de versión, y actualiza la versión citada en este archivo y en el `README.md`.
- No cambies el significado de un requisito sin que lo pida la persona; si detectas una incoherencia, señálala en el PR.

## 5. Flujo de trabajo

- Rama principal: `main`. Todo cambio entra por pull request.
- Mensajes de commit y descripciones de PR en español, citando los IDs de requisitos afectados.
- Lo que no esté decidido se marca en el código y en la documentación como **[PROVISIONAL]** (depende de un PI) o **[PROPUESTA]** (pendiente de acordar con otra parte del equipo), con el ID que corresponda.
- Si un cambio deja desactualizado un documento (este archivo, `README.md`, los README de `backend/` y `frontend/`, la guía de módulos o `frontend/docs/INTEGRACION.md`), actualízalo en la misma PR.

### Mapa del repositorio

| Carpeta | Qué hay | Guía |
|---------|---------|------|
| `docs/requisitos/` | Requisitos (fuente de verdad), copia .docx, originales, matriz de permisos y actas de reuniones (`reuniones/`, p. ej. RL2) | este archivo |
| `docs/adr/` | Decisiones de arquitectura | [`docs/adr/README.md`](docs/adr/README.md) |
| `docs/bd/` | Modelo de datos de referencia (`modelo/`: SQL por módulo + PDF), enunciado vigente para la subcontrata (`enunciado/`) y revisiones de sus entregas (`revisiones/`) | [`docs/bd/README.md`](docs/bd/README.md) |
| `docs/backlog/` | Product Backlog v0.4 (PDF, CSV, Markdown y fuente) y registro del Planning Poker | [`docs/backlog/planning-poker/README.md`](docs/backlog/planning-poker/README.md) |
| `docs/qa/` | Informe de QA: defectos, cómo ejecutar las pruebas y prompt para corregirlos | [`docs/qa/informe-qa.md`](docs/qa/informe-qa.md) |
| `docs/manual/` | Manual de usuario: fichas por tarea con capturas y capítulo de textos e imágenes (RNF-10) | [`docs/manual/README.md`](docs/manual/README.md) |
| `docs/guia-modulos.md` | Cómo crear o ampliar un módulo del backend, con plantilla de prompt | — |
| `backend/` | Servidor Rust | [`backend/README.md`](backend/README.md) |
| `frontend/` | Aplicación Angular, Tauri (escritorio, Android e iOS) y ejecutable web | [`frontend/README.md`](frontend/README.md) |
| `ejecutables/` | Ejecutables ya compilados que hablan con el servidor real en la red local; el de escritorio se actualiza solo y lleva dentro el servidor (ADR-0014, ADR-0016, ADR-0019, ADR-0021); la web la sirve el propio servidor (ADR-0026) | [`ejecutables/LEEME.md`](ejecutables/LEEME.md) |
| `despliegue/` | Docker Compose de servicios locales, `.env.example`, guía del correo con el exterior (`correo-exterior-gmail.md`) | [`backend/README.md`](backend/README.md) |
| `pruebas/` | Plan de pruebas por módulos, catálogo de casos de cada módulo (`modulos/`), datos ficticios e informes de resultados. El código de las pruebas sigue en `backend/` y `frontend/` | [`pruebas/README.md`](pruebas/README.md) |
| `pruebas/e2e/` | Batería de pruebas de extremo a extremo (Python, solo biblioteca estándar): recorre la API, los protocolos y las pantallas con un perfil de cada rol y deja un informe HTML con lo que hay que corregir. Contra un servidor **de pruebas**, nunca el real sin decidirlo | [`pruebas/e2e/README.md`](pruebas/e2e/README.md) |
| `tools/` | Utilidades sueltas (`pi_sync.py`, `qa_rendimiento.py`, `poblar_modulos.py` para cargar datos ficticios de RR. HH., flota y facturación por la API, `poblar_imagenes.py` para poner una foto a cada artículo) | — |

## 6. Convenciones del backend

Decisiones registradas en [`docs/adr/`](docs/adr/README.md); guía práctica en [`backend/README.md`](backend/README.md).

- **Arquitectura:** monolito modular en Rust (Axum + sqlx + MariaDB). `nucleo` no depende de módulos; los módulos no saben nada de HTTP ni leen tablas de otros módulos; `api` no contiene reglas de negocio.
- **Nombres:** código, tablas, rutas y permisos en español sin tildes ni eñes; comentarios y textos para el usuario en español correcto.
- **Antes de abrir una PR que toque `backend/`:** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y, si cambia la API, regenerar `backend/openapi/openapi.json`.
- **Módulos nuevos:** se crean con `cargo xtask nuevo-modulo <codigo> "<Nombre>"` (desde `backend/`), nunca a mano, para que todos tengan la misma estructura. Para crear o ampliar un módulo, sigue [`docs/guia-modulos.md`](docs/guia-modulos.md).
- **Ramas:** cortas, `feature/HU-xx-descripcion`, contra `main`. `main` no tiene protección técnica: nunca se empuja directamente.
- **Secretos:** las credenciales (por ejemplo `AMASON_BD_URL`) solo van en `.env` locales, nunca en el repositorio, en issues ni en PR.
- **Dependencias:** se añaden solo en `backend/Cargo.toml` y se justifican en la PR (RNF-03).
- **Decisiones:** un cambio de arquitectura necesita un ADR nuevo; lo marcado como provisional depende de un PI abierto y no se da por cerrado. Hoy los que más afectan al código son PI-80 (alcance del MVP), PI-112 (validación legal), PI-113 (idiomas y monedas) y, en el flujo Marketplace → Logística (ADR-0015, ADR-0018), PI-09, PI-119, PI-120 y PI-122; en el reparto automático y el simulador (ADR-0023), PI-36, PI-38 y PI-110; la elección de plataformas (PI-72) sigue en debate.

## 7. Convenciones del frontend

Guía práctica en [`frontend/README.md`](frontend/README.md) y conexión con el servidor en [`frontend/docs/INTEGRACION.md`](frontend/docs/INTEGRACION.md).

- **Tecnología:** Angular 22 con componentes independientes y señales; Tauri 2 para escritorio, Android e iOS (proyecto de Xcode en `src-tauri/gen/apple/`, provisional por PI-72). Nada de librerías de interfaz pesadas (RNF-03).
- **Contrato:** el único contrato real es `backend/openapi/openapi.json`. Lo que el servidor todavía no tiene va en `frontend/docs/api/openapi.yaml`, marcado como **[PROPUESTA]**, y se adapta cuando el backend lo implementa.
- **Permisos:** `core/auth/matriz-permisos.ts` se genera con `npm run permisos` desde `docs/requisitos/permisos/matriz-permisos.csv`; no se edita a mano. La interfaz solo oculta: quien protege es el servidor (RNF-05).
- **Simulado:** el backend simulado (`core/mock/`) solo entra en desarrollo y en la demo (`start:demo`, `build:demo-local`), nunca en la compilación de producción ni en `servidor`.
- **Textos e imágenes (RF-139, RN-27, ADR-0012):** ningún texto ni imagen visible se escribe en el código; se usan claves `pantalla.elemento` que se guardan en la base de datos. Los textos vigentes se cargan de `/contenidos` al arrancar. Para añadir un texto, pon la clave en su `*.textos.ts` con el respaldo en castellano y siembra la misma clave en una migración de `nucleo`.
- **Manual (RNF-10):** cada funcionalidad entregada actualiza su ficha en `docs/manual/`, con capturas hechas con datos ficticios.
- **Antes de abrir una PR que toque `frontend/`:** `npm test` y `npm run build`.

## 8. Ejecutables [PROVISIONAL · PI-72]

- Hablan con el servidor real (sesión por token, CORS sin credenciales; ADR-0014). Desde el 16 dic 2026 **no hay ejecutables de demostración** (ADR-0019); el modo demo sigue en el código.
- Se generan con `npm run ejecutables` desde `frontend/` (Windows, PowerShell) y se guardan en `ejecutables/`, que **sí** se sube al repositorio: instalador de escritorio, web y Android. **No cierran la decisión de plataformas** (PI-72).
- Solo funcionan en la red local, **sin servicios en la nube** (requisito del cliente, RNF-18, ADR-0016): el instalador de escritorio lleva dentro el servidor y, en el equipo marcado como servidor (pantalla «Servidor»), la app lo arranca al abrirse, lo pone a escuchar en la red local y abre el cortafuegos solo para la red local (ADR-0021). `npm run ejecutables` deja el nombre y la IP del equipo en `frontend/public/conexion.local.json` (nunca va al repositorio), de donde la app los lee. No añadas túneles ni servicios en la nube; la única excepción acordada es la cuenta de Gmail para el correo con el exterior, solo con destinatarios dados de alta (ADR-0017, PI-86).
- **El de escritorio se actualiza solo (ADR-0019):** instalador NSIS firmado con el actualizador de Tauri; al abrirse pregunta al servidor (`/api/v1/app/escritorio`) y, si hay versión nueva, la instala y se vuelve a abrir. Una versión nueva se publica en el servidor con `npm run ejecutables -- escritorio` en el equipo del servidor (no hay recompilado automático). La clave de firma (`%USERPROFILE%\.amason\actualizador.key`) nunca va al repositorio. Android, iOS y el `.exe` web no se actualizan solos.
- **La web la sirve el servidor (ADR-0026):** en `http://<servidor>:8080`, desde `datos/actualizaciones/web/`, publicada por `npm run ejecutables` junto al instalador de escritorio.
- Al regenerarlos a mano, actualiza la tabla de [`ejecutables/LEEME.md`](ejecutables/LEEME.md) (fecha, commit, tamaños y SHA-256) y súbelos en una PR propia, solo cuando haya algo nuevo que enseñar: cada versión añade decenas de MB al historial. Las versiones que solo se publican en el servidor (`-SoloPublicar`) no se suben.
