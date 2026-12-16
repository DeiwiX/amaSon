//! Módulo de recursos humanos (RF-04, RF-118; RN-16; PI-03, PI-97, PI-98, PI-101; P-05, P-18).
//!
//! **[PROVISIONAL · PI-112]**: los datos de RR. HH. tienen la validación legal pendiente. El
//! módulo se desarrolla y se prueba solo con datos ficticios (decisión del Product Owner del
//! 16 dic 2026); no se cargan datos reales hasta que un asesor valide PI-112.
//!
//! Qué hace (primera versión según PI-101):
//! - Fichas de empleado (PI-03: los datos de un cliente, más sector y estado alta/baja), con
//!   alta, modificación, baja reactivable y eliminación definitiva (PI-98). La ficha puede
//!   enlazarse a la cuenta interna con la que el empleado entra en la aplicación (`ident`).
//! - Horario semanal con vigencia y un calendario sencillo de vacaciones y ausencias.
//! - Los empleados piden sus vacaciones y permisos desde la aplicación y administración las
//!   aprueba o las rechaza (permiso `rrhh.mis_ausencias_solicitar`, añadido a la matriz el
//!   16 dic 2026 por decisión del Product Owner).
//! - Contratos y nóminas se archivan como documentos en la gestión documental, sin cálculo de
//!   nóminas (PI-101).
//!
//! RR. HH. no es un departamento (P-18): sus datos los protegen permisos sensibles que solo tiene
//! administración (P-05), y cada consulta de una ficha o de las ausencias queda en la auditoría.
//! El departamento de un dato de RR. HH. es el del empleado: con él se comprueba el ámbito de
//! quien lo tiene «para su departamento» (los jefes, en horarios).
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`]: servicio y utilidades comunes; los casos de uso están en [`empleados`],
//!   [`horarios`], [`ausencias`] y [`documentos`].
//! - [`repositorio`]: consultas SQL sobre las tablas `rrhh_*`, siempre con parámetros.
//! - [`interfaz`]: lo que usan otros módulos (`flota` y, más adelante, `reparto`).
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod ausencias;
pub mod catalogo;
pub mod documentos;
pub mod dominio;
pub mod empleados;
pub mod horarios;
pub mod interfaz;
pub mod mi_ficha;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "rrhh";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `rrhh.dato_accion` (ADR-0011).
pub mod permiso {
    pub const EMPLEADOS_VER: &str = "rrhh.empleados_ver";
    pub const EMPLEADOS_CREAR: &str = "rrhh.empleados_crear";
    pub const EMPLEADOS_MODIFICAR: &str = "rrhh.empleados_modificar";
    pub const EMPLEADOS_DAR_BAJA: &str = "rrhh.empleados_dar_baja";
    pub const EMPLEADOS_ELIMINAR: &str = "rrhh.empleados_eliminar";
    pub const HORARIOS_VER: &str = "rrhh.horarios_ver";
    pub const HORARIOS_GESTIONAR: &str = "rrhh.horarios_gestionar";
    pub const AUSENCIAS_VER: &str = "rrhh.ausencias_ver";
    pub const AUSENCIAS_GESTIONAR: &str = "rrhh.ausencias_gestionar";
    pub const MI_FICHA_VER: &str = "rrhh.mi_ficha_ver";
    pub const MIS_AUSENCIAS_SOLICITAR: &str = "rrhh.mis_ausencias_solicitar";
}

/// Módulo «Recursos humanos».
pub struct ModuloRrhh;

impl Modulo for ModuloRrhh {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Recursos humanos",
            version: Version::new(0, 1, 0),
            dependencias: ["ident", "docs", "terceros", "notif"]
                .into_iter()
                .map(|modulo| Dependencia {
                    modulo,
                    version_minima: Version::new(0, 1, 0),
                })
                .collect(),
            permisos: vec![
                Permiso::new(
                    permiso::EMPLEADOS_VER,
                    "Consultar fichas de empleado, contratos y nóminas archivados (RF-118, PI-101)",
                ),
                Permiso::new(
                    permiso::EMPLEADOS_CREAR,
                    "Crear fichas de empleado, contratos y nóminas archivados",
                ),
                Permiso::new(
                    permiso::EMPLEADOS_MODIFICAR,
                    "Modificar fichas de empleado, contratos y nóminas archivados",
                ),
                Permiso::new(
                    permiso::EMPLEADOS_DAR_BAJA,
                    "Dar de baja y reactivar fichas de empleado (PI-98)",
                ),
                Permiso::new(
                    permiso::EMPLEADOS_ELIMINAR,
                    "Eliminar definitivamente fichas de empleado (PI-98, P-08)",
                ),
                Permiso::new(
                    permiso::HORARIOS_VER,
                    "Consultar horarios y calendario de vacaciones",
                ),
                Permiso::new(permiso::HORARIOS_GESTIONAR, "Crear y cambiar horarios"),
                Permiso::new(permiso::AUSENCIAS_VER, "Consultar ausencias y sus motivos"),
                Permiso::new(
                    permiso::AUSENCIAS_GESTIONAR,
                    "Registrar y aprobar vacaciones y ausencias",
                ),
                Permiso::new(
                    permiso::MI_FICHA_VER,
                    "Consultar su propia ficha, horario y vacaciones",
                ),
                Permiso::new(
                    permiso::MIS_AUSENCIAS_SOLICITAR,
                    "Pedir sus propias vacaciones y permisos, que aprueba administración",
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
        registro.registrar(ident::ModuloIdent).expect("dependencia");
        registro.registrar(docs::ModuloDocs).expect("dependencia");
        registro
            .registrar(terceros::ModuloTerceros)
            .expect("dependencia");
        registro.registrar(notif::ModuloNotif).expect("dependencia");
        registro.registrar(ModuloRrhh).expect("código válido");
        let activos = registro
            .resolver(&["ident", "docs", "terceros", "notif", CODIGO].map(str::to_string))
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 5);
        let declarados: Vec<&str> = ModuloRrhh
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 11);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
