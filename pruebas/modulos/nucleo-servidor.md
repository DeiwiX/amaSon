# Catálogo de pruebas · Núcleo, servidor y protocolos

**Responsable:** David · **Revisa:** Carlos · **Requisitos:** RNF-08, RNF-17, RNF-18, ADR-0005,
ADR-0008, ADR-0013, ADR-0016, ADR-0019, ADR-0021, ADR-0022

## Lo que ya hay

`crates/nucleo/tests/bd_real.rs`, `crates/api/tests/rutas.rs`, `actualizaciones.rs`,
`qa_integridad_real.rs`.

## Casos

### A. Configuración y arranque

| ID | Requisito | Caso |
|---|---|---|
| T-NUC-A01 | ADR-0005 | `AMASON_MODULOS` monta solo los módulos listados; uno desconocido da error claro al arrancar |
| T-NUC-A02 | ADR-0005 | Un módulo que depende de otro no listado da error al arrancar, no en la primera petición |
| T-NUC-A03 | ADR-0008 | Falta una variable obligatoria → mensaje en castellano con su nombre, sin mostrar secretos |
| T-NUC-A04 | ADR-0022 | Arranque con migraciones ya aplicadas en menos de 1 s (se informa, no bloquea) |

### B. Base de datos

| ID | Requisito | Caso |
|---|---|---|
| T-NUC-B01 | — | Las migraciones de todos los módulos se aplican sobre una BD vacía y son idempotentes (hay en parte) |
| T-NUC-B02 | — | Las migraciones coinciden con el modelo de referencia `docs/bd/modelo/sql` (tablas y columnas) |
| T-NUC-B03 | RNF-08 | Una transacción que falla a medias no deja datos |
| T-NUC-B05 | RF-06, RF-01 | `tools/poblar_modulos.py` carga datos ficticios en una BD vacía por la API, sin errores (estructura para migrar) |
| T-NUC-B04 | — | Se pierde la conexión con MariaDB → 503 con problema RFC 9457 y se recupera sola |

### C. Servidor en red local (RNF-18, ADR-0016, ADR-0021)

| ID | Requisito | Caso |
|---|---|---|
| T-NUC-C01 | RNF-18 | El servidor escucha en la dirección configurada y `/salud` responde |
| T-NUC-C02 | ADR-0014 | CORS sin credenciales: un origen no permitido no recibe cabeceras de CORS |
| T-NUC-C03 | ADR-0019 | `/app/escritorio` sin instalador publicado responde lo que dice el contrato (hay) |
| T-NUC-C04 | ADR-0019 | Con instalador publicado, la firma y la versión se sirven correctamente |

### D. Consola Telnet de diagnóstico (RNF-17, PI-118)

| ID | Requisito | Caso |
|---|---|---|
| T-NUC-D01 | PI-118 | Desactivada por defecto: sin `AMASON_CONSOLA_TELNET` no escucha |
| T-NUC-D02 | RNF-05 | Solo admite 127.0.0.1 o ::1; otra dirección en la configuración da error al arrancar |
| T-NUC-D03 | RNF-17 | `ayuda`, versión, módulos, tiempo en marcha y estado de la BD responden lo esperado |
| T-NUC-D04 | RNF-05 | Ninguna orden cambia nada ni muestra datos personales o de negocio |
| T-NUC-D05 | — | Límite de conexiones, de longitud de línea y desconexión por inactividad |

SSH: el requisito de protocolos (RNF-17) lo nombra, pero hoy no hay servidor SSH propio en el
código; si se añade, se amplía esta sección.

### E. Rendimiento (solo se informa: RNF-03 y RNF-04 sin criterios medibles)

| ID | Requisito | Caso |
|---|---|---|
| T-NUC-E01 | RNF-03 | `tools/qa_rendimiento.py` con todos los módulos: p50 y p95 de los listados principales |
| T-NUC-E02 | RNF-04 | 50 usuarios simultáneos inician sesión y consultan sin errores |
| T-NUC-E03 | RNF-03 | Memoria del servidor con inicios de sesión simultáneos (Argon2, informe de QA §6) |
