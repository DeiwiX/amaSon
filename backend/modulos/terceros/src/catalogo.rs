//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `terceros.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `terceros_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se conceden
//! y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "terceros.clientes_ver", None, "todos"),
    ("ADMINISTRATIVO", "terceros.clientes_ver", None, "todos"),
    ("JEFE_DEPTO", "terceros.clientes_ver", None, "todos"),
    ("VENTAS", "terceros.clientes_ver", None, "propio"),
    ("CONTABILIDAD", "terceros.clientes_ver", None, "todos"),
    ("LOGISTICA", "terceros.clientes_ver", None, "todos"),
    ("ADMIN", "terceros.clientes_crear", None, "todos"),
    ("ADMINISTRATIVO", "terceros.clientes_crear", None, "todos"),
    ("JEFE_DEPTO", "terceros.clientes_crear", None, "propio"),
    ("VENTAS", "terceros.clientes_crear", None, "propio"),
    ("ADMIN", "terceros.clientes_modificar", None, "todos"),
    (
        "ADMINISTRATIVO",
        "terceros.clientes_modificar",
        None,
        "todos",
    ),
    ("JEFE_DEPTO", "terceros.clientes_modificar", None, "propio"),
    ("VENTAS", "terceros.clientes_modificar", None, "propio"),
    ("ADMIN", "terceros.clientes_dar_baja", None, "todos"),
    (
        "ADMINISTRATIVO",
        "terceros.clientes_dar_baja",
        None,
        "todos",
    ),
    ("JEFE_DEPTO", "terceros.clientes_dar_baja", None, "propio"),
    ("VENTAS", "terceros.clientes_dar_baja", None, "propio"),
    ("ADMIN", "terceros.clientes_eliminar", None, "todos"),
    ("JEFE_DEPTO", "terceros.clientes_eliminar", None, "propio"),
    (
        "ADMIN",
        "terceros.clientes_condiciones_modificar",
        None,
        "todos",
    ),
    (
        "JEFE_DEPTO",
        "terceros.clientes_condiciones_modificar",
        Some("CONT"),
        "todos",
    ),
    (
        "JEFE_DEPTO",
        "terceros.clientes_condiciones_modificar",
        Some("VENT"),
        "todos",
    ),
    ("ADMIN", "terceros.proveedores_ver", None, "todos"),
    ("ADMINISTRATIVO", "terceros.proveedores_ver", None, "todos"),
    ("JEFE_DEPTO", "terceros.proveedores_ver", None, "todos"),
    ("COMPRAS", "terceros.proveedores_ver", None, "propio"),
    ("CONTABILIDAD", "terceros.proveedores_ver", None, "todos"),
    ("ALMACEN", "terceros.proveedores_ver", None, "todos"),
    ("ADMIN", "terceros.proveedores_crear", None, "todos"),
    ("JEFE_DEPTO", "terceros.proveedores_crear", None, "propio"),
    ("COMPRAS", "terceros.proveedores_crear", None, "propio"),
    ("ADMIN", "terceros.proveedores_modificar", None, "todos"),
    (
        "JEFE_DEPTO",
        "terceros.proveedores_modificar",
        None,
        "propio",
    ),
    ("COMPRAS", "terceros.proveedores_modificar", None, "propio"),
    ("ADMIN", "terceros.proveedores_dar_baja", None, "todos"),
    (
        "JEFE_DEPTO",
        "terceros.proveedores_dar_baja",
        None,
        "propio",
    ),
    ("COMPRAS", "terceros.proveedores_dar_baja", None, "propio"),
    ("ADMIN", "terceros.proveedores_eliminar", None, "todos"),
    (
        "JEFE_DEPTO",
        "terceros.proveedores_eliminar",
        None,
        "propio",
    ),
    ("ADMIN", "terceros.solicitudes_ver", None, "todos"),
    ("JEFE_DEPTO", "terceros.solicitudes_ver", None, "todos"),
    ("ADMIN", "terceros.solicitudes_resolver", None, "todos"),
    ("JEFE_DEPTO", "terceros.solicitudes_resolver", None, "todos"),
];
