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
- Se apoya en una propuesta no aprobada (RF-136, RF-137, RF-138).
- Sale del alcance acordado. Ejemplos: tienda online propia (no hay), migración real de datos (la hace amaSón; aquí se usan datos ficticios), seguimiento GPS real (de momento solo simulación, RF-40/RF-48), automatizaciones no acordadas (RN-16, RN-18).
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

## 6. Convenciones del backend

Decisiones registradas en [`docs/adr/`](docs/adr/README.md); guía práctica en [`backend/README.md`](backend/README.md).

- **Arquitectura:** monolito modular en Rust (Axum + sqlx + MariaDB). `nucleo` no depende de módulos; los módulos no saben nada de HTTP ni leen tablas de otros módulos; `api` no contiene reglas de negocio.
- **Nombres:** código, tablas, rutas y permisos en español sin tildes ni eñes; comentarios y textos para el usuario en español correcto.
- **Antes de abrir una PR que toque `backend/`:** `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` y, si cambia la API, regenerar `backend/openapi/openapi.json`.
- **Módulos nuevos:** se crean con `cargo xtask nuevo-modulo <codigo> "<Nombre>"` (desde `backend/`), nunca a mano, para que todos tengan la misma estructura. Para crear o ampliar un módulo, sigue [`docs/guia-modulos.md`](docs/guia-modulos.md).
- **Ramas:** cortas, `feature/HU-xx-descripcion`, contra `main`. `main` no tiene protección técnica: nunca se empuja directamente.
- **Secretos:** las credenciales (por ejemplo `AMASON_BD_URL`) solo van en `.env` locales, nunca en el repositorio, en issues ni en PR.
- **Dependencias:** se añaden solo en `backend/Cargo.toml` y se justifican en la PR (RNF-03).
- **Decisiones:** un cambio de arquitectura necesita un ADR nuevo; lo marcado como provisional depende de un PI abierto (hoy, PI-112 y PI-113) y no se da por cerrado.
