//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `almacen.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `almacen_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se
//! conceden y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "almacen.existencias_ver", None, "todos"),
    ("JEFE_DEPTO", "almacen.existencias_ver", None, "todos"),
    ("COMPRAS", "almacen.existencias_ver", None, "todos"),
    ("VENTAS", "almacen.existencias_ver", None, "todos"),
    ("CONTABILIDAD", "almacen.existencias_ver", None, "todos"),
    ("LOGISTICA", "almacen.existencias_ver", None, "todos"),
    ("ALMACEN", "almacen.existencias_ver", None, "propio"),
    ("ADMIN", "almacen.movimientos_crear", None, "todos"),
    ("JEFE_DEPTO", "almacen.movimientos_crear", None, "propio"),
    ("ALMACEN", "almacen.movimientos_crear", None, "propio"),
    ("ADMIN", "almacen.ubicaciones_gestionar", None, "todos"),
    (
        "JEFE_DEPTO",
        "almacen.ubicaciones_gestionar",
        None,
        "propio",
    ),
    ("ADMIN", "almacen.alertas_gestionar", None, "todos"),
    ("JEFE_DEPTO", "almacen.alertas_gestionar", None, "propio"),
    ("ALMACEN", "almacen.alertas_gestionar", None, "propio"),
];
