# Backend de amaSón

Servidor del ERP: un monolito modular en Rust (Axum + sqlx) sobre MariaDB. Las decisiones están en
[`docs/adr/`](../docs/adr/README.md) y los requisitos en
[`docs/requisitos/requisitos.md`](../docs/requisitos/requisitos.md).

Estado: **fase 0 (cimientos)**. Todavía no hay módulos funcionales.

## Estructura

| Ruta | Qué es |
|------|--------|
| `crates/nucleo` | Configuración, errores, BD y migraciones, contrato y registro de módulos, permisos, eventos e importes |
| `crates/api` | Capa HTTP: rutas `/api/v1`, errores RFC 9457 y contrato OpenAPI |
| `crates/servidor` | Binario `amason` |
| `modulos/<codigo>` | Un crate por módulo funcional (desde la fase 1) |
| `openapi/openapi.json` | Contrato generado; CI comprueba que está al día |

## Puesta en marcha

Necesitas Rust estable ([rustup](https://rustup.rs)) y, para los servicios auxiliares, Docker.

1. Copia `despliegue/.env.example` a `despliegue/.env` y a `backend/.env`, y rellena
   `AMASON_BD_URL` con los datos de la MariaDB. **No subas `.env` al repositorio.**
2. Servicios auxiliares (correo simulado y almacenamiento de documentos):
   `docker compose -f ../despliegue/docker-compose.yml --env-file ../despliegue/.env up -d`.
   Añade `--profile bd` si quieres una MariaDB local en lugar de la proporcionada.
3. Desde `backend/`:

| Orden | Qué hace |
|-------|----------|
| `cargo run -p servidor` | Arranca el servidor en `AMASON_DIRECCION` (por defecto `127.0.0.1:8080`) |
| `cargo run -p servidor -- migrar` | Aplica las migraciones pendientes y termina |
| `cargo run -p servidor -- openapi > openapi/openapi.json` | Regenera el contrato |
| `cargo test --workspace` | Pruebas |
| `cargo fmt --all` y `cargo clippy --workspace --all-targets -- -D warnings` | Formato y lint, como en CI |

Comprueba que funciona con `curl http://127.0.0.1:8080/api/v1/salud`.

Las pruebas de integración con BD real solo se ejecutan si defines `AMASON_BD_URL_PRUEBAS`. Usa una
base de datos de pruebas, nunca la proporcionada.

## Cómo añadir un módulo

1. Crea el crate `modulos/<codigo>` con `src/{dominio,servicio,repositorio}.rs` y `migraciones/`, y
   añade `"modulos/*"` a los miembros del workspace si aún no está.
2. Implementa `nucleo::modulo::Modulo`: código, versión, dependencias, permisos `codigo.accion` y
   migraciones. Las tablas llevan el prefijo del módulo y los ficheros de migración, fecha y hora.
3. Regístralo en `crates/servidor/src/main.rs` (`registrar_modulos`) y monta sus rutas en
   `crates/api/src/rutas.rs` solo si está activo.
4. Actívalo con `AMASON_MODULOS=<codigo>`, regenera el contrato y añade pruebas.

Reglas: los módulos no saben nada de HTTP, no leen tablas de otros módulos y las reglas de negocio
van en `servicio`, nunca en `api`. Convenciones de nombres en [ADR-0006](../docs/adr/0006-codigo-en-espanol.md).
