# amaSón

Renovación completa del sistema de información de **amaSón**, empresa de comercio (dropshipping, sin tienda propia), paquetería y logística. El nuevo sistema sustituirá los programas antiguos y las hojas de cálculo Excel actuales por una plataforma integrada para gestión, almacén, reparto, devoluciones, pagos y atención al cliente.

Proyecto gestionado con **Scrum**.

## Documentación

| Documento | Descripción |
|-----------|-------------|
| [Requisitos (v0.4)](docs/requisitos/requisitos.md) | Documento maestro de requisitos: RF, RNF, reglas de negocio, pendientes de investigación y priorización provisional. Incluye los cambios del 13 dic 2026 (permisos, correo con colaboradores y seguimiento por número de pedido) y del 14 dic 2026 (textos e imágenes de la aplicación en la base de datos y manual ampliado). |
| [Requisitos v0.4 .docx](docs/requisitos/amaSon_Requisitos_v0.4.docx) | Copia en Word, generada desde el Markdown (al día con él a 14 dic 2026, con los contenidos editables). |
| [Matriz de permisos](docs/requisitos/permisos/matriz-permisos.md) · [CSV](docs/requisitos/permisos/matriz-permisos.csv) | Permisos por rol y módulo según las reglas del §8.1, aprobada el 13 dic 2026 (PI-67). |
| [Originales .docx](docs/requisitos/original/) | v0.3 consolidada y v0.1 (histórico). |
| [CLAUDE.md](CLAUDE.md) | Reglas de trabajo: leer y respetar los requisitos antes de cualquier cambio, convenciones de backend, frontend y ejecutables. |
| [Modelo de datos v1.0-borrador](docs/bd/modelo/README.md) | Base de datos de referencia sobre los requisitos v0.4: PDF, un script SQL por módulo y fuente para regenerarlo. |
| [Enunciado BD v0.5](docs/bd/amaSon_enunciado_BD_v0.5.pdf) | Enunciado de la base de datos para la subcontrata (vigente; v0.1, v0.2 y v0.4 quedan como histórico, igual que el [modelo v0.1](docs/bd/amaSon_modelo_datos_v0.1.pdf)). |
| [Revisiones de la BD](docs/bd/revisiones/) | Revisiones de las entregas de la subcontrata frente al modelo de referencia. |
| [Informe de QA](docs/qa/informe-qa.md) | Revisión de calidad del 14 dic 2026: pruebas de permisos, sesiones y correo público, y defectos abiertos. |
| [Backlog v0.3 (PDF)](docs/backlog/amaSon_backlog_v0.3.pdf) · [CSV](docs/backlog/amaSon_backlog_v0.3.csv) | Product Backlog alineado con requisitos v0.4: épicas e historias de usuario trazadas a RF y PI. |
| [Planning Poker](docs/backlog/planning-poker/README.md) | Estimaciones del equipo por módulo (sesión del 14 dic 2026) y registro original de la sesión. |
| [Decisiones de arquitectura (ADR)](docs/adr/README.md) | Decisiones técnicas y su justificación (ADR-0001 a ADR-0012). |
| [Guía de módulos](docs/guia-modulos.md) | Cómo crear o ampliar un módulo del backend, paso a paso y con plantilla de prompt para Claude. |
| [Backend](backend/README.md) | Servidor Rust: estructura, puesta en marcha y cómo añadir un módulo. |
| [Frontend](frontend/README.md) · [Integración](frontend/docs/INTEGRACION.md) | Aplicación Angular: puesta en marcha, modos (simulado, servidor real y demo), tecnologías, estructura del código, decisiones y qué partes del contrato son reales. |
| [Ejecutables de demostración](ejecutables/LEEME.md) | Aplicación compilada para Windows (escritorio y web), Android, macOS e iOS, con datos ficticios. |
| [Manual de usuario](docs/manual/README.md) | Manual con capturas de cada funcionalidad y capítulo de textos e imágenes de la aplicación (RNF-10, RF-139, RF-140); primer borrador. |
| [Plan del manual de usuario](https://claude.ai/artifact/SHbMu27GXfMAV1nAcbdZdo) | Plan del manual de usuario (RNF-10); documento externo al repositorio. |

## Estructura

```
docs/
  requisitos/   Requisitos (documento vivo), copia .docx, originales y matriz de permisos
  bd/           Modelo de datos de referencia (modelo/), enunciados y revisiones de la subcontrata
  backlog/      Product Backlog (PDF, CSV + fuente/ para regenerarlo)
  adr/          Decisiones de arquitectura
  manual/       Manual de usuario: una ficha por tarea, con capturas (RNF-10)
  guia-modulos.md
backend/        Servidor Rust (workspace de Cargo): núcleo, API, servidor, módulos y xtask
frontend/       Aplicación Angular, Tauri 2 (src-tauri/) y servidor web de demostración (ejecutable-web/)
ejecutables/    Ejecutables de demostración compilados (Windows, Android y Apple)
despliegue/     Docker Compose de servicios locales y .env.example
.github/        CI, CODEOWNERS y plantilla de PR
tools/
  pi_sync.py    Vuelca respuestas de PI (JSON) en las filas del §9 de requisitos.md
```

## Probarlo rápido

| Quiero… | Cómo |
|---------|------|
| Enseñar la aplicación sin instalar nada | Abre un ejecutable de [`ejecutables/`](ejecutables/LEEME.md) (datos ficticios, sin servidor). |
| Enseñar la aplicación con el servidor real | Arranca `despliegue/arrancar-conectado.ps1` y abre un ejecutable de `ejecutables/conectados/` (ADR-0014, provisional por PI-72). |
| Ver la web con el backend simulado | `cd frontend && npm ci && npm start` → <http://localhost:4200> |
| Probar contra el servidor real | MariaDB (`docker compose --profile bd` en `despliegue/`), luego en `backend/`: `cargo run -p servidor -- migrar`, `alta-superadmin` y `cargo run -p servidor`; en `frontend/`: `npm run start:servidor` (o `start:demo` para correo y seguimiento simulados). Detalles en [`backend/README.md`](backend/README.md). |

## Estado (14 dic 2026)

- **Requisitos:** v0.4. De los 112 PI activos, 101 están resueltos, 10 parciales y 1 pendiente (PI-113). El alcance del MVP sigue ligado a PI-80.
- **Backend:** fase 1 terminada y módulos en marcha. `ident` completo (sesiones, usuarios, roles, permisos, auditoría y parámetros); `terceros` con fichas de clientes y proveedores y la cola de solicitudes de colaboración; `correo` con el buzón de cada trabajador y la entrada de correo de fuera (simulado, PI-86); `puntos` con el alta de comercios como puntos de recogida desde su solicitud, horarios, activación, baja y la consulta pública de puntos disponibles; `docs` solo con tablas y permisos. El resto de módulos del modelo de datos está por hacer (ver la [guía de módulos](docs/guia-modulos.md#4-qué-módulos-hay-y-cuáles-se-pueden-hacer-ya)).
- **Frontend:** acceso, panel, usuarios y correo contra el servidor real; seguimiento sin cuenta por número de pedido (PI-71) todavía simulado, a falta de los módulos de pedidos y envíos.
- **Ejecutables de demostración:** escritorio, web y Android, del 13 dic 2026; macOS e iOS (`ejecutables/apple/`), compilados en GitHub Actions. Son provisionales: la elección de plataformas (PI-72) sigue en debate.
