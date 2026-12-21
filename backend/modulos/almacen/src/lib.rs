//! Módulo de almacén e inventario (RF-114, RF-117; PI-16, PI-17, PI-18, PI-19, PI-22, PI-97,
//! PI-100).
//!
//! Estado: **tablas, permisos y casos de uso**. Almacenes con su dirección y sus ubicaciones
//! (PI-17, PI-18); existencias por artículo y almacén calculadas con los movimientos de entrada,
//! salida, ajuste, devolución, recuento y merma (PI-19, PI-22, PI-100), que solo se añaden
//! (RNF-08); y alertas de existencias bajas con umbral por artículo o general (RF-117, PI-100).
//!
//! Compras, facturación y envíos registran sus movimientos por [`interfaz`], citando el documento
//! que los origina. Las compras del Marketplace reservan existencias (`cantidad_reservada`, tabla
//! `almacen_reserva`): se descuentan con una salida cuando la orden sale del almacén y se liberan
//! si se cancela antes ([`interfaz::reservar_para_pedido`], **[PROVISIONAL · PI-120, HU-19]**).
//!
//! Las migraciones son copia fiel del modelo de datos de referencia
//! (`docs/bd/modelo/sql/10_almacen.sql`) y siembran el parámetro `stock.minimo_defecto`, los
//! permisos y las concesiones de las filas `almacen.*` de la matriz aprobada (PI-67), que
//! [`catalogo`] repite para comprobarlo.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras (cantidades, umbral), sin BD ni HTTP.
//! - [`servicio`]: servicio del módulo y utilidades comunes; los casos de uso están en
//!   [`almacenes`], [`existencias`] y [`alertas`].
//! - [`repositorio`]: consultas SQL sobre las tablas `almacen_*`, siempre con parámetros.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod alertas;
pub mod almacenes;
pub mod catalogo;
pub mod dominio;
pub mod existencias;
pub mod interfaz;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "almacen";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `almacen.dato_accion` (ADR-0011).
pub mod permiso {
    pub const EXISTENCIAS_VER: &str = "almacen.existencias_ver";
    pub const MOVIMIENTOS_CREAR: &str = "almacen.movimientos_crear";
    pub const UBICACIONES_GESTIONAR: &str = "almacen.ubicaciones_gestionar";
    pub const ALERTAS_GESTIONAR: &str = "almacen.alertas_gestionar";
}

/// Módulo «Almacén e inventario».
pub struct ModuloAlmacen;

impl Modulo for ModuloAlmacen {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Almacén e inventario",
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
                Dependencia {
                    modulo: "catalogo",
                    version_minima: Version::new(0, 1, 0),
                },
                // Avisos de existencias bajas (RF-117, PI-100).
                Dependencia {
                    modulo: "notif",
                    version_minima: Version::new(0, 1, 0),
                },
            ],
            permisos: vec![
                Permiso::new(
                    permiso::EXISTENCIAS_VER,
                    "Consultar existencias, ubicaciones y movimientos",
                ),
                Permiso::new(
                    permiso::MOVIMIENTOS_CREAR,
                    "Registrar entradas, salidas y ajustes",
                ),
                Permiso::new(
                    permiso::UBICACIONES_GESTIONAR,
                    "Crear y cambiar almacenes y ubicaciones",
                ),
                Permiso::new(
                    permiso::ALERTAS_GESTIONAR,
                    "Configurar y atender alertas de existencias mínimas",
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
        registro
            .registrar(::catalogo::ModuloCatalogo)
            .expect("dependencia");
        registro.registrar(ModuloAlmacen).expect("código válido");
        let activos = registro
            .resolver(&[
                "ident".to_string(),
                "docs".to_string(),
                "terceros".to_string(),
                "notif".to_string(),
                "catalogo".to_string(),
                CODIGO.to_string(),
            ])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 6);
        let declarados: Vec<&str> = ModuloAlmacen
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 4);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
