# Catálogo de pruebas · Contenidos editables (textos e imágenes)

**Responsables:** David (servidor, secciones A–G) y Juanjo (pantalla y uso en el frontend, H) ·
**Revisa:** Carlos · **Requisitos:** RF-139, RF-140, RN-27, RNF-16, ADR-0012, PI-115, PI-116

## Lo que ya hay

- Servidor: `ident::contenidos` y `crates/api/tests/contenidos_real.rs` (un recorrido).
- Frontend: los textos de cada pantalla viven en `*.textos.ts` como respaldo; no hay pantalla de
  gestión (RF-140) todavía.

## Casos

Marca: **[P]** provisional (PI abierto), **(hay)** ya cubierto.

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-CONT-A01 | RF-139 | Una clave válida tiene la forma `pantalla.elemento`; otras se rechazan |
| T-CONT-A02 | RNF-16 | Se busca el texto en el idioma pedido y, si falta, en castellano |
| T-CONT-A03 | RF-140 | Cada cambio crea una versión nueva numerada; restaurar crea otra versión, no reescribe |
| T-CONT-A04 | — | Imagen: solo tipos permitidos (png, jpg, svg saneado, webp) y tamaño máximo |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-CONT-B01 | RF-139 | `GET /contenidos` de una pantalla devuelve todas sus claves |
| T-CONT-B02 | RF-140 | Historial de versiones ordenado; leer una versión antigua de imagen |
| T-CONT-B03 | RNF-08 | Restaurar no borra ninguna versión |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-CONT-D01 | RF-139 | `GET /contenidos` es público para las pantallas sin sesión (acceso, seguimiento, escaparate) |
| T-CONT-D02 | RF-140 | `PUT /contenidos/textos/{clave}` cambia el texto y el siguiente `GET` lo devuelve sin reiniciar |
| T-CONT-D03 | RF-140 | `PUT`/`PATCH` de imagen; `GET /contenidos/imagenes/{clave}` sirve el binario con su tipo |
| T-CONT-D04 | RF-140 | `restaurar` vuelve a una versión anterior |
| T-CONT-D05 | RN-27 | `POST /contenidos/fallos` registra una clave que falta (con límite de peticiones) |
| T-CONT-D06 | RF-140 | Listados de gestión por pantalla, texto e imagen con búsqueda |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-CONT-E01 | PI-115 | Solo quien tiene `ident.contenidos_gestionar` cambia textos e imágenes; el resto, 403 |
| T-CONT-E02 | — | Leer contenidos no exige permiso; gestionar sí |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-CONT-F01 | RF-140 | Cada cambio y restauración queda en la auditoría con la versión anterior |

### H. Frontend (Juanjo)

| ID | Requisito | Caso |
|---|---|---|
| T-CONT-H01 | RN-27 | Ninguna plantilla `.html` lleva texto visible fijo: una prueba recorre las plantillas y busca texto fuera de claves (salvo lista de excepciones justificadas) |
| T-CONT-H02 | RN-27 | Si `/contenidos` falla, la pantalla muestra el respaldo y avisa por `contenidos/fallos` |
| T-CONT-H03 | RF-139 | Cada clave usada en el frontend existe en el servidor (cruce con `qa_textos_real`, §8 del plan) |
| T-CONT-H04 | RF-140 | Pantalla de gestión: buscar por pantalla, editar, ver historial, restaurar, sustituir imagen |
| T-CONT-H05 | RF-140 | Un cambio se ve en otra pantalla abierta sin reinstalar (recarga de contenidos) |

## Pendiente de decidir

- PI-113 (idiomas concretos): solo se prueba castellano y el mecanismo de respaldo.
