# ADR-0003 · API REST versionada, OpenAPI generado y errores RFC 9457

**Estado:** Aceptado (11 dic 2026; decisiones C-01, C-11)

## Contexto

La API y el frontend los llevan otros integrantes. La lógica de negocio no debe duplicarse entre
web y aplicación móvil, y los clientes no acceden a la base de datos.

## Decisión

- La API es el crate `api` dentro del mismo servidor: traduce HTTP a llamadas a los servicios de los
  módulos. No contiene reglas de negocio.
- Rutas bajo `/api/v1/<modulo>/...`. Un cambio incompatible crea `/api/v2`, que convive con v1.
- JSON con fechas ISO 8601 en UTC. Errores en `application/problem+json` (RFC 9457) con los campos
  `type`, `title`, `status`, `detail`, `codigo` y, en validaciones, `campo`.
- El contrato se genera desde el código con utoipa. `backend/openapi/openapi.json` se guarda en el
  repositorio y CI falla si no está al día. Con él se genera el cliente TypeScript de Angular.
- Cada petición lleva un identificador `x-request-id` que aparece en el registro técnico.

## Alternativas

- **Contrato primero (OpenAPI a mano):** permite avanzar en paralelo, pero hay que mantener dos
  fuentes y se desfasan.
- **API como servicio aparte:** doble salto y dos modelos de datos.

## Consecuencias

- Cualquier cambio de API se ve en el diff de `openapi.json` durante la revisión.
- Paginación, filtros y autenticación se fijarán en un ADR al empezar la fase 1, de acuerdo con API
  y frontend.
