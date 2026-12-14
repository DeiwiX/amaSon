//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `catalogo.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `catalogo_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se
//! conceden y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "catalogo.articulos_ver", None, "todos"),
    ("ADMINISTRATIVO", "catalogo.articulos_ver", None, "todos"),
    ("JEFE_DEPTO", "catalogo.articulos_ver", None, "todos"),
    ("COMPRAS", "catalogo.articulos_ver", None, "propio"),
    ("VENTAS", "catalogo.articulos_ver", None, "todos"),
    ("CONTABILIDAD", "catalogo.articulos_ver", None, "todos"),
    ("LOGISTICA", "catalogo.articulos_ver", None, "todos"),
    ("ALMACEN", "catalogo.articulos_ver", None, "todos"),
    ("ADMIN", "catalogo.articulos_crear", None, "todos"),
    ("JEFE_DEPTO", "catalogo.articulos_crear", None, "propio"),
    ("COMPRAS", "catalogo.articulos_crear", None, "propio"),
    ("ADMIN", "catalogo.articulos_modificar", None, "todos"),
    ("JEFE_DEPTO", "catalogo.articulos_modificar", None, "propio"),
    ("COMPRAS", "catalogo.articulos_modificar", None, "propio"),
    ("ADMIN", "catalogo.articulos_dar_baja", None, "todos"),
    ("JEFE_DEPTO", "catalogo.articulos_dar_baja", None, "propio"),
    ("COMPRAS", "catalogo.articulos_dar_baja", None, "propio"),
    ("ADMIN", "catalogo.articulos_eliminar", None, "todos"),
    ("JEFE_DEPTO", "catalogo.articulos_eliminar", None, "propio"),
    ("ADMIN", "catalogo.impuestos_gestionar", None, "todos"),
    (
        "JEFE_DEPTO",
        "catalogo.impuestos_gestionar",
        Some("CONT"),
        "todos",
    ),
    (
        "CONTABILIDAD",
        "catalogo.impuestos_gestionar",
        None,
        "todos",
    ),
];
