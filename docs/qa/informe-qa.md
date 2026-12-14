# Informe de QA · 14 dic 2026

Resumen para retomar el trabajo y prompt con lo pendiente: [`contexto-y-pendiente.md`](contexto-y-pendiente.md).

Revisión de calidad de lo que hay en `main` a 14 dic 2026 (commit `802f1e5`), con la batería de
pruebas que la acompaña. Requisitos de referencia: [`requisitos.md`](../requisitos/requisitos.md)
v0.4, [ADR-0009](../adr/0009-autenticacion-y-sesiones.md),
[ADR-0010](../adr/0010-convenciones-api.md) y [ADR-0011](../adr/0011-modelo-de-permisos.md).

## 1. Resumen

- **Control de acceso: sin defectos.** El servidor aplica la matriz aprobada (PI-67) en todas las
  rutas, para los 11 perfiles. También cumple el efecto inmediato de los cambios (P-21), los roles
  vencidos (P-19), los límites del administrador (P-07), las altas de los jefes (P-12) y el
  aislamiento entre buzones.
- **Sesiones y contraseñas: sin defectos** en los casos límite de ADR-0009.
- **4 defectos abiertos**, todos de protección frente a abuso: falta el límite de peticiones en el
  inicio de sesión y en la ruta pública de correo, la ruta pública revela qué correos son de
  trabajadores y faltan cabeceras de seguridad. Cada uno tiene una prueba que lo demuestra.
- **2 riesgos sin prueba automática:** la dependencia de Google Fonts en el frontend y la falta de
  CI para el frontend.

## 2. Qué se hizo

1. **Análisis.** Lectura de los requisitos (§4, §5, §6, §8.1, §9 y §10), de los ADR 0009 a 0011,
   de la matriz de permisos y del contrato `openapi.json`. Inventario y ejecución de las pruebas
   existentes.
2. **Comprobaciones de coherencia.**
   - `openapi.json` está al día con el código.
   - `matriz-permisos.ts` está al día con el CSV.
   - Las concesiones sembradas en BD coinciden con la matriz en los cinco módulos que existen.
   - El backend simulado no entra en la compilación de producción.
3. **Pruebas exploratorias** contra el servidor arrancado: inicio de sesión, bloqueo y ruta
   pública de correo.
4. **Pruebas nuevas** en `backend/crates/api/tests/`. Siguen el patrón `*_real.rs`: solo se
   ejecutan con `AMASON_BD_URL_PRUEBAS`, usan datos ficticios con el prefijo `prueba-qa-<tema>-` y
   los borran al terminar.

| Fichero | Qué comprueba | Requisitos |
|---|---|---|
| `qa_comun/mod.rs` | Utilidades compartidas: montar la API con todos los módulos, altas, sesiones y lectura del contrato | — |
| `qa_permisos_real.rs` | (1) La BD coincide con la matriz, permiso a permiso y rol a rol. (2) Toda ruta protegida responde 401 sin sesión y en formato de problema. (3) Para los 11 perfiles en cada listado del contrato: con el permiso entra y sin él recibe 403. (4) Las altas sin permiso dan 403. (5) Nadie lee ni toca el correo de otro buzón (404). (6) Retirar un rol surte efecto al instante. (7) Un rol vencido no da permisos. (8) Límites del administrador. (9) Altas de los jefes | RNF-05, RF-14, RF-16, RN-17, P-07, P-12, P-19, P-21 |
| `qa_sesiones_real.rs` | Contraseña inicial obligatoria. Política de 10 a 128 caracteres, distinta del correo, con Unicode. Cambiar la contraseña cierra las demás sesiones. Tokens manipulados. Cierre de sesión. Rotación del token y revocación si se reutiliza. Una sesión web no se renueva. Bloqueo sin revelar si la cuenta existe. La baja cierra las sesiones | RF-94, RNF-05, PI-68, PI-69, ADR-0009 |
| `qa_correo_entrada_real.rs` | Validaciones de la ruta pública. Cuerpos mal formados (4xx, nunca 500). Unicode, HTML y SQL guardados como texto. Una sola solicitud por remitente, también con mayúsculas. Un no registrado no llega al buzón | RF-95, RF-96, RF-98, RN-20 |
| `qa_defectos_real.rs` | Los 4 defectos abiertos, marcados con `#[ignore]` (ver §4) | ver §4 |

## 3. Resultados

| Comprobación | Resultado |
|---|---|
| `cargo fmt --check` y `cargo clippy -D warnings` | Pasan |
| `cargo test --workspace` con BD de pruebas | 90 pasan, 0 fallan, 4 ignoradas (los defectos) |
| `cargo test -p api --test qa_defectos_real -- --ignored` | 4 fallan, como se espera mientras los defectos sigan abiertos |
| `npm test` (frontend) | 36 pasan, en 9 ficheros |
| `npm run build` (frontend) | Compila, salvo sin acceso a internet (QA-05) |

Entorno: MariaDB 10.11 local (en CI se usa `mariadb:lts`), Rust estable y Node 22.

## 4. Defectos

| ID | Gravedad | Defecto | Requisito | Prueba |
|---|---|---|---|---|
| QA-01 | Alta | **Corregido:** límite de peticiones por IP en el inicio de sesión, 429 con `Retry-After` (`crates/api/src/limite.rs`; la prueba ya no lleva `#[ignore]`). Era: el inicio de sesión no tenía límite de peticiones: 50 intentos seguidos no daban ningún 429. El bloqueo por cuenta no frena probar muchas cuentas y deja bloquear la de cualquiera con 5 intentos. | ADR-0009, RNF-05 | `qa01_limita_los_intentos_de_inicio_de_sesion` |
| QA-02 | Media-Alta | **Corregido** el límite: `POST /api/v1/correo/entrada` limita las peticiones por IP, 429 con `Retry-After` (`crates/api/src/limite.rs`; la prueba ya no lleva `#[ignore]`). El filtro de spam (RF-99) llegó con la PR 47. Era: la ruta pública no tenía límite: 50 remitentes seguidos abrían 50 solicitudes. | RF-98, RF-99 | `qa02_limita_la_entrada_publica_de_correo` |
| QA-03 | Media | **Corregido:** la ruta pública responde 202 también cuando el remitente es un trabajador; el correo se descarta y queda apuntado en la auditoría (la prueba ya no lleva `#[ignore]`). Era: la ruta pública revelaba qué correos son de trabajadores: con el correo de un trabajador como remitente respondía 422 («esa dirección es de un trabajador de amaSón»); con cualquier otro, 202. | ADR-0009 («la respuesta no revela si el correo existe»), RNF-05 | `qa03_la_entrada_no_revela_si_un_correo_es_de_un_trabajador` |
| QA-04 | Baja | Ninguna respuesta lleva `X-Content-Type-Options: nosniff` ni protección contra el enmarcado (`X-Frame-Options` o `frame-ancestors`). | RNF-05 | `qa04_las_respuestas_llevan_cabeceras_de_seguridad` |
| QA-05 | Media | `frontend/src/index.html` carga la fuente Inter desde Google Fonts. Sin red, `npm run build` falla al incrustarla, y en uso cada visita envía la IP del usuario a Google. Propuesta: servir la fuente desde el propio proyecto. | RNF-03, RNF-07 | Sin prueba automática: se reproduce con `npm run build` sin acceso a internet |

**Cómo reproducirlos:** con `AMASON_BD_URL_PRUEBAS` definida, desde `backend/`, ejecuta
`cargo test -p api --test qa_defectos_real -- --ignored`. Al corregir un defecto, quita su
`#[ignore]` en la misma PR para que la prueba quede como regresión.

## 5. Observaciones (no son defectos)

- **`/api/v1/modulos` sigue siendo pública.** El código dice «en la fase 1 esta ruta exigirá
  sesión iniciada», y la fase 1 está terminada. Hay que decidir si se cierra.
- **Un correo de fuera a una dirección que no existe responde 202 y abre una solicitud.** Así no
  revela qué direcciones existen, lo cual es coherente con QA-03. Hay que confirmar con el Product
  Owner que es lo deseado (RF-98).
- **`DELETE /api/v1/ident/sesion` sin sesión devuelve 204.** Es intencionado y está documentado:
  cerrar sesión no falla si ya estaba cerrada.
- **El frontend no tiene CI.** Solo `backend.yml` ejecuta pruebas. Se recomienda un flujo con
  `npm test` y `npm run build`.
- **Protección CSRF.** ADR-0009 pide «protección CSRF». Hoy se apoya en `SameSite=Strict`, cuerpos
  solo JSON y sin CORS, sin token anti-CSRF. Es razonable, pero conviene recogerlo en el ADR.

## 6. Qué falta por cubrir

- **Contrato de la API (ADR-0010):** validar cada respuesta contra su esquema de `openapi.json`,
  la paginación en sus límites (`tam` igual a 0, 201 o negativo) y los filtros con `%`, `_` y `'`.
- **Integridad (RNF-08, RNF-13):** migraciones repetidas, baja y reactivación sin pérdida de
  datos, y que la auditoría no se pueda alterar desde la API.
- **Frontend (RNF-01, RNF-05):** páginas de acceso, cambio de contraseña, usuarios y panel;
  ocultación según permisos; manejo de 401, 403 y 422.
- **Rendimiento (RNF-03, RNF-04):** RNF-03 y RNF-04 no tienen criterios medibles (el §5 lo deja
  pendiente), así que solo se podrá medir y señalar, sin dar nada por aprobado o suspendido.
- **Fuera de alcance:**
  - `docs` y `puntos`, porque aún no tienen rutas.
  - Los módulos que aún no existen.
  - El seguimiento por número de pedido, porque es simulado.
  - Los datos sensibles de RR. HH., DNI y firma, pendientes de validación legal (PI-112).
  - Android y Tauri.

## 7. Recomendaciones, por prioridad

1. Añadir un límite de peticiones en el inicio de sesión y en `POST /correo/entrada` (QA-01 y
   QA-02), por ejemplo una capa de `tower` por IP. Hay que justificar la dependencia en la PR
   (RNF-03).
2. Responder igual en la ruta pública cuando el remitente es un trabajador (QA-03).
3. Añadir las cabeceras de seguridad con `tower-http`, que ya es dependencia (QA-04).
4. Servir la fuente Inter desde el proyecto (QA-05) y añadir CI al frontend.
5. Seguir con los puntos de §6.
