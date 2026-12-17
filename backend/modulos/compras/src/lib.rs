//! Módulo de compras a proveedores (RF-113, RF-114, RN-22; PI-16, PI-97, PI-98, PI-99).
//!
//! Estado: **pedidos de compra a mano, su recepción en el almacén, facturas de proveedor, pagos
//! e IVA soportado, y borradores automáticos para los pedidos de venta sin existencias** (HU-49,
//! partes 1 a 4; PI-99, en [`reposicion`]). amaSón compra
//! a sus proveedores para tener existencias propias (PI-16) o para servir un pedido de venta sin
//! existencias (dropshipping, PI-99): el proveedor manda la mercancía al centro logístico.
//!
//! Un pedido de compra **no es** una recepción (albarán del proveedor), una factura de proveedor
//! ni un pago (RN-22): la recepción está en [`recepciones`]; las facturas de proveedor, sus pagos
//! y el IVA soportado (PI-101), en [`facturas`].
//!
//! Las migraciones son copia fiel del modelo de datos de referencia
//! (`docs/bd/modelo/sql/12_compras.sql`) y siembran los permisos y las concesiones de las filas
//! `compras.*` de la matriz aprobada (PI-67), que [`catalogo`] repite para comprobarlo.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras (estados, importes, código), sin BD ni HTTP.
//! - [`servicio`]: servicio del módulo y utilidades comunes; los casos de uso de los pedidos de
//!   compra están en [`pedidos_compra`], [`recepciones`] y [`facturas`].
//! - [`repositorio`]: consultas SQL sobre las tablas `compras_*`, siempre con parámetros.
//!
//! Lo que necesita de otros módulos lo pide a su interfaz pública: proveedores a `terceros`,
//! artículos y condiciones de compra a `catalogo`, almacenes y existencias a `almacen`, pedidos de
//! venta a `pedidos` y avisos a `notif`. El módulo no sabe nada de HTTP: sus rutas se montan en
//! el crate `api`.

pub mod catalogo;
pub mod dominio;
pub mod facturas;
pub mod informes;
pub mod pedidos_compra;
pub mod recepciones;
pub mod reposicion;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "compras";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `compras.dato_accion` (ADR-0011).
pub mod permiso {
    pub const PEDIDOS_VER: &str = "compras.pedidos_ver";
    pub const PEDIDOS_CREAR: &str = "compras.pedidos_crear";
    pub const PEDIDOS_MODIFICAR: &str = "compras.pedidos_modificar";
    pub const PEDIDOS_DAR_BAJA: &str = "compras.pedidos_dar_baja";
    pub const PEDIDOS_ELIMINAR: &str = "compras.pedidos_eliminar";
    pub const FACTURAS_VER: &str = "compras.facturas_ver";
    pub const FACTURAS_GESTIONAR: &str = "compras.facturas_gestionar";
    pub const PAGOS_VER: &str = "compras.pagos_ver";
    pub const PAGOS_REGISTRAR: &str = "compras.pagos_registrar";
}

fn dependencia(modulo: &'static str) -> Dependencia {
    Dependencia {
        modulo,
        version_minima: Version::new(0, 1, 0),
    }
}

/// Módulo «Compras a proveedores».
pub struct ModuloCompras;

impl Modulo for ModuloCompras {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Compras a proveedores",
            version: Version::new(0, 1, 0),
            // Las del modelo de datos: `docs` guarda el PDF de las facturas de proveedor.
            dependencias: vec![
                dependencia("ident"),
                dependencia("docs"),
                dependencia("terceros"),
                dependencia("catalogo"),
                dependencia("almacen"),
                dependencia("pedidos"),
                // Avisos del pedido de compra automático (PI-99); notif solo depende de ident.
                dependencia("notif"),
            ],
            permisos: vec![
                Permiso::new(permiso::PEDIDOS_VER, "Consultar pedidos de compra (RF-113)"),
                Permiso::new(
                    permiso::PEDIDOS_CREAR,
                    "Crear pedidos de compra (RF-113, PI-16, PI-99)",
                ),
                Permiso::new(permiso::PEDIDOS_MODIFICAR, "Modificar pedidos de compra"),
                Permiso::new(
                    permiso::PEDIDOS_DAR_BAJA,
                    "Dar de baja y reactivar pedidos de compra (PI-98)",
                ),
                Permiso::new(
                    permiso::PEDIDOS_ELIMINAR,
                    "Eliminar definitivamente pedidos de compra (PI-98, P-08)",
                ),
                Permiso::new(
                    permiso::FACTURAS_VER,
                    "Consultar facturas de proveedor (PI-101)",
                ),
                Permiso::new(
                    permiso::FACTURAS_GESTIONAR,
                    "Registrar y corregir facturas de proveedor (PI-101)",
                ),
                Permiso::new(permiso::PAGOS_VER, "Consultar pagos a proveedores (PI-101)"),
                Permiso::new(
                    permiso::PAGOS_REGISTRAR,
                    "Registrar pagos a proveedores (PI-101)",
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
        registro
            .registrar(almacen::ModuloAlmacen)
            .expect("dependencia");
        registro
            .registrar(pedidos::ModuloPedidos)
            .expect("dependencia");
        registro.registrar(notif::ModuloNotif).expect("dependencia");
        registro.registrar(ModuloCompras).expect("código válido");
        let activos = registro
            .resolver(&[
                "ident".to_string(),
                "docs".to_string(),
                "terceros".to_string(),
                "catalogo".to_string(),
                "almacen".to_string(),
                "pedidos".to_string(),
                "notif".to_string(),
                CODIGO.to_string(),
            ])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 8);
        let declarados: Vec<&str> = ModuloCompras
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 9);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
