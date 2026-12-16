//! Módulo del Marketplace (RF-142, RF-143, RF-144; HU-18) **[PROPUESTA · RL2]**.
//!
//! Estado: **escaparate y compra para la demostración**. El Marketplace es el escaparate público
//! de amaSón y su canal de venta (RL2 §2): cualquiera ve los artículos de alta del catálogo con su
//! precio y su disponibilidad, y el cliente con sesión confirma la compra con pago ficticio, sin
//! pasarela (PI-112). Al confirmar, en la **misma transacción**, se registra el pedido comercial
//! con canal `marketplace` ([`pedidos::interfaz`]) y la orden de envío de Logística con origen,
//! destino y plazo ([`envios::interfaz`], RL2 §4). El comprador sigue después el estado de la orden
//! en «Mis compras» (RF-144).
//!
//! Reabre PI-09: el alcance (§2 de los requisitos) admitía una tienda «salvo nueva petición», y
//! esta lo es. **Vendedores externos** ([`vendedores`], RL2 §3) **[PROVISIONAL · PI-119, PI-123]**:
//! solicitud de alta pública, aprobación manual de Ventas, ofertas sobre artículos del catálogo,
//! compra dividida en un pedido y una orden por vendedor, comisión de amaSón y valoraciones. Un
//! vendedor que además es punto de recogida (Colaborador, PI-119) tiene dos fichas con el mismo
//! CIF y puede usar la misma cuenta de comercio. Fuera de alcance: pago real, liquidación a
//! vendedores y facturación (PI-112) y enrutado real con cross-docking (PI-120).
//!
//! Marketplace y Logística son módulos separados que solo se hablan por interfaz (RL2 §4 y §5,
//! ADR-0015): este módulo solo lee sus tablas (`marketplace_*`), nunca las de otros.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: reglas puras (líneas, disponibilidad, origen y plazo), sin BD ni HTTP.
//! - [`servicio`]: servicio del módulo y utilidades comunes; los casos de uso están en
//!   [`escaparate`] (público) y [`compras`] (el cliente con sesión).
//! - [`repositorio`]: SQL de vendedores, ofertas, ventas y valoraciones.
//! - [`vendedores`]: casos de uso de los vendedores externos.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod catalogo;
pub mod compras;
pub mod dominio;
pub mod escaparate;
pub mod repositorio;
pub mod servicio;
pub mod vendedores;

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
    /// Aprobar, rechazar y suspender vendedores externos y ver sus ventas (Ventas) **[PROPUESTA · RL2]**.
    pub const VENDEDORES_GESTIONAR: &str = "marketplace.vendedores_gestionar";
    /// Publicar y retirar las ofertas propias y ver las ventas propias (rol COMERCIO, «lo suyo»).
    pub const MIS_OFERTAS_GESTIONAR: &str = "marketplace.mis_ofertas_gestionar";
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
                dependencia("puntos"),
            ],
            permisos: vec![
                Permiso::new(
                    permiso::COMPRAR,
                    "Confirmar compras en el Marketplace y consultar las suyas (RF-142, RF-143, RF-144)",
                ),
                Permiso::new(
                    permiso::VENDEDORES_GESTIONAR,
                    "Aprobar, rechazar y suspender vendedores y ver sus ventas y comisiones (RL2 §3, PI-119, PI-123)",
                ),
                Permiso::new(
                    permiso::MIS_OFERTAS_GESTIONAR,
                    "Publicar sus ofertas y ver sus ventas como vendedor (RL2 §3)",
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
            .registrar(ModuloMarketplace)
            .expect("código válido");
        let codigos: Vec<String> = [
            "ident", "docs", "notif", "terceros", "puntos", "catalogo", "almacen", "pedidos",
            "envios", CODIGO,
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
                permiso::VENDEDORES_GESTIONAR,
                permiso::MIS_OFERTAS_GESTIONAR
            ]
        );
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
