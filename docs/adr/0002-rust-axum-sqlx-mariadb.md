# ADR-0002 · Rust, Axum, sqlx y MariaDB

**Estado:** Aceptado (11 dic 2026; decisiones C-09, C-10, C-34, C-35; C-02 revisada el mismo día)

## Contexto

El equipo propuso Rust, MariaDB, REST y Angular. La instancia de MariaDB la proporcionan terceros.
Los portátiles son de gama media-baja (RNF-03).

Sobre el diseño de la base de datos: la decisión inicial (C-02) era que lo entregase la subcontrata.
El 11 dic 2026 el responsable del proyecto la cambió: **el equipo diseña la base de datos completa**
y, con las entregas de la subcontrata, la va guiando hasta que su diseño coincida con el propio.

## Decisión

- **Rust estable** con **Axum** (sobre Tokio) como framework HTTP.
- **sqlx** para acceso a datos, pool y migraciones: SQL explícito y siempre parametrizado.
- **MariaDB** en una versión LTS. Probado con 10.11; CI usa la imagen `mariadb:lts`.
- El equipo diseña el esquema completo y es su único dueño. Las migraciones se escriben a partir de
  ese diseño, una vez revisado; las entregas de la subcontrata se contrastan con él, no se integran
  directamente.

## Alternativas

- **NestJS (TypeScript) o Spring Boot:** aprendizaje más rápido; descartados por elección del equipo.
- **SeaORM:** menos SQL repetitivo, pero una capa más que aprender.
- **Diesel:** maduro, pero su backend de MySQL necesita la biblioteca C, problemática en Windows.
- **PostgreSQL:** mejor JSON y restricciones, pero contradice el enunciado entregado a la subcontrata.

## Consecuencias

- Curva de aprendizaje de Rust y compilación lenta: se mitiga con crates pequeños, perfil de
  desarrollo ligero, plantillas y un módulo de referencia.
- Las consultas se comprueban en pruebas de integración contra MariaDB real (CI).
- Ninguna tabla de negocio entra en las migraciones hasta que el diseño propio esté revisado.
- Las diferencias entre las entregas de la subcontrata y el diseño propio se registran para guiarla.
