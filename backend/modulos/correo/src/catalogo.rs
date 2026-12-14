//! Concesiones iniciales de los permisos del módulo.
//!
//! Son las filas `correo.*` de la matriz de permisos aprobada
//! (`docs/requisitos/permisos/matriz-permisos.md`, PI-67) y lo que siembra la migración
//! `correo_datos_iniciales` (lo comprueba una prueba). Una vez sembradas, los permisos se conceden
//! y se retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

/// (rol, permiso, departamento, ámbito). Con departamento, la concesión vale solo para quien
/// tiene el rol en él. El superadministrador no figura: lo puede todo (RF-11).
pub const CONCESIONES: &[(&str, &str, Option<&str>, &str)] = &[
    ("ADMIN", "correo.mi_buzon_usar", None, "propio"),
    ("ADMINISTRATIVO", "correo.mi_buzon_usar", None, "propio"),
    ("JEFE_DEPTO", "correo.mi_buzon_usar", None, "propio"),
    ("COMPRAS", "correo.mi_buzon_usar", None, "propio"),
    ("VENTAS", "correo.mi_buzon_usar", None, "propio"),
    ("CONTABILIDAD", "correo.mi_buzon_usar", None, "propio"),
    ("LOGISTICA", "correo.mi_buzon_usar", None, "propio"),
    ("ALMACEN", "correo.mi_buzon_usar", None, "propio"),
    ("REPARTIDOR", "correo.mi_buzon_usar", None, "propio"),
    ("ADMIN", "correo.buzon_departamento_usar", None, "todos"),
    (
        "ADMINISTRATIVO",
        "correo.buzon_departamento_usar",
        None,
        "propio",
    ),
    (
        "JEFE_DEPTO",
        "correo.buzon_departamento_usar",
        None,
        "propio",
    ),
    ("COMPRAS", "correo.buzon_departamento_usar", None, "propio"),
    ("VENTAS", "correo.buzon_departamento_usar", None, "propio"),
    (
        "CONTABILIDAD",
        "correo.buzon_departamento_usar",
        None,
        "propio",
    ),
    (
        "LOGISTICA",
        "correo.buzon_departamento_usar",
        None,
        "propio",
    ),
    ("ALMACEN", "correo.buzon_departamento_usar", None, "propio"),
    ("ADMIN", "correo.externo_usar", None, "todos"),
    ("JEFE_DEPTO", "correo.externo_usar", None, "propio"),
    ("ADMIN", "correo.cuentas_gestionar", None, "todos"),
    (
        "ADMIN",
        "correo.contactos_confianza_gestionar",
        None,
        "todos",
    ),
    (
        "JEFE_DEPTO",
        "correo.contactos_confianza_gestionar",
        None,
        "propio",
    ),
    ("ADMIN", "correo.reglas_gestionar", None, "todos"),
    ("ADMIN", "correo.programa_enviar", None, "todos"),
    ("JEFE_DEPTO", "correo.programa_enviar", None, "propio"),
];
