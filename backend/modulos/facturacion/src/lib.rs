//! Módulo de facturación: albaranes, facturas, cobros, reembolsos y reclamaciones (RF-07, RF-18,
//! RF-71, RF-85, RF-122, RF-123, RF-124, RF-127; RN-12, RN-22, RN-23; PI-59, PI-63, PI-64, PI-65,
//! PI-66, PI-101, PI-102, PI-103, PI-104).
//!
//! Qué hace (decisión del Product Owner del 16 dic 2026 sobre PI-66):
//! - **Al pagar** un pedido se emite sola su factura, sin validación previa de administración, y
//!   queda vinculada al pedido; sus albaranes apuntan a ella. El Marketplace cobra cada compra por
//!   [`interfaz`]; Contabilidad puede registrar a mano el cobro de un pedido.
//! - A los clientes con **pagos acumulados o a plazos** se les factura a periodo vencido: el mes
//!   por defecto, o hasta tres meses si lo tienen configurado (RN-23, PI-103). Lo hace el servidor
//!   solo ([`cierre`]) o se lanza a mano.
//! - **Numeración** como en otros ERP: una serie por tipo y año (`A2026` ordinarias, `R2026`
//!   rectificativas), correlativa y sin huecos, asignada al emitir.
//! - Una factura emitida no se edita ni se borra: se corrige con una **rectificativa** (PI-104).
//! - **Albaranes** de cada salida de mercancía, con entregas parciales (PI-102).
//! - **Cobros** totales o parciales, **reembolsos**, saldo y estado de cobro de cada factura,
//!   resumen trimestral de IVA (PI-101) y **reclamaciones** (RF-127).
//! - **Condiciones de cobro** de cada cliente: modalidad, periodo y vencimiento; las cambian
//!   quienes autorizan pagos aplazados (PI-64).
//! - **Mis facturas**: el cliente consulta, descarga y paga las suyas (RF-71).
//!
//! **[PROVISIONAL]** Sin pasarela de pago, los cobros con tarjeta son ficticios (PI-112). El PDF no
//! lleva aún los datos fiscales del emisor ni las menciones legales (PI-112). Las claves hacia
//! envíos, cancelaciones, devoluciones e incidencias esperan a que `envios` cree esas tablas.
//! La factura de una compra del Marketplace sale por correo al cliente con el aviso de confirmación
//! ([`interfaz::pdf_factura`], decisión del 17 dic 2026). Queda para más adelante el aviso de
//! impago (PI-65).
//!
//! Los datos de facturación son del departamento de Contabilidad: con él se comprueba el ámbito
//! de quien tiene un permiso «para su departamento» (matriz de permisos).
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`]: servicio y utilidades comunes; los casos de uso están en [`facturas`],
//!   [`albaranes`], [`pagos`], [`condiciones`], [`reclamaciones`], [`portal`] y [`cierre`].
//! - [`repositorio`]: consultas SQL sobre las tablas `facturacion_*`, siempre con parámetros.
//! - [`interfaz`]: lo que usa el Marketplace.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod albaranes;
pub mod catalogo;
pub mod cierre;
pub mod condiciones;
pub mod dominio;
pub mod emision;
pub mod facturas;
pub mod interfaz;
pub mod pagos;
mod pdf;
pub mod portal;
pub mod reclamaciones;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "facturacion";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que usa el módulo (ADR-0011).
pub mod permiso {
    pub use terceros::permiso::CLIENTES_CONDICIONES_MODIFICAR;

    pub const ALBARANES_VER: &str = "facturacion.albaranes_ver";
    pub const ALBARANES_GESTIONAR: &str = "facturacion.albaranes_gestionar";
    pub const FACTURAS_VER: &str = "facturacion.facturas_ver";
    pub const FACTURAS_EMITIR: &str = "facturacion.facturas_emitir";
    pub const FACTURAS_RECTIFICAR: &str = "facturacion.facturas_rectificar";
    pub const PAGOS_VER: &str = "facturacion.pagos_ver";
    pub const PAGOS_REGISTRAR: &str = "facturacion.pagos_registrar";
    pub const PAGOS_APLAZADOS_AUTORIZAR: &str = "facturacion.pagos_aplazados_autorizar";
    pub const RECLAMACIONES_GESTIONAR: &str = "facturacion.reclamaciones_gestionar";
    pub const MIS_FACTURAS_VER: &str = "facturacion.mis_facturas_ver";
    pub const MIS_PAGOS_REALIZAR: &str = "facturacion.mis_pagos_realizar";
}

/// Módulos de los que depende, según el modelo de datos.
pub const DEPENDENCIAS: [&str; 6] = ["ident", "docs", "terceros", "catalogo", "pedidos", "envios"];

/// Módulo «Facturación y cobros».
pub struct ModuloFacturacion;

impl Modulo for ModuloFacturacion {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Facturación y cobros",
            version: Version::new(0, 1, 0),
            dependencias: DEPENDENCIAS
                .into_iter()
                .map(|modulo| Dependencia {
                    modulo,
                    version_minima: Version::new(0, 1, 0),
                })
                .collect(),
            permisos: vec![
                Permiso::new(permiso::ALBARANES_VER, "Consultar albaranes (RF-18, P-09)"),
                Permiso::new(
                    permiso::ALBARANES_GESTIONAR,
                    "Crear, corregir y anular albaranes (PI-102)",
                ),
                Permiso::new(permiso::FACTURAS_VER, "Consultar facturas emitidas"),
                Permiso::new(
                    permiso::FACTURAS_EMITIR,
                    "Emitir facturas y agrupar albaranes (RN-23)",
                ),
                Permiso::new(
                    permiso::FACTURAS_RECTIFICAR,
                    "Anular o rectificar facturas emitidas",
                ),
                Permiso::new(permiso::PAGOS_VER, "Consultar cobros y saldos de clientes"),
                Permiso::new(
                    permiso::PAGOS_REGISTRAR,
                    "Registrar cobros y aplicarlos a facturas",
                ),
                Permiso::new(
                    permiso::PAGOS_APLAZADOS_AUTORIZAR,
                    "Autorizar pagos aplazados (RN-12, PI-64, P-17)",
                ),
                Permiso::new(
                    permiso::RECLAMACIONES_GESTIONAR,
                    "Registrar y seguir reclamaciones de cobro",
                ),
                Permiso::new(
                    permiso::MIS_FACTURAS_VER,
                    "Consultar y descargar sus propias facturas (RF-26)",
                ),
                Permiso::new(
                    permiso::MIS_PAGOS_REALIZAR,
                    "Pagar sus propias facturas y envíos",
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
        registro
            .registrar(envios::ModuloEnvios)
            .expect("dependencia");
        registro
            .registrar(ModuloFacturacion)
            .expect("código válido");
        let activos = registro
            .resolver(
                &[
                    "ident", "docs", "notif", "terceros", "puntos", "catalogo", "almacen",
                    "pedidos", "envios", CODIGO,
                ]
                .map(str::to_string),
            )
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 10);
        let declarados: Vec<&str> = ModuloFacturacion
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        for (_, permiso, _, _) in crate::catalogo::CONCESIONES {
            assert!(declarados.contains(permiso), "{permiso} no está declarado");
        }
    }
}
