//! Contrato que implementa cada módulo funcional (ADR-0001, ADR-0005).

use sqlx::migrate::Migrator;

use crate::permisos::Permiso;
use crate::version::Version;

/// Dependencia de un módulo respecto a otro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependencia {
    pub modulo: &'static str,
    /// Versión mínima compatible (misma versión mayor).
    pub version_minima: Version,
}

/// Datos con los que un módulo se presenta al núcleo.
#[derive(Debug, Clone)]
pub struct DescriptorModulo {
    /// Código único en minúsculas ASCII (`correo`, `identidad`). Se usa en rutas, permisos y tablas.
    pub codigo: &'static str,
    pub nombre: &'static str,
    pub version: Version,
    pub dependencias: Vec<Dependencia>,
    pub permisos: Vec<Permiso>,
}

/// Contrato común de los módulos.
///
/// Los módulos no saben nada de HTTP: sus rutas las monta el crate `api` solo si el módulo
/// está activo. Desactivar un módulo nunca borra sus datos (RNF-08).
pub trait Modulo: Send + Sync {
    /// Identidad, versión, dependencias y permisos del módulo.
    fn descriptor(&self) -> DescriptorModulo;

    /// Migraciones propias del módulo (carpeta `migraciones/` del crate), si tiene tablas.
    /// Cada fichero lleva prefijo de fecha y hora para no chocar con otros módulos.
    fn migraciones(&self) -> Option<&'static Migrator> {
        None
    }
}
