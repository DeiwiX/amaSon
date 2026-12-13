# amaSón

Renovación completa del sistema de información de **amaSón**, empresa de comercio (dropshipping, sin tienda propia), paquetería y logística. El nuevo sistema sustituirá los programas antiguos y las hojas de cálculo Excel actuales por una plataforma integrada para gestión, almacén, reparto, devoluciones, pagos y atención al cliente.

Proyecto gestionado con **Scrum**.

## Documentación

| Documento | Descripción |
|-----------|-------------|
| [Requisitos (v0.4)](docs/requisitos/requisitos.md) | Documento maestro de requisitos: RF, RNF, reglas de negocio, pendientes de investigación y priorización provisional. |
| [Requisitos v0.4 .docx](docs/requisitos/amaSon_Requisitos_v0.4.docx) | Copia en Word de la v0.4, generada desde el Markdown. |
| [Matriz de permisos](docs/requisitos/permisos/matriz-permisos.md) · [CSV](docs/requisitos/permisos/matriz-permisos.csv) | Permisos por rol y módulo según las reglas del §8.1, aprobada el 13 dic 2026 (PI-67). |
| [Original v0.3 .docx](docs/requisitos/original/amaSon_Requisitos_v0.3_consolidado.docx) | Versión original de la v0.3 consolidada. |
| [Original v0.1 .docx](docs/requisitos/original/amaSon_Requisitos_v0.1.docx) | Versión original de la v0.1 (histórico). |
| [CLAUDE.md](CLAUDE.md) | Reglas de trabajo: leer y respetar los requisitos antes de cualquier cambio. |
| [Modelo de datos v0.1](docs/bd/amaSon_modelo_datos_v0.1.pdf) | Modelo de datos de la base de datos. |
| [Enunciado BD v0.2](docs/bd/amaSon_enunciado_BD_v0.2.pdf) | Enunciado de la base de datos (vigente; la [v0.1](docs/bd/amaSon_enunciado_BD_v0.1.pdf) queda como histórico). |
| [Backlog v0.2 (PDF)](docs/backlog/amaSon_backlog_v0.2.pdf) · [CSV](docs/backlog/amaSon_backlog_v0.2.csv) | Product Backlog alineado con requisitos v0.4: épicas e historias de usuario trazadas a RF y PI. |
| [Decisiones de arquitectura (ADR)](docs/adr/README.md) | Decisiones técnicas del backend y su justificación. |
| [Backend](backend/README.md) | Servidor Rust: estructura, puesta en marcha y cómo añadir un módulo. |
| [Plan del manual de usuario](https://claude.ai/artifact/SHbMu27GXfMAV1nAcbdZdo) | Plan del manual de usuario (RNF-10); documento externo al repositorio. |

## Estructura

```
docs/
  requisitos/   Toma de requisitos (documento vivo) y originales .docx
  bd/           Modelo de datos y enunciado de BD (PDF + fuente/ para regenerarlos)
  backlog/      Product Backlog (PDF, CSV + fuente/ para regenerarlo)
  adr/          Decisiones de arquitectura
backend/        Servidor Rust (workspace de Cargo): núcleo, API y servidor
despliegue/     Docker Compose de servicios locales y .env.example
.github/        CI, CODEOWNERS y plantilla de PR
tools/
  pi_sync.py    Vuelca respuestas de PI (JSON) en las filas del §9 de requisitos.md
```

## Estado

Requisitos en la v0.4, con algunos PI todavía abiertos. Backend en la **fase 1 (identidad), en curso**: núcleo, servidor, CI, generador de módulos y el módulo `ident` con sus tablas, sesiones, contraseñas, usuarios, roles y permisos, y sus rutas HTTP; falta la consulta de auditoría. El alcance del MVP sigue ligado a PI-80.
