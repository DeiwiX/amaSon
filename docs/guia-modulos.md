# Guía para crear un módulo de amaSón

> Para el equipo y para Claude. Si estás leyendo esto como Claude, sigue la guía al pie de la letra:
> es lo que hace que el módulo encaje con el resto de la aplicación sin retoques al fusionarlo.

Esta guía explica cómo crear un módulo nuevo del ERP (por ejemplo `catalogo`, `pedidos` o
`almacen`) de forma que sea **100 % compatible** con lo que ya hay en `main`: misma estructura,
mismos permisos, mismas rutas, mismas pruebas y una PR lista para que el responsable del
repositorio la revise y la fusione.

Requisitos vigentes: [`docs/requisitos/requisitos.md`](requisitos/requisitos.md) **v0.4**. Normas
del repositorio: [`CLAUDE.md`](../CLAUDE.md). Si esta guía y esos documentos no coinciden, mandan
ellos y hay que avisar.

**Qué es un módulo.** Los módulos **son parte del backend**, no algo aparte. El backend es un
único servidor en Rust (un «monolito modular», ADR-0001) que se divide por dentro en módulos: cada
área del negocio (catálogo, pedidos, almacén…) es una carpeta `backend/modulos/<codigo>` con sus
tablas, sus permisos y sus reglas. Todos se compilan juntos en el mismo programa (`amason`) y se
encienden o apagan con la variable `AMASON_MODULOS`. Alrededor de los módulos están `nucleo`
(lo común: configuración, base de datos, auditoría), `api` (las rutas HTTP de cada módulo) y el
frontend Angular, que solo habla con la API.

## Índice

1. [Cómo usar esta guía con Claude](#1-cómo-usar-esta-guía-con-claude)
2. [Plantilla del prompt](#2-plantilla-del-prompt)
3. [Antes de empezar](#3-antes-de-empezar)
4. [Qué módulos hay y cuáles se pueden hacer ya](#4-qué-módulos-hay-y-cuáles-se-pueden-hacer-ya)
5. [Paso a paso](#5-paso-a-paso)
6. [Estructura de un módulo](#6-estructura-de-un-módulo)
7. [Migraciones](#7-migraciones)
8. [Permisos](#8-permisos)
9. [Casos de uso (servicio)](#9-casos-de-uso-servicio)
10. [Rutas HTTP y contrato OpenAPI](#10-rutas-http-y-contrato-openapi)
11. [Pruebas](#11-pruebas)
12. [Frontend (opcional)](#12-frontend-opcional)
13. [Git, PR y fusión](#13-git-pr-y-fusión)
14. [Trabajar en paralelo sin pisarse](#14-trabajar-en-paralelo-sin-pisarse)
15. [Lista de comprobación final](#15-lista-de-comprobación-final)
16. [Errores frecuentes](#16-errores-frecuentes)

---

## 1. Cómo usar esta guía con Claude

Lo recomendable es **Claude Code** (en [claude.ai/code](https://claude.ai/code), en la aplicación de
escritorio o en la terminal) con el repositorio `DeiwiX/amaSon` abierto. Así Claude puede leer el
código real, compilar y pasar las pruebas. Con un chat normal sin el repositorio, Claude no puede
comprobar nada y el módulo casi seguro no compilará a la primera.

1. Asegúrate de tener acceso de escritura al repositorio (si no, pídeselo a DeiwiX).
2. Abre Claude Code sobre el repositorio, partiendo de `main` actualizado.
3. Pega el prompt de la sección 2 con tus datos. Como esta guía está en el repositorio, basta con
   pedirle que la lea; si usas otro entorno, adjunta este fichero.
4. Deja que Claude trabaje. Si se para para preguntarte algo (un PI abierto, una contradicción con
   los requisitos), contesta tú o consulta con DeiwiX: **no le digas que se lo invente**.
5. Revisa la PR que abre y avisa a DeiwiX para que la fusione.

## 2. Plantilla del prompt

Copia esto, rellena lo que va entre `<…>` y bórralo de lo que no aplique.

```text
Lee docs/guia-modulos.md y CLAUDE.md, y síguelos al pie de la letra. Lee también las secciones de
docs/requisitos/requisitos.md (v0.4) que afecten al módulo.

Quiero crear el módulo <codigo> («<Nombre visible>»).

Qué debe hacer:
<Describe con tus palabras qué casos de uso quieres. Ejemplo: «Dar de alta, consultar, modificar
y dar de baja productos del catálogo, con su precio y su IVA; listar productos con filtros por
categoría y proveedor».>

Requisitos que creo que cubre: <RF-xx, RN-xx, PI-xx… o «búscalos tú»>
Historia del backlog: <HU-xx o «ninguna»>
Alcance de esta PR: <solo tablas y permisos | tablas, permisos y casos de uso | también rutas HTTP
| también pantalla en el frontend>
Rama: feature/HU-<xx>-<descripcion-corta>

Antes de escribir código, dime en una lista corta: qué tablas vas a migrar desde
docs/bd/modelo/sql, qué permisos declararás según la matriz, qué rutas propones y qué PI abiertos
o dudas afectan. Espera a que te diga «adelante». Después crea el módulo con
`cargo xtask nuevo-modulo`, pasa fmt, clippy y pruebas, regenera openapi.json si cambian rutas,
y abre la PR contra main con la plantilla del repositorio, pidiendo revisión a DeiwiX.
No fusiones nada.
```

Consejo: una PR por módulo y, si el módulo es grande, varias PR pequeñas (primero tablas y permisos,
luego cada grupo de casos de uso con sus rutas).

## 3. Antes de empezar

- **Lee los requisitos** que toca el módulo: RF (§4), RNF (§5), RN (§6), procesos (§7), roles y
  reglas de permisos (§8 y §8.1), PI (§9) y contradicciones (§10). Cita siempre los **IDs activos**
  (los absorbidos del Anexo A se traducen a su ID activo).
- **Para y avisa** (a ti mismo o a quien te pidió el trabajo) si lo que se pide:
  - contradice un RF, RNF o RN vigente;
  - depende de un PI **Pendiente** o **Parcial**, o de una cuestión del §10: no se inventa la
    respuesta; si hay que avanzar, se propone una solución **marcada como PROVISIONAL** y se cita
    el PI;
  - se apoya en una propuesta no aprobada (RF-136, RF-138);
  - sale del alcance: tienda online propia, migración real de datos (aquí solo datos ficticios,
    RF-06), seguimiento GPS real (solo simulación, RF-40/RF-48), automatizaciones no acordadas
    (RN-16, RN-18);
  - toca DNI y firma, geolocalización o auditoría de trabajadores, datos de RR. HH., plazos de
    devolución o facturación (validación normativa pendiente, PI-112 y PI-113).
- **Restricciones siempre presentes:** RNF-03 (portátiles de gama media-baja: nada de dependencias
  pesadas), RNF-01 (usuarios acostumbrados a Excel: listados con filtros combinables),
  RNF-05/RF-14/RF-16 (permisos por rol y departamento, concedidos a mano), RNF-08 (no perder
  información: baja lógica, nunca borrar al desactivar), y distinguir **pedido comercial,
  albarán, factura, pago y envío** (RF-18, RN-22).
- **Las tablas no se inventan.** Salen del modelo de datos de referencia
  ([`docs/bd/modelo`](bd/modelo/README.md)). Si al módulo le falta una tabla o una columna, se
  cambia primero el modelo (en `docs/bd/modelo/fuente/`, con PR propia y revisión de quien lleva la
  BD) y después la migración.
- **Las decisiones de arquitectura** están en [`docs/adr/`](adr/README.md). Si tu módulo necesita
  cambiar una, hace falta un ADR nuevo: no se cambia por la vía rápida.

## 4. Qué módulos hay y cuáles se pueden hacer ya

Un módulo solo se puede construir cuando **todos los módulos de los que depende están en `main`**.
Dependencias según el modelo de datos:

| Módulo | Depende de | Estado en `main` (17 dic 2026) | Estimación (SP) |
|---|---|---|---|
| `ident` | — | Hecho (sesiones, usuarios, roles, permisos, auditoría, parámetros) | 12,83 |
| `docs` | ident | Carpetas, documentos con versiones, vínculos, búsqueda y papelera; `docs::interfaz` para ficheros de otros módulos | 12,00 |
| `notif` | ident | Avisos de cada usuario e interfaz para que otros módulos avisen | 7,50 |
| `terceros` | ident, docs | Fichas de clientes y proveedores, cola de solicitudes | 9,33 |
| `puntos` | terceros, ident | Hecho salvo los paquetes del punto, que llegan con `envios` (RF-64) | 7,17 |
| `correo` | ident, docs, terceros, puntos | Buzón de cada trabajador, correo de fuera | 8,17 |
| `rrhh` | ident, terceros, docs, notif | Fichas de empleados, horarios, ausencias (y solicitudes del propio empleado), calendario, contratos y nóminas; `rrhh::interfaz` para `flota` y `reparto`. **[PROVISIONAL · PI-112]** solo datos ficticios | 15,17 |
| `catalogo` | terceros, ident | Artículos, proveedores de cada artículo, impuestos e interfaz pública | 9,00 |
| `almacen` | catalogo, terceros, ident | Almacenes, ubicaciones, existencias, movimientos, alertas de existencias bajas e interfaz pública | 15,17 |
| `pedidos` | terceros, catalogo, ident | Pedidos comerciales, sus líneas y estados, y los pedidos propios del panel del cliente | 17,83 |
| `compras` | catalogo, terceros, almacen, pedidos, docs, notif, ident | Pedidos de compra a mano con sus estados, cancelación y eliminación, recepción de la mercancía en el almacén, facturas de proveedor, pagos e IVA soportado (PI-101) borradores automáticos para los pedidos de venta sin existencias (PI-99), margen venta − compra (PI-99) y exportación en CSV para la gestoría (PI-101) (HU-49, partes 1 a 6). **[PROVISIONAL · PI-99, PI-112, PI-113, PI-120, D-01, D-02, D-06]** | 12,67 |
| `envios` | pedidos, terceros, puntos, almacen, ident | Órdenes de envío del Marketplace (recorrido desde almacén, desde vendedor y devolución) con su historial, bandeja de Logística, seguimiento público, avisos de salida por HTTP firmado (ADR-0018) e interfaz para `marketplace` [PROPUESTA · RL2]; envíos y paquetes por hacer | 9,83 |
| `flota` | ident, docs, terceros, rrhh, notif | Vehículos (PI-24 a PI-26), talleres, mantenimiento con factura (RF-137), asignaciones a repartidores (RF-36, RN-01), «Mi vehículo», aviso de revisión e ITV a Logística; `flota::interfaz` para `reparto` | 6,17 |
| `reparto` | flota, envios, almacen, puntos, terceros, rrhh, notif, docs, ident | Zonas de Málaga, planificación del día (capacidad, zonas, inserción y 2-opt), rutas con paradas e intentos, cierre con vuelta al centro, cancelación en reparto con aviso al repartidor, seguimiento del cliente con sesión, inserción a mitad de ruta con decisiones pendientes, paradas a mano, alertas de desvío y posiciones (ADR-0023) | 13,17 |
| `facturacion` | pedidos, envios, terceros, catalogo, docs, ident | Factura emitida sola al cobrar el pedido y a periodo vencido para pagos acumulados (PI-66), series sin huecos, albaranes ligados (PI-102), rectificativas, cobros y reembolsos, condiciones de cobro, reclamaciones, IVA, PDF y «Mis facturas»; `facturacion::interfaz` para `marketplace` | 24,17 |
| `marketplace` | ident, terceros, catalogo, almacen, pedidos, envios, facturacion, notif | Escaparate público, compra con pago ficticio que crea pedido y orden de envío, «Mis compras», devoluciones y receptor de los avisos de Logística [PROPUESTA · RL2] | — |

Estimación: desarrollo más pruebas, en puntos de historia, del [Planning Poker del 14 dic 2026](backlog/planning-poker/README.md). Es orientativa y se revisa en el refinamiento.

Comprueba el estado real con `ls backend/modulos` y el `README.md` de `backend/`: esta tabla
envejece. **Antes de empezar, dile a DeiwiX qué módulo coges**, para que dos personas no hagan el
mismo.

Para ampliar un módulo que ya existe (por ejemplo, los casos de uso de `docs`) se sigue la misma
guía, saltándose la creación con `xtask`.

## 5. Paso a paso

Desde `backend/`:

1. `git checkout main && git pull` y crea tu rama: `git checkout -b feature/HU-xx-descripcion`.
2. Crea el módulo **con el generador, nunca a mano**:

   ```text
   cargo xtask nuevo-modulo <codigo> "<Nombre visible>"
   ```

   Usa el mismo código que el modelo de datos (`catalogo`, `pedidos`…): código, prefijo de tablas
   y prefijo de permisos coinciden. El generador crea `modulos/<codigo>/` y lo registra en
   `backend/Cargo.toml`, `crates/servidor/Cargo.toml` y `crates/servidor/src/main.rs` (antes de
   las marcas `xtask:modulos`; no borres esas marcas).
3. En `modulos/<codigo>/Cargo.toml` añade las dependencias que use, **siempre con
   `.workspace = true`** (`ident`, los módulos de los que dependa, `chrono`, `serde_json`…). Nunca
   versiones sueltas: las versiones solo se fijan en `backend/Cargo.toml` y una dependencia
   externa nueva hay que justificarla en la PR (RNF-03).
4. Rellena `lib.rs`: descripción con los requisitos que cubre, dependencias y permisos (§6 y §8).
5. Copia las tablas del modelo en una migración y siembra permisos y concesiones (§7 y §8).
6. Escribe dominio, repositorio y servicio (§9).
7. Si la PR incluye rutas, crea `crates/api/src/<codigo>.rs` y regístralo (§10).
8. Pruebas (§11).
9. Comprobaciones, regenerar contrato y abrir la PR (§13 y §15).

## 6. Estructura de un módulo

Todos los módulos tienen esta forma (mira `modulos/terceros` como ejemplo completo). El generador
crea `Cargo.toml`, `build.rs`, `lib.rs`, `dominio.rs`, `servicio.rs`, `repositorio.rs` y
`migraciones/LEEME.md`;
`catalogo.rs`, los ficheros de casos de uso, las migraciones y `tests/` se añaden a mano siguiendo
el modelo de `terceros`. El permiso de ejemplo `<codigo>.ver` que pone el generador se sustituye por
los de la matriz.

```text
backend/modulos/<codigo>/
├── Cargo.toml
├── build.rs            recompila el crate si cambia una migración (sqlx::migrate! las mete al compilar)
├── migraciones/
│   ├── LEEME.md
│   ├── AAAAMMDDHHMMSS_<codigo>_tablas_iniciales.sql
│   └── AAAAMMDDHHMMSS_<codigo>_datos_iniciales.sql
├── src/
│   ├── lib.rs          descriptor: código, nombre, versión, dependencias, permisos, migraciones
│   ├── catalogo.rs     concesiones iniciales de la matriz de permisos (las comprueba una prueba)
│   ├── dominio.rs      tipos y reglas de negocio puras: sin BD ni HTTP
│   ├── servicio.rs     ServicioXxx y utilidades comunes (paginación, permitido, denegar)
│   ├── <caso>.rs       un fichero por grupo de casos de uso (clientes.rs, proveedores.rs…)
│   └── repositorio.rs  el ÚNICO sitio con SQL del módulo
└── tests/
    └── bd_real.rs      migra dos veces y comprueba tablas, permisos y concesiones
```

Reglas de dependencias (ADR-0004), que no se pueden saltar:

- El módulo **no sabe nada de HTTP**: nada de `axum` ni de `utoipa` dentro de `modulos/`.
- El módulo **solo lee y escribe sus tablas** (`<codigo>_*`). Lo que necesite de otro módulo lo
  pide por la interfaz pública de ese módulo (por ejemplo, `ident::interfaz::matriz_vigente`,
  `ident::interfaz::trabajador_por_id`). Si esa interfaz no existe, se añade en el otro módulo,
  en la misma PR y explicándolo.
- `nucleo` no depende de ningún módulo; `api` no contiene reglas de negocio.

`lib.rs` queda así (resumido de `terceros`):

```rust
pub const CODIGO: &str = "catalogo";
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

pub mod permiso {
    pub const PRODUCTOS_VER: &str = "catalogo.productos_ver";
    pub const PRODUCTOS_CREAR: &str = "catalogo.productos_crear";
    // …
}

pub struct ModuloCatalogo;

impl Modulo for ModuloCatalogo {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Catálogo de productos",
            version: Version::new(0, 1, 0),
            dependencias: vec![Dependencia {
                modulo: "terceros",
                version_minima: Version::new(0, 1, 0),
            }],
            permisos: vec![
                Permiso::new(permiso::PRODUCTOS_VER, "Consultar productos (RF-xx)"),
                // …
            ],
        }
    }

    fn migraciones(&self) -> Option<&'static Migrator> {
        Some(&MIGRACIONES)
    }
}
```

Mantén la prueba `el_modulo_se_registra_y_activa` que crea el generador y amplíala como en
`terceros`: registra también las dependencias y comprueba que todas las concesiones de
`catalogo.rs` usan permisos declarados.

Nombres (ADR-0006): código, tablas, columnas, rutas y permisos en español **sin tildes ni eñes**
(`anio`, `numero`, `albaran`); comentarios, documentación y textos para el usuario en español
correcto, con tildes. `snake_case` en funciones y módulos, `CamelCase` en tipos.

## 7. Migraciones

- **Copia fiel** de `docs/bd/modelo/sql/NN_<codigo>.sql`: mismas tablas, columnas, índices, claves
  foráneas y comentarios. No se rediseña en la migración.
- Nombre: `AAAAMMDDHHMMSS_<codigo>_descripcion.sql` con la **fecha y hora reales** de cuando la
  creas (con segundos). Todas las migraciones comparten la tabla `_sqlx_migrations`, así que el
  número tiene que ser único en todo el repositorio. Comprueba que nadie más usa el tuyo:
  `ls backend/crates/nucleo/migraciones backend/modulos/*/migraciones`.
- Normalmente son dos: `..._tablas_iniciales.sql` (esquema) y, un minuto después,
  `..._datos_iniciales.sql` (permisos, concesiones, catálogos y parámetros).
- MariaDB 10.11, InnoDB, `utf8mb4` / `utf8mb4_unicode_ci`, fechas en UTC.
- Importes en céntimos (`BIGINT`) con su moneda (`CHAR(3)`), ADR-0007. Nunca `FLOAT` ni `DECIMAL`
  para dinero.
- Claves foráneas a otros módulos solo hacia su clave primaria, solo si el módulo depende de
  ellos y con `ON DELETE RESTRICT`. `CASCADE` solo dentro del propio módulo.
- Maestros con baja lógica (estado `alta`/`baja`, PI-98): no se borran filas al dar de baja.
- **Una migración que ya está en `main` no se toca nunca.** Para cambiar algo, migración nueva.
- Desactivar un módulo nunca borra tablas ni datos (RNF-08, ADR-0005).
- **Textos e imágenes de sus pantallas (RF-139, RN-27, ADR-0012).** Si el módulo tiene pantallas,
  la migración de datos iniciales siembra sus textos en `nucleo_contenido_texto` (clave
  `pantalla.elemento`, `pantalla`, `valor`, `longitud_max` y `descripcion` para quien lo edite),
  como en `modulos/ident/migraciones/20261214113710_ident_contenidos_acceso.sql`. Los marcadores
  `{nombre}` que ponga el valor inicial son obligatorios para siempre: el editor no deja quitarlos.
  Las imágenes, igual en `nucleo_contenido_imagen` (con `SHA2(datos, 256)` como huella). Los datos
  de negocio no son contenidos (PI-116).

## 8. Permisos

Modelo completo en [ADR-0011](adr/0011-modelo-de-permisos.md) y §8.1 de los requisitos.

- Nombre: `<codigo>.<dato>_<accion>`, minúsculas ASCII. Acciones estándar: `ver`, `crear`,
  `modificar`, `dar_baja` y `eliminar`, más las propias que hagan falta (`facturas_emitir`…).
- Lo que un cliente, comercio o repartidor ve de sí mismo es un permiso aparte (`mis_…`:
  `pedidos.mis_pedidos_ver`), no un ámbito.
- Los datos que deben conservarse por trazabilidad (movimientos de almacén, facturas emitidas,
  auditoría) **no tienen** acción `eliminar`.
- Los permisos que dan acceso a datos sensibles se marcan `sensible = TRUE`.
- **Las concesiones no se inventan:** salen de las filas `<codigo>.*` de la matriz aprobada
  [`docs/requisitos/permisos/matriz-permisos.md`](requisitos/permisos/matriz-permisos.md). Si tu
  módulo necesita un permiso que no está en la matriz, **para y avisa**: cambiar la matriz es
  decisión del responsable del proyecto.
- El permiso se declara en **tres sitios que deben coincidir**, y una prueba lo comprueba:
  1. `lib.rs` (`permiso::…` y `Permiso::new` en el descriptor);
  2. `catalogo.rs` (`CONCESIONES`: rol, permiso, departamento, ámbito);
  3. la migración `..._datos_iniciales.sql` (`INSERT INTO ident_permiso` y
     `INSERT INTO ident_rol_permiso … SELECT`, igual que en `terceros`).
- El superadministrador no recibe concesiones: lo puede todo.

## 9. Casos de uso (servicio)

Cada caso de uso es un método de `ServicioXxx` (en `servicio.rs` o en su fichero de grupo) y sigue
**siempre el mismo orden** (copia el patrón de `terceros/src/clientes.rs`):

1. Validar la paginación o los filtros si es un listado (`pagina` desde 1, `tam` entre 1 y 200).
2. Abrir la transacción (`self.pool.begin()`) — o una conexión si solo se lee.
3. Leer la matriz vigente: `ident::interfaz::matriz_vigente(&mut tx)`. Los permisos se leen en
   **cada** operación, nunca se guardan (P-21).
4. Comprobar el permiso con el departamento responsable del dato
   (`matriz.alcance(actor, permiso).cubre(Some(departamento))`). Denegado por defecto. En
   operaciones que modifican, un intento denegado **también se apunta en la auditoría** (función
   `denegar` de `terceros/src/servicio.rs`) y devuelve `ErrorNucleo::Prohibido`. En las
   consultas (`GET`) no hace falta: la capa `crates/api/src/denegados.rs` apunta toda lectura que
   acabe en 403, con la ruta y el permiso que faltaba (PI-94). Si una consulta abre datos
   personales o sensibles (una ficha de cliente, un documento), apunta también la consulta que
   sale bien (`Accion::Consulta`, sin copiar el contenido), como `consultar_cliente`.
5. Validar los datos con funciones de `dominio` (devuelven `ErrorNucleo::validacion(campo, …)`).
6. Comprobar duplicados y estado (`ErrorNucleo::Conflicto`) y existencia
   (`ErrorNucleo::NoEncontrado`).
7. Escribir con funciones de `repositorio` (SQL siempre con parámetros `?` y `.bind`, nunca con
   `format!`).
8. Apuntar la operación en la auditoría (`nucleo::auditoria::registrar` con
   `Apunte::new(CODIGO, Accion::…, ENTIDAD)`, usuario, id, departamento y el «después»). Los datos
   personales sensibles van enmascarados (ver `enmascarar` en `clientes.rs`; provisional,
   PI-112).
9. `tx.commit()`.

Más reglas:

- Las altas, bajas y modificaciones son **manuales** (RN-16): nada de procesos automáticos que
  cambien datos sin que alguien lo pida. Tampoco se borran archivos solos (RN-18).
- Baja (conserva la ficha y admite reactivar) y eliminación definitiva son operaciones distintas
  (PI-98).
- Los errores que ve el usuario están en español correcto.
- Los tipos que recibe el servicio son del módulo (`NuevoCliente<'a>`, `CambiosCliente<'a>`,
  `FiltroListado<'a>`), no de la API.

## 10. Rutas HTTP y contrato OpenAPI

Solo si la PR incluye rutas. Las rutas son una propuesta que revisa quien lleva la API
(carlosroblescsanjosemlg-bit), según [ADR-0010](adr/0010-convenciones-api.md).

- Fichero `backend/crates/api/src/<codigo>.rs` con `pub fn rutas() -> Router<EstadoApp>`. Toma
  `crates/api/src/terceros.rs` como modelo.
- Rutas `/api/v1/<codigo>/<recurso>` en plural, minúsculas y con guiones. `GET` lee, `POST` crea o
  ejecuta una acción (`POST /…/{id}/reactivar`), `PATCH` modifica, `DELETE` da de baja.
- JSON con claves `snake_case` en español sin tildes; fechas ISO 8601 en UTC; importes como
  `{"centimos": 1349, "moneda": "EUR"}`; identificadores como texto.
- Listados (RF-114, RNF-01): `?pagina=1&tam=50&orden=campo,-otro&…filtros` →
  `{"datos": [...], "pagina", "tam", "total"}`. Declara `orden: Option<String>` en los parámetros
  OpenAPI con los campos permitidos y el orden por defecto. En el repositorio, define la lista
  blanca de `nucleo::orden::CampoOrden`. Valida con `Orden::analizar` antes de consultar la base
  de datos. Pasa el orden validado a `ORDER BY` con `Orden::sql` antes de `LIMIT/OFFSET`, o usa
  `Orden::ordenar` sobre la colección en su orden habitual antes de paginar en memoria.
- Errores RFC 9457: 401 sin sesión, 403 sin permiso, 404 no existe, 409 conflicto, 422 dato no
  válido. Se consiguen solos devolviendo `ErrorApi` desde el `ErrorNucleo` del servicio.
- En cada manejador con sesión: extractor `SesionActual`, `actual.exigir_contrasena_cambiada()?`
  y pasar `&actual.sesion.sujeto` al servicio. Para el cuerpo, `Cuerpo<T>` (de `crate::ident`).
- Un id que no es número da **404**, no 400 (ver `id_de` en `terceros.rs`).
- Cada manejador lleva `#[utoipa::path(...)]` con `tag = "<codigo>"`, `security(...)` y todas sus
  respuestas, y los tipos del contrato `#[derive(ToSchema)]`.
- La capa `api` **no tiene reglas de negocio**: valida formato, llama al servicio y traduce.

Registro (cuatro sitios, todos en `crates/api/`):

1. `Cargo.toml`: `<codigo>.workspace = true` en `[dependencies]`.
2. `src/lib.rs`: `pub mod <codigo>;`.
3. `src/rutas.rs`: montar solo si está activo:
   ```rust
   if estado.modulo_activo(::<codigo>::CODIGO) {
       v1 = v1.nest("/<codigo>", crate::<codigo>::rutas());
   }
   ```
4. `src/openapi.rs`: añadir cada manejador en `paths(...)`, el `use crate::<codigo>;` y la
   etiqueta en `tags(...)` con «(propuesta, ADR-0010)».

Después, desde `backend/`, regenera el contrato:

```text
cargo run -p servidor -- openapi > openapi/openapi.json
```

CI falla si `openapi.json` no está al día.

## 11. Pruebas

- **Unitarias** en `dominio.rs` y en `lib.rs` (`#[cfg(test)] mod pruebas`): reglas puras y la
  prueba de registro del módulo.
- **Con BD real** en `modulos/<codigo>/tests/bd_real.rs`: migra dos veces (las migraciones deben
  ser repetibles), comprueba que están todas las tablas `<codigo>_*`, y que los permisos y las
  concesiones sembrados coinciden con `lib.rs` y `catalogo.rs`. Copia
  `modulos/terceros/tests/bd_real.rs`.
- **De rutas**, si hay API, en `crates/api/tests/<codigo>_real.rs`: de principio a fin con
  `tower::ServiceExt::oneshot`, con al menos un caso que funciona, un **403 sin permiso**, un 401
  sin sesión, un 422 de validación y un 404. Copia `crates/api/tests/terceros_real.rs`. Si el
  módulo pasa a ser dependencia de las pruebas de `api`, añádelo a `[dev-dependencies]` de
  `crates/api/Cargo.toml`.
- Datos **siempre ficticios** (RF-06), con correos `prueba-…@….example`. Cada prueba borra al
  empezar y al terminar lo que crea.
- Las pruebas de BD solo corren si existe `AMASON_BD_URL_PRUEBAS`, y **sin ella pasan en verde sin
  hacer nada**. Pásala en la misma orden y usa una base de datos de pruebas, nunca la buena:

  ```text
  AMASON_BD_URL_PRUEBAS=mysql://usuario:clave@127.0.0.1:3306/amason_pruebas cargo test --workspace
  ```

  Si no tienes MariaDB, CI la tiene: la PR se comprueba igual. Dilo en la PR («pruebas de BD
  comprobadas solo en CI»).
- Si una prueba de BD falla a medias puede dejar usuarios `prueba-%`; bórralos a mano antes de
  repetir.

## 12. Frontend (opcional)

Solo si la PR incluye pantalla. La app es Angular (`frontend/`, ver `frontend/README.md` y
`frontend/docs/INTEGRACION.md`); revisan juanjito05 y maariaaledesmaa.

- Una carpeta por funcionalidad en `src/app/features/<funcionalidad>/` (página, servicio y sus
  pruebas `*.spec.ts`).
- Ruta en `src/app/app.routes.ts` con `canActivate: [authGuard, permissionGuard]` y
  `data: { permission: '<codigo>.<dato>_ver' }`, cargada con `loadComponent`.
- Opción del menú en `src/app/core/auth/app-modules.ts` con su `backendModule: '<codigo>'`: si el
  servidor no tiene el módulo activo, el menú lo marca como pendiente.
- Los permisos del frontend se generan con `npm run permisos` desde la matriz; no se editan a mano.
- Los tipos salen del contrato `backend/openapi/openapi.json`. Interfaz ligera (RNF-03), tablas
  con filtros tipo hoja de cálculo (RNF-01). La interfaz solo oculta; quien protege es el servidor.
- `npm test` y `npm run build` en verde.

## 13. Git, PR y fusión

- **Nunca** se empuja a `main` (no tiene protección técnica; hay un aviso automático). Todo entra
  por PR, y **solo DeiwiX fusiona**, por *squash*.
- Rama corta desde `main` actualizado: `feature/HU-xx-descripcion` (si no hay historia,
  `feature/<codigo>-descripcion`).
- Commits y PR **en español**, citando los IDs de requisitos. Ejemplo de título:
  `catalogo: fichas de productos con precio e IVA (RF-xx, PI-xx)`.
- La PR usa la plantilla del repositorio (`.github/pull_request_template.md`): qué cambia,
  requisitos (y qué queda provisional y por qué PI), cómo probarlo y la lista de comprobaciones
  marcada.
- Pide revisión a **DeiwiX** y, según lo que toques: API → carlosroblescsanjosemlg-bit;
  migraciones → kennethdavidlopezg-dotcom y Pabloovm13; frontend → juanjito05 y maariaaledesmaa
  (ver `.github/CODEOWNERS`; GitHub no las pide solo, hay que pedirlas a mano).
- Nada de secretos: `AMASON_BD_URL` y demás credenciales solo en `.env` locales, nunca en el
  repositorio, en issues ni en la PR.
- Actualiza el `backend/README.md` (estado de los módulos y el `AMASON_MODULOS` de ejemplo) si tu
  módulo pasa a tener casos de uso.

## 14. Trabajar en paralelo sin pisarse

Si varias personas crean módulos a la vez, todas tocan estos ficheros comunes, y es normal que
haya conflictos al fusionar. Se resuelven así:

| Fichero | Qué añade cada módulo | Cómo resolver el conflicto |
|---|---|---|
| `backend/Cargo.toml` | Una línea antes de `# xtask:modulos` | Quedarse con **las dos** líneas |
| `backend/crates/servidor/Cargo.toml` y `src/main.rs` | Una línea antes de la marca | Quedarse con las dos |
| `backend/crates/api/Cargo.toml`, `src/lib.rs`, `src/rutas.rs`, `src/openapi.rs` | Sus líneas | Quedarse con las de los dos módulos |
| `backend/Cargo.lock` | Entradas del crate nuevo | No editar a mano: aceptar la de `main` y ejecutar `cargo build` |
| `backend/openapi/openapi.json` | Sus rutas | **No editar a mano**: aceptar la de `main` y regenerarlo |
| `backend/README.md` | Su párrafo | Quedarse con los dos |

Pasos cuando `main` ha avanzado mientras trabajabas:

```text
git fetch origin
git merge origin/main            # resuelve conflictos según la tabla
cargo build && cargo run -p servidor -- openapi > openapi/openapi.json
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
git push
```

Y para evitarlos en lo posible:

- Un módulo por persona, avisando antes a DeiwiX.
- PR pequeñas y que se fusionen pronto; mejor tres PR de un día que una de una semana.
- No cambies código de otro módulo salvo para añadir una función a su interfaz pública, y dilo en
  la PR.
- No reformatees ni reordenes ficheros ajenos.

## 15. Lista de comprobación final

Claude debe revisar cada punto antes de abrir la PR y decir en ella cuáles no aplican.

- [ ] Leídos los requisitos que afectan; los IDs activos están citados en `lib.rs`, commits y PR.
- [ ] Avisado de cualquier contradicción, PI abierto o propuesta no aprobada; lo provisional está
      marcado como **PROVISIONAL** con su PI.
- [ ] Módulo creado con `cargo xtask nuevo-modulo`; marcas `xtask:modulos` intactas.
- [ ] Dependencias del crate con `.workspace = true`; ninguna dependencia externa nueva sin
      justificar (RNF-03).
- [ ] Tablas copiadas fielmente de `docs/bd/modelo/sql`; migraciones con número único; ninguna
      migración ya fusionada modificada.
- [ ] Permisos iguales en `lib.rs`, `catalogo.rs` y la migración de datos, y sacados de la matriz
      aprobada.
- [ ] El módulo no usa HTTP, no lee tablas de otros módulos y no tiene SQL fuera de
      `repositorio.rs`.
- [ ] Cada caso de uso: permiso (denegado por defecto), validación, transacción, auditoría
      (también de los intentos denegados que modifican).
- [ ] Rutas según ADR-0010, montadas solo si el módulo está activo, en `openapi.rs` y con
      `openapi.json` regenerado.
- [ ] Pruebas: registro del módulo, BD real (migra dos veces, permisos y concesiones) y, si hay
      rutas, éxito, 401, 403, 404 y 422.
- [ ] `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` y
      `cargo test --workspace` en verde (con `AMASON_BD_URL_PRUEBAS` si hay BD).
- [ ] Datos ficticios; ningún secreto en el código, los commits ni la PR.
- [ ] Rama `feature/…` desde `main` actualizado; PR en español con la plantilla, revisión pedida a
      DeiwiX; **sin fusionar**.

## 16. Errores frecuentes

| Síntoma | Causa | Solución |
|---|---|---|
| El servidor no arranca: «dependencia no activa» | Falta activar un módulo del que depende | `AMASON_MODULOS=ident,docs,terceros,<codigo>` con todas sus dependencias |
| `xtask: falta la marca «xtask:modulos»` | Alguien borró la marca | Restaurarla desde `main` |
| CI falla en «Contrato OpenAPI al día» | No se regeneró `openapi.json` | `cargo run -p servidor -- openapi > openapi/openapi.json` |
| Las pruebas de BD tardan 0,00 s | No se pasó `AMASON_BD_URL_PRUEBAS` en la misma orden | Ponerla delante de `cargo test` |
| «ya existe un superadministrador» en pruebas | Una prueba anterior dejó usuarios `prueba-%` | Borrarlos en la BD de pruebas |
| Error de migración por versión repetida | Dos migraciones con el mismo número | Renombrar la tuya (si aún no está en `main`) |
| La prueba de concesiones falla | Permiso distinto entre `lib.rs`, `catalogo.rs` y la migración | Dejar los tres iguales a la matriz |
| Clippy falla con `-D warnings` | Avisos tratados como errores | Corregirlos; no se desactivan lints sin justificarlo |
