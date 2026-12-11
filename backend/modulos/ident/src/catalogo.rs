//! Catálogo inicial **provisional** de departamentos, roles y permisos de identidad.
//!
//! Los códigos son los del modelo de datos de referencia (`docs/bd/modelo`): roles del §8 de los
//! requisitos v0.4 y departamentos de la empresa. Las concesiones salen de PI-68 y PI-69. La
//! matriz de permisos no está aprobada (PI-67, parcial): estos datos solo sirven de punto de
//! partida y se validarán con los responsables de gestión y logística.
//!
//! La migración `ident_datos_iniciales` siembra exactamente este catálogo (lo comprueba una
//! prueba). Una vez sembrado, los permisos se conceden y retiran a mano desde la aplicación
//! (RN-17); el catálogo no se vuelve a aplicar.

use crate::permiso as p;
use crate::permisos::{Ambito, Concesion, MatrizPermisos};

/// Departamentos iniciales: (código, nombre).
pub const DEPARTAMENTOS: &[(&str, &str)] = &[
    ("ADM", "Administración"),
    ("COMP", "Compras"),
    ("VENT", "Ventas"),
    ("CONT", "Contabilidad"),
    ("LOG", "Logística"),
    ("ALM", "Almacén"),
    ("RRHH", "Recursos humanos"),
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
/// - Gestionar permisos: administrador (§8: «gestión del sistema, permisos y colaboradores»).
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
}
