# Migraciones de «Flota»

Un fichero por cambio de esquema, con el nombre `AAAAMMDDHHMMSS_flota_descripcion.sql`
(por ejemplo `20270115093000_flota_tablas_iniciales.sql`). El prefijo de fecha y hora evita
choques con las migraciones de otros módulos.

- Tablas con prefijo `flota_`, InnoDB, `utf8mb4` / `utf8mb4_unicode_ci`, fechas en UTC.
- Importes en céntimos (`BIGINT`) junto a su moneda (`CHAR(3)`), ADR-0007.
- Claves foráneas a otros módulos solo hacia su clave primaria y solo si este módulo depende de
  ellos; entre módulos, `ON DELETE RESTRICT`.
- Una migración ya fusionada en `main` no se modifica: se añade otra.
- Nunca se borran datos al desactivar el módulo (RNF-08).
