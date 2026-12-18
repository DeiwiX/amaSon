//! Módulo de puntos de recogida (RF-58, RF-17, RF-61, RF-63, RN-13; PI-41 a PI-47, PI-98, P-14).
//!
//! Estado: **casos de uso**. Comercios colaboradores que actúan como punto de recogida y sus
//! horarios: alta a partir de la solicitud del comercio (RN-13), consulta, modificación,
//! horario, activar y desactivar (RF-58), cuenta del comercio, baja, reactivación y eliminación
//! (PI-98), la ficha del propio punto para el comercio (P-14) y la consulta pública de puntos
//! disponibles (RF-63, propuesta). El correo usa los puntos de alta como colaboradores validados
//! (RF-95, PI-114). Los paquetes del punto (RF-64) llegarán con el módulo de envíos.
//!
//! Las migraciones son copia fiel del modelo de datos de referencia
//! (`docs/bd/modelo/sql/07_puntos.sql`) y siembran los permisos y las concesiones de las filas
//! `puntos.*` de la matriz aprobada (PI-67), que [`catalogo`] repite para comprobarlo.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`] y [`puntos`]: casos de uso; comprueban permisos, abren la transacción y llaman
//!   al repositorio.
//! - [`repositorio`]: consultas SQL sobre las tablas `puntos_*`, siempre con parámetros.
//!
//! La dirección del punto y la solicitud de la que sale son de `terceros`, y la cuenta del
//! comercio de `ident`: se usan por su interfaz pública. El módulo no sabe nada de HTTP: sus
//! rutas se montan en el crate `api`.

pub mod catalogo;
pub mod dominio;
pub mod interfaz;
pub mod puntos;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "puntos";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `puntos.dato_accion` (ADR-0011).
pub mod permiso {
    pub const PUNTOS_VER: &str = "puntos.puntos_ver";
    pub const PUNTOS_CREAR: &str = "puntos.puntos_crear";
    pub const PUNTOS_MODIFICAR: &str = "puntos.puntos_modificar";
    pub const PUNTOS_DAR_BAJA: &str = "puntos.puntos_dar_baja";
    pub const PUNTOS_ELIMINAR: &str = "puntos.puntos_eliminar";
    pub const MI_PUNTO_GESTIONAR: &str = "puntos.mi_punto_gestionar";
}

/// Módulo «Puntos de recogida».
pub struct ModuloPuntos;

impl Modulo for ModuloPuntos {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Puntos de recogida",
            version: Version::new(0, 1, 0),
            dependencias: vec![
                Dependencia {
                    modulo: "ident",
                    version_minima: Version::new(0, 1, 0),
                },
                Dependencia {
                    modulo: "terceros",
                    version_minima: Version::new(0, 1, 0),
                },
            ],
            permisos: vec![
                Permiso::new(
                    permiso::PUNTOS_VER,
                    "Consultar puntos de recogida y horarios",
                ),
                Permiso::new(
                    permiso::PUNTOS_CREAR,
                    "Dar de alta un comercio colaborador como punto (RN-13)",
                ),
                Permiso::new(
                    permiso::PUNTOS_MODIFICAR,
                    "Modificar datos y horarios de un punto",
                ),
                Permiso::new(permiso::PUNTOS_DAR_BAJA, "Dar de baja y reactivar un punto"),
                Permiso::new(
                    permiso::PUNTOS_ELIMINAR,
                    "Eliminar definitivamente un punto (P-08)",
                ),
                Permiso::new(
                    permiso::MI_PUNTO_GESTIONAR,
                    "Ver y registrar los paquetes de su punto: código, destinatario y estado (P-14)",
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
        registro.registrar(ModuloPuntos).expect("código válido");
        let activos = registro
            .resolver(&[
                "ident".to_string(),
                "docs".to_string(),
                "terceros".to_string(),
                CODIGO.to_string(),
            ])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 4);
        let declarados: Vec<&str> = ModuloPuntos
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 6);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
