//! Módulo de notificaciones: los avisos del propio ERP (PI-77).
//!
//! Requisitos: RF-55 (cancelación en reparto, en tiempo real), RF-88 (cambios de estado al
//! cliente), RF-41 y RF-132 (alertas y cambios de ruta), RF-98 (resultado de una solicitud),
//! PI-100 (stock bajo a los departamentos), PI-107 (confirmación de los cambios de ruta),
//! RNF-12 (las críticas, en tiempo real) y RNF-08 (nada se borra).
//!
//! Los avisos los crean **otros módulos** (`envios`, `reparto`, `almacen`, `terceros`…) dentro de
//! su propia transacción, con las funciones de [`interfaz`]: este módulo no decide cuándo se avisa
//! ni comprueba el permiso de quien provoca el aviso, que ya ha comprobado el módulo que lo crea.
//! Cada usuario consulta, marca como leídos y confirma sus propios avisos con el permiso
//! `notif.mis_avisos_ver` ([`avisos`]).
//!
//! Canales (PI-77, «desde el propio ERP»): `app`, el buzón de avisos de la aplicación, y
//! `correo`, para quien no tiene cuenta (cliente no registrado). A quien no tiene cuenta no se le
//! escribe de verdad (RN-20): su aviso queda registrado como enviado sin salir del sistema.
//!
//! **Correo real (PI-86 y RN-20, decisión del Product Owner del 17 dic 2026):** un aviso a un
//! cliente o a un comercio dado de alta puede pedir llegar también por correo
//! ([`interfaz::NuevoAviso::tambien_por_correo`], con la factura adjunta si hace falta). Se deja
//! en la cola `notif_correo` y lo envía [`correo`] por la cuenta de Gmail del correo con el
//! exterior (ADR-0025).
//!
//! **[PROVISIONAL] RF-139, PI-116:** las plantillas de los avisos son contenidos de la base de
//! datos. Hasta que `nucleo` sirva los contenidos, el módulo que avisa pasa el título y el texto
//! ya resueltos (puede usar [`dominio::rellenar`] para sustituir los `{datos}`); este módulo no
//! escribe ningún texto visible.
//!
//! Las migraciones son copia fiel del modelo de datos de referencia
//! (`docs/bd/modelo/sql/04_notif.sql`) y siembran los permisos y las concesiones de las filas
//! `notif.*` de la matriz aprobada (PI-67), que [`catalogo`] repite para comprobarlo.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`], [`avisos`] e [`interfaz`]: casos de uso; comprueban permisos, abren la
//!   transacción y llaman al repositorio.
//! - [`repositorio`]: consultas SQL sobre las tablas `notif_*`, siempre con parámetros.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod avisos;
pub mod bienvenida;
pub mod catalogo;
pub mod correo;
pub mod dominio;
pub mod interfaz;
pub mod repositorio;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "notif";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `notif.dato_accion` (ADR-0011).
pub mod permiso {
    pub const MIS_AVISOS_VER: &str = "notif.mis_avisos_ver";
}

/// Módulo «Notificaciones».
pub struct ModuloNotif;

impl Modulo for ModuloNotif {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Notificaciones",
            version: Version::new(0, 1, 0),
            dependencias: vec![Dependencia {
                modulo: "ident",
                version_minima: Version::new(0, 1, 0),
            }],
            permisos: vec![Permiso::new(
                permiso::MIS_AVISOS_VER,
                "Consultar y marcar como leídos sus propios avisos (PI-77)",
            )],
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
        registro.registrar(ModuloNotif).expect("código válido");
        let activos = registro
            .resolver(&["ident".to_string(), CODIGO.to_string()])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 2);
        let declarados: Vec<&str> = ModuloNotif
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados, vec![permiso::MIS_AVISOS_VER]);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }

    #[test]
    fn sin_activar_ident_no_se_activa() {
        let mut registro = RegistroModulos::new();
        registro.registrar(ident::ModuloIdent).expect("dependencia");
        registro.registrar(ModuloNotif).expect("código válido");
        assert!(registro.resolver(&[CODIGO.to_string()]).is_err());
    }
}
