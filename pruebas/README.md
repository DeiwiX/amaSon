# Plan de pruebas por módulos · amaSón

**Versión:** 1.0 (17 dic 2026) · **Requisitos de referencia:** [`docs/requisitos/requisitos.md`](../docs/requisitos/requisitos.md) v0.4 · **Estado:** plan, sin pruebas nuevas escritas todavía.

Este plan organiza las pruebas de **todos los módulos** de amaSón (backend, API y frontend), dice
**qué** probar en cada uno, **dónde** guardarlo, **quién** lo hace y **cuándo** se da por terminado.
Cada módulo tiene su catálogo de casos en [`modulos/`](modulos/). La batería de extremo a extremo
que se ejecuta en el equipo del servidor con todos los módulos montados va aparte, en
[`e2e/`](e2e/), y la lleva otro trabajo; este plan solo dice cómo encaja con ella (§9).

---

## Índice

1. [Objetivo y alcance](#1-objetivo-y-alcance)
2. [Punto de partida: lo que ya hay](#2-punto-de-partida-lo-que-ya-hay)
3. [Dónde se guarda cada cosa](#3-dónde-se-guarda-cada-cosa)
4. [Niveles de prueba](#4-niveles-de-prueba)
5. [Convenciones](#5-convenciones)
6. [Reparto del trabajo](#6-reparto-del-trabajo)
7. [Catálogo por módulo](#7-catálogo-por-módulo)
8. [Pruebas transversales](#8-pruebas-transversales)
9. [Relación con la batería de extremo a extremo](#9-relación-con-la-batería-de-extremo-a-extremo)
10. [Avisos: requisitos abiertos que afectan a las pruebas](#10-avisos-requisitos-abiertos-que-afectan-a-las-pruebas)
11. [Calendario y definición de terminado](#11-calendario-y-definición-de-terminado)
12. [Cómo se ejecutan](#12-cómo-se-ejecutan)
13. [Informe de resultados](#13-informe-de-resultados)

---

## 1. Objetivo y alcance

**Objetivo.** Que cada requisito implementado (RF, RNF y RN de la v0.4) tenga al menos una prueba
automática que lo compruebe, que cada ruta de la API se pruebe con un rol que **puede** y con uno que
**no puede** (RNF-05, RF-14, RF-16), y que los defectos que aparezcan queden como pruebas de
regresión.

**Dentro del alcance:**

- Los 15 módulos del backend que hay en `main` (`ident`, `docs`, `correo`, `notif`, `terceros`,
  `catalogo`, `pedidos`, `facturacion`, `marketplace`, `almacen`, `envios`, `reparto`, `flota`,
  `puntos`, `rrhh`), el `nucleo`, la capa `api`, los servidores de protocolos (`sftp`, `pop3imap`,
  consola Telnet de `servidor`) y los contenidos editables (RF-139, RF-140).
- El módulo `compras` (todavía no existe): sus pruebas se escriben **a la vez** que el código, a
  partir del plan del módulo.
- Las pantallas del frontend (Angular), sus servicios y el backend simulado.
- Lo transversal: contrato OpenAPI, permisos, seguridad, integridad (RNF-08), auditoría (RNF-13),
  rendimiento (RNF-03, RNF-04) y textos por clave (RN-27).

**Fuera del alcance de este plan:**

- La batería de extremo a extremo en el equipo del servidor (otro trabajo, §9).
- Lo que no está aprobado: RF-136 (incidencias) y RF-138 (recuperación) no se prueban hasta que se
  aprueben. Lo del Marketplace (RF-142 a RF-144) sí se prueba porque ya está en `main`, pero marcado
  **[PROPUESTA · RL2]**.
- Seguimiento GPS real (solo simulación, RF-40, RF-48), migración real de datos (RF-06: solo datos
  ficticios) y la firma de los ejecutables.
- Android e iOS como plataformas (PI-72 abierto): se prueba la interfaz móvil en el navegador, no
  el empaquetado.

## 2. Punto de partida: lo que ya hay

Medido sobre `main` a 17 dic 2026 (commit `2a1bee4`, PR 120).

**Backend.**

| Tipo | Dónde | Cuántas | Qué cubren |
|---|---|---|---|
| Unitarias | `backend/modulos/<m>/src/**` (`#[cfg(test)]`) | ≈ 190 | Reglas de dominio de cada módulo (correo 32, ident 31, envios 16, docs 12…) |
| Repositorio contra MariaDB | `backend/modulos/<m>/tests/*_real.rs` | 1 o pocas por módulo | Un recorrido largo por las tablas del módulo |
| API contra MariaDB | `backend/crates/api/tests/<m>_real.rs` | 1 o 2 por módulo | Un recorrido HTTP largo por módulo |
| QA | `backend/crates/api/tests/qa_*_real.rs` | 8 ficheros | Contrato, permisos (matriz CSV ↔ BD), seguridad, sesiones, integridad, correo de entrada y defectos |
| Rutas sin BD | `backend/crates/api/tests/rutas.rs`, `actualizaciones.rs` | 11 | Montaje de rutas y actualizador |
| Protocolos | `backend/crates/sftp/tests/`, `correo_smtp_*`, `correo_pop3imap_real.rs` | 5 | SFTP, SMTP, POP3, IMAP |

Las pruebas `*_real` se saltan solas si no hay `AMASON_BD_URL_PRUEBAS`. En la CI corren contra
`mariadb:lts`.

**Frontend.** 37 ficheros `.spec.ts` con unos 240 casos (Vitest con `@angular/build:unit-test`):
núcleo (`core/api`, `core/auth`, `core/mock`), barra y menú, y las pantallas de auditoría, acceso,
documentos, flota, logística, correo, marketplace, paquete, panel, reparto, RR. HH., solicitudes,
terceros y seguimiento. **Sin pruebas:** catálogo, facturación y pedidos.

**Defectos abiertos** ([`docs/qa/informe-qa.md`](../docs/qa/informe-qa.md)): QA-04 (cabeceras de
seguridad), QA-05 (fuente de Google), QA-06 (422 con `campo`), QA-07 (405 sin cuerpo) y QA-08
(referencias colgantes en `openapi.json`). Sus pruebas existen con `#[ignore]`.

**Qué falla del modelo actual.** Cada módulo tiene **una** prueba larga que recorre todo: cuando
falla, no dice qué requisito se ha roto y lo que viene detrás no se ejecuta. Este plan las parte en
casos pequeños con nombre de requisito, sin tirar las que hay.

## 3. Dónde se guarda cada cosa

Todo lo que es **plan, catálogo, datos e informes** vive en esta carpeta, `pruebas/`. El **código**
de las pruebas va donde lo exige la herramienta, para que `cargo test`, `ng test` y la CI lo
encuentren sin configuración extra (RNF-03: nada de herramientas nuevas que pesen).

```
pruebas/
├── README.md                  ← este plan
├── modulos/                   ← un catálogo de casos por módulo (§7)
│   ├── _plantilla.md          ← para un módulo nuevo
│   ├── ident.md
│   ├── …
│   └── frontend.md
├── trazabilidad.csv           ← requisito → casos (sale de tools/trazabilidad_pruebas.py)
├── datos/                     ← datos ficticios comunes (RF-06): usuarios por rol, clientes, artículos…
├── informes/                  ← resultados de cada ronda (§13)
└── e2e/                       ← batería de extremo a extremo (otro trabajo, §9)

backend/
├── modulos/<m>/src/**         ← unitarias (#[cfg(test)] mod pruebas)
├── modulos/<m>/tests/         ← repositorio y servicio contra MariaDB
└── crates/api/tests/
    ├── comun/                 ← utilidades compartidas (sale de qa_comun, §5.5)
    ├── <m>_real.rs            ← API del módulo, un fichero por módulo
    └── qa_*_real.rs           ← transversales (§8)

frontend/src/app/**/x.spec.ts  ← junto al componente o servicio que prueban
```

**Por qué no se mueve todo el código a `pruebas/`.** Rust compila cada fichero de `tests/` como un
programa aparte enlazado con el crate al que pertenece; sacarlos del crate obliga a un crate nuevo
que dependa de todos los módulos y alarga la compilación en los portátiles. En Angular, el
constructor de pruebas busca los `.spec.ts` dentro de `src/`. Si el equipo prefiere de todos modos
tener el código en esta carpeta, se puede hacer (crate `backend/crates/pruebas` y `include` en
`angular.json`), pero hay que decidirlo antes de empezar.

## 4. Niveles de prueba

Cada catálogo de módulo usa estas secciones. No todas aplican a todos los módulos.

| Sección | Nivel | Qué comprueba | Herramienta |
|---|---|---|---|
| **A. Dominio** | Unitaria | Reglas puras: validaciones, cálculos, máquinas de estado, permisos derivados | `#[test]` en `src/` |
| **B. Repositorio** | Integración con BD | Altas, bajas, cambios, filtros, paginación, restricciones e índices, transacciones | `modulos/<m>/tests/` con `AMASON_BD_URL_PRUEBAS` |
| **C. Interfaz entre módulos** | Integración | Lo que el módulo ofrece a otros en `interfaz.rs` y lo que consume (sin leer tablas ajenas, ADR-0001) | `modulos/<m>/tests/` |
| **D. API** | Integración HTTP | Cada ruta: caso bueno, validación (422 con `campo`), no existe (404), conflicto (409), formato RFC 9457 (ADR-0010) | `crates/api/tests/<m>_real.rs` |
| **E. Permisos** | Integración HTTP | Cada ruta con un rol permitido y uno sin permiso (403), sin sesión (401), ámbito de departamento (P-02), jefes (P-03), datos sensibles (P-05) | `crates/api/tests/<m>_real.rs` + `qa_permisos_real.rs` |
| **F. Auditoría e integridad** | Integración | Queda en la auditoría quién hizo qué (RF-106, RNF-13); bajas lógicas y papelera en vez de borrar (RNF-08, PI-98) | `crates/api/tests/<m>_real.rs` |
| **G. Avisos y tiempo real** | Integración | Avisos de `notif` y eventos por WebSocket que dispara el módulo (RNF-12, RNF-17) | `crates/api/tests/<m>_real.rs` |
| **H. Frontend** | Componente | La pantalla carga, filtra, valida y muestra errores en castellano; oculta lo que el rol no puede (la protección real es del servidor); textos por clave (RN-27); vista móvil cuando aplica (RNF-11) | `.spec.ts` con el backend simulado |

## 5. Convenciones

### 5.1. Identificador de caso

Cada caso del catálogo tiene un identificador `T-<MÓDULO>-<sección><número>`, por ejemplo
`T-PEDIDOS-D07`. Se usa en el nombre de la prueba, en `trazabilidad.csv` y en los informes, para
que un fallo lleve directo al requisito.

### 5.2. Nombre de la prueba

En español, sin tildes ni eñes, con el requisito delante:

```rust
#[tokio::test]
async fn rf18_un_pedido_admite_varios_articulos() { … }     // T-PEDIDOS-D01

#[tokio::test]
async fn rnf05_ventas_no_puede_anular_albaranes() { … }     // T-FACT-E04
```

```ts
it('RF-114: combina filtros de existencia y precio (T-CATALOGO-H03)', …)
```

### 5.3. Una prueba, un comportamiento

Las pruebas largas que hay ahora se conservan, pero lo nuevo va en casos pequeños e independientes.
Si un caso necesita estado previo, lo crea él (o con las utilidades de §5.5), no depende del orden.

### 5.4. Datos ficticios y aislamiento

- Solo datos ficticios (RF-06). Nada de la BD real del portátil ni de la del instituto.
- Cada fichero usa su propio prefijo (`prueba-<modulo>-…`) en correos, códigos y nombres y borra lo
  suyo al empezar y al terminar, como ya hace `qa_comun`.
- Los datos comunes (un usuario por cada rol del §8, un cliente, un proveedor, artículos con y sin
  existencias…) se describen en `pruebas/datos/` y se crean con las utilidades de §5.5.
- **Nunca** se apunta `AMASON_BD_URL_PRUEBAS` a la BD real: las pruebas borran datos.

### 5.5. Utilidades comunes

Fase 0 (§11): `qa_comun/mod.rs` pasa a `crates/api/tests/comun/` y se amplía con:

- `entorno(tema)` → servidor de pruebas con **todos** los módulos montados.
- `sesion(rol, departamento)` → token de un usuario ficticio con ese rol.
- `crear_cliente`, `crear_articulo`, `crear_pedido`, `crear_orden_envio`… para preparar estado.
- `assert_problema(resp, estado, codigo, campo)` → comprueba el formato RFC 9457 (ADR-0010).
- `assert_auditado(accion, recurso)` → comprueba la entrada de auditoría.
- `assert_aviso(destinatario, tipo)` → comprueba el aviso de `notif`.

En el frontend, `core/mock/` ya da el backend simulado. Se añade un `probar-con-rol(rol)` para
montar una pantalla con los permisos de un rol, y los datos simulados se copian en cada prueba
(observación del informe de QA: hoy se comparten entre pruebas).

### 5.6. Lo no decidido

Un caso que depende de un PI pendiente o parcial, o de una propuesta, se marca en el catálogo y en
la prueba:

```rust
// [PROVISIONAL · PI-36] umbral de desviación de 50 km, por parámetro
```

y lee el valor de un parámetro, nunca de una constante, para que al cerrarse el PI baste con cambiar
el dato. Los casos marcados así **no bloquean** la definición de terminado (§11).

### 5.7. Defectos encontrados

Un defecto nuevo se apunta en `docs/qa/informe-qa.md` con el siguiente número (QA-10, QA-11…), su
prueba se deja con `#[ignore = "QA-10"]` o `it.skip` y, al corregirlo, se quita el `ignore` en la
misma PR.

## 6. Reparto del trabajo

Criterio: **cada uno prueba lo que desarrolla o lo que más conoce**. Cada persona es responsable de
todas las secciones (A–H) de sus módulos, salvo que la tabla diga otra cosa; lo transversal tiene un
responsable propio.

| Persona | Rol en el equipo | Módulos y secciones |
|---|---|---|
| **David** (DeiwiX) | Backend y estructura | Fase 0 (utilidades, datos, CI). Backend A–G de `nucleo`, `ident` (usuarios, roles, permisos, sesiones, parámetros, auditoría), contenidos (RF-139/140, servidor), `docs` (+ SFTP), `correo` (+ SMTP, POP3, IMAP), `notif` (+ WebSocket), `rrhh`, consola Telnet. Transversal: seguridad, integridad, auditoría y rendimiento (§8). |
| **Carlos** (carlosroblescsanjosemlg-bit) | API | Backend A–G de `terceros`, `pedidos`, `facturacion` y `marketplace` [PROPUESTA · RL2] (incluidos los avisos firmados de Logística, ADR-0018). Transversal: contrato OpenAPI y convenciones de la API (ADR-0003, ADR-0010) y defectos QA-04, QA-06, QA-07 y QA-08. Frontend: capa de servicios `*.api.ts` y coherencia entre el simulado y el contrato real. |
| **Pablo** (Pabloovm13) | Compras | Backend A–G de `compras` (a la vez que se desarrolla), `almacen` y `catalogo` (artículos, proveedores del artículo, impuestos). Frontend H de compras, almacén y catálogo. |
| **Kenneth** (kennethdavidlopezg-dotcom) | Logística | Backend A–G de `envios`, `reparto` (planificación, rutas, intentos, simulador, ADR-0023), `flota` y `puntos`. Seguimiento público (RF-26, RN-11). Frontend H de logística, reparto, «Mi reparto», escaneo, flota, «Mi vehículo», seguimiento y puntos. |
| **Juanjo** (juanjito05) | Frontend | Frontend H del resto de pantallas: acceso y servidor, panel, usuarios y roles, correo, documentos y visor, auditoría, terceros y solicitudes, pedidos, facturación, marketplace, RR. HH., configuración e impuestos, y la pantalla de gestión de contenidos (RF-140). Núcleo del frontend (guardas, interceptores, `toApiError`, actualizador, menú). Transversal frontend: textos por clave (RN-27), accesibilidad y usabilidad (RNF-01, RNF-09) y QA-05. |

**Reparto de carga (orientativo).** Los módulos con más rutas y reglas pesan más; el reparto
compensa así:

| Persona | Rutas de API que le tocan | Pantallas | Transversal |
|---|---|---|---|
| David | ident 27 + contenidos 12 + docs 20 + correo 25 + notif 6 + rrhh 22 = 112 | — | Seguridad, integridad, rendimiento, fase 0 |
| Carlos | terceros 17 + pedidos 10 + facturación 25 + marketplace 6 = 58 | Servicios `*.api.ts` | Contrato y QA-04/06/07/08 |
| Pablo | almacén 15 + catálogo 13 + compras (≈ 20) = ≈ 48 | 3 | — |
| Kenneth | envíos 4 + reparto 13 + flota 23 + puntos 13 = 53 (+ simulador) | 8 | Seguimiento público |
| Juanjo | — | ≈ 14 + núcleo | Textos, accesibilidad, QA-05 |

María no entra en el reparto: lleva la documentación. Las fichas del manual (RNF-10) usan las
capturas que salgan de estas pruebas cuando convenga.

**Revisión cruzada.** Cada PR de pruebas la revisa otra persona del equipo (no Claude), con este
emparejamiento para que alguien más conozca cada módulo: David ↔ Carlos, Pablo ↔ Kenneth y Juanjo
↔ David (frontend).

## 7. Catálogo por módulo

| Módulo | Catálogo | Responsable | Requisitos principales |
|---|---|---|---|
| Núcleo, servidor y protocolos | [nucleo-servidor.md](modulos/nucleo-servidor.md) | David | RNF-08, RNF-17, RNF-18, ADR-0005, ADR-0021 |
| Identidad, permisos y auditoría | [ident.md](modulos/ident.md) | David | RF-11, RF-14, RF-16, RF-94, RF-106, RNF-05, RNF-13, §8.1 |
| Contenidos editables | [contenidos.md](modulos/contenidos.md) | David (servidor) · Juanjo (pantalla) | RF-139, RF-140, RN-27, RNF-16 |
| Gestión documental | [docs.md](modulos/docs.md) | David | RF-02, RF-102, RF-103, RF-106, RF-108, RF-141, RN-18, RN-24 |
| Correo | [correo.md](modulos/correo.md) | David | RF-93, RF-95, RF-96, RF-98, RF-99, RF-100, RN-19, RN-20, RN-21 |
| Avisos | [notif.md](modulos/notif.md) | David | RF-88, RF-130, RNF-12 |
| RR. HH. | [rrhh.md](modulos/rrhh.md) | David | RF-04, RF-118, P-05, P-18 |
| Clientes, proveedores y solicitudes | [terceros.md](modulos/terceros.md) | Carlos | RF-03, RF-112, RF-114, RF-17, RF-98, RN-13, RN-16 |
| Pedidos comerciales | [pedidos.md](modulos/pedidos.md) | Carlos | RF-18, RF-70, RF-74, RN-22 |
| Facturación y pagos | [facturacion.md](modulos/facturacion.md) | Carlos | RF-07, RF-71, RF-83, RF-85, RF-86, RF-122–RF-127, RN-12, RN-23 |
| Marketplace [PROPUESTA · RL2] | [marketplace.md](modulos/marketplace.md) | Carlos | RF-142, RF-143, RF-144, RF-73, RF-78 |
| API (transversal) | [api-contrato.md](modulos/api-contrato.md) | Carlos | ADR-0003, ADR-0010, QA-04, QA-06–QA-08 |
| Catálogo de artículos | [catalogo.md](modulos/catalogo.md) | Pablo | RF-05, RF-113, RF-114, RNF-16 |
| Almacén | [almacen.md](modulos/almacen.md) | Pablo | RF-30, RF-31, RF-32, RF-117 |
| Compras | [compras.md](modulos/compras.md) | Pablo | RF-113, RF-112, RF-31 |
| Envíos y seguimiento | [envios.md](modulos/envios.md) | Kenneth | RF-19–RF-28, RF-74, RF-82, RN-10, RN-11 |
| Reparto y simulador | [reparto.md](modulos/reparto.md) | Kenneth | RF-37, RF-38, RF-40, RF-41, RF-44, RF-47–RF-49, RF-55, RF-132, RF-135, RN-01, RN-14, RN-15, RN-25, RN-26 |
| Flota | [flota.md](modulos/flota.md) | Kenneth | RF-35, RF-36, RF-137, RN-01 |
| Puntos de recogida | [puntos.md](modulos/puntos.md) | Kenneth | RF-58, RF-61, RF-63, RF-64, RF-17, RN-13, P-14 |
| Frontend | [frontend.md](modulos/frontend.md) | Juanjo (y cada uno en sus pantallas) | RNF-01, RNF-05, RNF-09, RNF-11, RN-27 |

**Trazabilidad.** [`trazabilidad.csv`](trazabilidad.csv) lista los 130 requisitos activos (RF,
RNF y RN de los §4 a §6) con los casos del catálogo que los cubren y su responsable. Hoy todos
tienen al menos un caso planificado salvo seis que no se pueden o no se deben probar todavía
(RF-126, RF-131, RF-136, RF-138, RNF-07 y RNF-10, con el motivo en la columna «Estado»). Al
cambiar un catálogo o los requisitos, se regenera con `python3 tools/trazabilidad_pruebas.py`; la
columna «Pruebas escritas» se rellena a mano con el nombre de la prueba y se conserva al
regenerar. En total, el catálogo tiene **unos 500 casos**.

## 8. Pruebas transversales

Además de los catálogos, hay pruebas que recorren todos los módulos. Ya existen en
`crates/api/tests/qa_*_real.rs` y se amplían así:

| Fichero | Responsable | Qué añadir |
|---|---|---|
| `qa_permisos_real.rs` | David | Ya compara matriz CSV ↔ BD ↔ contrato. Añadir: para **cada** ruta del contrato, una petición sin sesión (401) y otra con un rol sin el permiso (403). Sale de la matriz, así que cubre módulos nuevos sin tocarlo. |
| `qa_contrato_real.rs` | Carlos | Cada ruta del contrato existe y cada respuesta cumple su esquema; ningún `$ref` colgante (QA-08); 405 y 422 con problema RFC 9457 (QA-06, QA-07). |
| `qa_seguridad_real.rs` | David | Cabeceras (QA-04), límite de peticiones en rutas públicas (inicio de sesión, entrada de correo, seguimiento, escaparate), inyección SQL y de rutas en filtros y nombres de fichero, tamaño máximo de subida, CORS sin credenciales (ADR-0014). |
| `qa_sesiones_real.rs` | David | Caducidad, renovación, cierre, baja de usuario y cambio de permisos con efecto inmediato (P-21). |
| `qa_integridad_real.rs` | David | Por módulo: dar de baja no borra (PI-98), solo los rangos de P-08 eliminan definitivamente, nada queda huérfano tras una baja (RNF-08). |
| `qa_auditoria_real.rs` (nuevo) | David | Cada acción que cambia datos deja auditoría; la auditoría no se puede modificar ni borrar por la API (RNF-13); el jefe solo ve la de su departamento (P-11). |
| `qa_textos_real.rs` (nuevo) | David | Cada clave `pantalla.elemento` que usa el frontend existe en `/contenidos` (RN-27). Lo comprueba también Juanjo desde el frontend. |
| `tools/qa_rendimiento.py` | David | Repetir la medición con todos los módulos y los datos de `tools/poblar_modulos.py`. Solo se informa: RNF-03 y RNF-04 no tienen criterios medibles (§10). |

## 9. Relación con la batería de extremo a extremo

La batería de extremo a extremo (procesos completos de §7 de los requisitos, en el equipo del
servidor y con todos los módulos montados) va en [`e2e/`](e2e/) y la prepara otro trabajo. Para no
repetir:

- **Aquí** se prueba cada módulo por separado y cada regla, con datos preparados a propósito.
- **Allí** se prueban los recorridos de punta a punta (pedido → albarán → factura → pago; envío →
  reparto → entrega; devolución; cancelación en reparto…) a través de la interfaz y la red local.
- Los identificadores `T-…` de este plan sirven para que el informe de extremo a extremo diga qué
  prueba de módulo cubre el fallo que encuentre.

## 10. Avisos: requisitos abiertos que afectan a las pruebas

Estos puntos **no** se pueden probar como cerrados. Los casos que los tocan llevan la marca
correspondiente y leen el valor de un parámetro (§5.6).

| Tema | Identificadores | Cómo se prueba |
|---|---|---|
| Criterios de rendimiento y capacidad | RNF-03, RNF-04 (sin criterios medibles, §5) | Se mide e informa; no aprueba ni suspende. |
| Plazo de devolución | RN-09 dice «máximo tres días» pendiente de validar (PI-55, PI-56); el Marketplace siembra **14 días** por parámetro | **Contradicción a resolver por el Product Owner.** Las pruebas leen el plazo del parámetro y comprueban el límite exacto (día N sí, día N+1 no), sin fijar 3 ni 14. |
| DNI y firma en la entrega | RF-52, RN-02, PI-112 | [PROVISIONAL · PI-112]: se prueba que el dato se pide y se protege como sensible (P-05), no su validez legal. |
| Datos sensibles de RR. HH. y auditoría de trabajadores | RF-118, PI-112 | [PROVISIONAL · PI-112]: se prueba el permiso sensible y la auditoría de cada consulta. |
| Desviación de ruta | RF-41, RN-14, PI-36, PI-38 | [PROVISIONAL · PI-36/PI-38]: umbral y destinatarios por parámetro. |
| Simulación y mapa del cliente | RF-48, RF-135, RN-26, PI-109, PI-110, RNF-14 | [PROVISIONAL · PI-110]: se prueba el corte en siete paradas y que no se muestran datos de otros clientes. |
| Incidencias logísticas | RF-136 (propuesta), PI-58 | No se prueba hasta que se apruebe. |
| Recuperación ante pérdida | RF-138 (propuesta), PI-74, PI-93 | No se prueba; sí la papelera y las bajas lógicas que ya existen. |
| Marketplace | RF-142–RF-144, PI-09, PI-119–PI-124 | [PROPUESTA · RL2]: se prueba lo que hay en `main`; si cambia el alcance, se rehacen los casos. |
| Compras | Decisiones D-01–D-07 del plan del módulo sin responder | Los casos que dependen de ellas se marcan [PROVISIONAL] y se cierran al decidirse. |
| Tipos de paquete y tarifas | RF-23, RF-24, PI-15 (parcial) | Tarifas por parámetro. |
| Idiomas y monedas | RNF-16, PI-113 | Solo castellano y euro; se prueba que el importe guarda moneda y que el texto se busca por idioma. |
| Alcance del MVP | PI-80 | Los módulos «Could have» (§11 de requisitos) tienen menos prioridad en el calendario. |

## 11. Calendario y definición de terminado

Propuesta en sprints cortos; se ajusta en la planificación del equipo.

| Fase | Qué | Quién | Bloquea a |
|---|---|---|---|
| **0. Base** | Utilidades comunes (§5.5), datos ficticios de `pruebas/datos/`, plantilla de informe | David | Todos (las fases 1 y 2 pueden empezar las secciones A y H mientras tanto) |
| **1. Módulos** | Secciones A–H de cada catálogo, en paralelo | Cada responsable | — |
| **2. Transversal** | §8 | David y Carlos | — |
| **3. Cierre** | Ejecución completa, informe en `pruebas/informes/`, defectos al informe de QA | David | Batería de extremo a extremo |

Orden dentro de la fase 1, según la prioridad MoSCoW (§11 de requisitos): primero lo **Must have**
(correo, documentos, permisos, puntos de recogida, seguimiento del portal, contenidos), después lo
**Should have** (terceros, catálogo, facturación, almacén, reparto, rutas, devoluciones,
simulación) y al final lo **Could have** (RR. HH., informes).

**Un módulo está terminado cuando:**

1. Todos los casos de su catálogo están escritos, salvo los marcados [PROVISIONAL] o [PROPUESTA]
   sin decidir.
2. Cada ruta de la API del módulo tiene al menos: caso bueno, caso inválido, 401 y 403.
3. Cada RF del módulo aparece en `trazabilidad.csv` con al menos un caso.
4. `cargo test --workspace` y `npm test` pasan en la CI, sin pruebas nuevas ignoradas salvo
   defectos apuntados (§5.7).
5. `cargo fmt`, `cargo clippy -D warnings` y `npm run build` pasan (CLAUDE.md §6 y §7).

**Cobertura.** No se fija un porcentaje: se mide por requisitos (punto 3). Si alguien quiere ver
cobertura de líneas, puede usar `cargo llvm-cov` o `ng test --coverage` en su equipo, sin añadirlo
a la CI.

## 12. Cómo se ejecutan

**Backend**, desde `backend/`, con `AMASON_BD_URL_PRUEBAS` apuntando a una **BD de pruebas vacía**
(ver [`backend/README.md`](../backend/README.md) y `despliegue/` para levantar MariaDB en local):

```
cargo test --workspace                          # todo
cargo test -p ident                             # un módulo (unitarias y repositorio)
cargo test -p api --test pedidos_real           # la API de un módulo
cargo test -p api --test qa_defectos_real -- --ignored   # defectos abiertos (deben fallar)
```

**Frontend**, desde `frontend/`:

```
npx ng test --watch=false                       # todo
npx ng test --watch=false --include='src/app/features/pedidos/**'   # una carpeta
npm run build
```

En la CI ya corren los dos (`.github/workflows/backend.yml` y `frontend.yml`); no hace falta
cambiarlos para las pruebas nuevas.

## 13. Informe de resultados

Al cerrar cada ronda (como mínimo al final de la fase 3), se deja en `pruebas/informes/` un fichero
`AAAA-MM-DD.md` con:

1. Commit probado y entorno (MariaDB, Rust, Node, equipo).
2. Resumen por módulo: casos escritos / del catálogo, pasan, fallan, ignorados.
3. Requisitos sin ningún caso (sale de `trazabilidad.csv`).
4. Defectos nuevos, con su QA-xx, gravedad y requisito.
5. Casos provisionales pendientes de un PI.

Los defectos se pasan también a [`docs/qa/informe-qa.md`](../docs/qa/informe-qa.md), que sigue
siendo la lista oficial.
