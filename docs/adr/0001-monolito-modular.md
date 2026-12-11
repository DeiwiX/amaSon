# ADR-0001 · Monolito modular en un único servidor

**Estado:** Aceptado (11 dic 2026; decisiones C-01, C-03, C-07, C-33)

## Contexto

amaSón es una sola empresa con un almacén, unos 50 usuarios internos y 300–500 clientes al mes
(§1, RNF-04, PI-76). El equipo son cinco personas. El §3 de los requisitos habla de áreas
funcionales y aclara que «no implica aplicaciones independientes». Se quiere poder repartir el
trabajo por módulos con poco acoplamiento.

## Decisión

Un único servidor (un binario) organizado como monolito modular: un crate de núcleo, un crate de
API y un crate por módulo funcional. Los módulos se comunican solo por sus interfaces públicas o por
eventos del núcleo. No hay multiempresa ni licencias por módulo.

## Alternativas

- **Microservicios:** escalado y despliegue independientes, pero red, datos distribuidos y operación
  desproporcionados para esta escala y este equipo.
- **Núcleo con plugins cargados en ejecución:** permite ampliar sin recompilar, pero Rust no tiene
  ABI estable y la carga dinámica es frágil e insegura.
- **ERP genérico multiempresa:** no lo piden los requisitos; añade una columna de empresa a todo.

## Consecuencias

- Un despliegue, transacciones locales sencillas y un único esquema de BD.
- Los límites entre módulos dependen de la disciplina y de las reglas de dependencias (ADR-0004).
- Si algún día hiciera falta multiempresa o separar un servicio, habrá que migrar tablas; los
  límites por módulo lo facilitan.
