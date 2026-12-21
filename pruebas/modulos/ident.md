# Catálogo de pruebas · Identidad, permisos y auditoría (`ident`)

**Responsable:** David · **Revisa:** Carlos · **Requisitos:** RF-11, RF-14, RF-16, RF-94, RF-106,
RNF-05, RNF-13, RN-16, RN-17, §8.1 (P-01 a P-23), ADR-0009, ADR-0011, ADR-0022

## Lo que ya hay

- Unitarias (31) en `contrasenas`, `bloqueo`, `permisos`, `tokens`, `cache`.
- `modulos/ident/tests/`: `bd_real`, `servicio_real`, `gestion_real`, `roles_real`,
  `auditoria_real`, `usuarios_parametros_real`.
- `crates/api/tests/`: `ident_real`, `cache_sesiones_real`, `qa_sesiones_real`, `qa_permisos_real`,
  `qa_seguridad_real` (QA-01 y QA-03 corregidos).

## Casos

Marca: **[P]** provisional (PI abierto), **(hay)** ya cubierto por una prueba existente.

### A. Dominio

| ID | Requisito | Caso |
|---|---|---|
| T-IDENT-A01 | ADR-0009 | La política de contraseñas rechaza las cortas, sin variedad y con espacios en los extremos (PR 97) (hay en parte) |
| T-IDENT-A02 | ADR-0009 | Argon2id: el mismo texto da huellas distintas y ambas se verifican (hay) |
| T-IDENT-A03 | ADR-0009 | Bloqueo: N fallos seguidos bloquean; un acierto antes de N reinicia la cuenta; el bloqueo caduca (hay) |
| T-IDENT-A04 | P-10 | Los permisos de varios roles en varios departamentos se suman |
| T-IDENT-A05 | P-10, P-19 | Un rol con fecha de fin vencida no da permisos |
| T-IDENT-A06 | P-02 | Un permiso «su departamento» no da acceso a datos de otro departamento |
| T-IDENT-A07 | P-03 | Jefe: consulta documentos de todos, modifica solo los del suyo salvo concesión del superadmin |
| T-IDENT-A08 | P-05 | Los permisos sensibles nunca se heredan por el acceso transversal de los jefes |
| T-IDENT-A09 | P-07 | El administrador no puede crear ni modificar superadministradores ni parámetros del sistema |
| T-IDENT-A10 | ADR-0022 | La caché de sesiones caduca y se invalida al cambiar permisos |

### B. Repositorio

| ID | Requisito | Caso |
|---|---|---|
| T-IDENT-B01 | RF-11 | Alta de usuario con correo único; un correo repetido (sin distinguir mayúsculas) da conflicto |
| T-IDENT-B02 | PI-98 | Baja lógica conserva el usuario; reactivar lo devuelve; eliminar definitivo solo si no tiene historial que lo impida |
| T-IDENT-B03 | RF-14 | Conceder y retirar un permiso a un rol en un departamento; no se duplica la concesión |
| T-IDENT-B04 | P-20 | Crear un rol nuevo, darlo de baja y reactivarlo; los roles del §8 no se pueden borrar |
| T-IDENT-B05 | — | Parámetros: lectura, cambio con tipo validado, valor por defecto si falta |
| T-IDENT-B06 | RF-106 | Auditoría: filtros por usuario, acción, recurso y fechas; paginación estable |

### C. Interfaz entre módulos

| ID | Requisito | Caso |
|---|---|---|
| T-IDENT-C01 | ADR-0011 | `interfaz` responde a «¿tiene X el permiso P en el departamento D?» igual que la API |
| T-IDENT-C02 | RF-94 | Otros módulos crean cuentas (comercio de `puntos`, cliente del portal) solo por la interfaz |
| T-IDENT-C03 | RF-106 | Otros módulos apuntan en la auditoría por la interfaz dentro de su transacción; si la transacción falla, no queda apunte |

### D. API

| ID | Requisito | Caso |
|---|---|---|
| T-IDENT-D01 | ADR-0009 | `POST /ident/sesion` bueno → token y permisos en `GET /ident/sesion` (hay) |
| T-IDENT-D02 | ADR-0009 | Contraseña mala y usuario inexistente dan la misma respuesta y el mismo tiempo aproximado |
| T-IDENT-D03 | PI-69 | Con contraseña inicial, todo lo que no sea cambiarla da 409 hasta cambiarla (hay) |
| T-IDENT-D04 | ADR-0009 | `renovar` alarga la sesión; un token caducado da 401 |
| T-IDENT-D05 | — | `DELETE /ident/sesion` cierra; repetirlo da 204 |
| T-IDENT-D06 | RF-11 | Usuarios: listar con filtros combinados (estado, departamento, rol, texto) y paginación |
| T-IDENT-D07 | RF-11 | Alta con datos inválidos → 422 con `campo` en castellano |
| T-IDENT-D08 | P-10 | Asignar y quitar roles a un usuario; asignar con fecha de fin |
| T-IDENT-D09 | — | `restablecer-contrasena` obliga a cambiarla en el siguiente acceso |
| T-IDENT-D10 | RF-14 | Roles: crear, cambiar, dar de baja, reactivar, listar y modificar sus permisos |
| T-IDENT-D11 | — | `GET /ident/departamentos` y `GET /ident/permisos` devuelven el catálogo de la matriz |
| T-IDENT-D12 | P-07 | `PATCH /ident/parametros/{clave}` con valor de tipo incorrecto → 422 |

### E. Permisos

| ID | Requisito | Caso |
|---|---|---|
| T-IDENT-E01 | P-12 | Un jefe da altas solo en su departamento y solo con roles de empleado |
| T-IDENT-E02 | P-12 | Un jefe no puede dar bajas (solo administración) |
| T-IDENT-E03 | P-04, RN-17 | Solo administrador y superadministrador conceden permisos; el jefe recibe 403 |
| T-IDENT-E04 | P-07 | El administrador recibe 403 al tocar un superadministrador o un parámetro del sistema |
| T-IDENT-E05 | P-11 | El jefe ve solo la auditoría de su departamento; un empleado no la ve |
| T-IDENT-E06 | P-21 | Retirar un permiso surte efecto en la petición siguiente del usuario afectado, sin volver a entrar |
| T-IDENT-E07 | P-21 | Dar de baja a un usuario invalida su sesión al instante |
| T-IDENT-E08 | RNF-05 | Matriz CSV ↔ BD ↔ rutas del contrato coinciden (hay, `qa_permisos_real`) |

### F. Auditoría e integridad

| ID | Requisito | Caso |
|---|---|---|
| T-IDENT-F01 | RF-106 | Inicio y cierre de sesión, intentos fallidos y bloqueo quedan en la auditoría |
| T-IDENT-F02 | RF-106 | Altas, bajas, cambios de rol y de permisos quedan con quién, cuándo, qué y antes/después |
| T-IDENT-F03 | RNF-13 | No hay ruta para modificar ni borrar la auditoría; un `PATCH`/`DELETE` da 405 |
| T-IDENT-F04 | RNF-13, PI-94 | [P] La retención de un año no borra apuntes más recientes (solo si hay tarea de purga) |
| T-IDENT-F05 | — | Pendiente de decidir (informe QA): apuntar apertura de fichas, intentos sin permiso y cierre de sesión |

### G. Avisos y tiempo real

No aplica salvo el aviso al usuario cuando le cambian los roles (si se decide).

### H. Frontend (lo hace Juanjo, ver [frontend.md](frontend.md))

Acceso, cambio de contraseña, panel de usuarios, roles y permisos, auditoría.

## Pendiente de decidir

- Si `/api/v1/modulos` deja de ser pública (observación del informe de QA).
- Qué más se apunta en la auditoría (T-IDENT-F05).
