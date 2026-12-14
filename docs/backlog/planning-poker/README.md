# Planning Poker

Registro de las sesiones de estimación del equipo de desarrollo. Cada sesión se guarda tal como la entregó el equipo, en un fichero con su fecha; solo se corrigen errores confirmados por el Product Owner, que se anotan abajo.

| Sesión | Qué se estimó | Registro |
|--------|---------------|----------|
| 14 dic 2026 | Los 15 módulos del backend, sus pruebas, la creación de módulos y el manual | [`2026-12-14.md`](2026-12-14.md) (subido por María en la rama `planning-poker`) |

## Resumen de la sesión del 14 dic 2026

- **Participantes:** Pablo, Kenneth, Juanjo, María, David y Carlos.
- **Escala:** Fibonacci modificada (1, 2, 3, 5, 8, 13, 20, 40).
- **Valor final:** media aritmética de los votos de la última ronda. Cuando la primera ronda salió muy dispersa se hizo una segunda (ident, correo, reparto y facturación).
- Las medias se han comprobado a partir de los votos del registro y coinciden.

| Módulo | Desarrollo (SP) | Pruebas (SP) | Total (SP) | Rondas |
|--------|----------------:|-------------:|-----------:|-------:|
| `ident` | 8,83 | 4,00 | 12,83 | 2 |
| `docs` | 8,33 | 3,67 | 12,00 | 1 |
| `notif` | 5,17 | 2,33 | 7,50 | 1 |
| `terceros` | 6,00 | 3,33 | 9,33 | 1 |
| `puntos` | 4,83 | 2,33 | 7,17 | 1 |
| `correo` | 5,50 | 2,67 | 8,17 | 2 |
| `rrhh` | 10,50 | 4,67 | 15,17 | 1 |
| `catalogo` | 6,00 | 3,00 | 9,00 | 1 |
| `almacen` | 9,67 | 5,50 | 15,17 | 1 |
| `pedidos` | 11,33 | 6,50 | 17,83 | 1 |
| `compras` | 8,00 | 4,67 | 12,67 | 1 |
| `envios` | 6,50 | 3,33 | 9,83 | 1 |
| `flota` | 4,00 | 2,17 | 6,17 | 1 |
| `reparto` | 8,83 | 4,33 | 13,17 | 2 |
| `facturacion` | 15,33 | 8,83 | 24,17 | 2 |
| **Subtotal módulos** | **118,83** | **61,33** | **180,17** | |
| Creación de módulos (arquitectura base y generador) | | | 20,00 | 1 |
| Manual de usuario y documentación técnica (RNF-10) | | | 5,33 | 1 |
| **Total** | | | **205,50** | |

## Cómo se relaciona con el Product Backlog

- El [Product Backlog v0.3](../amaSon_backlog_v0.3.pdf) estima por **historia de usuario** y deja la columna en blanco; esta sesión estima por **módulo del backend** (los de la [guía de módulos](../../guia-modulos.md#4-qué-módulos-hay-y-cuáles-se-pueden-hacer-ya)). Una historia puede tocar varios módulos y un módulo sirve a varias historias, así que estas cifras **no se copian** a las historias: repartirlas es tarea del equipo en el refinamiento.
- Las estimaciones por módulo se recogen también en la tabla de módulos de la guía, para que quien coja un módulo vea su tamaño.

## Aclaraciones y puntos que conviene revisar con el equipo

- **`puntos` son los puntos de recogida.** El registro original lo llamaba «Sistema de Fidelización»; el Product Owner confirmó el 14 dic 2026 que son los **puntos de recogida** en comercios colaboradores (épica E6), y se ha corregido el título en el registro. Los requisitos no tienen ningún programa de fidelización.
- **`correo` no envía correos reales.** El registro lo llama «Envío de Emails»; es el correo interno corporativo, que es también la mensajería interna, y se simula dentro de la aplicación (RF-100, PI-86).
- **`ident` ya está hecho** en `main`; su estimación sirve como referencia para calibrar el resto.
- **`rrhh`** depende de la validación legal pendiente (PI-112): la estimación puede cambiar cuando se cierre.
- La media no es un valor de la escala (por ejemplo 8,83). Si el Scrum Master prefiere trabajar con valores de la escala, se puede redondear al valor superior; aquí se deja la media tal cual la votó el equipo.
