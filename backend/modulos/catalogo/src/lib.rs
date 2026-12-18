//! Módulo del catálogo de artículos (RF-05, RF-113, RF-114).
//!
//! Estado: **tablas, permisos y casos de uso**. Fichas de artículos con su precio de venta e
//! impuesto (PI-04, PI-97), los proveedores que sirven cada artículo con su precio de compra y el
//! preferente (PI-99), los tipos de impuesto (PI-104) y la baja lógica y la eliminación
//! definitiva (PI-98).
//!
//! Las migraciones son copia fiel del modelo de datos de referencia
//! (`docs/bd/modelo/sql/09_catalogo.sql`) y siembran los permisos y las concesiones de las filas
//! `catalogo.*` de la matriz aprobada (PI-67), que [`catalogo`] repite para comprobarlo.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`]: servicio del módulo y utilidades comunes de los casos de uso, que están en
//!   [`articulos`], [`imagenes`], [`proveedores`] e [`impuestos`].
//! - [`repositorio`]: consultas SQL sobre las tablas `catalogo_*`, siempre con parámetros.
//! - [`interfaz`]: lo que pueden pedir otros módulos (pedidos, almacén, compras…).
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod articulos;
pub mod catalogo;
pub mod dominio;
pub mod imagenes;
pub mod impuestos;
pub mod interfaz;
pub mod proveedores;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "catalogo";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `catalogo.dato_accion` (ADR-0011).
pub mod permiso {
    pub const ARTICULOS_VER: &str = "catalogo.articulos_ver";
    pub const ARTICULOS_CREAR: &str = "catalogo.articulos_crear";
    pub const ARTICULOS_MODIFICAR: &str = "catalogo.articulos_modificar";
    pub const ARTICULOS_DAR_BAJA: &str = "catalogo.articulos_dar_baja";
    pub const ARTICULOS_ELIMINAR: &str = "catalogo.articulos_eliminar";
    pub const IMPUESTOS_GESTIONAR: &str = "catalogo.impuestos_gestionar";
}

/// Módulo «Catálogo de artículos».
pub struct ModuloCatalogo;

impl Modulo for ModuloCatalogo {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Catálogo de artículos",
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
                    permiso::ARTICULOS_VER,
                    "Consultar artículos y sus proveedores",
                ),
                Permiso::new(
                    permiso::ARTICULOS_CREAR,
                    "Crear artículos y sus proveedores",
                ),
                Permiso::new(
                    permiso::ARTICULOS_MODIFICAR,
                    "Modificar artículos y sus proveedores",
                ),
                Permiso::new(
                    permiso::ARTICULOS_DAR_BAJA,
                    "Dar de baja y reactivar artículos y sus proveedores (PI-98)",
                ),
                Permiso::new(
                    permiso::ARTICULOS_ELIMINAR,
                    "Eliminar definitivamente artículos y sus proveedores (PI-98, P-08)",
                ),
                Permiso::new(
                    permiso::IMPUESTOS_GESTIONAR,
                    "Mantener los tipos de impuesto",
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
        registro.registrar(ModuloCatalogo).expect("código válido");
        let activos = registro
            .resolver(&[
                "ident".to_string(),
                "docs".to_string(),
                "terceros".to_string(),
                CODIGO.to_string(),
            ])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 4);
        let declarados: Vec<&str> = ModuloCatalogo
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
