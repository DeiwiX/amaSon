# Informe de pruebas · Lo que faltaba según la hoja del cliente (21 dic 2026)

**Actividad:** implementar las cinco faltas de la hoja del cliente y probarlas con un bloque breve de
pruebas. Este informe es solo de esta actividad: qué se probó, qué errores salieron y cómo quedaron.
**Rama:** `claude/project-thread-bd7h69` (desde `main` 0669633, con `main` 6846905 integrado al final) · **Requisitos:** v0.4.

| Falta de la hoja | Qué se ha hecho | Requisitos |
|---|---|---|
| 1. Servicios numerados por base y tipo de vehículo | Vehículo con `tipo` (furgoneta o monovolumen) y `base` (por defecto MLG). Cada ruta de reparto es un servicio con número correlativo por base y tipo: `MLG-F-000001`, `MLG-M-000001`. Se reserva en la misma transacción que crea la ruta y las rutas antiguas se numeran al migrar | PI-24 (ampliado), RF-35, RF-38, RF-44 |
| 2. Contadores en la ficha del punto | `contadores` con servicios, entregados y recogidos en la ficha del punto y en «Mi punto» | RF-58, RF-64 |
| 3. FTP: con escritura se borraban archivos de otros | Con «escribir» solo se manda a la papelera lo que subió uno mismo; lo ajeno pide «gestionar». La misma regla vale por SFTP (`rm`) porque usa la misma función | RF-149, RF-141, RNF-05 |
| 4. Entrega fallida sin foto ni aviso a Flota | Foto del justificante (JPEG, PNG o WebP, hasta 5 MB) guardada en la gestión documental; aviso en la campana y correo en el buzón interno de Flota | RF-136, RF-52, RNF-08 |
| 5. Auditoría sin exportar | `GET /ident/auditoria/exportar?formato=csv\|pdf` con los mismos filtros; la descarga queda auditada; botones en la pantalla | RF-106, RNF-13 |

## 1. Qué se ha probado

| Bloque | Dónde | Resultado |
|---|---|---|
| Backend completo (`cargo test --workspace`, MariaDB local) | `backend/` | **775 de 775** correctas; tras integrar `main`, 494 de 495 en los módulos que cambian (la que falla es E-10, ajena a esta actividad, y pasa al repetirla) |
| Formato y lint (`cargo fmt --check`, `cargo clippy -D warnings`) | `backend/` | Limpios |
| Contrato OpenAPI regenerado y pruebas de contrato (ADR-0010) | `backend/openapi/openapi.json` | Correctas |
| Frontend (`ng test`) | `frontend/` | **405 de 405** correctas (8 nuevas); **427 de 427** tras integrar `main` |
| Compilación de producción (`npm run build`) | `frontend/` | Correcta |
| **Bloque E2E de la hoja**, HOJ-01 a HOJ-06, contra un servidor de pruebas con los 16 módulos | `pruebas/e2e/escenarios/s13_hoja_cliente.py` | **24 de 24** (6 de la hoja y 18 de los que dependen) |
| Esquema del modelo de datos cargado en MariaDB | `docs/bd/modelo/sql/esquema_completo.sql` | Carga sin errores |
| PDF de la auditoría abierto y mirado a mano | — | Una página A4 apaisada, legible, denegados en negrita |

Los escenarios E2E se lanzan solos con `--solo "HOJ-*"` (ver [`../e2e/README.md`](../e2e/README.md)):

| ID | Qué comprueba |
|---|---|
| HOJ-01 | Alta y cambio de un vehículo con tipo y base; un tipo inventado da 422 |
| HOJ-02 | Cada ruta planificada tiene `codigo_servicio` con el formato `BASE-T-NNNNNN`, sin repetir, y coincide con la base y el tipo de su vehículo |
| HOJ-03 | La ficha del punto (administración) y «Mi punto» (comercio) traen los tres contadores y son coherentes |
| HOJ-04 | Un jefe con «escribir» no puede borrar el documento de otro (403, queda en la auditoría), sí el suyo; con «gestionar», sí el ajeno |
| HOJ-05 | Una foto GIF se rechaza (422); la entrega fallida con foto deja aviso `reparto.entrega_fallida` en la campana de Flota y un correo en su buzón con el servicio y la foto |
| HOJ-06 | Exportar a CSV y PDF; un formato inventado da 422; sin permiso, 403; la descarga queda en la auditoría |

## 2. Errores encontrados

| N.º | Error | Cómo salió | Gravedad | Estado |
|---|---|---|---|---|
| E-01 | **El correo de la entrega fallida llegaba al buzón equivocado** (al del repartidor). `notif::interfaz::avisar_a_quien_puede` devuelve los **ids de los avisos** creados, no los de los usuarios, y se usaban como si fueran usuarios. El comentario de `reparto::servicio::avisar_a_logistica` también lo decía mal | HOJ-05 falló: «no ha llegado el correo de la entrega fallida» | Alta: correo a quien no debía | **Corregido**: los destinatarios salen de `ident::interfaz::usuarios_con_permiso` y el comentario está arreglado. HOJ-05 en verde |
| E-02 | **Versión de migración repetida**: la primera numeración (20261221110000) ya la usaba `nucleo`, y sqlx paraba con «previously applied but has been modified» | Al arrancar las pruebas de BD | Alta: el servidor no arrancaría | **Corregido**: migraciones renumeradas a 20261221130000–130300 |
| E-03 | La exportación aceptaba `pagina` y `tam`, y las pruebas de contrato la tomaban por un listado paginado (ADR-0010) | `api_contrato_casos_real` y `qa_contrato_real` | Media | **Corregido**: la exportación tiene su propia consulta, sin páginas |
| E-04 | Contrato OpenAPI desfasado tras los cambios | `api_contrato_casos_real` | Media | **Corregido**: regenerado |
| E-05 | La prueba de tablas de `reparto` no conocía `reparto_contador_servicio` | `reparto/tests/bd_real.rs` | Baja | **Corregido** |
| E-06 | `clippy` rechazaba `registrar_intento` por tener 8 argumentos | `cargo clippy -D warnings` | Baja | **Corregido** con `allow`, como ya hacía `intento_del_actor` |
| E-07 | La prueba nueva del CSV miraba el BOM con `Blob.text()`, que lo quita al leer | `ng test` | Baja (de la prueba, no del código) | **Corregido**: se mira en bytes |
| E-08 | **Del entorno de pruebas, no del código:** al recrear la BD de pruebas, los ficheros de documentos de ejecuciones anteriores siguen en `backend/crates/api/datos/documentos`. Los ids nuevos chocan con ellos y el servidor responde 500 («ya existe en el almacén el fichero…»); la prueba que falla deja la BD sucia y arrastra a las siguientes (hasta 91 fallos en una pasada) | Batería completa del backend tras recrear la BD | Media: confunde, parecen fallos del código | **Sorteado**: borrar esa carpeta a la vez que la BD. Propuesta: que las pruebas usen una carpeta temporal por ejecución |
| E-10 | **Prueba frágil que ya estaba:** `p11_el_jefe_solo_ve_la_auditoria_de_su_departamento` filtra solo por `entidad_id` y falla cuando el id de la sesión del jefe coincide con el del usuario de Compras (en una BD recién creada los ids van a la par) | Pruebas tras integrar `main` | Baja: no es un fallo del programa | **Sin tocar**: pasa al repetirla (32 de 32). Arreglo propuesto: filtrar también por `entidad` |
| E-09 | **De la batería E2E:** con la sesión única encendida (RF-151, `ident.sesion_unica`) la batería falla en IDE-01 con 409, porque vuelve a entrar con cada perfil | Primera pasada del bloque E2E | Baja | **Documentado** en `pruebas/e2e/README.md`: apagarla en la BD de pruebas |

## 3. Lo que no cubre este bloque

- **Contadores con datos:** la batería no manda ningún envío a un punto, así que HOJ-03 los ve a 0;
  comprueba la forma y la coherencia, no la cuenta con envíos reales. En el simulado del frontend sí
  hay datos.
- **`rm` por SFTP:** usa la misma función que la API (`puede_borrar_de_otro`), pero no se ha lanzado
  por SFTP en este bloque.
- **Reducir la foto en el navegador:** el entorno de pruebas (jsdom) no dibuja en un lienzo; se
  prueba el camino sin reducir y el cálculo de medidas, no el JPEG que sale.
- **Capturas del manual:** las fichas están al día en texto; faltan capturas nuevas de los campos y
  botones.

## 4. Decisiones que conviene confirmar

- **Formato del número:** `MLG-F-000001`, con 6 cifras (en la tarjeta salía `MLG-F-0001`). Con 10
  furgonetas al día, 4 cifras se acabarían en menos de 3 años.
- **Quién es «Flota»:** no hay departamento de Flota; recibe el aviso quien tiene
  `flota.vehiculos_modificar` en Logística **[PROPUESTA]**. El correo va solo por el buzón interno.
- **Base:** hoy hay una sola sede (MLG); si un punto actúa como base, se escribe su código en el
  vehículo.
