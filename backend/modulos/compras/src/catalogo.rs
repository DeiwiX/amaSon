//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `compras.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `compras_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se
//! conceden y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.
//!
//! «Su dpto.» es el ámbito `propio`: Compras (`COMP`) para los pedidos de compra y Contabilidad
//! (`CONT`) para las facturas de proveedor y sus pagos. `pagos_ver` y `pagos_registrar` son
//! sensibles (P-05).

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "compras.pedidos_ver", None, "todos"),
    ("JEFE_DEPTO", "compras.pedidos_ver", None, "todos"),
    ("COMPRAS", "compras.pedidos_ver", None, "propio"),
    ("CONTABILIDAD", "compras.pedidos_ver", None, "todos"),
    ("ALMACEN", "compras.pedidos_ver", None, "todos"),
    ("ADMIN", "compras.pedidos_crear", None, "todos"),
    ("JEFE_DEPTO", "compras.pedidos_crear", None, "propio"),
    ("COMPRAS", "compras.pedidos_crear", None, "propio"),
    ("ADMIN", "compras.pedidos_modificar", None, "todos"),
    ("JEFE_DEPTO", "compras.pedidos_modificar", None, "propio"),
    ("COMPRAS", "compras.pedidos_modificar", None, "propio"),
    ("ADMIN", "compras.pedidos_dar_baja", None, "todos"),
    ("JEFE_DEPTO", "compras.pedidos_dar_baja", None, "propio"),
    ("COMPRAS", "compras.pedidos_dar_baja", None, "propio"),
    ("ADMIN", "compras.pedidos_eliminar", None, "todos"),
    ("JEFE_DEPTO", "compras.pedidos_eliminar", None, "propio"),
    ("ADMIN", "compras.facturas_ver", None, "todos"),
    ("JEFE_DEPTO", "compras.facturas_ver", None, "todos"),
    ("COMPRAS", "compras.facturas_ver", None, "todos"),
    ("CONTABILIDAD", "compras.facturas_ver", None, "propio"),
    ("ADMIN", "compras.facturas_gestionar", None, "todos"),
    ("JEFE_DEPTO", "compras.facturas_gestionar", None, "propio"),
    ("CONTABILIDAD", "compras.facturas_gestionar", None, "propio"),
    ("ADMIN", "compras.pagos_ver", None, "todos"),
    ("JEFE_DEPTO", "compras.pagos_ver", None, "propio"),
    ("CONTABILIDAD", "compras.pagos_ver", None, "propio"),
    ("ADMIN", "compras.pagos_registrar", None, "todos"),
    ("JEFE_DEPTO", "compras.pagos_registrar", None, "propio"),
    ("CONTABILIDAD", "compras.pagos_registrar", None, "propio"),
];
