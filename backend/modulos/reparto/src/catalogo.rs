//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `reparto.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `reparto_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se conceden
//! y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "reparto.rutas_ver", None, "todos"),
    ("JEFE_DEPTO", "reparto.rutas_ver", None, "todos"),
    ("LOGISTICA", "reparto.rutas_ver", None, "propio"),
    ("ADMIN", "reparto.rutas_crear", None, "todos"),
    ("JEFE_DEPTO", "reparto.rutas_crear", None, "propio"),
    ("LOGISTICA", "reparto.rutas_crear", None, "propio"),
    ("ADMIN", "reparto.rutas_modificar", None, "todos"),
    ("JEFE_DEPTO", "reparto.rutas_modificar", None, "propio"),
    ("LOGISTICA", "reparto.rutas_modificar", None, "propio"),
    ("ADMIN", "reparto.rutas_dar_baja", None, "todos"),
    ("JEFE_DEPTO", "reparto.rutas_dar_baja", None, "propio"),
    ("LOGISTICA", "reparto.rutas_dar_baja", None, "propio"),
    ("ADMIN", "reparto.rutas_eliminar", None, "todos"),
    ("JEFE_DEPTO", "reparto.rutas_eliminar", None, "propio"),
    ("ADMIN", "reparto.zonas_gestionar", None, "todos"),
    ("JEFE_DEPTO", "reparto.zonas_gestionar", None, "propio"),
    ("ADMIN", "reparto.alertas_gestionar", None, "todos"),
    ("JEFE_DEPTO", "reparto.alertas_gestionar", None, "propio"),
    ("LOGISTICA", "reparto.alertas_gestionar", None, "propio"),
    ("ADMIN", "reparto.posiciones_ver", None, "todos"),
    ("JEFE_DEPTO", "reparto.posiciones_ver", None, "propio"),
    ("LOGISTICA", "reparto.posiciones_ver", None, "propio"),
    ("ADMIN", "reparto.pruebas_entrega_ver", None, "todos"),
    ("JEFE_DEPTO", "reparto.pruebas_entrega_ver", None, "propio"),
    ("REPARTIDOR", "reparto.mis_rutas_ver", None, "propio"),
    (
        "REPARTIDOR",
        "reparto.mis_entregas_registrar",
        None,
        "propio",
    ),
    ("CLIENTE", "reparto.mi_seguimiento_ver", None, "propio"),
];

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_migracion_siembra_las_mismas_concesiones() {
        let sql = include_str!("../migraciones/20261217110100_reparto_datos_iniciales.sql");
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
