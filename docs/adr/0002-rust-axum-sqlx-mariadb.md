# ADR-0002 · Rust, Axum, sqlx y MariaDB

**Estado:** Aceptado (11 dic 2026; decisiones C-02, C-09, C-10, C-34, C-35)

## Contexto

El equipo propuso Rust, MariaDB, REST y Angular. La base de datos la diseña una subcontrata a partir
del enunciado de BD y la instancia de MariaDB la proporcionan terceros. Los portátiles son de gama
media-baja (RNF-03).

## Decisión

- **Rust estable** con **Axum** (sobre Tokio) como framework HTTP.
- **sqlx** para acceso a datos, pool y migraciones: SQL explícito y siempre parametrizado.
- **MariaDB** en una versión LTS. Probado con 10.11; CI usa la imagen `mariadb:lts`.
- El esquema lógico llega de la subcontrata; el equipo de backend lo traduce a migraciones y es el
  único dueño del esquema físico.

## Alternativas

- **NestJS (TypeScript) o Spring Boot:** aprendizaje más rápido; descartados por elección del equipo.
- **SeaORM:** menos SQL repetitivo, pero una capa más que aprender.
- **Diesel:** maduro, pero su backend de MySQL necesita la biblioteca C, problemática en Windows.
- **PostgreSQL:** mejor JSON y restricciones, pero contradice el enunciado entregado a la subcontrata.

## Consecuencias

- Curva de aprendizaje de Rust y compilación lenta: se mitiga con crates pequeños, perfil de
  desarrollo ligero, plantillas y un módulo de referencia.
- Las consultas se comprueban en pruebas de integración contra MariaDB real (CI).
- Las diferencias entre el modelo de la subcontrata y las migraciones se anotarán en un ADR propio.
