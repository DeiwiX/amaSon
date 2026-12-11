# ADR-0006 · Código en español sin tildes ni eñes

**Estado:** Aceptado (11 dic 2026; decisiones C-25, D-10)

## Contexto

Los requisitos, el backlog y el equipo usan español, y el dominio tiene términos propios (pedido,
albarán, factura, envío; RF-18, RN-22) que se pierden al traducir.

## Decisión

- Identificadores de código, tablas, columnas, rutas y permisos en español, en ASCII: sin tildes ni
  eñes (`anio`, `numero`, `direccion`, `albaran`).
- Comentarios, documentación, mensajes de commit y textos para el usuario en español correcto, con
  tildes.
- Se respeta el estilo de Rust: `snake_case` en funciones y módulos, `CamelCase` en tipos.

## Alternativas

- **Inglés con glosario:** estándar en bibliotecas, pero obliga a mantener traducciones del dominio.
- **Español con tildes:** más natural, pero da problemas en herramientas, teclados y búsquedas.

## Consecuencias

- El código mezcla nombres en español con los de las bibliotecas en inglés.
- Hay que acordar un glosario mínimo de formas sin tilde para no duplicar nombres.
