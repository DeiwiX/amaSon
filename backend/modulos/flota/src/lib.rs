//! Módulo de flota: vehículos, talleres, mantenimiento y asignación a repartidores (RF-36,
//! RF-137; RN-01; PI-24, PI-25, PI-26, PI-111).
//!
//! Qué hace:
//! - Vehículos (PI-24: diez furgonetas; PI-25: 500 kg de carga por defecto, parámetro
//!   `flota.capacidad_kg_defecto`) con los datos de PI-26: estado, matrícula, conductor asignado,
//!   taller asignado y kilómetros. Alta, modificación, baja reactivable y eliminación definitiva
//!   (PI-98). La localización llegará con el módulo de reparto (simulada, RF-40, RF-48).
//! - Talleres externos, con el mismo ciclo de alta y baja.
//! - Mantenimiento (RF-137, aprobado el 16 dic 2026): revisiones, ITV, averías y otras entradas en
//!   taller, con taller, fechas, kilómetros, coste y factura. Mientras un vehículo está en el
//!   taller no se puede asignar. Cada vehículo guarda la fecha de su próxima revisión y de su
//!   próxima ITV, y cuando faltan N días (parámetro `flota.dias_aviso_mantenimiento`) la
//!   aplicación avisa a Logística con un aviso interno, una sola vez por fecha.
//! - Asignaciones (RF-36, RN-01): qué repartidor lleva qué vehículo y cuándo. Solo a empleados de
//!   alta que reparten y tienen permiso de conducir (lo dice `rrhh`), sin solapes por vehículo ni
//!   por repartidor. Si el repartidor tiene una ausencia aprobada ese día se avisa, sin impedirlo.
//! - «Mi vehículo»: el repartidor ve el vehículo que tiene asignado.
//!
//! Los datos de flota son del departamento de Logística: con él se comprueba el ámbito de quien
//! tiene un permiso «para su departamento» (matriz de permisos).
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`]: servicio y utilidades comunes; los casos de uso están en [`vehiculos`],
//!   [`talleres`], [`mantenimientos`], [`asignaciones`], [`mi_vehiculo`] y [`avisos`].
//! - [`repositorio`]: consultas SQL sobre las tablas `flota_*`, siempre con parámetros.
//! - [`interfaz`]: lo que usará `reparto`.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod asignaciones;
pub mod avisos;
pub mod bases;
pub mod catalogo;
pub mod dominio;
pub mod interfaz;
pub mod mantenimientos;
pub mod mi_vehiculo;
pub mod repositorio;
pub mod rutas_fijas;
pub mod servicio;
pub mod talleres;
pub mod vehiculos;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "flota";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `flota.dato_accion` (ADR-0011).
pub mod permiso {
    pub const VEHICULOS_VER: &str = "flota.vehiculos_ver";
    pub const VEHICULOS_CREAR: &str = "flota.vehiculos_crear";
    pub const VEHICULOS_MODIFICAR: &str = "flota.vehiculos_modificar";
    pub const VEHICULOS_DAR_BAJA: &str = "flota.vehiculos_dar_baja";
    pub const VEHICULOS_ELIMINAR: &str = "flota.vehiculos_eliminar";
    pub const MANTENIMIENTOS_GESTIONAR: &str = "flota.mantenimientos_gestionar";
    pub const ASIGNACIONES_GESTIONAR: &str = "flota.asignaciones_gestionar";
    pub const MI_VEHICULO_VER: &str = "flota.mi_vehiculo_ver";
}

/// Módulo «Flota».
pub struct ModuloFlota;

impl Modulo for ModuloFlota {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Flota",
            version: Version::new(0, 1, 0),
            dependencias: ["ident", "docs", "terceros", "rrhh", "notif", "puntos"]
                .into_iter()
                .map(|modulo| Dependencia {
                    modulo,
                    version_minima: Version::new(0, 1, 0),
                })
                .collect(),
            permisos: vec![
                Permiso::new(permiso::VEHICULOS_VER, "Consultar vehículos y talleres"),
                Permiso::new(permiso::VEHICULOS_CREAR, "Crear vehículos y talleres"),
                Permiso::new(
                    permiso::VEHICULOS_MODIFICAR,
                    "Modificar vehículos y talleres",
                ),
                Permiso::new(
                    permiso::VEHICULOS_DAR_BAJA,
                    "Dar de baja y reactivar vehículos y talleres (PI-98)",
                ),
                Permiso::new(
                    permiso::VEHICULOS_ELIMINAR,
                    "Eliminar definitivamente vehículos y talleres (PI-98, P-08)",
                ),
                Permiso::new(
                    permiso::MANTENIMIENTOS_GESTIONAR,
                    "Registrar mantenimientos",
                ),
                Permiso::new(
                    permiso::ASIGNACIONES_GESTIONAR,
                    "Asignar vehículos a repartidores (RN-01)",
                ),
                Permiso::new(
                    permiso::MI_VEHICULO_VER,
                    "Consultar el vehículo que tiene asignado",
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
        registro.registrar(rrhh::ModuloRrhh).expect("dependencia");
        registro
            .registrar(puntos::ModuloPuntos)
            .expect("dependencia");
        registro.registrar(ModuloFlota).expect("código válido");
        let activos = registro
            .resolver(
                &[
                    "ident", "docs", "terceros", "notif", "rrhh", "puntos", CODIGO,
                ]
                .map(str::to_string),
            )
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 7);
        let declarados: Vec<&str> = ModuloFlota
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 8);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
