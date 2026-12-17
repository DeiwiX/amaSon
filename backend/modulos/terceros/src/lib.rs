//! Módulo de clientes, proveedores y solicitudes de colaboración (RF-03, RF-17, RF-98, RF-112).
//!
//! Estado: **tablas y permisos**. Fichas de clientes y proveedores con sus direcciones y
//! contactos (PI-02, PI-97), y la cola única de solicitudes de colaboración, con su conversación
//! (RF-98, RN-13, PI-89, PI-114).
//!
//! Las migraciones son copia fiel del modelo de datos de referencia
//! (`docs/bd/modelo/sql/05_terceros.sql`) y siembran los permisos y las concesiones de las filas
//! `terceros.*` de la matriz aprobada (PI-67), que [`catalogo`] repite para comprobarlo.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`]: casos de uso; comprueban permisos, abren la transacción y llaman al repositorio.
//! - [`repositorio`]: consultas SQL sobre las tablas `terceros_*`, siempre con parámetros.
//! - [`interfaz`]: lo que usan otros módulos (hoy, `puntos` para dar de alta comercios).
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod alta_clientes;
pub mod catalogo;
pub mod clientes;
pub mod dominio;
pub mod interfaz;
pub mod proveedores;
pub mod repositorio;
pub mod servicio;
pub mod solicitudes;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "terceros";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `terceros.dato_accion` (ADR-0011).
pub mod permiso {
    pub const CLIENTES_VER: &str = "terceros.clientes_ver";
    pub const CLIENTES_CREAR: &str = "terceros.clientes_crear";
    pub const CLIENTES_MODIFICAR: &str = "terceros.clientes_modificar";
    pub const CLIENTES_DAR_BAJA: &str = "terceros.clientes_dar_baja";
    pub const CLIENTES_ELIMINAR: &str = "terceros.clientes_eliminar";
    pub const CLIENTES_CONDICIONES_MODIFICAR: &str = "terceros.clientes_condiciones_modificar";
    pub const PROVEEDORES_VER: &str = "terceros.proveedores_ver";
    pub const PROVEEDORES_CREAR: &str = "terceros.proveedores_crear";
    pub const PROVEEDORES_MODIFICAR: &str = "terceros.proveedores_modificar";
    pub const PROVEEDORES_DAR_BAJA: &str = "terceros.proveedores_dar_baja";
    pub const PROVEEDORES_ELIMINAR: &str = "terceros.proveedores_eliminar";
    pub const SOLICITUDES_VER: &str = "terceros.solicitudes_ver";
    pub const SOLICITUDES_RESOLVER: &str = "terceros.solicitudes_resolver";
}

/// Módulo «Clientes, proveedores y solicitudes».
pub struct ModuloTerceros;

impl Modulo for ModuloTerceros {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Clientes, proveedores y solicitudes",
            version: Version::new(0, 1, 0),
            dependencias: vec![
                Dependencia {
                    modulo: "ident",
                    version_minima: Version::new(0, 1, 0),
                },
                Dependencia {
                    modulo: "docs",
                    version_minima: Version::new(0, 1, 0),
                },
            ],
            permisos: vec![
                Permiso::new(permiso::CLIENTES_VER, "Consultar clientes (RF-17)"),
                Permiso::new(permiso::CLIENTES_CREAR, "Crear clientes"),
                Permiso::new(permiso::CLIENTES_MODIFICAR, "Modificar clientes"),
                Permiso::new(
                    permiso::CLIENTES_DAR_BAJA,
                    "Dar de baja y reactivar clientes (PI-98)",
                ),
                Permiso::new(
                    permiso::CLIENTES_ELIMINAR,
                    "Eliminar definitivamente clientes (PI-98, P-08)",
                ),
                Permiso::new(
                    permiso::CLIENTES_CONDICIONES_MODIFICAR,
                    "Cambiar el periodo de facturación y el vencimiento de un cliente (PI-103, P-17)",
                ),
                Permiso::new(permiso::PROVEEDORES_VER, "Consultar proveedores"),
                Permiso::new(permiso::PROVEEDORES_CREAR, "Crear proveedores"),
                Permiso::new(permiso::PROVEEDORES_MODIFICAR, "Modificar proveedores"),
                Permiso::new(
                    permiso::PROVEEDORES_DAR_BAJA,
                    "Dar de baja y reactivar proveedores (PI-98)",
                ),
                Permiso::new(
                    permiso::PROVEEDORES_ELIMINAR,
                    "Eliminar definitivamente proveedores (PI-98, P-08)",
                ),
                Permiso::new(
                    permiso::SOLICITUDES_VER,
                    "Consultar las solicitudes de colaboración, incluido el correo de remitentes no registrados (RF-98, RN-13, RN-21)",
                ),
                Permiso::new(
                    permiso::SOLICITUDES_RESOLVER,
                    "Responder al solicitante y aceptar o rechazar solicitudes de colaboración (RF-98, RN-13, PI-89)",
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
        registro.registrar(ModuloTerceros).expect("código válido");
        let activos = registro
            .resolver(&["ident".to_string(), "docs".to_string(), CODIGO.to_string()])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 3);
        let declarados: Vec<&str> = ModuloTerceros
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 13);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
