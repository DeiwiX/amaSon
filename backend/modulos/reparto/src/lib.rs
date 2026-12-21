//! Módulo de reparto: zonas, rutas del día, paradas, intentos de entrega y recogida (RF-37,
//! RF-38, RF-44, RF-47, RF-49; RN-01, RN-15; PI-28, PI-29, PI-31, PI-49, PI-50, PI-107, PI-108;
//! ADR-0023).
//!
//! Qué hace:
//! - Zonas de reparto: grupos de códigos postales de Málaga (PI-28), con alta, cambio y baja.
//!   Cada código postal tiene un centro aproximado (`reparto_codigo_postal`) que da coordenadas a
//!   las direcciones sin geocodificación externa (RNF-18, D-13).
//! - Planificación del día ([`planificacion`]): con las furgonetas de alta, fuera del taller y con
//!   un repartidor asignado que no esté ausente (`flota`, `rrhh`), reparte los paquetes listos y
//!   las recogidas pendientes por capacidad (RN-01) y zona, ordena cada ruta (inserción más barata
//!   y 2-opt sobre distancia en línea recta con rodeo, PI-29, PI-31) y pone la hora estimada de
//!   cada parada. Las órdenes que salen pasan a «en tránsito» y las recogidas a «recogida
//!   pendiente». La pide a mano Logística; el simulador la lanzará a su hora (ADR-0023).
//! - Acciones de la ruta ([`rutas`]), las mismas para la app del repartidor y para el simulador:
//!   iniciar, registrar un intento (entregado, ausente…; D-15: con el destinatario ausente, un
//!   segundo intento al final de la ruta; tras el segundo fallo, vuelta al almacén e incidencia) y
//!   cerrar (lo no entregado y lo recogido entra en el almacén). Cada cambio sube la versión de la
//!   ruta y recalcula las horas de las paradas pendientes (PI-107, PI-108).
//! - Cancelación en reparto ([`interfaz::atender_cancelacion`]): al oír el suceso
//!   `envios.orden_cancelada` anula la parada, recalcula la ruta y avisa al repartidor, que debe
//!   confirmar el aviso (RF-55, RF-74).
//! - Seguimiento del cliente con sesión: estado, paradas que quedan y hora estimada, sin posición
//!   (D-05, RN-26; la posición llega con el simulador).
//!
//! Los datos de reparto son del departamento de Logística: con él se comprueba el ámbito de quien
//! tiene un permiso «para su departamento» (matriz de permisos).
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: reglas puras: distancias, planificador, horas estimadas, intentos.
//! - [`servicio`]: servicio y utilidades comunes; los casos de uso están en [`zonas`],
//!   [`planificacion`] y [`rutas`].
//! - [`repositorio`]: consultas SQL sobre las tablas `reparto_*`, siempre con parámetros.
//! - [`interfaz`]: lo que usan el servidor (cancelaciones) y, más adelante, el simulador.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod alertas;
pub mod bultos;
pub mod catalogo;
pub mod directo;
pub mod dominio;
pub mod insercion;
pub mod interfaz;
pub mod planificacion;
pub mod repositorio;
pub mod rutas;
pub mod servicio;
pub mod servicios;
pub mod zonas;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "reparto";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `reparto.dato_accion` (ADR-0011).
pub mod permiso {
    pub const RUTAS_VER: &str = "reparto.rutas_ver";
    pub const RUTAS_CREAR: &str = "reparto.rutas_crear";
    pub const RUTAS_MODIFICAR: &str = "reparto.rutas_modificar";
    pub const RUTAS_DAR_BAJA: &str = "reparto.rutas_dar_baja";
    pub const RUTAS_ELIMINAR: &str = "reparto.rutas_eliminar";
    pub const ZONAS_GESTIONAR: &str = "reparto.zonas_gestionar";
    pub const ALERTAS_GESTIONAR: &str = "reparto.alertas_gestionar";
    pub const POSICIONES_VER: &str = "reparto.posiciones_ver";
    pub const PRUEBAS_ENTREGA_VER: &str = "reparto.pruebas_entrega_ver";
    pub const MIS_RUTAS_VER: &str = "reparto.mis_rutas_ver";
    pub const MIS_ENTREGAS_REGISTRAR: &str = "reparto.mis_entregas_registrar";
    pub const MI_SEGUIMIENTO_VER: &str = "reparto.mi_seguimiento_ver";
}

/// Módulo «Rutas y reparto».
pub struct ModuloReparto;

impl Modulo for ModuloReparto {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Rutas y reparto",
            version: Version::new(0, 1, 0),
            // Las de las claves foráneas de sus tablas y las interfaces que usa.
            dependencias: [
                "ident", "docs", "terceros", "puntos", "notif", "rrhh", "flota", "almacen",
                "envios",
            ]
            .into_iter()
            .map(|modulo| Dependencia {
                modulo,
                version_minima: Version::new(0, 1, 0),
            })
            .collect(),
            permisos: vec![
                Permiso::new(permiso::RUTAS_VER, "Consultar rutas y paradas (RN-25)"),
                Permiso::new(permiso::RUTAS_CREAR, "Crear rutas y paradas"),
                Permiso::new(permiso::RUTAS_MODIFICAR, "Modificar rutas y paradas"),
                Permiso::new(
                    permiso::RUTAS_DAR_BAJA,
                    "Dar de baja y reactivar rutas y paradas (PI-98)",
                ),
                Permiso::new(
                    permiso::RUTAS_ELIMINAR,
                    "Eliminar definitivamente rutas y paradas (PI-98, P-08)",
                ),
                Permiso::new(permiso::ZONAS_GESTIONAR, "Mantener las zonas de reparto"),
                Permiso::new(
                    permiso::ALERTAS_GESTIONAR,
                    "Configurar y atender alertas de desviación (RN-14)",
                ),
                Permiso::new(
                    permiso::POSICIONES_VER,
                    "Ver la posición de los repartidores en ruta",
                ),
                Permiso::new(
                    permiso::PRUEBAS_ENTREGA_VER,
                    "Consultar DNI y firma de las entregas y la foto de las entregas fallidas (RN-02)",
                ),
                Permiso::new(
                    permiso::MIS_RUTAS_VER,
                    "Consultar sus rutas y entregas asignadas y su historial (P-15)",
                ),
                Permiso::new(
                    permiso::MIS_ENTREGAS_REGISTRAR,
                    "Registrar entregas, recogidas, intentos, pausas y mensajes de sus rutas (RN-15)",
                ),
                Permiso::new(
                    permiso::MI_SEGUIMIENTO_VER,
                    "Ver el seguimiento de su envío cuando quedan menos de siete paradas (RN-26)",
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
        registro.registrar(rrhh::ModuloRrhh).expect("dependencia");
        registro.registrar(flota::ModuloFlota).expect("dependencia");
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
        registro.registrar(ModuloReparto).expect("código válido");
        let activos = registro
            .resolver(
                &[
                    "ident", "docs", "terceros", "puntos", "notif", "rrhh", "flota", "catalogo",
                    "almacen", "pedidos", "envios", CODIGO,
                ]
                .map(str::to_string),
            )
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 12);
        let declarados: Vec<&str> = ModuloReparto
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 12);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
