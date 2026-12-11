# ADR-0005 · Módulos compilados y activados por configuración

**Estado:** Aceptado (11 dic 2026; decisión C-06)

## Contexto

Se quiere poder añadir, mantener, activar y desactivar funcionalidades de forma ordenada, sin
sobreingeniería. Los requisitos no piden activación en caliente ni licencias.

## Decisión

- Cada módulo implementa el contrato `nucleo::modulo::Modulo` y declara código, nombre, versión,
  dependencias (con versión mínima), permisos (`modulo.accion`) y migraciones.
- El binario registra todos los módulos compilados. La variable `AMASON_MODULOS` dice cuáles se
  activan al arrancar.
- Al arrancar se valida: módulos conocidos, dependencias registradas, activas y compatibles, sin
  ciclos, y permisos bien formados. Si algo falla, el servidor no arranca y explica por qué.
- Las migraciones se aplican en orden de dependencias: primero el núcleo.
- La tabla `nucleo_modulo` refleja qué módulos hay y cuáles están activos.
- **Desactivar un módulo nunca borra tablas ni datos** (RNF-08): deja de exponer rutas y de
  conceder permisos. Al reactivarlo se aplican solo las migraciones pendientes.

## Alternativas

- **Activación en caliente desde la aplicación:** cómoda, pero exige rutas, permisos y caché
  dinámicos.
- **Carga dinámica de plugins:** descartada (ADR-0001).

## Consecuencias

- Cambiar la activación requiere reiniciar el servidor.
- Dos servidores con distinta configuración podrían escribir estados distintos en `nucleo_modulo`;
  no es un caso previsto (un solo servidor).
