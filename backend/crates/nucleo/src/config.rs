//! Configuración centralizada.
//!
//! Se lee de variables de entorno con prefijo `AMASON_` (y de un `.env` local que carga el
//! binario). Los secretos, como la URL de la BD con su contraseña, nunca van en el repositorio:
//! ver `despliegue/.env.example`.

use std::collections::HashMap;
use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

use crate::errores::{ErrorNucleo, Resultado};

/// Entorno de ejecución.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entorno {
    Desarrollo,
    Pruebas,
    Produccion,
}

/// Formato del registro técnico (C-30).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatoRegistro {
    /// Legible en consola, para desarrollo.
    Texto,
    /// JSON estructurado, para producción.
    Json,
}

/// Configuración de la base de datos. `Debug` oculta la URL porque lleva la contraseña.
#[derive(Clone)]
pub struct ConfigBd {
    pub url: String,
    pub max_conexiones: u32,
    pub segundos_espera: u64,
}

impl fmt::Debug for ConfigBd {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigBd")
            .field("url", &"***")
            .field("max_conexiones", &self.max_conexiones)
            .field("segundos_espera", &self.segundos_espera)
            .finish()
    }
}

/// Límites de peticiones por dirección IP en las rutas públicas sensibles (ADR-0009, RF-98).
///
/// **[PROVISIONAL]** Ningún requisito fija las cifras: son valores razonables por defecto que se
/// pueden cambiar con variables de entorno. Un `0` desactiva esa regla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfigLimites {
    /// Intentos de inicio de sesión por minuto e IP (`AMASON_LIMITE_SESION_MINUTO`).
    pub sesion_por_minuto: u32,
    /// Correos de fuera por minuto e IP (`AMASON_LIMITE_CORREO_ENTRADA_MINUTO`).
    pub correo_entrada_por_minuto: u32,
    /// Correos de fuera por hora e IP (`AMASON_LIMITE_CORREO_ENTRADA_HORA`).
    pub correo_entrada_por_hora: u32,
}

impl ConfigLimites {
    /// Sin ningún límite. Solo para pruebas que hacen muchas peticiones seguidas.
    pub const SIN_LIMITE: Self = Self {
        sesion_por_minuto: 0,
        correo_entrada_por_minuto: 0,
        correo_entrada_por_hora: 0,
    };
}

impl Default for ConfigLimites {
    /// **[PROVISIONAL]** 10 inicios de sesión por minuto; 5 correos de fuera por minuto y 30 por
    /// hora, por IP.
    fn default() -> Self {
        Self {
            sesion_por_minuto: 10,
            correo_entrada_por_minuto: 5,
            correo_entrada_por_hora: 30,
        }
    }
}

/// Configuración completa del servidor.
#[derive(Debug, Clone)]
pub struct Configuracion {
    pub entorno: Entorno,
    pub direccion: SocketAddr,
    pub bd: ConfigBd,
    /// Códigos de los módulos activos (ADR-0005). Vacío = ninguno además del núcleo.
    pub modulos_activos: Vec<String>,
    pub formato_registro: FormatoRegistro,
    /// Aplicar migraciones pendientes al arrancar.
    pub migrar_al_arrancar: bool,
    /// Límites de peticiones por IP de las rutas públicas.
    pub limites: ConfigLimites,
    /// Directorio de los ficheros de la gestión documental (`AMASON_DOCS_DIRECTORIO`).
    /// Provisional hasta el almacén MinIO (D-08).
    pub directorio_documentos: PathBuf,
    /// Dirección del servidor SFTP de documentos (`AMASON_SFTP_DIRECCION`, RF-141, PI-117).
    /// `None` si se ha apagado con «no».
    pub sftp_direccion: Option<SocketAddr>,
    /// Fichero con la clave de host del servidor SFTP (`AMASON_SFTP_CLAVE_HOST`). Si no existe,
    /// se genera al arrancar. Es un secreto: no se sube al repositorio.
    pub sftp_clave_host: PathBuf,
    /// Dirección de la consola Telnet de diagnóstico (`AMASON_CONSOLA_TELNET`), o `None` si está
    /// desactivada, que es lo predeterminado. Solo se admiten direcciones del propio equipo
    /// porque Telnet no cifra (RNF-05, RNF-17). PI-118.
    pub consola_telnet: Option<SocketAddr>,
}

impl Configuracion {
    /// Lee la configuración de las variables de entorno del proceso.
    pub fn desde_entorno() -> Resultado<Self> {
        Self::desde_mapa(&std::env::vars().collect())
    }

    /// Lee la configuración de un mapa clave-valor (permite probarla sin tocar el entorno).
    pub fn desde_mapa(v: &HashMap<String, String>) -> Resultado<Self> {
        let leer = |clave: &str| v.get(clave).map(|s| s.trim()).filter(|s| !s.is_empty());

        let entorno = match leer("AMASON_ENTORNO").unwrap_or("desarrollo") {
            "desarrollo" => Entorno::Desarrollo,
            "pruebas" => Entorno::Pruebas,
            "produccion" => Entorno::Produccion,
            otro => {
                return Err(ErrorNucleo::validacion(
                    "AMASON_ENTORNO",
                    format!("«{otro}» no es desarrollo, pruebas ni produccion"),
                ));
            }
        };

        let direccion: SocketAddr = leer("AMASON_DIRECCION")
            .unwrap_or("127.0.0.1:8080")
            .parse()
            .map_err(|_| ErrorNucleo::validacion("AMASON_DIRECCION", "debe ser IP:puerto"))?;

        let url = leer("AMASON_BD_URL")
            .ok_or_else(|| {
                ErrorNucleo::validacion(
                    "AMASON_BD_URL",
                    "falta la URL de MariaDB (ver .env.example)",
                )
            })?
            .to_string();
        if !url.starts_with("mysql://") && !url.starts_with("mariadb://") {
            return Err(ErrorNucleo::validacion(
                "AMASON_BD_URL",
                "debe empezar por mysql:// o mariadb://",
            ));
        }

        let numero = |clave: &str, defecto: u64| -> Resultado<u64> {
            match leer(clave) {
                None => Ok(defecto),
                Some(t) => t
                    .parse()
                    .map_err(|_| ErrorNucleo::validacion(clave, "debe ser un número entero")),
            }
        };
        let max_conexiones = numero("AMASON_BD_MAX_CONEXIONES", 10)?;
        if max_conexiones == 0 || max_conexiones > 200 {
            return Err(ErrorNucleo::validacion(
                "AMASON_BD_MAX_CONEXIONES",
                "debe estar entre 1 y 200",
            ));
        }

        let modulos_activos = leer("AMASON_MODULOS")
            .map(|t| {
                t.split(',')
                    .map(|m| m.trim().to_string())
                    .filter(|m| !m.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let formato_registro = match leer("AMASON_REGISTRO_FORMATO") {
            Some("json") => FormatoRegistro::Json,
            Some("texto") => FormatoRegistro::Texto,
            Some(_) => {
                return Err(ErrorNucleo::validacion(
                    "AMASON_REGISTRO_FORMATO",
                    "debe ser texto o json",
                ));
            }
            None if entorno == Entorno::Produccion => FormatoRegistro::Json,
            None => FormatoRegistro::Texto,
        };

        let migrar_al_arrancar = match leer("AMASON_MIGRAR_AL_ARRANCAR") {
            None => entorno != Entorno::Produccion,
            Some("si" | "true" | "1") => true,
            Some("no" | "false" | "0") => false,
            Some(_) => {
                return Err(ErrorNucleo::validacion(
                    "AMASON_MIGRAR_AL_ARRANCAR",
                    "debe ser si o no",
                ));
            }
        };

        let limite = |clave: &str, defecto: u32| -> Resultado<u32> {
            u32::try_from(numero(clave, u64::from(defecto))?)
                .map_err(|_| ErrorNucleo::validacion(clave, "número demasiado grande"))
        };
        let por_defecto = ConfigLimites::default();
        let limites = ConfigLimites {
            sesion_por_minuto: limite(
                "AMASON_LIMITE_SESION_MINUTO",
                por_defecto.sesion_por_minuto,
            )?,
            correo_entrada_por_minuto: limite(
                "AMASON_LIMITE_CORREO_ENTRADA_MINUTO",
                por_defecto.correo_entrada_por_minuto,
            )?,
            correo_entrada_por_hora: limite(
                "AMASON_LIMITE_CORREO_ENTRADA_HORA",
                por_defecto.correo_entrada_por_hora,
            )?,
        };
        let directorio_documentos =
            PathBuf::from(leer("AMASON_DOCS_DIRECTORIO").unwrap_or("datos/documentos"));
        let sftp_direccion = match leer("AMASON_SFTP_DIRECCION").unwrap_or("127.0.0.1:2222") {
            "no" => None,
            texto => Some(texto.parse().map_err(|_| {
                ErrorNucleo::validacion("AMASON_SFTP_DIRECCION", "debe ser IP:puerto o «no»")
            })?),
        };
        let sftp_clave_host =
            PathBuf::from(leer("AMASON_SFTP_CLAVE_HOST").unwrap_or("datos/sftp_clave_host"));

        let consola_telnet = match leer("AMASON_CONSOLA_TELNET") {
            None | Some("no") => None,
            Some(t) => {
                let dir: SocketAddr = t.parse().map_err(|_| {
                    ErrorNucleo::validacion("AMASON_CONSOLA_TELNET", "debe ser IP:puerto o no")
                })?;
                if !dir.ip().is_loopback() {
                    return Err(ErrorNucleo::validacion(
                        "AMASON_CONSOLA_TELNET",
                        "Telnet no cifra: solo puede escuchar en 127.0.0.1 o ::1",
                    ));
                }
                Some(dir)
            }
        };

        Ok(Self {
            entorno,
            direccion,
            bd: ConfigBd {
                url,
                max_conexiones: max_conexiones as u32,
                segundos_espera: numero("AMASON_BD_SEGUNDOS_ESPERA", 5)?,
            },
            modulos_activos,
            formato_registro,
            migrar_al_arrancar,
            limites,
            directorio_documentos,
            sftp_direccion,
            sftp_clave_host,
            consola_telnet,
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn mapa(pares: &[(&str, &str)]) -> HashMap<String, String> {
        pares
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn valores_por_defecto() {
        let c =
            Configuracion::desde_mapa(&mapa(&[("AMASON_BD_URL", "mysql://u:p@localhost/amason")]))
                .expect("configuración válida");
        assert_eq!(c.entorno, Entorno::Desarrollo);
        assert_eq!(c.direccion.port(), 8080);
        assert_eq!(c.bd.max_conexiones, 10);
        assert!(c.modulos_activos.is_empty());
        assert_eq!(c.formato_registro, FormatoRegistro::Texto);
        assert!(c.migrar_al_arrancar);
        assert_eq!(c.limites, ConfigLimites::default());
        assert_eq!(c.sftp_direccion.map(|d| d.port()), Some(2222));
        assert_eq!(c.sftp_clave_host, PathBuf::from("datos/sftp_clave_host"));
    }

    #[test]
    fn sftp_configurable_y_apagable() {
        let c = Configuracion::desde_mapa(&mapa(&[
            ("AMASON_BD_URL", "mysql://h/db"),
            ("AMASON_SFTP_DIRECCION", "0.0.0.0:22022"),
        ]))
        .expect("configuración válida");
        assert_eq!(c.sftp_direccion.map(|d| d.port()), Some(22022));
        let c = Configuracion::desde_mapa(&mapa(&[
            ("AMASON_BD_URL", "mysql://h/db"),
            ("AMASON_SFTP_DIRECCION", "no"),
        ]))
        .expect("configuración válida");
        assert!(c.sftp_direccion.is_none());
        assert!(
            Configuracion::desde_mapa(&mapa(&[
                ("AMASON_BD_URL", "mysql://h/db"),
                ("AMASON_SFTP_DIRECCION", "puerto"),
            ]))
            .is_err()
        );
    }

    #[test]
    fn limites_configurables() {
        let c = Configuracion::desde_mapa(&mapa(&[
            ("AMASON_BD_URL", "mysql://h/db"),
            ("AMASON_LIMITE_SESION_MINUTO", "0"),
            ("AMASON_LIMITE_CORREO_ENTRADA_HORA", "100"),
        ]))
        .expect("configuración válida");
        assert_eq!(c.limites.sesion_por_minuto, 0);
        assert_eq!(c.limites.correo_entrada_por_minuto, 5);
        assert_eq!(c.limites.correo_entrada_por_hora, 100);
        assert_eq!(c.directorio_documentos, PathBuf::from("datos/documentos"));
    }

    #[test]
    fn consola_telnet_solo_en_el_propio_equipo() {
        let base = ("AMASON_BD_URL", "mysql://h/db");
        let c = Configuracion::desde_mapa(&mapa(&[base])).expect("configuración válida");
        assert_eq!(c.consola_telnet, None);
        let c =
            Configuracion::desde_mapa(&mapa(&[base, ("AMASON_CONSOLA_TELNET", "127.0.0.1:2323")]))
                .expect("configuración válida");
        assert_eq!(c.consola_telnet.map(|d| d.port()), Some(2323));
        let e =
            Configuracion::desde_mapa(&mapa(&[base, ("AMASON_CONSOLA_TELNET", "0.0.0.0:2323")]))
                .expect_err("debe rechazar otras interfaces");
        assert!(e.to_string().contains("AMASON_CONSOLA_TELNET"));
    }

    #[test]
    fn falta_url_bd() {
        let e = Configuracion::desde_mapa(&mapa(&[])).expect_err("debe fallar");
        assert!(e.to_string().contains("AMASON_BD_URL"));
    }

    #[test]
    fn modulos_y_produccion() {
        let c = Configuracion::desde_mapa(&mapa(&[
            ("AMASON_BD_URL", "mariadb://u:p@bd/amason"),
            ("AMASON_ENTORNO", "produccion"),
            ("AMASON_MODULOS", " identidad, correo ,,"),
        ]))
        .expect("configuración válida");
        assert_eq!(c.modulos_activos, vec!["identidad", "correo"]);
        assert_eq!(c.formato_registro, FormatoRegistro::Json);
        assert!(!c.migrar_al_arrancar);
    }

    #[test]
    fn debug_oculta_contrasena() {
        let c = Configuracion::desde_mapa(&mapa(&[("AMASON_BD_URL", "mysql://u:secreta@h/db")]))
            .expect("configuración válida");
        assert!(!format!("{c:?}").contains("secreta"));
    }

    #[test]
    fn rechaza_valores_invalidos() {
        for (k, v) in [
            ("AMASON_ENTORNO", "otro"),
            ("AMASON_DIRECCION", "puerto"),
            ("AMASON_BD_MAX_CONEXIONES", "0"),
            ("AMASON_REGISTRO_FORMATO", "xml"),
            ("AMASON_LIMITE_SESION_MINUTO", "muchos"),
            ("AMASON_LIMITE_CORREO_ENTRADA_MINUTO", "99999999999"),
        ] {
            let r = Configuracion::desde_mapa(&mapa(&[("AMASON_BD_URL", "mysql://h/db"), (k, v)]));
            assert!(r.is_err(), "{k}={v} debería rechazarse");
        }
    }
}
