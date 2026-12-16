# ADR-0011 · Modelo de permisos

**Estado:** Aceptado (13 dic 2026; decisiones P-01 a P-23 del responsable del proyecto, recogidas
en el §8.1 de los requisitos). La matriz de concesiones por rol quedó aprobada el mismo día
(PI-67 resuelto).

## Contexto

RF-14, RF-16 y RN-17 piden permisos por rol y departamento, concedidos a mano. RN-24 y RF-108 dan a
los jefes acceso a documentos de otros departamentos. El modelo de datos ya guarda roles por
departamento (`ident_usuario_rol`) y concesiones con ámbito (`ident_rol_permiso`). Faltaba decidir
qué acciones se distinguen, hasta dónde llega cada rol y cómo se nombran los permisos para que
todos los módulos los declaren igual.

## Decisión

- **Nombre de un permiso:** `modulo.dato_accion`, en minúsculas ASCII. Sobre cada tipo de dato se
  distinguen cinco acciones: `ver`, `crear`, `modificar`, `dar_baja` y `eliminar` (P-01, PI-98).
  Un módulo añade las acciones propias que necesite (`facturas_emitir`, `roles_asignar`…) y puede
  agrupar varias en `gestionar` cuando separarlas no aporta control.
- **Ámbito (P-02):** una concesión vale para datos del departamento en el que la persona tiene el
  rol (`propio`) o de cualquiera (`todos`). El servicio de cada módulo indica a qué departamento
  pertenece el dato: el de la carpeta en documentos (P-16), el del usuario en identidad y, en el
  resto, el departamento responsable del módulo que fija la matriz.
- **Datos propios:** lo que ven un cliente, un comercio o un repartidor sobre sí mismos son
  permisos distintos (`pedidos.mis_pedidos_ver`, `reparto.mis_rutas_ver`…), no un tercer ámbito.
  El servicio filtra por el titular (P-14, P-15).
- **Jefes (P-03):** `ver` con ámbito `todos` y el resto con ámbito `propio`. Para que un jefe
  modifique datos de otro departamento, el superadministrador le asigna un rol en él.
- **Sin permisos por usuario (P-06):** todo va por rol y departamento. Los roles se suman (P-10),
  pueden tener fecha de fin (P-19) y el administrador puede crear roles nuevos (P-20).
- **Superadministrador y administrador (P-07):** el rol `SUPERADMIN` no necesita concesiones. El
  administrador no asigna ese rol, no actúa sobre superadministradores y no tiene
  `ident.parametros_gestionar`.
- **Eliminación definitiva (P-08):** el permiso `eliminar` se concede al administrador y a los
  jefes en su departamento. Los datos que deben conservarse por trazabilidad (movimientos de
  almacén, facturas emitidas, auditoría) no tienen acción `eliminar`.
- **Permisos sensibles (P-05):** `ident_permiso.sensible` marca los que dan acceso a datos
  sensibles. No se conceden con ámbito `todos` a los jefes y cada uso se apunta en la auditoría.
- **Efecto inmediato (P-21):** las concesiones y los roles vigentes se leen en cada operación; no
  se guardan en la sesión. Dar de baja a un usuario cierra sus sesiones. Desde ADR-0022 el servidor
  los recuerda como mucho 15 s y los olvida en cuanto cambian, así que el efecto sigue siendo
  inmediato.
- **Auditoría (P-11, PI-94):** el permiso de consulta vive en identidad (`ident.auditoria_ver`)
  porque `nucleo` no es un módulo activable ni declara permisos.
- **Quién cambia la matriz (P-04):** solo quien tiene `ident.permisos_gestionar`. No hay doble
  confirmación; la operación queda en la auditoría (P-22).

## Alternativas

- **Tres acciones (consultar, modificar, eliminar):** matriz más corta, pero no separa la baja de
  la eliminación definitiva que distingue PI-98.
- **Un tercer ámbito «asignado» en `ident_rol_permiso`:** evitaría los permisos `mis_…`, pero
  obliga a cambiar el esquema y mezcla el departamento con la titularidad del dato.
- **Permisos por usuario:** excepciones rápidas, a costa de una matriz que nadie puede leer.
  Descartado en la primera versión (P-06).

## Consecuencias

- Cada módulo nuevo declara sus permisos con esta forma y siembra sus concesiones a partir de
  `docs/requisitos/permisos/matriz-permisos.md`.
- Recursos humanos deja de ser un departamento (P-18): sus datos se protegen solo con permisos
  sensibles y siguen pendientes de validación legal (PI-112), igual que DNI, firma y
  geolocalización.
- La eliminación definitiva por jefes aumenta el riesgo de pérdida frente a RNF-08; se compensa
  con la papelera de una semana (PI-93) y con la auditoría.
- Si la matriz cambia más adelante, las concesiones se corrigen desde la aplicación o con una
  migración de datos; el modelo no cambia.
