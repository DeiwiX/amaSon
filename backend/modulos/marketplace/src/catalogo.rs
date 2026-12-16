//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `marketplace.*` de la matriz de permisos
//! (`docs/requisitos/permisos/matriz-permisos.csv`, **[PROPUESTA · RL2]**) y lo que siembra la
//! migración `marketplace_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los
//! permisos se conceden y se retiran a mano desde la aplicación (RN-17).

/// (rol, permiso, departamento, ámbito). El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("CLIENTE", "marketplace.comprar", None, "propio"),
    ("ADMIN", "marketplace.vendedores_gestionar", None, "todos"),
    (
        "JEFE_DEPTO",
        "marketplace.vendedores_gestionar",
        None,
        "propio",
    ),
    ("VENTAS", "marketplace.vendedores_gestionar", None, "propio"),
    (
        "COMERCIO",
        "marketplace.mis_ofertas_gestionar",
        None,
        "propio",
    ),
];
