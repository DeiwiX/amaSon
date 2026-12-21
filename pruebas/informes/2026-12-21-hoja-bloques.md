# Informe de pruebas · Hoja del cliente en seis bloques (21 dic 2026, tarde)

**Actividad:** completar lo que pide la hoja del cliente en seis bloques (modelo de datos, CRUD y
validaciones, FTP, auditoría, buzones y entrega fallida), con una PR y un bloque de pruebas por
bloque. Este informe es solo de esta actividad: qué se probó en cada bloque, qué errores salieron y
cómo quedaron. El de la mañana (cinco faltas, PR 227) está en
[`2026-12-21-hoja-cliente.md`](2026-12-21-hoja-cliente.md). **Requisitos:** v0.4.

| Bloque | PR | Estado |
|---|---|---|
| 1. Modelo de datos | rama `claude/project-thread-bd7h69` | Hecho |
| 2. CRUD y validaciones | — | Pendiente |
| 3. FTP | — | Pendiente |
| 4. Logs y auditoría | — | Pendiente |
| 5. Correo: buzones al dar de alta | — | Pendiente |
| 6. Entrega fallida | — | Pendiente |

## Bloque 1 · Modelo de datos

**Qué pedía la hoja:** entidad Base; camión de tipo Furgoneta o Monovolumen (restringido en la BD)
vinculado a una base y a una ruta; ruta fija N:M con los puntos de entrega; servicio con clave
compuesta (punto, código) y numeración independiente por punto; pedido con punto de origen y de
destino; contadores por punto siempre consistentes; códigos únicos de ruta y punto; diagrama E-R.

**Qué se ha hecho** (ADR-0027; RF-44, RF-58, RF-64, RN-22, PI-24, PI-34):

| Pide | Dónde queda |
|---|---|
| Base | `flota_base`, código único con formato comprobado (`CHECK`); `MLG` sembrada |
| Camión con tipo restringido, de UNA base y UNA ruta | `flota_vehiculo`: `tipo` `ENUM` + `CHECK`; `base` clave ajena a `flota_base.codigo`; `ruta_fija_id` clave ajena a `flota_ruta_fija` |
| Ruta fija N:M con puntos | `flota_ruta_fija` (código único, de una base) y `flota_ruta_fija_punto` (clave (ruta, punto), orden único dentro de la ruta) |
| Servicio con clave (punto, código) | `reparto_servicio`, clave primaria (`punto_id`, `codigo`); la aplicación da el siguiente número del punto y, con código 0, lo da un disparador |
| Pedido con origen y destino | `envios_orden.punto_origen_id` (nueva) y `punto_destino_id` (ya estaba), las dos a `puntos_punto`; `CHECK` origen ≠ destino |
| Contadores siempre consistentes | `puntos_punto.contador_servicios`, `contador_entregados`, `contador_recogidos`, que solo escriben disparadores de `reparto` y `envios`; se recuentan al migrar |
| Códigos únicos de ruta y punto | `uk_flota_ruta_fija_codigo`, `uk_puntos_punto_codigo` (ya estaba), `uk_flota_base_codigo`, `uk_reparto_ruta_codigo_servicio` |
| Diagrama E-R | [`docs/bd/modelo/er/hoja-logistica.svg`](../../docs/bd/modelo/er/hoja-logistica.svg) y el modelo de referencia (`modelo.py` y SQL) |

La ruta del día que planifica el sistema (ADR-0023) no cambia. El código `MLG-F-000001` de la
mañana pasa a ser el número del viaje del día (en «Rutas» se lee «Viaje»).

### Pruebas

`backend/crates/api/tests/hoja_modelo_real.rs` comprueba en la propia base de datos, sin pasar
por la API, lo que tiene que garantizar el modelo:

| ID | Qué comprueba | Resultado |
|---|---|---|
| T-HOJA-M01 | La base `MLG` existe; un código de base repetido da 1062 y uno mal formado da 4025 (`CHECK`) | Correcta |
| T-HOJA-M02 | Un camión «camion» o «trailer» da 1265; una base que no existe da 1452; no se borra una base con camiones (1451) | Correcta |
| T-HOJA-M03 | Código de ruta y de punto repetidos dan 1062; un punto en dos rutas; el mismo punto dos veces en una ruta o dos puntos en la misma posición dan 1062; no se borra un punto que está en una ruta (1451) | Correcta |
| T-HOJA-M04 | El camión apunta a una ruta que existe (1452 si no); no se borra una ruta con camiones (1451); al borrar una ruta sin camiones se van sus puntos, sin huérfanos | Correcta |
| T-HOJA-M05 | Servicios 1 y 2 en el punto A y 1 en el B; código repetido en el mismo punto da 1062; camión que no existe da 1452 | Correcta |
| T-HOJA-M06 | Pedido del punto A al B; origen = destino da 4025; origen que no existe da 1452; no se borra un punto con pedidos o servicios (1451) | Correcta |
| T-HOJA-M07 | El contador de servicios suma al insertar y resta al borrar | Correcta |
| T-HOJA-M08 | Recogido en el origen, entregado en el destino una sola vez aunque el estado se repita, recogida del cliente que suma y resta | Correcta |
| T-HOJA-M09 | Los contadores de todos los puntos cuadran con un recuento desde cero | Correcta |

Además: las migraciones nuevas se aplican sobre una base de datos vacía y sobre la de pruebas que
ya tenía datos (camino de actualización del portátil); el esquema de referencia completo carga en
MariaDB (98 tablas y vistas, 10 disparadores).

| Comprobación | Resultado |
|---|---|
| `hoja_modelo_real` en BD vacía y en BD con datos | 1 de 1, las dos |
| `cargo fmt --check` y `cargo clippy --workspace --all-targets -D warnings` | Limpios |
| `cargo test --workspace` | 782 de 782 tras corregir B1-05 y B1-06 (la primera pasada dio 781 de 782) |
| `ng test` y `npm run build` (solo cambian tres textos) | 431 de 431; compila |

### Errores encontrados

| ID | Error | Cómo queda |
|---|---|---|
| B1-01 | Una sentencia que borra servicios leyendo `puntos_punto` (`DELETE s FROM reparto_servicio s JOIN puntos_punto …`) falla con el error 1442 de MariaDB: un disparador no puede escribir en una tabla que la sentencia ya está leyendo | Es una consecuencia del diseño con disparadores. Documentado en ADR-0027; la prueba borra por id. Ningún código de la aplicación hace eso hoy (revisado) |
| B1-02 | `docs/bd/modelo/sql/esquema_completo.sql` no coincidía con `03_docs.sql`: le faltaban `docs_privilegio` y la zona `facturas` | Corregido: se ha rehecho uniendo los ficheros por módulo |
| B1-03 | Las violaciones de clave ajena, de `CHECK` y de unicidad que llegan a la API sin validar antes salen como 500 (el núcleo las trata como error interno) | Se arregla en el bloque 2 (validaciones sin 500) |
| B1-04 | El escenario E2E HOJ-03 suponía que recogidos ≤ entregados ≤ servicios, que ya no se cumple con los contadores nuevos | Corregido: comprueba que son enteros no negativos |
| B1-05 | Ya en `main`: la prueba de contrato `la_api_cumple_su_contrato` fallaba al leer `GET /ident/auditoria/exportar` (de la PR 227): con la BD de pruebas reutilizada, el CSV de toda la auditoría pasa de 1 MiB, el límite del lector de respuestas de las pruebas | Corregido en las pruebas: el lector admite hasta 16 MiB. Los filtros de la exportación llegan en el bloque 4 |
| B1-06 | `qa_textos_real` decía que faltaban seis textos del seguimiento (de la PR 228) que sí tienen su migración. Causa: `sqlx::migrate!` mete las migraciones en el binario al compilar y una compilación incremental no ve los ficheros nuevos, así que el servidor salía sin ellas (es lo mismo que pasó al publicar la 0.1.339 en el portátil, que se sorteó tocando ficheros a mano) | Corregido: cada crate con migraciones tiene un `build.rs` con `cargo:rerun-if-changed=migraciones`, y el generador de módulos lo crea en los nuevos |
