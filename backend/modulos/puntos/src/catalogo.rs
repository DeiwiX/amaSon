//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `puntos.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `puntos_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se conceden
//! y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "puntos.puntos_ver", None, "todos"),
    ("ADMINISTRATIVO", "puntos.puntos_ver", None, "todos"),
    ("JEFE_DEPTO", "puntos.puntos_ver", None, "todos"),
    ("VENTAS", "puntos.puntos_ver", None, "todos"),
    ("LOGISTICA", "puntos.puntos_ver", None, "propio"),
    ("ALMACEN", "puntos.puntos_ver", None, "todos"),
    ("ADMIN", "puntos.puntos_crear", None, "todos"),
    ("ADMIN", "puntos.puntos_modificar", None, "todos"),
    ("JEFE_DEPTO", "puntos.puntos_modificar", None, "propio"),
    ("LOGISTICA", "puntos.puntos_modificar", None, "propio"),
    ("ADMIN", "puntos.puntos_dar_baja", None, "todos"),
    ("ADMIN", "puntos.puntos_eliminar", None, "todos"),
    ("JEFE_DEPTO", "puntos.puntos_eliminar", None, "propio"),
    ("COMERCIO", "puntos.mi_punto_gestionar", None, "propio"),
];
