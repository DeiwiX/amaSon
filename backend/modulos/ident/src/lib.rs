//! Módulo de identidad y acceso (RF-11, RF-14, RF-16, RF-94).
//!
//! Estado: **dominio, tablas y casos de uso**. Contiene las reglas que no dependen de la base de datos (política
//! y cifrado de contraseñas en [`contrasenas`], bloqueo por intentos fallidos en [`bloqueo`] y el
//! modelo de permisos por rol y departamento en [`permisos`]), el catálogo inicial ([`catalogo`],
//! según las reglas del §8.1 de los requisitos y la matriz aprobada, PI-67) y las migraciones de
//! las tablas `ident_*`, tomadas del modelo de datos de referencia (`docs/bd/modelo`).
//!
//! Los casos de uso de sesión, contraseñas y alta de usuarios están en [`servicio`]; el listado,
//! la modificación, las bajas, la eliminación y la asignación de roles, en [`gestion`]; los roles, el catálogo de permisos y las
//! concesiones, en [`roles`]; la consulta de la auditoría, en [`auditoria`]; los parámetros del sistema, en
//! [`parametros`]; la gestión de los textos e imágenes de la aplicación (RF-140), en [`contenidos`]. Todos trabajan sobre
//! [`repositorio`] y [`tokens`]. Las rutas HTTP se montan en el crate `api` (propuesta, ADR-0010).

pub mod auditoria;
pub mod auditoria_exportar;
pub mod bloqueo;
pub mod cache;
pub mod catalogo;
pub mod contenidos;
pub mod contrasenas;
pub mod gestion;
pub mod interfaz;
pub mod parametros;
pub mod permisos;
pub mod repositorio;
pub mod roles;
pub mod servicio;
pub mod tokens;

use nucleo::modulo::{DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, rutas y tablas (`ident_`).
pub const CODIGO: &str = "ident";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `modulo.dato_accion` (ADR-0011).
pub mod permiso {
    pub const USUARIOS_VER: &str = "ident.usuarios_ver";
    pub const USUARIOS_CREAR: &str = "ident.usuarios_crear";
    pub const USUARIOS_MODIFICAR: &str = "ident.usuarios_modificar";
    pub const USUARIOS_DAR_BAJA: &str = "ident.usuarios_dar_baja";
    pub const USUARIOS_ELIMINAR: &str = "ident.usuarios_eliminar";
    pub const CONTRASENAS_RESTABLECER: &str = "ident.contrasenas_restablecer";
    pub const PERMISOS_VER: &str = "ident.permisos_ver";
    pub const PERMISOS_GESTIONAR: &str = "ident.permisos_gestionar";
    pub const ROLES_ASIGNAR: &str = "ident.roles_asignar";
    pub const ROLES_GESTIONAR: &str = "ident.roles_gestionar";
    pub const AUDITORIA_VER: &str = "ident.auditoria_ver";
    pub const PARAMETROS_GESTIONAR: &str = "ident.parametros_gestionar";
    /// Textos e imágenes de la aplicación (RF-140, PI-115); ver [`crate::contenidos`].
    pub const CONTENIDOS_GESTIONAR: &str = "ident.contenidos_gestionar";
}

/// Módulo de identidad.
pub struct ModuloIdent;

impl Modulo for ModuloIdent {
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
                Permiso::new(
                    permiso::USUARIOS_ELIMINAR,
                    "Eliminar definitivamente usuarios (PI-98)",
                ),
                Permiso::new(
                    permiso::ROLES_ASIGNAR,
                    "Asignar y retirar roles a usuarios, con fecha de fin opcional",
                ),
                Permiso::new(
                    permiso::ROLES_GESTIONAR,
                    "Crear, modificar y dar de baja roles que no son de sistema",
                ),
                Permiso::new(
                    permiso::AUDITORIA_VER,
                    "Consultar la auditoría (RF-106, PI-94)",
                ),
                Permiso::new(
                    permiso::PARAMETROS_GESTIONAR,
                    "Cambiar los parámetros del sistema",
                ),
                Permiso::new(
                    permiso::CONTENIDOS_GESTIONAR,
                    "Modificar los textos e imágenes de la aplicación, ver su historial y restaurarlos (RF-140, PI-115)",
                ),
            ],
        }
    }

    fn migraciones(&self) -> Option<&'static Migrator> {
        Some(&MIGRACIONES)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use nucleo::registro::RegistroModulos;

    #[test]
    fn el_modulo_se_registra_y_activa() {
        let mut registro = RegistroModulos::new();
        registro.registrar(ModuloIdent).expect("registro");
        let activos = registro
            .resolver(&[CODIGO.to_string()])
            .expect("permisos bien formados");
        assert_eq!(activos.len(), 1);
        assert_eq!(activos[0].descriptor.permisos.len(), 13);
    }
}
