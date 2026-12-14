# Backend de amaSón

Servidor del ERP: un monolito modular en Rust (Axum + sqlx) sobre MariaDB. Las decisiones están en
[`docs/adr/`](../docs/adr/README.md) y los requisitos en
[`docs/requisitos/requisitos.md`](../docs/requisitos/requisitos.md).

Estado: **fase 1 en curso**. Hay cimientos (fase 0) y el módulo `ident` (identidad y acceso) con
sus tablas y sus casos de uso: inicio, renovación y cierre de sesión, bloqueo por intentos, alta,
listado, modificación, baja, reactivación y eliminación definitiva de usuarios, asignación de
roles con fecha de fin, creación de roles, concesión y retirada de permisos, contraseñas, permisos
por rol y departamento (ADR-0011), consulta de la auditoría por departamento y parámetros del
sistema (`nucleo::parametros`), todo con auditoría. Sus rutas HTTP
(`/api/v1/ident/...`, en `crates/api/src/ident.rs` y `crates/api/src/ident/`) son una propuesta pendiente de acordar con API y
frontend (ADR-0010); el contrato está en `openapi/openapi.json`. Las tablas salen del modelo de datos
de referencia ([`docs/bd/modelo`](../docs/bd/modelo)): el esquema se cambia primero allí y después
se añade una migración.

Los módulos `docs` (gestión documental) y `terceros` (clientes, proveedores y solicitudes de
colaboración) tienen ya sus tablas y sus permisos, con las concesiones de la matriz aprobada;
`terceros` tiene ya las fichas de clientes y de proveedores (alta, consulta, modificación, baja y
reactivación, en `/api/v1/terceros/clientes` y `/api/v1/terceros/proveedores`); el resto de casos de uso está por hacer. Se activan con `AMASON_MODULOS=ident,docs,terceros`.

El módulo `correo` (correo corporativo y mensajería interna, RF-95 y RF-100) da a cada trabajador
su buzón: enviar a otros trabajadores y a colaboradores validados, carpetas de entrada, enviados y
papelera, leído, destacado y conversaciones, en `/api/v1/correo/...`. El correo es simulado
(PI-86): no sale nada del sistema. Depende de `puntos` (puntos de recogida), que de momento solo
tiene sus tablas y permisos. El correo de fuera entra por la ruta pública
`POST /api/v1/correo/entrada`: el de un colaborador validado se entrega y el de un remitente no
registrado abre una solicitud de colaboración (RF-98), que administración y los jefes consultan,
responden, aceptan o rechazan en `/api/v1/terceros/solicitudes`. Faltan los buzones de
departamento, los adjuntos, las reglas contra el spam y el límite de peticiones de la ruta
pública. Se activan con
`AMASON_MODULOS=ident,docs,terceros,puntos,correo`.

El módulo `notif` (avisos del propio ERP, PI-77) guarda los avisos que le dejan otros módulos con
`notif::interfaz` (a un usuario, a una dirección de quien no tiene cuenta o a quien tenga un
permiso sobre un departamento) dentro de su propia transacción, y cada usuario consulta, marca
como leídos y confirma los suyos en `/api/v1/notif/avisos` (permiso `notif.mis_avisos_ver`). Los
críticos que piden confirmación (cancelaciones y cambios de ruta, RF-55 y PI-107) no se marcan
con «leer todos» y su confirmación queda en la auditoría. Provisional: el tiempo real (RNF-12) se
consigue preguntando por `/api/v1/notif/avisos/resumen`, el correo a externos es simulado (PI-86)
y el módulo que avisa pasa los textos ya resueltos hasta que haya contenidos en la BD (RF-139).
Solo depende de `ident`: `AMASON_MODULOS=ident,notif`.

## Estructura

| Ruta | Qué es |
|------|--------|
| `crates/nucleo` | Configuración, errores, BD y migraciones, contrato y registro de módulos, permisos, eventos e importes |
| `crates/api` | Capa HTTP: rutas `/api/v1`, errores RFC 9457 y contrato OpenAPI |
| `crates/servidor` | Binario `amason` |
| `modulos/<codigo>` | Un crate por módulo funcional, todos con la misma estructura |
| `xtask` | Tareas de desarrollo: `cargo xtask nuevo-modulo` |
| `openapi/openapi.json` | Contrato generado; CI comprueba que está al día |

## Puesta en marcha

Necesitas Rust estable ([rustup](https://rustup.rs)) y, para los servicios auxiliares, Docker.

1. Copia `despliegue/.env.example` a `despliegue/.env` y a `backend/.env`, y rellena
   `AMASON_BD_URL` con los datos de la MariaDB. **No subas `.env` al repositorio.**
2. Servicios auxiliares (correo simulado y almacenamiento de documentos):
   `docker compose -f ../despliegue/docker-compose.yml --env-file ../despliegue/.env up -d`.
   Añade `--profile bd` si quieres una MariaDB local en lugar de la proporcionada.
3. Desde `backend/`:

| Orden | Qué hace |
|-------|----------|
| `cargo run -p servidor` | Arranca el servidor en `AMASON_DIRECCION` (por defecto `127.0.0.1:8080`) |
| `cargo run -p servidor -- migrar` | Aplica las migraciones pendientes y termina |
| `cargo run -p servidor -- openapi > openapi/openapi.json` | Regenera el contrato |
| `cargo run -p servidor -- alta-superadmin <correo> "<Nombre>"` | Crea el primer superadministrador; pide la contraseña por la entrada estándar |
| `cargo test --workspace` | Pruebas |
| `cargo fmt --all` y `cargo clippy --workspace --all-targets -- -D warnings` | Formato y lint, como en CI |

Comprueba que funciona con `curl http://127.0.0.1:8080/api/v1/salud`.

Las pruebas de integración con BD real solo se ejecutan si defines `AMASON_BD_URL_PRUEBAS`. Usa una
base de datos de pruebas, nunca la proporcionada.

Las pruebas de QA (`crates/api/tests/qa_*_real.rs`) recorren la API con todos los módulos: permisos
frente a la matriz aprobada, sesiones y la ruta pública de correo. Las de
`qa_defectos_real.rs` demuestran defectos abiertos y llevan `#[ignore]` para no romper CI; se
ejecutan con `cargo test -p api --test qa_defectos_real -- --ignored`. Al corregir un defecto, quita
su `#[ignore]`. Detalle en [`docs/qa/informe-qa.md`](../docs/qa/informe-qa.md).

## Cómo añadir un módulo

Guía completa para el equipo (y para pedírselo a Claude, con plantilla de prompt):
[`docs/guia-modulos.md`](../docs/guia-modulos.md).

Todos los módulos tienen la misma estructura y se crean con una orden, desde `backend/`:

```text
cargo xtask nuevo-modulo <codigo> "<Nombre visible>" [prefijo_tablas]
```

Por ejemplo, `cargo xtask nuevo-modulo correo "Correo interno"` crea:

| Fichero | Contenido |
|---------|-----------|
| `modulos/correo/Cargo.toml` | Crate del módulo, con las versiones y lints del workspace |
| `modulos/correo/src/lib.rs` | Descriptor: código, versión, dependencias, permisos `correo.dato_accion` y migraciones |
| `modulos/correo/src/dominio.rs` | Tipos y reglas de negocio puras |
| `modulos/correo/src/servicio.rs` | Casos de uso (permisos, transacción, eventos) |
| `modulos/correo/src/repositorio.rs` | Único sitio con SQL del módulo |
| `modulos/correo/migraciones/LEEME.md` | Normas de las migraciones del módulo |

Además lo añade al workspace y lo registra en el servidor (líneas marcadas con `xtask:modulos`; no
borres esas marcas). El módulo queda compilado pero **inactivo**. Después:

1. Define en `lib.rs` sus permisos y de qué módulos depende. Los permisos se llaman
   `modulo.dato_accion` (ver, crear, modificar, dar_baja, eliminar y las acciones propias) y sus
   concesiones salen de la matriz de `docs/requisitos/permisos` (ADR-0011).
2. Añade sus migraciones (tablas con el prefijo del módulo, ficheros con fecha y hora).
3. Monta sus rutas en `crates/api/src/rutas.rs` solo si está activo.
4. Actívalo con `AMASON_MODULOS=<codigo>`, regenera el contrato y añade pruebas.

El código va en minúsculas ASCII, dígitos y guion bajo, y no puede coincidir con una dependencia
existente. Usa el mismo nombre que el módulo tiene en el modelo de datos (`ident`, `docs`,
`pedidos`…): código del módulo, prefijo de tablas y prefijo de permisos coinciden. Para cambiar la estructura común de los módulos se edita `xtask/src/plantilla.rs`.

Reglas: los módulos no saben nada de HTTP, no leen tablas de otros módulos y las reglas de negocio
van en `servicio`, nunca en `api`. Convenciones de nombres en [ADR-0006](../docs/adr/0006-codigo-en-espanol.md).
