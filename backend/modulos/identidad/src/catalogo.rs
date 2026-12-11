//! Catálogo inicial **provisional** de departamentos, roles y permisos de identidad.
//!
//! Sale de los roles del §8 y de los departamentos del §1 de los requisitos v0.4, y de las
//! respuestas PI-68 y PI-69. La matriz de permisos no está aprobada (PI-67, parcial): estos datos
//! solo sirven de punto de partida para sembrar la base de datos y probar el MVP, y se validarán
//! con los responsables de gestión y logística. Una vez sembrados, los permisos se conceden y
//! retiran a mano desde la aplicación (RN-17); este catálogo no se vuelve a aplicar.

use crate::permiso as p;
use crate::permisos::{Ambito, Concesion, MatrizPermisos};

/// Departamentos iniciales: (código, nombre).
pub const DEPARTAMENTOS: &[(&str, &str)] = &[
    ("administracion", "Administración"),
    ("compras", "Compras"),
    ("ventas", "Ventas"),
    ("contabilidad", "Contabilidad"),
    ("logistica", "Logística"),
    ("almacen", "Almacén"),
];

/// Roles iniciales del §8: (código, nombre, es interno).
///
/// De los trece perfiles del §8 faltan dos a propósito: el superadministrador, que no es un rol
/// con concesiones sino una marca del usuario (RF-11), y el cliente no registrado, que no tiene
/// cuenta y accede con un código de un solo uso (PI-71).
pub const ROLES: &[(&str, &str, bool)] = &[
    ("administrador", "Administrador", true),
    ("administrativo", "Administrativo", true),
    ("jefe_departamento", "Jefe de departamento", true),
    ("empleado_logistica", "Empleado de logística", true),
    ("empleado_almacen", "Empleado de almacén", true),
    ("empleado_compras", "Empleado de compras", true),
    ("empleado_ventas", "Empleado de ventas", true),
    ("empleado_contabilidad", "Empleado de contabilidad", true),
    ("repartidor", "Repartidor", true),
    ("cliente_registrado", "Cliente registrado", false),
    ("comercio_colaborador", "Comercio colaborador", false),
];

/// Concesiones iniciales de los permisos de identidad.
///
/// - Altas de usuarios: administración y jefatura (PI-68); la jefatura, solo en su departamento.
/// - Restablecer contraseñas: administración (PI-69).
/// - Gestionar permisos: administrador (§8: «gestión del sistema, permisos y colaboradores»).
pub fn concesiones_iniciales() -> Vec<Concesion> {
    let c = Concesion::new;
    vec![
        c("administrador", None, p::USUARIOS_VER, Ambito::Todos),
        c("administrador", None, p::USUARIOS_CREAR, Ambito::Todos),
        c("administrador", None, p::USUARIOS_MODIFICAR, Ambito::Todos),
        c("administrador", None, p::USUARIOS_DAR_BAJA, Ambito::Todos),
        c(
            "administrador",
            None,
            p::CONTRASENAS_RESTABLECER,
            Ambito::Todos,
        ),
        c("administrador", None, p::PERMISOS_VER, Ambito::Todos),
        c("administrador", None, p::PERMISOS_GESTIONAR, Ambito::Todos),
        c(
            "jefe_departamento",
            None,
            p::USUARIOS_VER,
            Ambito::DepartamentoPropio,
        ),
        c(
            "jefe_departamento",
            None,
            p::USUARIOS_CREAR,
            Ambito::DepartamentoPropio,
        ),
        c(
            "jefe_departamento",
            None,
            p::USUARIOS_MODIFICAR,
            Ambito::DepartamentoPropio,
        ),
        c(
            "jefe_departamento",
            None,
            p::PERMISOS_VER,
            Ambito::DepartamentoPropio,
        ),
        c("administrativo", None, p::USUARIOS_VER, Ambito::Todos),
    ]
}

/// Matriz inicial provisional.
pub fn matriz_inicial() -> MatrizPermisos {
    MatrizPermisos::new(concesiones_iniciales())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::permisos::Sujeto;
    use crate::{ModuloIdentidad, permiso};
    use nucleo::modulo::Modulo;
    use std::collections::HashSet;

    fn sujeto(rol: &str, departamento: Option<&str>) -> Sujeto {
        Sujeto {
            usuario_id: 7,
            activo: true,
            superadministrador: false,
            roles: vec![rol.into()],
            departamento: departamento.map(Into::into),
        }
    }

    #[test]
    fn el_catalogo_es_coherente() {
        let roles: HashSet<_> = ROLES.iter().map(|r| r.0).collect();
        let deps: HashSet<_> = DEPARTAMENTOS.iter().map(|d| d.0).collect();
        assert_eq!(roles.len(), ROLES.len(), "roles duplicados");
        assert_eq!(deps.len(), DEPARTAMENTOS.len(), "departamentos duplicados");
        let declarados: HashSet<_> = ModuloIdentidad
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
        let admin = sujeto("administrador", Some("administracion"));
        let jefe = sujeto("jefe_departamento", Some("ventas"));
        let vendedor = sujeto("empleado_ventas", Some("ventas"));

        assert!(m.puede(&admin, permiso::USUARIOS_CREAR, Some("compras")));
        assert!(m.puede(&jefe, permiso::USUARIOS_CREAR, Some("ventas")));
        assert!(!m.puede(&jefe, permiso::USUARIOS_CREAR, Some("compras")));
        assert!(!m.puede(&vendedor, permiso::USUARIOS_CREAR, Some("ventas")));

        assert!(m.puede(&admin, permiso::CONTRASENAS_RESTABLECER, None));
        assert!(!m.puede(&jefe, permiso::CONTRASENAS_RESTABLECER, Some("ventas")));
        assert!(!m.puede(&jefe, permiso::PERMISOS_GESTIONAR, None));

        // Los roles externos no tienen ningún permiso de identidad.
        let cliente = sujeto("cliente_registrado", None);
        assert!(!m.puede(&cliente, permiso::USUARIOS_VER, None));
    }
}
