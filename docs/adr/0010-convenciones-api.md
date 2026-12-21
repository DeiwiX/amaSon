# ADR-0010 · Convenciones de la API REST

**Estado:** Propuesto (11 dic 2026). Pendiente de acordar con los responsables de API y frontend;
amplía el ADR-0003.

## Contexto

Web y aplicación móvil consumen la misma API. RF-114 pide listados con filtros seleccionables y
combinables, y RNF-01 una interfaz parecida a una hoja de cálculo. Conviene que todas las rutas se
comporten igual para que el cliente generado y las tablas del frontend sean uniformes.

## Decisión

- **Rutas:** `/api/v1/<modulo>/<recurso>` en plural, minúsculas y con guiones
  (`/api/v1/pedidos/pedidos/{id}`, `/api/v1/ident/usuarios`). Acciones que no son CRUD, como
  subrecurso con verbo: `POST /api/v1/pedidos/pedidos/{id}/cancelar`.
- **Métodos:** `GET` lee, `POST` crea o ejecuta una acción, `PATCH` modifica parcialmente,
  `DELETE` da de baja. Baja y eliminación definitiva son operaciones distintas (PI-98).
- **JSON:** claves en `snake_case` en español sin tildes; fechas ISO 8601 en UTC; importes como
  `{"centimos": 1349, "moneda": "EUR"}` (ADR-0007); identificadores como texto.
- **Listados:** `?pagina=1&tam=50&orden=campo,-otro` y filtros como parámetros con el nombre del
  campo. Cada listado declara en el contrato su lista de campos ordenables. Un campo no admitido
  devuelve 422 con `campo: orden`. El orden por defecto se aplica siempre como desempate antes de
  paginar. `tam` máximo 200. Respuesta:
  `{"datos": [...], "pagina": 1, "tam": 50, "total": 1234}`.
- **Errores:** `application/problem+json` (RFC 9457) con `codigo` estable y `campo` en validaciones.
  Códigos HTTP: 401 sin sesión, 403 sin permiso, 404 no existe o no visible, 409 conflicto de
  estado, 422 dato no válido, 503 servicio no disponible.
- **Idempotencia:** las operaciones que la aplicación del repartidor puede reenviar tras estar sin
  conexión llevan la cabecera `Idempotency-Key`; el servidor las acepta una sola vez.
- **Trazabilidad:** cada respuesta incluye `x-request-id`.
- **Tiempo real:** un único canal WebSocket autenticado, `/api/v1/eventos`, con mensajes
  `{"modulo", "tipo", "datos", "momento"}`.

## Alternativas

- **Paginación por cursor:** mejor en listas enormes, pero impide saltar de página como en una hoja
  de cálculo; innecesaria a esta escala.
- **GraphQL:** flexible para el frontend, pero complica permisos, caché y el contrato OpenAPI.

## Consecuencias

- Los módulos comparten tipos de paginación y filtros en `api`.
- Cambiar estas convenciones después obliga a una versión nueva de la API.
