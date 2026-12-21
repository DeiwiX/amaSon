//! Módulo de correo corporativo (RF-93, RF-95, RF-96, RF-100; RN-19, RN-20).
//!
//! Los mensajes entre trabajadores se entregan en el buzón de cada destinatario; es también la
//! mensajería interna (RF-100). Desde el 16 dic 2026 («el correo viaja por SMTP») el correo que se
//! envía desde la aplicación viaja por el servidor SMTP propio, que deja la copia en cada buzón
//! ([`interna`]). Con el exterior, el correo sale por SMTP desde una cola con reintentos
//! ([`salida`]) y entra por POP3 o IMAP ([`entrada`]) o por el formulario público. El correo con
//! el exterior lo decidió el Product Owner el 16 dic 2026 (PI-86): sin servidores configurados,
//! se simula con el formulario. Con una sola cuenta real ([`publica`], 15 dic 2026) cada buzón
//! tiene además una dirección pública.
//!
//! Estado: el buzón personal de cada trabajador (enviar, carpetas con sus totales, leído,
//! destacado, archivo, papelera y conversaciones), los borradores ([`borradores`]), la entrada
//! de correo externo con el filtro de spam ([`filtro`], RF-99) y sus reglas ([`reglas`]); lo de
//! remitentes no registrados entra en las solicitudes (RF-98), y los buzones de departamento
//! ([`buzones`], RF-93), con sus adjuntos.
//!
//! Las migraciones son copia fiel del modelo de datos de referencia
//! (`docs/bd/modelo/sql/08_correo.sql`) y siembran los permisos y las concesiones de las filas
//! `correo.*` de la matriz aprobada (PI-67), que [`catalogo`] repite para comprobarlo.
//!
//! Estructura común de todos los módulos (ADR-0004):
//! - [`dominio`]: tipos y reglas de negocio puras, sin BD ni HTTP.
//! - [`servicio`] y [`mensajes`]: casos de uso; comprueban permisos, abren la transacción y
//!   llaman al repositorio.
//! - [`repositorio`]: consultas SQL sobre las tablas `correo_*`, siempre con parámetros.
//!
//! El módulo no sabe nada de HTTP: sus rutas se montan en el crate `api`.

pub mod avisos;
pub mod bienvenida;
pub mod borradores;
pub mod buzones;
pub mod catalogo;
mod conexion;
pub mod dominio;
pub mod entrada;
pub mod filtro;
pub mod formato;
mod imap;
pub mod interna;
pub mod mensajes;
mod pop3;
pub mod publica;
pub mod reglas;
pub mod remoto;
pub mod repositorio;
pub mod salida;
pub mod servicio;

use nucleo::modulo::{Dependencia, DescriptorModulo, Modulo};
use nucleo::permisos::Permiso;
use nucleo::version::Version;
use sqlx::migrate::Migrator;

/// Código del módulo: prefijo de sus permisos, de sus rutas y de sus tablas.
pub const CODIGO: &str = "correo";

/// Migraciones del módulo (carpeta `migraciones/`).
static MIGRACIONES: Migrator = sqlx::migrate!("./migraciones");

/// Permisos que declara el módulo, con la forma `correo.dato_accion` (ADR-0011).
pub mod permiso {
    pub const MI_BUZON_USAR: &str = "correo.mi_buzon_usar";
    pub const BUZON_DEPARTAMENTO_USAR: &str = "correo.buzon_departamento_usar";
    pub const EXTERNO_USAR: &str = "correo.externo_usar";
    pub const CUENTAS_GESTIONAR: &str = "correo.cuentas_gestionar";
    pub const CONTACTOS_CONFIANZA_GESTIONAR: &str = "correo.contactos_confianza_gestionar";
    pub const REGLAS_GESTIONAR: &str = "correo.reglas_gestionar";
    pub const PROGRAMA_ENVIAR: &str = "correo.programa_enviar";
}

/// Módulo «Correo corporativo».
pub struct ModuloCorreo;

impl Modulo for ModuloCorreo {
    fn descriptor(&self) -> DescriptorModulo {
        DescriptorModulo {
            codigo: CODIGO,
            nombre: "Correo corporativo",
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
                Dependencia {
                    modulo: "terceros",
                    version_minima: Version::new(0, 1, 0),
                },
                Dependencia {
                    modulo: "puntos",
                    version_minima: Version::new(0, 1, 0),
                },
            ],
            permisos: vec![
                Permiso::new(
                    permiso::MI_BUZON_USAR,
                    "Usar su buzón: correo con otros trabajadores y con colaboradores validados (RF-95, RF-96, RF-100, RN-19)",
                ),
                Permiso::new(
                    permiso::BUZON_DEPARTAMENTO_USAR,
                    "Leer y enviar desde el buzón de su departamento (RF-93)",
                ),
                Permiso::new(
                    permiso::EXTERNO_USAR,
                    "Escribir a contactos del círculo de confianza que no son colaboradores (RF-96, RN-20)",
                ),
                Permiso::new(
                    permiso::CUENTAS_GESTIONAR,
                    "Crear y dar de baja buzones internos y externos (PI-87)",
                ),
                Permiso::new(
                    permiso::CONTACTOS_CONFIANZA_GESTIONAR,
                    "Administrar el círculo de confianza (PI-87, PI-89)",
                ),
                Permiso::new(
                    permiso::REGLAS_GESTIONAR,
                    "Configurar filtros y reglas contra el spam (RF-99, PI-88)",
                ),
                Permiso::new(
                    permiso::PROGRAMA_ENVIAR,
                    "Enviar desde su propio programa de correo por SMTP (RNF-17, RF-95)",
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
        registro.registrar(ModuloCorreo).expect("código válido");
        let activos = registro
            .resolver(&[
                "ident".to_string(),
                "docs".to_string(),
                "terceros".to_string(),
                "puntos".to_string(),
                CODIGO.to_string(),
            ])
            .expect("dependencias y permisos bien formados");
        assert_eq!(activos.len(), 5);
        let declarados: Vec<&str> = ModuloCorreo
            .descriptor()
            .permisos
            .iter()
            .map(|p| p.codigo)
            .collect();
        assert_eq!(declarados.len(), 7);
        assert!(
            catalogo::CONCESIONES
                .iter()
                .all(|c| declarados.contains(&c.1))
        );
    }
}
