//! Módulo de pedidos comerciales (RF-18, RF-26, RF-70, RF-74, RN-22).
//!
//! Estado: **tablas, permisos y casos de uso del flujo mínimo**. Pedidos de venta con uno o
//! varios artículos, precio, fecha, total e impuestos (RF-18, RN-22), registrados igual vengan del
//! portal, del teléfono o del correo (PI-10); sus estados (PI-12) y su cancelación (RF-74); y la
//! consulta de los propios pedidos desde el panel del cliente (RF-26, RF-70).
//!
//! Un pedido comercial **no es** un albarán, una factura, un pago ni un envío (RF-18, RN-22):
//! esos documentos llegan con `facturacion` y `envios` y citan al pedido.
//! Para cancelar la entrega asociada, Pedidos usa `envios::interfaz`. La dependencia de
//! `envios` sobre `pedidos` en Cargo se limita a las pruebas.
//!
//! Las migraciones son copia fiel del modelo de datos de referencia
//! (`docs/bd/modelo/sql/11_pedidos.sql`) y siembran los permisos y las concesiones de las filas
//! `pedidos.*` de la matriz aprobada (PI-67), que [`catalogo`] repite para comprobarlo.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras (estados, importes), sin BD ni HTTP.
//! - [`servicio`]: servicio del módulo y utilidades comunes; los casos de uso están en
//!   [`gestion`] (personal de amaSón) y [`portal`] (el cliente, sus propios pedidos).
//! - [`repositorio`]: consultas SQL sobre las tablas `pedidos_*`, siempre con parámetros.
//! - [`interfaz`]: lo que pueden pedir otros módulos (el Marketplace crea sus pedidos aquí).
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod catalogo;
pub mod dominio;
pub mod gestion;
pub mod interfaz;
pub mod portal;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "pedidos";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `pedidos.dato_accion` (ADR-0011).
pub mod permiso {
    pub const PEDIDOS_VER: &str = "pedidos.pedidos_ver";
    pub const PEDIDOS_CREAR: &str = "pedidos.pedidos_crear";
    pub const PEDIDOS_MODIFICAR: &str = "pedidos.pedidos_modificar";
    pub const PEDIDOS_DAR_BAJA: &str = "pedidos.pedidos_dar_baja";
    pub const PEDIDOS_ELIMINAR: &str = "pedidos.pedidos_eliminar";
    pub const MIS_PEDIDOS_VER: &str = "pedidos.mis_pedidos_ver";
}

/// Módulo «Pedidos comerciales».
pub struct ModuloPedidos;

impl Modulo for ModuloPedidos {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Pedidos comerciales",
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
            ],
            permisos: vec![
                Permiso::new(
                    permiso::PEDIDOS_VER,
                    "Consultar pedidos comerciales (RF-18, RN-22)",
                ),
                Permiso::new(permiso::PEDIDOS_CREAR, "Crear pedidos comerciales"),
                Permiso::new(permiso::PEDIDOS_MODIFICAR, "Modificar pedidos comerciales"),
                Permiso::new(
                    permiso::PEDIDOS_DAR_BAJA,
                    "Dar de baja y reactivar pedidos comerciales (PI-98)",
                ),
                Permiso::new(
                    permiso::PEDIDOS_ELIMINAR,
                    "Eliminar definitivamente pedidos comerciales (PI-98, P-08)",
                ),
                Permiso::new(
                    permiso::MIS_PEDIDOS_VER,
                    "Consultar sus propios pedidos (RF-26, RF-70)",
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
        registro
            .registrar(::catalogo::ModuloCatalogo)
            .expect("dependencia");
        registro.registrar(ModuloPedidos).expect("código válido");
        let activos = registro
            .resolver(&[
                "ident".to_string(),
                "docs".to_string(),
                "terceros".to_string(),
                "catalogo".to_string(),
                CODIGO.to_string(),
            ])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 5);
        let declarados: Vec<&str> = ModuloPedidos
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
