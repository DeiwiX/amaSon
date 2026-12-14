//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `notif.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `notif_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se conceden
//! y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
///
/// Todos los perfiles ven sus propios avisos («Lo suyo» en la matriz).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "notif.mis_avisos_ver", None, "propio"),
    ("ADMINISTRATIVO", "notif.mis_avisos_ver", None, "propio"),
    ("JEFE_DEPTO", "notif.mis_avisos_ver", None, "propio"),
    ("COMPRAS", "notif.mis_avisos_ver", None, "propio"),
    ("VENTAS", "notif.mis_avisos_ver", None, "propio"),
    ("CONTABILIDAD", "notif.mis_avisos_ver", None, "propio"),
    ("LOGISTICA", "notif.mis_avisos_ver", None, "propio"),
    ("ALMACEN", "notif.mis_avisos_ver", None, "propio"),
    ("REPARTIDOR", "notif.mis_avisos_ver", None, "propio"),
    ("CLIENTE", "notif.mis_avisos_ver", None, "propio"),
    ("COMERCIO", "notif.mis_avisos_ver", None, "propio"),
];
