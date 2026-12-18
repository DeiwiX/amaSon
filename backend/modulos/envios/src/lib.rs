//! Módulo de envíos: órdenes de envío de Logística (HU-17, HU-20, RL2 §4, RF-25, RF-26).
//!
//! Estado: **órdenes de envío del Marketplace** [PROPUESTA · RL2]. Al confirmar una compra en el
//! Marketplace se crea sola una orden de envío con el origen de la mercancía, el destino y el
//! plazo (RL2 §4, [`interfaz::crear_orden`]); Logística la ve en su bandeja y le cambia el estado
//! (admisión, preparación, transporte, reparto y entrega), cada cambio queda en el historial
//! (RF-25) y se avisa al Marketplace ([PROVISIONAL] PI-122, HU-20); y el comprador ve el estado en
//! «Mis compras» ([`interfaz::estado_por_pedido`]) y en el seguimiento público por número de
//! pedido (RF-26, PI-71).
//!
//! Una orden de envío **no es** el pedido comercial (RF-18, RF-20, RN-22) y usa el lenguaje de
//! Logística: admisión, transporte, ruteo y entrega, nunca términos de venta (RL2 §6.3).
//!
//! Lo provisional:
//! - **PI-120:** el origen de la mercancía (almacén propio o vendedor) decide el recorrido de la
//!   orden: desde el vendedor, Logística primero la recoge en su local. Sin cross-docking.
//! - **PI-122:** estados, transiciones y avisos de vuelta al Marketplace ([`avisos`]): Logística
//!   guarda un aviso por cada orden admitida y cada cambio de estado, y el servidor se lo manda
//!   por HTTP firmado al Marketplace, que es quien avisa al comprador.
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

pub mod api_empresas;
pub mod avisos;
pub mod catalogo;
pub mod directos;
pub mod dominio;
pub mod interfaz;
pub mod mi_punto;
pub mod mis_envios;
pub mod ordenes;
pub mod preparacion;
pub mod repositorio;
pub mod seguimiento;
pub mod servicio;
pub mod tarifas;
pub mod transiciones;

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
    /// Consultar envíos y paquetes.
    pub const ENVIOS_VER: &str = "envios.envios_ver";
    /// Crear envíos y paquetes.
    pub const ENVIOS_CREAR: &str = "envios.envios_crear";
    /// Modificar envíos y paquetes.
    pub const ENVIOS_MODIFICAR: &str = "envios.envios_modificar";
    /// Dar de baja y reactivar envíos y paquetes (PI-98).
    pub const ENVIOS_DAR_BAJA: &str = "envios.envios_dar_baja";
    /// Eliminar definitivamente envíos y paquetes (PI-98, P-08).
    pub const ENVIOS_ELIMINAR: &str = "envios.envios_eliminar";
    /// Mantener tipos de paquete y tarifas.
    pub const TARIFAS_GESTIONAR: &str = "envios.tarifas_gestionar";
    /// Tramitar devoluciones y cancelaciones (RN-07, RN-08, RN-10).
    pub const DEVOLUCIONES_GESTIONAR: &str = "envios.devoluciones_gestionar";
    /// Registrar y resolver incidencias.
    pub const INCIDENCIAS_GESTIONAR: &str = "envios.incidencias_gestionar";
    /// Consultar sus propios envíos y su historial (RF-26, RF-70).
    pub const MIS_ENVIOS_VER: &str = "envios.mis_envios_ver";
    /// Cancelar o devolver sus propios envíos (PI-70).
    pub const MIS_ENVIOS_CANCELAR_DEVOLVER: &str = "envios.mis_envios_cancelar_devolver";
    /// Contratar y pagar sus propios envíos directos (RF-145) [PROPUESTA · RL2].
    pub const MIS_ENVIOS_CONTRATAR: &str = "envios.mis_envios_contratar";
    /// Emitir y revocar las claves de la API para empresas (RF-147) [PROVISIONAL · PI-121, PI-123].
    pub const CREDENCIALES_API_GESTIONAR: &str = "envios.credenciales_api_gestionar";
    /// Consultar las órdenes de envío y su historial (RF-143, RL2 §4).
    pub const ORDENES_VER: &str = "envios.ordenes_ver";
    /// Cambiar el estado de las órdenes de envío: admisión, transporte, ruteo y entrega (RF-143, RF-144).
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
            // Las de las claves foráneas de sus tablas (pedido, almacén, dirección, proveedor,
            // punto de recogida, usuario). Al comprador no lo avisa Logística, sino el
            // Marketplace (PI-122).
            dependencias: vec![
                dependencia("ident"),
                dependencia("terceros"),
                dependencia("puntos"),
                dependencia("almacen"),
                dependencia("pedidos"),
                dependencia("notif"),
            ],
            permisos: vec![
                Permiso::new(permiso::ENVIOS_VER, "Consultar envíos y paquetes"),
                Permiso::new(permiso::ENVIOS_CREAR, "Crear envíos y paquetes"),
                Permiso::new(permiso::ENVIOS_MODIFICAR, "Modificar envíos y paquetes"),
                Permiso::new(
                    permiso::ENVIOS_DAR_BAJA,
                    "Dar de baja y reactivar envíos y paquetes (PI-98)",
                ),
                Permiso::new(
                    permiso::ENVIOS_ELIMINAR,
                    "Eliminar definitivamente envíos y paquetes (PI-98, P-08)",
                ),
                Permiso::new(
                    permiso::TARIFAS_GESTIONAR,
                    "Mantener tipos de paquete y tarifas",
                ),
                Permiso::new(
                    permiso::DEVOLUCIONES_GESTIONAR,
                    "Tramitar devoluciones y cancelaciones (RN-07, RN-08, RN-10)",
                ),
                Permiso::new(
                    permiso::INCIDENCIAS_GESTIONAR,
                    "Registrar y resolver incidencias",
                ),
                Permiso::new(
                    permiso::MIS_ENVIOS_VER,
                    "Consultar sus propios envíos y su historial (RF-26, RF-70)",
                ),
                Permiso::new(
                    permiso::MIS_ENVIOS_CANCELAR_DEVOLVER,
                    "Cancelar o devolver sus propios envíos (PI-70)",
                ),
                Permiso::new(
                    permiso::MIS_ENVIOS_CONTRATAR,
                    "Contratar y pagar sus propios envíos directos (RF-145)",
                ),
                Permiso::new(
                    permiso::CREDENCIALES_API_GESTIONAR,
                    "Emitir y revocar las claves de la API para empresas (RF-147, PI-123)",
                ),
                Permiso::new(
                    permiso::ORDENES_VER,
                    "Consultar las órdenes de envío y su historial (RF-143, RL2 §4)",
                ),
                Permiso::new(
                    permiso::ORDENES_GESTIONAR,
                    "Cambiar el estado de las órdenes de envío: admisión, transporte, ruteo y entrega (RF-143, RF-144)",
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
            .registrar(puntos::ModuloPuntos)
            .expect("dependencia");
        registro.registrar(notif::ModuloNotif).expect("dependencia");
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
        registro.registrar(ModuloEnvios).expect("código válido");
        let activos = registro
            .resolver(&[
                "ident".to_string(),
                "docs".to_string(),
                "terceros".to_string(),
                "notif".to_string(),
                "puntos".to_string(),
                "catalogo".to_string(),
                "almacen".to_string(),
                "pedidos".to_string(),
                "notif".to_string(),
                CODIGO.to_string(),
            ])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 9);
        let declarados: Vec<&str> = ModuloEnvios
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 14);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
