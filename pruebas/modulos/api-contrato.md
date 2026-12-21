# Catálogo de pruebas · API y contrato (transversal)

**Responsable:** Carlos · **Revisa:** David · **Requisitos:** ADR-0003, ADR-0010, RNF-01, RNF-05;
defectos QA-04, QA-06, QA-07, QA-08

## Lo que ya hay

`qa_contrato_real.rs` (recorre el contrato), `qa_defectos_real.rs` (QA-04, 06, 07, 08 con
`#[ignore]`), `rutas.rs`, y en CI la comprobación de que `openapi.json` está al día.

## Casos

### D. Contrato

| ID | Requisito | Caso |
|---|---|---|
| T-API-D01 | ADR-0003 | Cada ruta montada está en `openapi.json` y cada ruta del contrato está montada |
| T-API-D02 | QA-08 | Ningún `$ref` colgante |
| T-API-D03 | ADR-0003 | Cada respuesta 2xx de las pruebas de módulo cumple su esquema (validador sobre las respuestas) |
| T-API-D04 | ADR-0010 | Todo error es `application/problem+json` con `codigo`, `title`, `detail` en castellano |
| T-API-D05 | QA-06 | Consulta mal formada → 422 con `campo` |
| T-API-D06 | QA-07 | Método no permitido → 405 con problema |
| T-API-D07 | ADR-0010 | Paginación: `pagina`, `tam`, máximo de `tam`, total y orden estable en todos los listados |
| T-API-D08 | ADR-0010 | Cuerpo JSON inválido o de tipo distinto → 422 en castellano, nunca 500 |
| T-API-D09 | ADR-0007 | Importes como texto decimal o céntimos según ADR, nunca coma flotante |
| T-API-D10 | QA-04 | Cabeceras `X-Content-Type-Options: nosniff` y protección contra enmarcado |

### E. Permisos (con David)

Ver `qa_permisos_real.rs` en el §8 del plan: 401 y 403 para cada ruta, generado desde la matriz.

### H. Frontend: capa de servicios (Carlos)

| ID | Requisito | Caso |
|---|---|---|
| T-API-H01 | ADR-0003 | Cada `*.api.ts` llama a rutas que existen en el contrato real (o en `frontend/docs/api/openapi.yaml` marcadas [PROPUESTA]) |
| T-API-H02 | — | El backend simulado (`core/mock/`) devuelve la misma forma que el contrato real para cada ruta que imita |
| T-API-H03 | QA-09 | `toApiError` usa `detail` en castellano del servidor real (hay) |
| T-API-H04 | — | Errores de red y 5xx se muestran con un mensaje en castellano, sin pantallas en blanco |
