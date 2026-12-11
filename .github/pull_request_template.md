## Qué cambia

<!-- Resumen breve en español. -->

## Requisitos

<!-- IDs activos que cubre: RF, RNF, RN, PI. Indica si depende de un PI abierto y qué queda provisional. -->

## Cómo probarlo

<!-- Pasos u órdenes para comprobar el cambio. -->

## Comprobaciones

- [ ] La rama sale de `main` actualizado y la PR es pequeña (una historia o tarea).
- [ ] `cargo fmt`, `cargo clippy` y `cargo test` pasan (si toca `backend/`).
- [ ] `backend/openapi/openapi.json` está regenerado si cambia la API.
- [ ] Hay pruebas de las reglas nuevas y de al menos un caso de permiso denegado, si aplica.
- [ ] No se añaden secretos ni datos reales; los datos son ficticios (RF-06).
- [ ] Las dependencias nuevas están justificadas (RNF-03).
- [ ] Hay ADR si cambia una decisión de arquitectura.
