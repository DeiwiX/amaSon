//! Módulo de envíos: órdenes de envío de Logística (HU-17, HU-20, RL2 §4, RF-25, RF-26).
//!
//! Estado: **órdenes de envío del Marketplace** [PROPUESTA · RL2]. Al confirmar una compra en el
//! Marketplace se crea sola una orden de envío con el origen de la mercancía, el destino y el
//! plazo (RL2 §4, [`interfaz::crear_orden`]); Logística la ve en su bandeja y le cambia el estado
//! (admisión, preparación, transporte, reparto y entrega), cada cambio queda en el historial
//! (RF-25) y se avisa al cliente ([PROVISIONAL] PI-122, HU-20); y el comprador ve el estado en
//! «Mis compras» ([`interfaz::estado_por_pedido`]) y en el seguimiento público por número de
//! pedido (RF-26, PI-71).
//!
//! Una orden de envío **no es** el pedido comercial (RF-18, RF-20, RN-22) y usa el lenguaje de
//! Logística: admisión, transporte, ruteo y entrega, nunca términos de venta (RL2 §6.3).
//!
//! Lo provisional:
//! - **PI-120:** el origen de la mercancía (almacén propio o vendedor) solo se guarda y se
//!   muestra; el ruteo real (cross-docking, recogida en el vendedor) llega con HU-19.
//! - **PI-122:** estados, transiciones y avisos de retorno al comprador.
//! - El resto del modelo de envíos (`envios_envio`, paquetes con QR, tarifas, devoluciones,
//!   incidencias; `docs/bd/modelo/sql/13_envios.sql`) llega con sus historias.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras (estados, origen, destino), sin BD ni HTTP.
//! - [`servicio`]: servicio del módulo y utilidades comunes; los casos de uso están en
//!   [`ordenes`] (bandeja de Logística) y [`seguimiento`] (consulta pública).
//! - [`interfaz`]: lo que usan otros módulos (`marketplace`).
//! - [`repositorio`]: consultas SQL sobre las tablas `envios_*`, siempre con parámetros.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod catalogo;
pub mod dominio;
pub mod interfaz;
pub mod ordenes;
pub mod repositorio;
pub mod seguimiento;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "envios";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `envios.dato_accion` (ADR-0011).
pub mod permiso {
    /// [PROPUESTA · RL2] Consultar las órdenes de envío y su historial.
    pub const ORDENES_VER: &str = "envios.ordenes_ver";
    /// [PROPUESTA · RL2] Cambiar el estado de las órdenes de envío.
    pub const ORDENES_GESTIONAR: &str = "envios.ordenes_gestionar";
}

/// Módulo «Envíos».
pub struct ModuloEnvios;

fn dependencia(modulo: &'static str) -> Dependencia {
    Dependencia {
        modulo,
        version_minima: Version::new(0, 1, 0),
    }
}

impl Modulo for ModuloEnvios {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Envíos",
            version: Version::new(0, 1, 0),
            // Las de las claves foráneas de sus tablas (pedido, almacén, dirección, usuario) y
            // notif para los avisos al cliente.
            dependencias: vec![
                dependencia("ident"),
                dependencia("notif"),
                dependencia("terceros"),
                dependencia("almacen"),
                dependencia("pedidos"),
            ],
            permisos: vec![
                Permiso::new(
                    permiso::ORDENES_VER,
                    "Consultar las órdenes de envío y su historial (HU-17, RL2)",
                ),
                Permiso::new(
                    permiso::ORDENES_GESTIONAR,
                    "Cambiar el estado de las órdenes de envío (HU-17, HU-20)",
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
        registro.registrar(notif::ModuloNotif).expect("dependencia");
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
        registro.registrar(ModuloEnvios).expect("código válido");
        let activos = registro
            .resolver(&[
                "ident".to_string(),
                "notif".to_string(),
                "docs".to_string(),
                "terceros".to_string(),
                "catalogo".to_string(),
                "almacen".to_string(),
                "pedidos".to_string(),
                CODIGO.to_string(),
            ])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 8);
        let declarados: Vec<&str> = ModuloEnvios
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 2);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
