# Matriz de permisos

> **Estado: aprobada por el Product Owner el 13 dic 2026.** Desarrolla las reglas del §8.1 de los requisitos (P-01 a P-23) y cierra PI-67. Los cambios posteriores entran por PR, editando la fuente y regenerando.

> Se genera desde `fuente/matriz.py`; no editar a mano. La misma tabla, para abrir con Excel, está en `matriz-permisos.csv`.

## Cómo leerla

- Cada fila es un permiso (`modulo.dato_accion`). Sobre cada tipo de dato se distinguen cinco acciones: ver, crear, modificar, dar de baja y eliminar (P-01), más las acciones propias de cada módulo.
- **Todos**: vale para datos de cualquier departamento. **Su dpto.**: solo para datos del departamento en el que la persona tiene el rol (P-02). **Solo CONT y VENT**: solo quien tiene el rol en uno de esos departamentos. **Sus pedidos**: solo lo ligado a pedidos de su departamento. **Lo suyo**: solo sus propios datos (sus pedidos, sus rutas, su punto, su ficha). **—**: sin permiso.
- El **superadministrador** no aparece: lo puede todo (RF-11, P-07). El administrador no puede crear ni modificar superadministradores ni cambiar los parámetros del sistema.
- Lo que no figura está denegado. Los permisos se conceden y retiran a mano (RN-17) y solo los cambian el administrador y el superadministrador (P-04); un cambio surte efecto al instante (P-21).
- Una persona puede tener varios roles, cada uno en un departamento, y sus permisos se suman (P-10). No hay permisos sueltos por persona (P-06): una excepción se resuelve con otro rol o con un rol nuevo (P-20).
- **S** marca los permisos **sensibles** (P-05): no entran en el acceso transversal de los jefes, se conceden expresamente y cada uso queda en la auditoría.
- Departamentos: ADM administración (incluye recursos humanos, P-18), COMP compras, VENT ventas, CONT contabilidad, LOG logística, ALM almacén.

Total: 130 permisos en 16 módulos.

## Identidad y acceso (`ident`)

Departamento responsable de los datos: El del usuario (según su rol).

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `ident.usuarios_ver`<br>Consultar usuarios y sus perfiles |  | Todos | Todos | Su dpto. | — | — | — | — | — | — | — | — |
| `ident.usuarios_crear`<br>Dar de alta usuarios (PI-68) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `ident.usuarios_modificar`<br>Modificar datos de usuarios |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `ident.usuarios_dar_baja`<br>Dar de baja y reactivar usuarios (PI-98, P-13) |  | Todos | — | — | — | — | — | — | — | — | — | — |
| `ident.usuarios_eliminar`<br>Eliminar definitivamente usuarios (P-08) |  | Todos | — | — | — | — | — | — | — | — | — | — |
| `ident.contrasenas_restablecer`<br>Restablecer la contraseña de otro usuario (PI-69) | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `ident.roles_asignar`<br>Asignar y retirar roles a usuarios, con fecha de fin opcional (P-12, P-19) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `ident.roles_gestionar`<br>Crear, modificar y dar de baja roles que no son de sistema (P-20) |  | Todos | — | — | — | — | — | — | — | — | — | — |
| `ident.permisos_ver`<br>Consultar roles, departamentos y permisos |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `ident.permisos_gestionar`<br>Conceder y retirar permisos a roles y departamentos (RF-14, RN-17, P-04) | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `ident.auditoria_ver`<br>Consultar y exportar la auditoría (RF-106, PI-94, P-11) | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `ident.parametros_gestionar`<br>Cambiar los parámetros del sistema (P-07) | S | — | — | — | — | — | — | — | — | — | — | — |
| `ident.contenidos_gestionar`<br>Modificar los textos e imágenes de la aplicación, ver su historial y restaurarlos (RF-140, PI-115) |  | Todos | — | — | — | — | — | — | — | — | — | — |

- `ident.usuarios_crear`: El jefe solo da altas en su departamento. Los clientes del portal se registran ellos mismos (PI-68).
- `ident.usuarios_dar_baja`: El jefe lo solicita a administración (P-13).
- `ident.usuarios_eliminar`: Los jefes no: las bajas de usuario son de administración (P-13).
- `ident.roles_asignar`: El jefe solo asigna roles de empleado de su departamento (P-12).
- `ident.auditoria_ver`: Solo administración, aunque se conceda a otro rol (P-11 cambiada en la hoja del cliente, 21 dic 2026).
- `ident.parametros_gestionar`: Solo el superadministrador.
- `ident.contenidos_gestionar`: Administrador y superadministrador (PI-115, 14 dic 2026).

## Documentos (`docs`)

Departamento responsable de los datos: El propietario de la carpeta (P-16).

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `docs.documentos_ver`<br>Consultar y descargar carpetas y documentos (RF-16, RN-24) |  | Todos | Su dpto. | Todos | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | — | — | — |
| `docs.documentos_crear`<br>Crear carpetas y subir documentos |  | Todos | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | — | — | — |
| `docs.documentos_modificar`<br>Editar, renombrar, mover y versionar documentos (PI-92) |  | Todos | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | — | — | — |
| `docs.documentos_dar_baja`<br>Enviar a la papelera y restaurar durante una semana (PI-93) |  | Todos | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | — | — | — |
| `docs.documentos_eliminar`<br>Eliminar definitivamente o vaciar la papelera antes de plazo (P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `docs.mi_zona_usar`<br>Subir y consultar sus propios archivos en la parte pública de su zona de documentos (RF-150, RN-28) |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |

- `docs.documentos_ver`: Los jefes consultan los de todos los departamentos (P-03).
- `docs.documentos_modificar`: Un jefe modifica los de otro departamento solo si el superadministrador le da un rol en él (P-03).
- `docs.mi_zona_usar`: Ve solo lo que ha subido él; lo cambia o lo borra durante 30 minutos (RN-28).

## Notificaciones (`notif`)

Departamento responsable de los datos: —.

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `notif.mis_avisos_ver`<br>Consultar y marcar como leídos sus propios avisos (PI-77) |  | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo |

- `notif.mis_avisos_ver`: Cada usuario ve solo los suyos.

## Clientes, proveedores y solicitudes (`terceros`)

Departamento responsable de los datos: Clientes: Ventas · Proveedores: Compras · Solicitudes: Administración.

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `terceros.clientes_ver`<br>Consultar clientes (RF-17) |  | Todos | Todos | Todos | — | Su dpto. | Todos | Todos | — | — | — | — |
| `terceros.clientes_crear`<br>Crear clientes |  | Todos | Todos | Su dpto. | — | Su dpto. | — | — | — | — | — | — |
| `terceros.clientes_modificar`<br>Modificar clientes |  | Todos | Todos | Su dpto. | — | Su dpto. | — | — | — | — | — | — |
| `terceros.clientes_dar_baja`<br>Dar de baja y reactivar clientes (PI-98) |  | Todos | Todos | Su dpto. | — | Su dpto. | — | — | — | — | — | — |
| `terceros.clientes_eliminar`<br>Eliminar definitivamente clientes (PI-98, P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `terceros.clientes_condiciones_modificar`<br>Cambiar el periodo de facturación y el vencimiento de un cliente (PI-103, P-17) |  | Todos | — | Solo CONT y VENT | — | — | — | — | — | — | — | — |
| `terceros.proveedores_ver`<br>Consultar proveedores |  | Todos | Todos | Todos | Su dpto. | — | Todos | — | Todos | — | — | — |
| `terceros.proveedores_crear`<br>Crear proveedores |  | Todos | — | Su dpto. | Su dpto. | — | — | — | — | — | — | — |
| `terceros.proveedores_modificar`<br>Modificar proveedores |  | Todos | — | Su dpto. | Su dpto. | — | — | — | — | — | — | — |
| `terceros.proveedores_dar_baja`<br>Dar de baja y reactivar proveedores (PI-98) |  | Todos | — | Su dpto. | Su dpto. | — | — | — | — | — | — | — |
| `terceros.proveedores_eliminar`<br>Eliminar definitivamente proveedores (PI-98, P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `terceros.solicitudes_ver`<br>Consultar las solicitudes de colaboración, incluido el correo de remitentes no registrados (RF-98, RN-13, RN-21) |  | Todos | — | Todos | — | — | — | — | — | — | — | — |
| `terceros.solicitudes_resolver`<br>Responder al solicitante y aceptar o rechazar solicitudes de colaboración (RF-98, RN-13, PI-89) |  | Todos | — | Todos | — | — | — | — | — | — | — | — |

- `terceros.clientes_condiciones_modificar`: Solo los jefes de contabilidad y de ventas.
- `terceros.solicitudes_ver`: Solo administración y jefes: incluyen el correo de remitentes no registrados (RN-20; decisión del 13 dic 2026).
- `terceros.solicitudes_resolver`: PI-89: administración, jefes de departamento y superadministrador. Es la vía por la que los rangos superiores reciben el correo de remitentes no registrados (RN-20).

## Recursos humanos (`rrhh`)

Departamento responsable de los datos: El del empleado; lo gestiona administración (P-18). Provisional: RF-118 depende de PI-112 (validación legal).

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `rrhh.empleados_ver`<br>Consultar fichas de empleado, contratos y nóminas archivados (RF-118, PI-101) | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `rrhh.empleados_crear`<br>Crear fichas de empleado, contratos y nóminas archivados | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `rrhh.empleados_modificar`<br>Modificar fichas de empleado, contratos y nóminas archivados | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `rrhh.empleados_dar_baja`<br>Dar de baja y reactivar fichas de empleado, contratos y nóminas archivados (PI-98) | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `rrhh.empleados_eliminar`<br>Eliminar definitivamente fichas de empleado, contratos y nóminas archivados (PI-98, P-08) | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `rrhh.horarios_ver`<br>Consultar horarios y calendario de vacaciones |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `rrhh.horarios_gestionar`<br>Crear y cambiar horarios |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `rrhh.ausencias_ver`<br>Consultar ausencias y sus motivos | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `rrhh.ausencias_gestionar`<br>Registrar y aprobar vacaciones y ausencias | S | Todos | — | — | — | — | — | — | — | — | — | — |
| `rrhh.mi_ficha_ver`<br>Consultar su propia ficha, horario y vacaciones |  | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | — | — |
| `rrhh.mis_ausencias_solicitar`<br>Pedir sus propias vacaciones y permisos, que aprueba administración |  | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | — | — |

- `rrhh.ausencias_ver`: Los motivos pueden incluir datos de salud.
- `rrhh.mis_ausencias_solicitar`: Añadido el 16 dic 2026 por decisión del Product Owner.

## Correo corporativo (mensajería interna) (`correo`)

Departamento responsable de los datos: El del buzón. Correo simulado (PI-86).

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `correo.mi_buzon_usar`<br>Usar su buzón: correo con otros trabajadores y con colaboradores validados (RF-95, RF-96, RF-100, RN-19) |  | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | Lo suyo | — | — |
| `correo.buzon_departamento_usar`<br>Leer y enviar desde el buzón de su departamento (RF-93) |  | Todos | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | Su dpto. | — | — | — |
| `correo.externo_usar`<br>Escribir a contactos del círculo de confianza que no son colaboradores (RF-96, RN-20) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `correo.cuentas_gestionar`<br>Crear y dar de baja buzones internos y externos (PI-87) |  | Todos | — | — | — | — | — | — | — | — | — | — |
| `correo.contactos_confianza_gestionar`<br>Administrar el círculo de confianza (PI-87, PI-89) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `correo.reglas_gestionar`<br>Configurar filtros y reglas contra el spam (RF-99, PI-88) |  | Todos | — | — | — | — | — | — | — | — | — | — |
| `correo.programa_enviar`<br>Enviar desde su propio programa de correo por SMTP (RNF-17, RF-95) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |

- `correo.mi_buzon_usar`: Todos los trabajadores escriben a colaboradores validados y reciben sus respuestas (aclaración del 13 dic 2026).
- `correo.externo_usar`: Rangos superiores: administración y cada jefe con los contactos de su departamento. A otra persona se le concede a mano (PI-87).
- `correo.programa_enviar`: Administración, superadministración y jefes de departamento (pedido del usuario, 14 dic 2026). Los demás escriben desde la aplicación. Valen las mismas reglas de destinatarios que en la aplicación.

## Catálogo de artículos (`catalogo`)

Departamento responsable de los datos: Compras.

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `catalogo.articulos_ver`<br>Consultar artículos y sus proveedores |  | Todos | Todos | Todos | Su dpto. | Todos | Todos | Todos | Todos | — | — | — |
| `catalogo.articulos_crear`<br>Crear artículos y sus proveedores |  | Todos | — | Su dpto. | Su dpto. | — | — | — | — | — | — | — |
| `catalogo.articulos_modificar`<br>Modificar artículos y sus proveedores |  | Todos | — | Su dpto. | Su dpto. | — | — | — | — | — | — | — |
| `catalogo.articulos_dar_baja`<br>Dar de baja y reactivar artículos y sus proveedores (PI-98) |  | Todos | — | Su dpto. | Su dpto. | — | — | — | — | — | — | — |
| `catalogo.articulos_eliminar`<br>Eliminar definitivamente artículos y sus proveedores (PI-98, P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `catalogo.impuestos_gestionar`<br>Mantener los tipos de impuesto |  | Todos | — | Solo CONT | — | — | Todos | — | — | — | — | — |

## Almacén e inventario (`almacen`)

Departamento responsable de los datos: Almacén.

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `almacen.existencias_ver`<br>Consultar existencias, ubicaciones y movimientos |  | Todos | — | Todos | Todos | Todos | Todos | Todos | Su dpto. | — | — | — |
| `almacen.movimientos_crear`<br>Registrar entradas, salidas y ajustes |  | Todos | — | Su dpto. | — | — | — | — | Su dpto. | — | — | — |
| `almacen.ubicaciones_gestionar`<br>Crear y cambiar almacenes y ubicaciones |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `almacen.alertas_gestionar`<br>Configurar y atender alertas de existencias mínimas |  | Todos | — | Su dpto. | — | — | — | — | Su dpto. | — | — | — |

- `almacen.movimientos_crear`: Los movimientos no se modifican ni se eliminan: se corrigen con otro movimiento (RNF-08).

## Pedidos comerciales (`pedidos`)

Departamento responsable de los datos: Ventas.

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `pedidos.pedidos_ver`<br>Consultar pedidos comerciales (RF-18, RN-22) |  | Todos | Todos | Todos | Todos | Su dpto. | Todos | Todos | Todos | — | — | — |
| `pedidos.pedidos_crear`<br>Crear pedidos comerciales |  | Todos | — | Su dpto. | — | Su dpto. | — | — | — | — | — | — |
| `pedidos.pedidos_modificar`<br>Modificar pedidos comerciales |  | Todos | — | Su dpto. | — | Su dpto. | — | — | — | — | — | — |
| `pedidos.pedidos_dar_baja`<br>Dar de baja y reactivar pedidos comerciales (PI-98) |  | Todos | — | Su dpto. | — | Su dpto. | — | — | — | — | — | — |
| `pedidos.pedidos_eliminar`<br>Eliminar definitivamente pedidos comerciales (PI-98, P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `pedidos.mis_pedidos_ver`<br>Consultar sus propios pedidos (RF-26, RF-70) |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |

## Compras a proveedores (`compras`)

Departamento responsable de los datos: Pedidos de compra: Compras · Facturas y pagos: Contabilidad.

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `compras.pedidos_ver`<br>Consultar pedidos de compra |  | Todos | — | Todos | Su dpto. | — | Todos | — | Todos | — | — | — |
| `compras.pedidos_crear`<br>Crear pedidos de compra |  | Todos | — | Su dpto. | Su dpto. | — | — | — | — | — | — | — |
| `compras.pedidos_modificar`<br>Modificar pedidos de compra |  | Todos | — | Su dpto. | Su dpto. | — | — | — | — | — | — | — |
| `compras.pedidos_dar_baja`<br>Dar de baja y reactivar pedidos de compra (PI-98) |  | Todos | — | Su dpto. | Su dpto. | — | — | — | — | — | — | — |
| `compras.pedidos_eliminar`<br>Eliminar definitivamente pedidos de compra (PI-98, P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `compras.facturas_ver`<br>Consultar facturas de proveedor |  | Todos | — | Todos | Todos | — | Su dpto. | — | — | — | — | — |
| `compras.facturas_gestionar`<br>Registrar y corregir facturas de proveedor |  | Todos | — | Su dpto. | — | — | Su dpto. | — | — | — | — | — |
| `compras.pagos_ver`<br>Consultar pagos a proveedores | S | Todos | — | Su dpto. | — | — | Su dpto. | — | — | — | — | — |
| `compras.pagos_registrar`<br>Registrar pagos a proveedores | S | Todos | — | Su dpto. | — | — | Su dpto. | — | — | — | — | — |

## Puntos físicos de recogida (`puntos`)

Departamento responsable de los datos: Logística.

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `puntos.puntos_ver`<br>Consultar puntos de recogida y horarios |  | Todos | Todos | Todos | — | Todos | — | Su dpto. | Todos | — | — | — |
| `puntos.puntos_crear`<br>Dar de alta un comercio colaborador como punto (RN-13) |  | Todos | — | — | — | — | — | — | — | — | — | — |
| `puntos.puntos_modificar`<br>Modificar datos y horarios de un punto |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `puntos.puntos_dar_baja`<br>Dar de baja y reactivar un punto |  | Todos | — | — | — | — | — | — | — | — | — | — |
| `puntos.puntos_eliminar`<br>Eliminar definitivamente un punto (P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `puntos.mi_punto_gestionar`<br>Ver y registrar los paquetes de su punto: código, destinatario y estado (P-14) |  | — | — | — | — | — | — | — | — | — | — | Lo suyo |

- `puntos.puntos_crear`: RN-13: lo da de alta un administrador.
- `puntos.mi_punto_gestionar`: Sin teléfono, dirección ni contenido.

## Envíos, devoluciones e incidencias (`envios`)

Departamento responsable de los datos: Logística.

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `envios.envios_ver`<br>Consultar envíos y paquetes |  | Todos | Todos | Todos | — | Todos | Todos | Su dpto. | Todos | — | — | — |
| `envios.envios_crear`<br>Crear envíos y paquetes |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `envios.envios_modificar`<br>Modificar envíos y paquetes |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `envios.envios_dar_baja`<br>Dar de baja y reactivar envíos y paquetes (PI-98) |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `envios.envios_eliminar`<br>Eliminar definitivamente envíos y paquetes (PI-98, P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `envios.tarifas_gestionar`<br>Mantener tipos de paquete y tarifas |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `envios.devoluciones_gestionar`<br>Tramitar devoluciones y cancelaciones (RN-07, RN-08, RN-10) |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `envios.incidencias_gestionar`<br>Registrar y resolver incidencias |  | Todos | — | Su dpto. | — | — | — | Su dpto. | Todos | — | — | — |
| `envios.mis_envios_ver`<br>Consultar sus propios envíos y su historial (RF-26, RF-70) |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |
| `envios.mis_envios_cancelar_devolver`<br>Cancelar o devolver sus propios envíos (PI-70) |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |
| `envios.ordenes_ver`<br>Consultar las órdenes de envío y su historial (RF-143, RL2 §4) |  | Todos | — | Todos | — | — | — | Su dpto. | Todos | — | — | — |
| `envios.ordenes_gestionar`<br>Cambiar el estado de las órdenes de envío: admisión, transporte, ruteo y entrega (RF-143, RF-144) |  | Todos | — | Su dpto. | — | — | — | Su dpto. | Todos | — | — | — |
| `envios.mis_envios_contratar`<br>Contratar y pagar sus propios envíos directos (RF-145) |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |
| `envios.credenciales_api_gestionar`<br>Emitir y revocar las claves de la API para empresas (RF-147, PI-123) | S | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |

- `envios.mis_envios_ver`: El cliente no registrado consulta con un código de un solo uso (PI-70, PI-71).
- `envios.mis_envios_cancelar_devolver`: Plazos y coste pendientes de validación legal (PI-112).
- `envios.ordenes_ver`: [PROPUESTA · RL2] Bandeja de Logística con las órdenes que llegan del Marketplace.
- `envios.ordenes_gestionar`: [PROPUESTA · RL2] Cada cambio avisa al comprador (RF-144, PI-122).
- `envios.mis_envios_contratar`: [PROPUESTA · RL2] Recogida y entrega a domicilio; pago simulado sin pasarela (PI-112, RNF-18).
- `envios.credenciales_api_gestionar`: [PROPUESTA · RL2] [PROVISIONAL · PI-121, PI-123] La clave se enseña una vez; se revoca, no se borra (RNF-08).

## Flota (`flota`)

Departamento responsable de los datos: Logística.

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `flota.vehiculos_ver`<br>Consultar vehículos y talleres |  | Todos | — | Todos | — | — | — | Su dpto. | — | — | — | — |
| `flota.vehiculos_crear`<br>Crear vehículos y talleres |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `flota.vehiculos_modificar`<br>Modificar vehículos y talleres |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `flota.vehiculos_dar_baja`<br>Dar de baja y reactivar vehículos y talleres (PI-98) |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `flota.vehiculos_eliminar`<br>Eliminar definitivamente vehículos y talleres (PI-98, P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `flota.mantenimientos_gestionar`<br>Registrar mantenimientos |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `flota.asignaciones_gestionar`<br>Asignar vehículos a repartidores (RN-01) |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `flota.mi_vehiculo_ver`<br>Consultar el vehículo que tiene asignado |  | — | — | — | — | — | — | — | — | Lo suyo | — | — |

## Rutas y reparto (`reparto`)

Departamento responsable de los datos: Logística. Seguimiento simulado (RF-40, RF-48).

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `reparto.rutas_ver`<br>Consultar rutas y paradas (RN-25) |  | Todos | — | Todos | — | — | — | Su dpto. | — | — | — | — |
| `reparto.rutas_crear`<br>Crear rutas y paradas |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `reparto.rutas_modificar`<br>Modificar rutas y paradas |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `reparto.rutas_dar_baja`<br>Dar de baja y reactivar rutas y paradas (PI-98) |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `reparto.rutas_eliminar`<br>Eliminar definitivamente rutas y paradas (PI-98, P-08) |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `reparto.zonas_gestionar`<br>Mantener las zonas de reparto |  | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `reparto.alertas_gestionar`<br>Configurar y atender alertas de desviación (RN-14) |  | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `reparto.posiciones_ver`<br>Ver la posición de los repartidores en ruta | S | Todos | — | Su dpto. | — | — | — | Su dpto. | — | — | — | — |
| `reparto.pruebas_entrega_ver`<br>Consultar DNI y firma de las entregas y la foto de las entregas fallidas (RN-02) | S | Todos | — | Su dpto. | — | — | — | — | — | — | — | — |
| `reparto.mis_rutas_ver`<br>Consultar sus rutas y entregas asignadas y su historial (P-15) |  | — | — | — | — | — | — | — | — | Lo suyo | — | — |
| `reparto.mis_entregas_registrar`<br>Registrar entregas, recogidas, intentos, pausas y mensajes de sus rutas (RN-15) |  | — | — | — | — | — | — | — | — | Lo suyo | — | — |
| `reparto.mi_seguimiento_ver`<br>Ver el seguimiento de su envío cuando quedan menos de siete paradas (RN-26) |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |

- `reparto.posiciones_ver`: Geolocalización de trabajadores: validación legal pendiente (PI-112).
- `reparto.pruebas_entrega_ver`: DNI, firma y foto del justificante: validación legal pendiente (PI-112). Sin él, abrir la foto da 403 (hoja del cliente, 21 dic 2026).
- `reparto.mis_rutas_ver`: No ve las de otros repartidores.

## Albaranes, facturas y cobros (`facturacion`)

Departamento responsable de los datos: Contabilidad. Plazos y reglas de facturación con validación legal pendiente (PI-112).

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `facturacion.albaranes_ver`<br>Consultar albaranes (RF-18, P-09) |  | Todos | Todos | Todos | — | Sus pedidos | Su dpto. | — | Todos | — | — | — |
| `facturacion.albaranes_gestionar`<br>Crear, corregir y anular albaranes (PI-102) |  | Todos | — | Su dpto. | — | — | Su dpto. | — | — | — | — | — |
| `facturacion.facturas_ver`<br>Consultar facturas emitidas |  | Todos | Todos | Todos | — | — | Su dpto. | — | — | — | — | — |
| `facturacion.facturas_emitir`<br>Emitir facturas y agrupar albaranes (RN-23) |  | Todos | — | Su dpto. | — | — | Su dpto. | — | — | — | — | — |
| `facturacion.facturas_rectificar`<br>Anular o rectificar facturas emitidas |  | Todos | — | Su dpto. | — | — | Su dpto. | — | — | — | — | — |
| `facturacion.pagos_ver`<br>Consultar cobros y saldos de clientes | S | Todos | — | Su dpto. | — | — | Su dpto. | — | — | — | — | — |
| `facturacion.pagos_registrar`<br>Registrar cobros y aplicarlos a facturas | S | Todos | — | Su dpto. | — | — | Su dpto. | — | — | — | — | — |
| `facturacion.pagos_aplazados_autorizar`<br>Autorizar pagos aplazados (RN-12, PI-64, P-17) |  | Todos | — | Solo CONT y VENT | — | — | — | — | — | — | — | — |
| `facturacion.reclamaciones_gestionar`<br>Registrar y seguir reclamaciones de cobro |  | Todos | — | Su dpto. | — | — | Su dpto. | — | — | — | — | — |
| `facturacion.mis_facturas_ver`<br>Consultar y descargar sus propias facturas (RF-26) |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |
| `facturacion.mis_pagos_realizar`<br>Pagar sus propias facturas y envíos |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |

- `facturacion.albaranes_ver`: Ventas consulta los de los pedidos de su departamento, sin gestionarlos (P-09).
- `facturacion.facturas_rectificar`: Una factura emitida no se elimina: se anula o se rectifica.
- `facturacion.pagos_aplazados_autorizar`: Solo los jefes de contabilidad y de ventas.

## Marketplace (`marketplace`)

Departamento responsable de los datos: Ventas. [PROPUESTA · RL2] Reabre PI-09. El escaparate es público y no necesita permiso (RF-142).

| Permiso | S | Administrador | Administrativo | Jefe de departamento | Compras | Ventas | Contabilidad | Logística | Almacén | Repartidor | Cliente | Comercio |
|---|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|:-:|
| `marketplace.comprar`<br>Confirmar compras en el Marketplace y consultar las suyas (RF-142, RF-143, RF-144) |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |
| `marketplace.mis_productos_proponer`<br>Proponer productos propios para vender en el Marketplace y seguir su revisión (RF-146) |  | — | — | — | — | — | — | — | — | — | Lo suyo | — |
| `marketplace.productos_publicar`<br>Revisar, publicar, rechazar y retirar los productos que proponen los clientes (RF-146) |  | Todos | — | — | — | — | — | — | — | — | — | — |

- `marketplace.comprar`: [PROPUESTA · RL2] Pago ficticio, sin pasarela (PI-112).
- `marketplace.mis_productos_proponer`: [PROPUESTA] El cliente dado de alta rellena la ficha del producto; lo publica administración (18 dic 2026).
- `marketplace.productos_publicar`: [PROPUESTA] Administración por bloque (PI-119). Al publicar, el cliente queda como proveedor del artículo [PROVISIONAL · PI-119].

## Criterios aplicados al rellenarla

1. **Consulta entre departamentos.** P-02 deja a cada empleado en los datos de su departamento. La matriz añade las consultas que cada puesto necesita para trabajar (por ejemplo, logística y almacén consultan pedidos; ventas consulta existencias y envíos).
2. **Jefes y datos de otros departamentos.** RN-24 y P-03 hablan de documentos. La matriz extiende la consulta de los jefes a los datos no sensibles de los demás departamentos; modificar, solo los del suyo.
3. **Eliminación definitiva (P-08).** La tienen el administrador y cada jefe en su departamento. No existe para movimientos de almacén ni para facturas emitidas, que se corrigen con otro movimiento o con una rectificativa (RNF-08).
4. **Datos sensibles (P-05).** Fichas de empleado, ausencias, pagos, DNI y firma, posición de repartidores, contraseñas, permisos y auditoría. Empiezan concedidos al mínimo; todo lo de RR. HH., DNI, firma y geolocalización sigue pendiente de validación legal (PI-112).
5. **Recursos humanos (P-18).** Al quedar dentro de administración, sus datos los protege solo el permiso sensible: el administrativo no los ve salvo concesión expresa.
6. **Correo con el exterior (RF-95, RF-96, RF-98).** Aclarado el 13 dic 2026: todos los trabajadores escriben a los colaboradores validados desde su buzón; el correo de remitentes no registrados entra como solicitud y lo resuelven administración y los jefes; escribir a contactos de confianza que no son colaboradores queda para los rangos superiores o para quien se autorice a mano (PI-87).
7. **Facturas y ventas.** Ventas consulta albaranes de sus pedidos (P-09) pero no facturas ni cobros.
8. **Prueba de entrega.** DNI y firma solo los consultan administración y el jefe de logística.
