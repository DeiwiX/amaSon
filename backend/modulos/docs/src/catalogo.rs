//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `docs.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `docs_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se conceden
//! y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "docs.documentos_ver", None, "todos"),
    ("ADMINISTRATIVO", "docs.documentos_ver", None, "propio"),
    ("JEFE_DEPTO", "docs.documentos_ver", None, "todos"),
    ("COMPRAS", "docs.documentos_ver", None, "propio"),
    ("VENTAS", "docs.documentos_ver", None, "propio"),
    ("CONTABILIDAD", "docs.documentos_ver", None, "propio"),
    ("LOGISTICA", "docs.documentos_ver", None, "propio"),
    ("ALMACEN", "docs.documentos_ver", None, "propio"),
    ("ADMIN", "docs.documentos_crear", None, "todos"),
    ("ADMINISTRATIVO", "docs.documentos_crear", None, "propio"),
    ("JEFE_DEPTO", "docs.documentos_crear", None, "propio"),
    ("COMPRAS", "docs.documentos_crear", None, "propio"),
    ("VENTAS", "docs.documentos_crear", None, "propio"),
    ("CONTABILIDAD", "docs.documentos_crear", None, "propio"),
    ("LOGISTICA", "docs.documentos_crear", None, "propio"),
    ("ALMACEN", "docs.documentos_crear", None, "propio"),
    ("ADMIN", "docs.documentos_modificar", None, "todos"),
    (
        "ADMINISTRATIVO",
        "docs.documentos_modificar",
        None,
        "propio",
    ),
    ("JEFE_DEPTO", "docs.documentos_modificar", None, "propio"),
    ("COMPRAS", "docs.documentos_modificar", None, "propio"),
    ("VENTAS", "docs.documentos_modificar", None, "propio"),
    ("CONTABILIDAD", "docs.documentos_modificar", None, "propio"),
    ("LOGISTICA", "docs.documentos_modificar", None, "propio"),
    ("ALMACEN", "docs.documentos_modificar", None, "propio"),
    ("ADMIN", "docs.documentos_dar_baja", None, "todos"),
    ("ADMINISTRATIVO", "docs.documentos_dar_baja", None, "propio"),
    ("JEFE_DEPTO", "docs.documentos_dar_baja", None, "propio"),
    ("COMPRAS", "docs.documentos_dar_baja", None, "propio"),
    ("VENTAS", "docs.documentos_dar_baja", None, "propio"),
    ("CONTABILIDAD", "docs.documentos_dar_baja", None, "propio"),
    ("LOGISTICA", "docs.documentos_dar_baja", None, "propio"),
    ("ALMACEN", "docs.documentos_dar_baja", None, "propio"),
    ("ADMIN", "docs.documentos_eliminar", None, "todos"),
    ("JEFE_DEPTO", "docs.documentos_eliminar", None, "propio"),
    ("CLIENTE", "docs.mi_zona_usar", None, "propio"),
];
