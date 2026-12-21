//! Núcleo del ERP amaSón.
//!
//! Servicios transversales que usan todos los módulos funcionales:
//! configuración ([`config`]), errores de dominio ([`errores`]), base de datos y
//! migraciones ([`bd`]), auditoría ([`auditoria`]), contrato y registro de módulos ([`modulo`], [`registro`]),
//! permisos con nombre ([`permisos`]), parámetros configurables ([`parametros`]), textos e
//! imágenes de la aplicación ([`contenidos`]), eventos de dominio ([`eventos`]) e importes
//! con moneda ([`importe`]).
//!
//! Regla de dependencias (ADR-0004): este crate no depende de ningún módulo ni de HTTP.

pub mod auditoria;
pub mod bd;
pub mod config;
pub mod contenidos;
pub mod errores;
pub mod eventos;
pub mod importe;
pub mod modulo;
pub mod orden;
pub mod parametros;
pub mod permisos;
pub mod registro;
pub mod version;

pub use errores::{ErrorNucleo, Resultado};
