//! Módulo del Marketplace (RF-142, RF-143, RF-144; HU-18) **[PROPUESTA · RL2]**.
//!
//! Estado: **escaparate y compra para la demostración**. El Marketplace es el escaparate público
//! de amaSón y su canal de venta (RL2 §2): cualquiera ve los artículos de alta del catálogo con su
//! precio y su disponibilidad, y el cliente con sesión confirma la compra con pago ficticio, sin
//! dinero real (PI-112). Al confirmar, en la **misma transacción**, se registra el pedido comercial
//! con canal `marketplace` ([`pedidos::interfaz`]) y la orden de envío de Logística con origen,
//! destino y plazo ([`envios::interfaz`], RL2 §4), y se cobra el pedido emitiendo su factura
//! ([`facturacion::interfaz`], PI-66). El comprador sigue después el estado de la orden
//! en «Mis compras» (RF-144).
//!
//! Reabre PI-09: el alcance (§2 de los requisitos) admitía una tienda «salvo nueva petición», y
//! esta lo es. Los clientes dados de alta proponen productos propios y administración los publica
//! ([`productos`], RF-146) **[PROPUESTA]**. Fuera de alcance: API pública y credenciales (PI-123),
//! pago real y facturación (PI-112) y enrutado real con cross-docking (PI-120).
//!
//! Marketplace y Logística son módulos separados que no leen las tablas del otro (RL2 §4 y §5,
//! ADR-0015). Al comprar, el Marketplace crea la orden por la interfaz de `envios`; de vuelta,
//! Logística le manda avisos por HTTP firmado ([`logistica`], ADR-0018) y es el Marketplace quien
//! avisa al comprador. Sus tablas son `marketplace_aviso_logistica` (avisos atendidos),
//! `marketplace_producto` (productos propuestos por los clientes) y `marketplace_pago` (pagos en
//! las pruebas de Redsys).
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: reglas puras (líneas, disponibilidad, origen y plazo), sin BD ni HTTP.
//! - [`servicio`]: servicio del módulo y utilidades comunes; los casos de uso están en
//!   [`escaparate`] (público), [`compras`] y [`devoluciones`] (el cliente con sesión).
//! - [`logistica`]: avisos que llegan de Logística (PI-122).
//! - [`pagos`] y [`redsys`]: pago con tarjeta en el entorno de pruebas de Redsys (PI-59)
//!   **[PROVISIONAL · PI-112]**.
//! - [`productos`]: productos que proponen los clientes y que publica administración (RF-146).
//! - [`repositorio`]: SQL de su única tabla, los avisos atendidos.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod catalogo;
pub mod compras;
pub mod devoluciones;
pub mod dominio;
pub mod escaparate;
pub mod logistica;
pub mod pagos;
pub mod productos;
pub mod redsys;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos y de sus rutas.
pub const CODIGO: &str = "marketplace";

/// Migraciones del módulo (carpeta `migraciones/`): solo siembran su permiso.
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `marketplace.dato_accion` (ADR-0011).
pub mod permiso {
    /// Confirmar compras y consultar las propias (rol CLIENTE, «lo suyo»).
    pub const COMPRAR: &str = "marketplace.comprar";
    /// Proponer productos propios para vender y seguir su revisión (rol CLIENTE, «lo suyo»;
    /// RF-146) **[PROPUESTA]**.
    pub const MIS_PRODUCTOS_PROPONER: &str = "marketplace.mis_productos_proponer";
    /// Revisar, publicar, rechazar y retirar los productos de los clientes (administración;
    /// RF-146) **[PROPUESTA]**.
    pub const PRODUCTOS_PUBLICAR: &str = "marketplace.productos_publicar";
}

/// Módulo «Marketplace».
pub struct ModuloMarketplace;

impl Modulo for ModuloMarketplace {
    fn descriptor(&self) -> DescriptorModulo {
        let dependencia = |modulo| Dependencia {
            modulo,
            version_minima: Version::new(0, 1, 0),
        };
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Marketplace",
            version: Version::new(0, 1, 0),
            dependencias: vec![
                dependencia("ident"),
                dependencia("terceros"),
                dependencia("catalogo"),
                dependencia("almacen"),
                dependencia("pedidos"),
                dependencia("envios"),
                // Al pagar se emite la factura del pedido (PI-66).
                dependencia("facturacion"),
                // Avisos al comprador cuando Logística cambia el estado del envío (PI-122).
                dependencia("notif"),
            ],
            permisos: vec![
                Permiso::new(
                    permiso::COMPRAR,
                    "Confirmar compras en el Marketplace y consultar las suyas (RF-142, RF-143, RF-144)",
                ),
                Permiso::new(
                    permiso::MIS_PRODUCTOS_PROPONER,
                    "Proponer productos propios para vender en el Marketplace y seguir su revisión (RF-146)",
                ),
                Permiso::new(
                    permiso::PRODUCTOS_PUBLICAR,
                    "Revisar, publicar, rechazar y retirar los productos que proponen los clientes (RF-146)",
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
        registro.registrar(notif::ModuloNotif).expect("dependencia");
        registro
            .registrar(terceros::ModuloTerceros)
            .expect("dependencia");
        registro
            .registrar(puntos::ModuloPuntos)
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
        registro
            .registrar(envios::ModuloEnvios)
            .expect("dependencia");
        registro
            .registrar(facturacion::ModuloFacturacion)
            .expect("dependencia");
        registro
            .registrar(ModuloMarketplace)
            .expect("código válido");
        let codigos: Vec<String> = [
            "ident",
            "docs",
            "notif",
            "terceros",
            "puntos",
            "catalogo",
            "almacen",
            "pedidos",
            "envios",
            "facturacion",
            CODIGO,
        ]
        .iter()
        .map(|c| c.to_string())
        .collect();
        let activos = registro
            .resolver(&codigos)
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), codigos.len());
        let declarados: Vec<&str> = ModuloMarketplace
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(
            declarados,
            vec![
                permiso::COMPRAR,
                permiso::MIS_PRODUCTOS_PROPONER,
                permiso::PRODUCTOS_PUBLICAR
            ]
        );
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
