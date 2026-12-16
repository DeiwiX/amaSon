//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `flota.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `flota_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se conceden
//! y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "flota.vehiculos_ver", None, "todos"),
    ("JEFE_DEPTO", "flota.vehiculos_ver", None, "todos"),
    ("LOGISTICA", "flota.vehiculos_ver", None, "propio"),
    ("ADMIN", "flota.vehiculos_crear", None, "todos"),
    ("JEFE_DEPTO", "flota.vehiculos_crear", None, "propio"),
    ("LOGISTICA", "flota.vehiculos_crear", None, "propio"),
    ("ADMIN", "flota.vehiculos_modificar", None, "todos"),
    ("JEFE_DEPTO", "flota.vehiculos_modificar", None, "propio"),
    ("LOGISTICA", "flota.vehiculos_modificar", None, "propio"),
    ("ADMIN", "flota.vehiculos_dar_baja", None, "todos"),
    ("JEFE_DEPTO", "flota.vehiculos_dar_baja", None, "propio"),
    ("LOGISTICA", "flota.vehiculos_dar_baja", None, "propio"),
    ("ADMIN", "flota.vehiculos_eliminar", None, "todos"),
    ("JEFE_DEPTO", "flota.vehiculos_eliminar", None, "propio"),
    ("ADMIN", "flota.mantenimientos_gestionar", None, "todos"),
    (
        "JEFE_DEPTO",
        "flota.mantenimientos_gestionar",
        None,
        "propio",
    ),
    (
        "LOGISTICA",
        "flota.mantenimientos_gestionar",
        None,
        "propio",
    ),
    ("ADMIN", "flota.asignaciones_gestionar", None, "todos"),
    ("JEFE_DEPTO", "flota.asignaciones_gestionar", None, "propio"),
    ("LOGISTICA", "flota.asignaciones_gestionar", None, "propio"),
    ("REPARTIDOR", "flota.mi_vehiculo_ver", None, "propio"),
];

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_migracion_siembra_las_mismas_concesiones() {
        let sql = include_str!("../migraciones/20261216150100_flota_datos_iniciales.sql");
        let filas = sql.matches("SELECT '").count();
        assert_eq!(filas, CONCESIONES.len());
        for (rol, permiso, _, ambito) in CONCESIONES {
            assert!(
                sql.contains(&format!("'{rol}', '{permiso}', NULL, '{ambito}'"))
                    || sql.contains(&format!(
                        "'{rol}' AS rol, '{permiso}' AS permiso, NULL AS departamento, '{ambito}'"
                    )),
                "falta {rol} {permiso}"
            );
        }
    }
}
