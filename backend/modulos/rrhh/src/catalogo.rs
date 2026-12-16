//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `rrhh.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67; `rrhh.mis_ausencias_solicitar` se añadió
//! el 16 dic 2026 por decisión del Product Owner) y lo que siembra la migración
//! `rrhh_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se conceden y
//! se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "rrhh.empleados_ver", None, "todos"),
    ("ADMIN", "rrhh.empleados_crear", None, "todos"),
    ("ADMIN", "rrhh.empleados_modificar", None, "todos"),
    ("ADMIN", "rrhh.empleados_dar_baja", None, "todos"),
    ("ADMIN", "rrhh.empleados_eliminar", None, "todos"),
    ("ADMIN", "rrhh.horarios_ver", None, "todos"),
    ("JEFE_DEPTO", "rrhh.horarios_ver", None, "propio"),
    ("ADMIN", "rrhh.horarios_gestionar", None, "todos"),
    ("JEFE_DEPTO", "rrhh.horarios_gestionar", None, "propio"),
    ("ADMIN", "rrhh.ausencias_ver", None, "todos"),
    ("ADMIN", "rrhh.ausencias_gestionar", None, "todos"),
    ("ADMIN", "rrhh.mi_ficha_ver", None, "propio"),
    ("ADMINISTRATIVO", "rrhh.mi_ficha_ver", None, "propio"),
    ("JEFE_DEPTO", "rrhh.mi_ficha_ver", None, "propio"),
    ("COMPRAS", "rrhh.mi_ficha_ver", None, "propio"),
    ("VENTAS", "rrhh.mi_ficha_ver", None, "propio"),
    ("CONTABILIDAD", "rrhh.mi_ficha_ver", None, "propio"),
    ("LOGISTICA", "rrhh.mi_ficha_ver", None, "propio"),
    ("ALMACEN", "rrhh.mi_ficha_ver", None, "propio"),
    ("REPARTIDOR", "rrhh.mi_ficha_ver", None, "propio"),
    ("ADMIN", "rrhh.mis_ausencias_solicitar", None, "propio"),
    (
        "ADMINISTRATIVO",
        "rrhh.mis_ausencias_solicitar",
        None,
        "propio",
    ),
    ("JEFE_DEPTO", "rrhh.mis_ausencias_solicitar", None, "propio"),
    ("COMPRAS", "rrhh.mis_ausencias_solicitar", None, "propio"),
    ("VENTAS", "rrhh.mis_ausencias_solicitar", None, "propio"),
    (
        "CONTABILIDAD",
        "rrhh.mis_ausencias_solicitar",
        None,
        "propio",
    ),
    ("LOGISTICA", "rrhh.mis_ausencias_solicitar", None, "propio"),
    ("ALMACEN", "rrhh.mis_ausencias_solicitar", None, "propio"),
    ("REPARTIDOR", "rrhh.mis_ausencias_solicitar", None, "propio"),
];

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Roles internos: los que tienen ficha de empleado y ven «lo suyo».
    const INTERNOS: [&str; 9] = [
        "ADMIN",
        "ADMINISTRATIVO",
        "JEFE_DEPTO",
        "COMPRAS",
        "VENTAS",
        "CONTABILIDAD",
        "LOGISTICA",
        "ALMACEN",
        "REPARTIDOR",
    ];

    #[test]
    fn todos_los_internos_ven_lo_suyo() {
        for permiso in ["rrhh.mi_ficha_ver", "rrhh.mis_ausencias_solicitar"] {
            for rol in INTERNOS {
                assert!(
                    CONCESIONES
                        .iter()
                        .any(|c| c.0 == rol && c.1 == permiso && c.3 == "propio"),
                    "{rol} sin {permiso}"
                );
            }
        }
    }
}
