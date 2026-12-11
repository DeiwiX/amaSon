//! Módulo de identidad y acceso (RF-11, RF-14, RF-16, RF-94).
//!
//! Estado: **solo dominio**. Contiene las reglas que no dependen de la base de datos: política y
//! cifrado de contraseñas ([`contrasenas`]), bloqueo por intentos fallidos ([`bloqueo`]) y el
//! modelo de permisos por rol y departamento ([`permisos`]), con un catálogo inicial provisional
//! ([`catalogo`], pendiente de PI-67).
//!
//! Las tablas, el repositorio, las sesiones y las rutas se añadirán cuando el diseño de la base de
//! datos esté revisado (ADR-0002, ADR-0009).

pub mod bloqueo;
pub mod catalogo;
pub mod contrasenas;
pub mod permisos;

use nucleo::modulo::{DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;

/// Código del módulo: prefijo de sus permisos, rutas y tablas (`ident_`).
pub const CODIGO: &str = "identidad";

/// Permisos que declara el módulo.
pub mod permiso {
    pub const USUARIOS_VER: &str = "identidad.usuarios_ver";
    pub const USUARIOS_CREAR: &str = "identidad.usuarios_crear";
    pub const USUARIOS_MODIFICAR: &str = "identidad.usuarios_modificar";
    pub const USUARIOS_DAR_BAJA: &str = "identidad.usuarios_dar_baja";
    pub const CONTRASENAS_RESTABLECER: &str = "identidad.contrasenas_restablecer";
    pub const PERMISOS_VER: &str = "identidad.permisos_ver";
    pub const PERMISOS_GESTIONAR: &str = "identidad.permisos_gestionar";
}

/// Módulo de identidad.
pub struct ModuloIdentidad;

impl Modulo for ModuloIdentidad {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Identidad y acceso",
            version: Version::new(0, 1, 0),
            dependencias: vec![],
            permisos: vec![
                Permiso::new(permiso::USUARIOS_VER, "Consultar usuarios y sus perfiles"),
                Permiso::new(permiso::USUARIOS_CREAR, "Dar de alta usuarios (PI-68)"),
                Permiso::new(permiso::USUARIOS_MODIFICAR, "Modificar datos de usuarios"),
                Permiso::new(
                    permiso::USUARIOS_DAR_BAJA,
                    "Dar de baja y reactivar usuarios (PI-98)",
                ),
                Permiso::new(
                    permiso::CONTRASENAS_RESTABLECER,
                    "Restablecer la contraseña de otro usuario (PI-69)",
                ),
                Permiso::new(
                    permiso::PERMISOS_VER,
                    "Consultar roles, departamentos y permisos",
                ),
                Permiso::new(
                    permiso::PERMISOS_GESTIONAR,
                    "Conceder y retirar permisos a roles y departamentos (RF-14, RN-17)",
                ),
            ],
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use nucleo::registro::RegistroModulos;

    #[test]
    fn el_modulo_se_registra_y_activa() {
        let mut registro = RegistroModulos::new();
        registro.registrar(ModuloIdentidad).expect("registro");
        let activos = registro
            .resolver(&[CODIGO.to_string()])
            .expect("permisos bien formados");
        assert_eq!(activos.len(), 1);
        assert_eq!(activos[0].descriptor.permisos.len(), 7);
    }
}
