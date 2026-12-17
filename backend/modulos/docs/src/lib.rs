//! Módulo de gestión documental (RF-02, RF-102, RF-103, RF-106, RF-149, RN-18, RNF-08; PI-91,
//! PI-92, PI-93, PI-94, PI-96).
//!
//! Estado: **casos de uso**. Carpetas con privilegios por rama para usuarios y roles
//! ([`carpetas`], [`privilegios`], [`asignaciones`]; RF-149, ADR-0024); documentos con
//! versiones, propiedades libres, vínculos con registros de otros módulos, búsqueda, descarga
//! con comprobación de huella, papelera de una semana y eliminación definitiva
//! ([`documentos`]); la zona de documentos de cada cliente, con su parte privada y su parte
//! pública ([`zonas`]; RF-150, RN-28); y una [`interfaz`] para que otros módulos (el correo, para sus adjuntos)
//! guarden y lean ficheros. Los ficheros están en el [`almacen`]: de momento un directorio del
//! servidor (ADR-0020).
//!
//! Las migraciones son copia fiel del modelo de datos de referencia
//! (`docs/bd/modelo/sql/03_docs.sql`) y siembran los permisos y las concesiones de las filas
//! `docs.*` de la matriz aprobada (PI-67), que [`catalogo`] repite para comprobarlo.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`]: el servicio y la comprobación de permisos; los casos de uso están en
//!   [`carpetas`] y [`documentos`].
//! - [`repositorio`]: consultas SQL sobre las tablas `docs_*`, siempre con parámetros.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod almacen;
pub mod asignaciones;
pub mod carpetas;
pub mod catalogo;
pub mod documentos;
pub mod dominio;
pub mod interfaz;
pub mod privilegios;
pub mod repositorio;
pub mod servicio;
pub mod zonas;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "docs";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `docs.dato_accion` (ADR-0011).
pub mod permiso {
    pub const DOCUMENTOS_VER: &str = "docs.documentos_ver";
    pub const DOCUMENTOS_CREAR: &str = "docs.documentos_crear";
    pub const DOCUMENTOS_MODIFICAR: &str = "docs.documentos_modificar";
    pub const DOCUMENTOS_DAR_BAJA: &str = "docs.documentos_dar_baja";
    pub const DOCUMENTOS_ELIMINAR: &str = "docs.documentos_eliminar";
    pub const MI_ZONA_USAR: &str = "docs.mi_zona_usar";
}

/// Módulo «Gestión documental».
pub struct ModuloDocs;

impl Modulo for ModuloDocs {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Gestión documental",
            version: Version::new(0, 4, 0),
            dependencias: vec![Dependencia {
                modulo: "ident",
                version_minima: Version::new(0, 1, 0),
            }],
            permisos: vec![
                Permiso::new(
                    permiso::DOCUMENTOS_VER,
                    "Consultar y descargar carpetas y documentos (RF-16, RN-24)",
                ),
                Permiso::new(
                    permiso::DOCUMENTOS_CREAR,
                    "Crear carpetas y subir documentos",
                ),
                Permiso::new(
                    permiso::DOCUMENTOS_MODIFICAR,
                    "Editar, renombrar, mover y versionar documentos (PI-92)",
                ),
                Permiso::new(
                    permiso::DOCUMENTOS_DAR_BAJA,
                    "Enviar a la papelera y restaurar durante una semana (PI-93)",
                ),
                Permiso::new(
                    permiso::DOCUMENTOS_ELIMINAR,
                    "Eliminar definitivamente o vaciar la papelera antes de plazo (P-08)",
                ),
                Permiso::new(
                    permiso::MI_ZONA_USAR,
                    "Subir y consultar sus propios archivos en la parte pública de su zona de documentos (RF-150, RN-28)",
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
        registro.registrar(ModuloDocs).expect("código válido");
        let activos = registro
            .resolver(&["ident".to_string(), CODIGO.to_string()])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 2);
        let declarados: Vec<&str> = ModuloDocs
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
