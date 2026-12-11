# ADR-0007 · Importes con moneda y textos traducibles

**Estado:** Aceptado, pendiente de que el requisito entre en `requisitos.md` (decisiones C-26, D-04)

## Contexto

El responsable del proyecto quiere prever varios idiomas y monedas. Los requisitos v0.4 no lo
recogen: describen una empresa española que opera en euros. El requisito se propone en una PR
aparte contra `main`, como exige CLAUDE.md §4.

## Decisión

- Todo importe se guarda en céntimos enteros junto a su código de moneda ISO 4217
  (`nucleo::importe::Importe`). No se suman importes de monedas distintas.
- Los mensajes para el usuario se identificarán por claves traducibles.
- En el MVP solo se usa EUR y español: no hay conversión de divisas ni traducciones.

## Alternativas

- **Solo euros y español:** más simple, pero añadir moneda después obliga a migrar todas las tablas
  con importes.
- **Multimoneda completa desde el inicio:** tipos de cambio y redondeos sin demanda actual.

## Consecuencias

- Cada columna de importe va acompañada de su columna de moneda.
- Si el requisito no se aprueba, el modelo sigue siendo válido usando siempre EUR.
