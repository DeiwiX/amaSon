//! Concesiones iniciales de los permisos del módulo.
//!
//! **[PROPUESTA · RL2]** Son las filas `envios.ordenes_*` que añade a la matriz de permisos
//! (`docs/requisitos/permisos/matriz-permisos.csv`) la propuesta de requisitos del Marketplace
//! (HU-16): Logística, Almacén y Administración. Es lo que siembra la migración
//! `envios_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se conceden
//! y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.
//!
//! El resto de filas `envios.*` de la matriz (envíos, paquetes, tarifas, devoluciones,
//! incidencias) llegan con sus casos de uso.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "envios.ordenes_ver", None, "todos"),
    ("LOGISTICA", "envios.ordenes_ver", None, "todos"),
    ("ALMACEN", "envios.ordenes_ver", None, "todos"),
    ("ADMIN", "envios.ordenes_gestionar", None, "todos"),
    ("LOGISTICA", "envios.ordenes_gestionar", None, "todos"),
    ("ALMACEN", "envios.ordenes_gestionar", None, "todos"),
];
