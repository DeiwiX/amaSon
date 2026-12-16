//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `facturacion.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `facturacion_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se
//! conceden y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "facturacion.albaranes_ver", None, "todos"),
    ("ADMINISTRATIVO", "facturacion.albaranes_ver", None, "todos"),
    ("JEFE_DEPTO", "facturacion.albaranes_ver", None, "todos"),
    ("VENTAS", "facturacion.albaranes_ver", None, "propio"),
    ("CONTABILIDAD", "facturacion.albaranes_ver", None, "propio"),
    ("ALMACEN", "facturacion.albaranes_ver", None, "todos"),
    ("ADMIN", "facturacion.albaranes_gestionar", None, "todos"),
    (
        "JEFE_DEPTO",
        "facturacion.albaranes_gestionar",
        None,
        "propio",
    ),
    (
        "CONTABILIDAD",
        "facturacion.albaranes_gestionar",
        None,
        "propio",
    ),
    ("ADMIN", "facturacion.facturas_ver", None, "todos"),
    ("ADMINISTRATIVO", "facturacion.facturas_ver", None, "todos"),
    ("JEFE_DEPTO", "facturacion.facturas_ver", None, "todos"),
    ("CONTABILIDAD", "facturacion.facturas_ver", None, "propio"),
    ("ADMIN", "facturacion.facturas_emitir", None, "todos"),
    ("JEFE_DEPTO", "facturacion.facturas_emitir", None, "propio"),
    (
        "CONTABILIDAD",
        "facturacion.facturas_emitir",
        None,
        "propio",
    ),
    ("ADMIN", "facturacion.facturas_rectificar", None, "todos"),
    (
        "JEFE_DEPTO",
        "facturacion.facturas_rectificar",
        None,
        "propio",
    ),
    (
        "CONTABILIDAD",
        "facturacion.facturas_rectificar",
        None,
        "propio",
    ),
    ("ADMIN", "facturacion.pagos_ver", None, "todos"),
    ("JEFE_DEPTO", "facturacion.pagos_ver", None, "propio"),
    ("CONTABILIDAD", "facturacion.pagos_ver", None, "propio"),
    ("ADMIN", "facturacion.pagos_registrar", None, "todos"),
    ("JEFE_DEPTO", "facturacion.pagos_registrar", None, "propio"),
    (
        "CONTABILIDAD",
        "facturacion.pagos_registrar",
        None,
        "propio",
    ),
    (
        "ADMIN",
        "facturacion.pagos_aplazados_autorizar",
        None,
        "todos",
    ),
    (
        "JEFE_DEPTO",
        "facturacion.pagos_aplazados_autorizar",
        Some("CONT"),
        "todos",
    ),
    (
        "JEFE_DEPTO",
        "facturacion.pagos_aplazados_autorizar",
        Some("VENT"),
        "todos",
    ),
    (
        "ADMIN",
        "facturacion.reclamaciones_gestionar",
        None,
        "todos",
    ),
    (
        "JEFE_DEPTO",
        "facturacion.reclamaciones_gestionar",
        None,
        "propio",
    ),
    (
        "CONTABILIDAD",
        "facturacion.reclamaciones_gestionar",
        None,
        "propio",
    ),
    ("CLIENTE", "facturacion.mis_facturas_ver", None, "propio"),
    ("CLIENTE", "facturacion.mis_pagos_realizar", None, "propio"),
];

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_migracion_siembra_las_mismas_concesiones() {
        let sql = include_str!("../migraciones/20261216193100_facturacion_datos_iniciales.sql");
        let filas = sql.matches("SELECT '").count();
        assert_eq!(filas, CONCESIONES.len());
        for (rol, permiso, departamento, ambito) in CONCESIONES {
            let dpto = departamento.map_or("NULL".to_string(), |d| format!("'{d}'"));
            assert!(
                sql.contains(&format!("'{rol}', '{permiso}', {dpto}, '{ambito}'"))
                    || sql.contains(&format!(
                        "'{rol}' AS rol, '{permiso}' AS permiso, {dpto} AS departamento, '{ambito}'"
                    )),
                "falta {rol} {permiso}"
            );
        }
    }
}
