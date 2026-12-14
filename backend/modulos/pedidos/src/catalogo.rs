//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `pedidos.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `pedidos_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se
//! conceden y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "pedidos.pedidos_ver", None, "todos"),
    ("ADMINISTRATIVO", "pedidos.pedidos_ver", None, "todos"),
    ("JEFE_DEPTO", "pedidos.pedidos_ver", None, "todos"),
    ("COMPRAS", "pedidos.pedidos_ver", None, "todos"),
    ("VENTAS", "pedidos.pedidos_ver", None, "propio"),
    ("CONTABILIDAD", "pedidos.pedidos_ver", None, "todos"),
    ("LOGISTICA", "pedidos.pedidos_ver", None, "todos"),
    ("ALMACEN", "pedidos.pedidos_ver", None, "todos"),
    ("ADMIN", "pedidos.pedidos_crear", None, "todos"),
    ("JEFE_DEPTO", "pedidos.pedidos_crear", None, "propio"),
    ("VENTAS", "pedidos.pedidos_crear", None, "propio"),
    ("ADMIN", "pedidos.pedidos_modificar", None, "todos"),
    ("JEFE_DEPTO", "pedidos.pedidos_modificar", None, "propio"),
    ("VENTAS", "pedidos.pedidos_modificar", None, "propio"),
    ("ADMIN", "pedidos.pedidos_dar_baja", None, "todos"),
    ("JEFE_DEPTO", "pedidos.pedidos_dar_baja", None, "propio"),
    ("VENTAS", "pedidos.pedidos_dar_baja", None, "propio"),
    ("ADMIN", "pedidos.pedidos_eliminar", None, "todos"),
    ("JEFE_DEPTO", "pedidos.pedidos_eliminar", None, "propio"),
    ("CLIENTE", "pedidos.mis_pedidos_ver", None, "propio"),
];
