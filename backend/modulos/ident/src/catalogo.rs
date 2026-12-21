//! Catálogo inicial **provisional** de departamentos, roles y permisos de identidad.
//!
//! Los códigos son los del modelo de datos de referencia (`docs/bd/modelo`): roles del §8 de los
//! requisitos v0.4 y departamentos de la empresa. Las concesiones aplican las reglas de permisos
//! decididas el 13 dic 2026 (requisitos §8.1, P-01 a P-23) y coinciden con las filas `ident.*` de
//! la matriz propuesta (`docs/requisitos/permisos/matriz-permisos.md`). La matriz no está
//! aprobada hasta que la revisen los jefes de departamento (PI-67, parcial).
//!
//! Las migraciones `ident_datos_iniciales` e `ident_permisos_decididos` siembran exactamente este
//! catálogo (lo comprueba una prueba). Una vez sembrado, los permisos se conceden y retiran a mano desde la aplicación
//! (RN-17); el catálogo no se vuelve a aplicar.

use crate::permiso as p;
use crate::permisos::{Ambito, Concesion, MatrizPermisos};

/// Departamentos iniciales: (código, nombre).
///
/// Recursos humanos no es un departamento: queda dentro de administración (P-18).
pub const DEPARTAMENTOS: &[(&str, &str)] = &[
    ("ADM", "Administración"),
    ("COMP", "Compras"),
    ("VENT", "Ventas"),
    ("CONT", "Contabilidad"),
    ("LOG", "Logística"),
    ("ALM", "Almacén"),
];

/// Roles iniciales del §8: (código, nombre, es interno).
///
/// El cliente no registrado no figura: no tiene cuenta y accede con un código de un solo uso
/// (PI-70, PI-71).
pub const ROLES: &[(&str, &str, bool)] = &[
    ("SUPERADMIN", "Superadministrador", true),
    ("ADMIN", "Administrador", true),
    ("ADMINISTRATIVO", "Administrativo", true),
    ("LOGISTICA", "Empleado de logística", true),
    ("ALMACEN", "Empleado de almacén", true),
    ("REPARTIDOR", "Repartidor", true),
    ("CLIENTE", "Cliente registrado", false),
    ("COMERCIO", "Comercio colaborador", false),
    ("COMPRAS", "Empleado de compras", true),
    ("VENTAS", "Empleado de ventas", true),
    ("CONTABILIDAD", "Empleado de contabilidad", true),
    ("JEFE_DEPTO", "Jefe de departamento", true),
];

/// Concesiones iniciales de los permisos de identidad.
///
/// - El superadministrador no necesita concesiones: lo puede todo (RF-11).
/// - Altas de usuarios: administración y jefatura (PI-68); la jefatura, solo en su departamento.
/// - Restablecer contraseñas: administración (PI-69).
/// - Gestionar permisos: administrador (§8: «gestión del sistema, permisos y colaboradores»; P-04).
/// - Bajas de usuario: administración; el jefe las solicita (P-13).
/// - Eliminación definitiva de usuarios: administrador (P-08); los jefes no, por P-13.
/// - Roles: el administrador crea roles nuevos (P-20) y asigna cualquiera salvo el de
///   superadministrador; el jefe asigna roles de empleado en su departamento (P-12).
/// - Auditoría: administración, toda; cada jefe, la de su departamento (P-11).
/// - Parámetros del sistema: sin concesiones, solo el superadministrador (P-07).
pub fn concesiones_iniciales() -> Vec<Concesion> {
    let c = Concesion::new;
    let propio = Ambito::DepartamentoPropio;
    vec![
        c("ADMIN", None, p::USUARIOS_VER, Ambito::Todos),
        c("ADMIN", None, p::USUARIOS_CREAR, Ambito::Todos),
        c("ADMIN", None, p::USUARIOS_MODIFICAR, Ambito::Todos),
        c("ADMIN", None, p::USUARIOS_DAR_BAJA, Ambito::Todos),
        c("ADMIN", None, p::CONTRASENAS_RESTABLECER, Ambito::Todos),
        c("ADMIN", None, p::PERMISOS_VER, Ambito::Todos),
        c("ADMIN", None, p::PERMISOS_GESTIONAR, Ambito::Todos),
        c("JEFE_DEPTO", None, p::USUARIOS_VER, propio),
        c("JEFE_DEPTO", None, p::USUARIOS_CREAR, propio),
        c("JEFE_DEPTO", None, p::USUARIOS_MODIFICAR, propio),
        c("JEFE_DEPTO", None, p::PERMISOS_VER, propio),
        c("ADMINISTRATIVO", None, p::USUARIOS_VER, Ambito::Todos),
        c("ADMIN", None, p::USUARIOS_ELIMINAR, Ambito::Todos),
        c("ADMIN", None, p::ROLES_ASIGNAR, Ambito::Todos),
        c("ADMIN", None, p::ROLES_GESTIONAR, Ambito::Todos),
        c("ADMIN", None, p::AUDITORIA_VER, Ambito::Todos),
        c("JEFE_DEPTO", None, p::ROLES_ASIGNAR, propio),
        // P-11 cambiada en la hoja del cliente (21 dic 2026): la auditoría, solo administración.
        // Textos e imágenes de la aplicación (RF-140, PI-115), 14 dic 2026.
        c("ADMIN", None, p::CONTENIDOS_GESTIONAR, Ambito::Todos),
    ]
}

/// Matriz inicial provisional.
pub fn matriz_inicial() -> MatrizPermisos {
    MatrizPermisos::new(concesiones_iniciales())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::permisos::{ROL_SUPERADMIN, RolAsignado, Sujeto};
    use crate::{ModuloIdent, permiso};
    use nucleo::modulo::Modulo;
    use std::collections::HashSet;

    fn sujeto(rol: &str, departamento: Option<&str>) -> Sujeto {
        Sujeto {
            usuario_id: 7,
            activo: true,
            roles: vec![RolAsignado::new(rol, departamento)],
        }
    }

    #[test]
    fn el_catalogo_es_coherente() {
        let roles: HashSet<_> = ROLES.iter().map(|r| r.0).collect();
        let deps: HashSet<_> = DEPARTAMENTOS.iter().map(|d| d.0).collect();
        assert_eq!(roles.len(), ROLES.len(), "roles duplicados");
        assert_eq!(deps.len(), DEPARTAMENTOS.len(), "departamentos duplicados");
        assert!(roles.contains(ROL_SUPERADMIN));
        let declarados: HashSet<_> = ModuloIdent
            .descriptor()
            .permisos
            .iter()
            .map(|x| x.codigo)
            .collect();
        for c in concesiones_iniciales() {
            assert!(roles.contains(c.rol.as_str()), "rol desconocido: {}", c.rol);
            assert!(
                declarados.contains(c.permiso.as_str()),
                "permiso no declarado: {}",
                c.permiso
            );
            if let Some(d) = &c.departamento {
                assert!(deps.contains(d.as_str()), "departamento desconocido: {d}");
            }
        }
    }

    #[test]
    fn altas_y_contrasenas_segun_pi_68_y_pi_69() {
        let m = matriz_inicial();
        let admin = sujeto("ADMIN", Some("ADM"));
        let jefe = sujeto("JEFE_DEPTO", Some("VENT"));
        let vendedor = sujeto("VENTAS", Some("VENT"));

        assert!(m.puede(&admin, permiso::USUARIOS_CREAR, Some("COMP")));
        assert!(m.puede(&jefe, permiso::USUARIOS_CREAR, Some("VENT")));
        assert!(!m.puede(&jefe, permiso::USUARIOS_CREAR, Some("COMP")));
        assert!(!m.puede(&vendedor, permiso::USUARIOS_CREAR, Some("VENT")));

        assert!(m.puede(&admin, permiso::CONTRASENAS_RESTABLECER, None));
        assert!(!m.puede(&jefe, permiso::CONTRASENAS_RESTABLECER, Some("VENT")));
        assert!(!m.puede(&jefe, permiso::PERMISOS_GESTIONAR, None));

        // Los roles externos no tienen ningún permiso de identidad.
        let cliente = sujeto("CLIENTE", None);
        assert!(!m.puede(&cliente, permiso::USUARIOS_VER, None));
    }

    #[test]
    fn reglas_decididas_el_13_de_diciembre() {
        let m = matriz_inicial();
        let superadmin = sujeto(ROL_SUPERADMIN, None);
        let admin = sujeto("ADMIN", Some("ADM"));
        let jefe = sujeto("JEFE_DEPTO", Some("VENT"));
        let vendedor = sujeto("VENTAS", Some("VENT"));

        // P-13: las bajas de usuario son de administración; el jefe las solicita.
        assert!(m.puede(&admin, permiso::USUARIOS_DAR_BAJA, Some("VENT")));
        assert!(!m.puede(&jefe, permiso::USUARIOS_DAR_BAJA, Some("VENT")));
        // P-08: el administrador elimina definitivamente; el jefe no elimina usuarios.
        assert!(m.puede(&admin, permiso::USUARIOS_ELIMINAR, Some("LOG")));
        assert!(!m.puede(&jefe, permiso::USUARIOS_ELIMINAR, Some("VENT")));
        // P-11 (cambiada el 21 dic 2026): la auditoría, solo administración; el jefe, nada.
        assert!(m.puede(&admin, permiso::AUDITORIA_VER, Some("CONT")));
        assert!(!m.puede(&jefe, permiso::AUDITORIA_VER, Some("VENT")));
        assert!(!m.puede(&jefe, permiso::AUDITORIA_VER, Some("CONT")));
        assert!(!m.puede(&vendedor, permiso::AUDITORIA_VER, Some("VENT")));
        // P-12 y P-20: el jefe asigna roles en su departamento; crear roles, el administrador.
        assert!(m.puede(&jefe, permiso::ROLES_ASIGNAR, Some("VENT")));
        assert!(!m.puede(&jefe, permiso::ROLES_ASIGNAR, Some("ALM")));
        assert!(m.puede(&admin, permiso::ROLES_GESTIONAR, None));
        assert!(!m.puede(&jefe, permiso::ROLES_GESTIONAR, None));
        // P-04: solo administración concede permisos.
        assert!(!m.puede(&jefe, permiso::PERMISOS_GESTIONAR, Some("VENT")));
        // P-07: los parámetros del sistema, solo el superadministrador.
        assert!(!m.puede(&admin, permiso::PARAMETROS_GESTIONAR, None));
        assert!(m.puede(&superadmin, permiso::PARAMETROS_GESTIONAR, None));
        // P-18: recursos humanos no es un departamento.
        assert!(!DEPARTAMENTOS.iter().any(|d| d.0 == "RRHH"));
    }
}
