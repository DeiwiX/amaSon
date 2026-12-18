//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `envios.*` de la matriz de permisos (`docs/requisitos/permisos/matriz-permisos.csv`,
//! PI-67) y lo que siembra la migración `envios_datos_iniciales` (lo comprueba una prueba). Las
//! filas `envios.ordenes_*` son **[PROPUESTA · RL2]**: las añade la propuesta de requisitos del
//! Marketplace (RF-143, RF-144). Una vez sembradas, los permisos se conceden y se retiran a mano
//! desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "envios.envios_ver", None, "todos"),
    ("ADMINISTRATIVO", "envios.envios_ver", None, "todos"),
    ("JEFE_DEPTO", "envios.envios_ver", None, "todos"),
    ("VENTAS", "envios.envios_ver", None, "todos"),
    ("CONTABILIDAD", "envios.envios_ver", None, "todos"),
    ("LOGISTICA", "envios.envios_ver", None, "propio"),
    ("ALMACEN", "envios.envios_ver", None, "todos"),
    ("ADMIN", "envios.envios_crear", None, "todos"),
    ("JEFE_DEPTO", "envios.envios_crear", None, "propio"),
    ("LOGISTICA", "envios.envios_crear", None, "propio"),
    ("ADMIN", "envios.envios_modificar", None, "todos"),
    ("JEFE_DEPTO", "envios.envios_modificar", None, "propio"),
    ("LOGISTICA", "envios.envios_modificar", None, "propio"),
    ("ADMIN", "envios.envios_dar_baja", None, "todos"),
    ("JEFE_DEPTO", "envios.envios_dar_baja", None, "propio"),
    ("LOGISTICA", "envios.envios_dar_baja", None, "propio"),
    ("ADMIN", "envios.envios_eliminar", None, "todos"),
    ("JEFE_DEPTO", "envios.envios_eliminar", None, "propio"),
    ("ADMIN", "envios.tarifas_gestionar", None, "todos"),
    ("JEFE_DEPTO", "envios.tarifas_gestionar", None, "propio"),
    ("ADMIN", "envios.devoluciones_gestionar", None, "todos"),
    (
        "JEFE_DEPTO",
        "envios.devoluciones_gestionar",
        None,
        "propio",
    ),
    ("LOGISTICA", "envios.devoluciones_gestionar", None, "propio"),
    ("ADMIN", "envios.incidencias_gestionar", None, "todos"),
    ("JEFE_DEPTO", "envios.incidencias_gestionar", None, "propio"),
    ("LOGISTICA", "envios.incidencias_gestionar", None, "propio"),
    ("ALMACEN", "envios.incidencias_gestionar", None, "todos"),
    ("CLIENTE", "envios.mis_envios_ver", None, "propio"),
    (
        "CLIENTE",
        "envios.mis_envios_cancelar_devolver",
        None,
        "propio",
    ),
    ("CLIENTE", "envios.mis_envios_contratar", None, "propio"),
    ("ADMIN", "envios.credenciales_api_gestionar", None, "todos"),
    (
        "JEFE_DEPTO",
        "envios.credenciales_api_gestionar",
        None,
        "propio",
    ),
    ("ADMIN", "envios.ordenes_ver", None, "todos"),
    ("JEFE_DEPTO", "envios.ordenes_ver", None, "todos"),
    ("LOGISTICA", "envios.ordenes_ver", None, "propio"),
    ("ALMACEN", "envios.ordenes_ver", None, "todos"),
    ("ADMIN", "envios.ordenes_gestionar", None, "todos"),
    ("JEFE_DEPTO", "envios.ordenes_gestionar", None, "propio"),
    ("LOGISTICA", "envios.ordenes_gestionar", None, "propio"),
    ("ALMACEN", "envios.ordenes_gestionar", None, "todos"),
];
