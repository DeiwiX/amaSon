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
    /// Consultas del seguimiento público por minuto e IP
    /// (`AMASON_LIMITE_SEGUIMIENTO_MINUTO`; RF-26, PI-71).
    pub seguimiento_por_minuto: u32,
    /// Lecturas del Marketplace por minuto e IP: escaparate, ficha de un artículo y «Mis
    /// compras» (`AMASON_LIMITE_MARKETPLACE_MINUTO`; RF-142, RF-144).
    pub marketplace_por_minuto: u32,
    /// Compras y devoluciones del Marketplace por minuto e IP
    /// (`AMASON_LIMITE_MARKETPLACE_COMPRAS_MINUTO`; RF-143).
    pub marketplace_compras_por_minuto: u32,
    /// Compras y devoluciones del Marketplace por hora e IP
    /// (`AMASON_LIMITE_MARKETPLACE_COMPRAS_HORA`; RF-143).
    pub marketplace_compras_por_hora: u32,
    /// Avisos de claves de textos o imágenes que faltan por minuto e IP
    /// (`AMASON_LIMITE_CONTENIDOS_FALLOS_MINUTO`; RN-27, QA-60).
    pub contenidos_fallos_por_minuto: u32,
}

impl ConfigLimites {
    /// Sin ningún límite. Solo para pruebas que hacen muchas peticiones seguidas.
    pub const SIN_LIMITE: Self = Self {
        sesion_por_minuto: 0,
        correo_entrada_por_minuto: 0,
        correo_entrada_por_hora: 0,
        seguimiento_por_minuto: 0,
        marketplace_por_minuto: 0,
        marketplace_compras_por_minuto: 0,
        marketplace_compras_por_hora: 0,
        contenidos_fallos_por_minuto: 0,
    };
}

impl Default for ConfigLimites {
    /// **[PROVISIONAL]** 10 inicios de sesión por minuto; 5 correos de fuera por minuto y 30 por
    /// hora; 30 consultas del seguimiento público por minuto; 60 lecturas del Marketplace por
    /// minuto; 10 compras o devoluciones del Marketplace por minuto y 60 por hora; 60 avisos de
    /// claves que faltan por minuto, por IP.
    fn default() -> Self {
        Self {
            sesion_por_minuto: 10,
            correo_entrada_por_minuto: 5,
            correo_entrada_por_hora: 30,
            seguimiento_por_minuto: 30,
            marketplace_por_minuto: 60,
            marketplace_compras_por_minuto: 10,
            marketplace_compras_por_hora: 60,
            contenidos_fallos_por_minuto: 60,
        }
    }
}

/// Cómo se protege la conexión con un servidor de correo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeguridadCorreo {
    /// Sin cifrar. Solo para el servidor de pruebas local (Mailpit).
    Ninguna,
    /// Empieza sin cifrar y pasa a TLS con STARTTLS (SMTP en el puerto 587).
    StartTls,
    /// TLS desde el principio (SMTP en el 465, POP3 en el 995).
    Tls,
}

/// Servidor de correo (SMTP o POP3). `Debug` oculta la contraseña.
#[derive(Clone, PartialEq, Eq)]
pub struct ConfigServidorCorreo {
    pub servidor: String,
    pub puerto: u16,
    pub seguridad: SeguridadCorreo,
    pub usuario: Option<String>,
    pub clave: Option<String>,
}

impl fmt::Debug for ConfigServidorCorreo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigServidorCorreo")
            .field("servidor", &self.servidor)
            .field("puerto", &self.puerto)
            .field("seguridad", &self.seguridad)
            .field("usuario", &self.usuario)
            .field("clave", &self.clave.as_ref().map(|_| "***"))
            .finish()
    }
}

/// Correo con el exterior por SMTP (enviar) y POP3 o IMAP (recibir).
///
/// **[PROPUESTA]** Lo pidió el usuario el 14 dic 2026 y choca con PI-86 («el correo se
/// simula»): por eso es opcional. Sin `AMASON_SMTP_SERVIDOR` los correos a colaboradores se
/// quedan en la cola sin salir; sin `AMASON_POP3_SERVIDOR` ni `AMASON_IMAP_SERVIDOR` el correo
/// de fuera solo entra por el formulario público.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigCorreoExterno {
    pub smtp: Option<ConfigServidorCorreo>,
    pub pop3: Option<ConfigServidorCorreo>,
    pub imap: Option<ConfigServidorCorreo>,
    /// Carpetas IMAP de las que se recoge, separadas por comas (`AMASON_IMAP_CARPETA`, por
    /// defecto `INBOX`; con Gmail conviene `INBOX,[Gmail]/Spam`).
    pub imap_carpeta: String,
    /// Segundos entre dos pasadas de envío y recogida (`AMASON_CORREO_INTERVALO`).
    pub intervalo_segundos: u64,
    /// Cuenta real por la que entra y sale el correo de fuera (`AMASON_CORREO_CUENTA`): cada
    /// buzón recibe en `cuenta+etiqueta@…` (módulo `correo`, `publica`).
    pub cuenta: Option<String>,
    /// Dirección interna que recibe lo que llega a la cuenta sin etiqueta
    /// (`AMASON_CORREO_GENERAL`).
    pub general: Option<String>,
}

impl Default for ConfigCorreoExterno {
    fn default() -> Self {
        Self {
            smtp: None,
            pop3: None,
            imap: None,
            imap_carpeta: "INBOX".into(),
            intervalo_segundos: 30,
            cuenta: None,
            general: None,
        }
    }
}

/// Servidor POP3, IMAP y SMTP de envío propio, para que cada trabajador lea su buzón corporativo
/// con su programa de correo, y administración envíe desde él (RNF-17, RF-95; pedido del usuario
/// el 14 dic 2026).
///
/// Sin certificado solo escucha en el propio equipo y sin cifrar, como Telnet y Mailpit
/// (ADR-0013): la contraseña no sale nunca en claro del equipo (RNF-05). Con certificado
/// (`AMASON_BUZON_CERTIFICADO` y `AMASON_BUZON_CLAVE_TLS`, en PEM) ofrece STARTTLS y puede
/// escuchar en la red; quien entra desde otro equipo tiene que cifrar antes de dar la
/// contraseña. `AMASON_BUZON_POP3S` y `AMASON_BUZON_IMAPS` abren además los puertos de TLS
/// directo (995 y 993 en un servidor real).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigBuzones {
    /// POP3 (`AMASON_BUZON_POP3`, por defecto 127.0.0.1:1100; «no» lo apaga).
    pub pop3: Option<SocketAddr>,
    /// IMAP (`AMASON_BUZON_IMAP`, por defecto 127.0.0.1:1430; «no» lo apaga).
    pub imap: Option<SocketAddr>,
    /// POP3 con TLS directo (`AMASON_BUZON_POP3S`; apagado por defecto).
    pub pop3s: Option<SocketAddr>,
    /// IMAP con TLS directo (`AMASON_BUZON_IMAPS`; apagado por defecto).
    pub imaps: Option<SocketAddr>,
    /// SMTP de envío (`AMASON_BUZON_SMTP`, por defecto 127.0.0.1:1587; «no» lo apaga). Solo
    /// envía quien tiene `correo.programa_enviar`.
    pub smtp: Option<SocketAddr>,
    /// SMTP de envío con TLS directo (`AMASON_BUZON_SMTPS`; apagado por defecto; 465 en un
    /// servidor real).
    pub smtps: Option<SocketAddr>,
    /// Certificado y clave privada TLS, en PEM. Son secretos: no se suben al repositorio.
    pub tls: Option<(PathBuf, PathBuf)>,
}

impl Default for ConfigBuzones {
    fn default() -> Self {
        Self {
            pop3: Some(SocketAddr::from(([127, 0, 0, 1], 1100))),
            imap: Some(SocketAddr::from(([127, 0, 0, 1], 1430))),
            pop3s: None,
            imaps: None,
            smtp: Some(SocketAddr::from(([127, 0, 0, 1], 1587))),
            smtps: None,
            tls: None,
        }
    }
}

/// Avisos de Logística al Marketplace (webhook firmado, **[PROVISIONAL · PI-122]**).
#[derive(Clone, Default)]
pub struct ConfigAvisosLogistica {
    /// Dirección `http://` a la que Logística manda sus avisos (`AMASON_AVISOS_LOGISTICA_URL`).
    /// Sin ella, la del propio servidor si el Marketplace está activo; `no` los apaga (se
    /// guardan igualmente y salen cuando se active, RNF-08).
    pub url: Option<String>,
    /// Clave compartida con la que se firman (`AMASON_AVISOS_LOGISTICA_SECRETO`). Sin ella, el
    /// servidor inventa una al arrancar: vale mientras emisor y receptor sean el mismo servidor.
    pub secreto: Option<String>,
    /// Cada cuántos segundos se buscan avisos pendientes (`AMASON_AVISOS_LOGISTICA_SEGUNDOS`).
    pub intervalo_segundos: u64,
}

/// La clave no sale nunca en el registro.
impl std::fmt::Debug for ConfigAvisosLogistica {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ConfigAvisosLogistica")
            .field("url", &self.url)
            .field("secreto", &self.secreto.as_ref().map(|_| "***"))
            .field("intervalo_segundos", &self.intervalo_segundos)
            .finish()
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
    /// Directorio con la última versión publicada de la aplicación de escritorio conectada
    /// (`AMASON_ACTUALIZACIONES_DIRECTORIO`, ADR-0019) [PROVISIONAL · PI-72]. Lo rellena
    /// `despliegue/publicar-escritorio.ps1`.
    pub directorio_actualizaciones: PathBuf,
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
    /// Avisos de Logística al Marketplace por HTTP (webhook firmado; RF-144, PI-122).
    pub avisos_logistica: ConfigAvisosLogistica,
    /// Envío por SMTP y recogida por POP3 o IMAP del correo con el exterior.
    pub correo_externo: ConfigCorreoExterno,
    /// Servidor POP3 e IMAP para los programas de correo de los trabajadores.
    pub buzones: ConfigBuzones,
    /// Orígenes a los que se permite llamar a la API desde otra dirección (CORS,
    /// `AMASON_CORS_ORIGENES`, ADR-0014). Vacío = CORS apagado. Por defecto, las aplicaciones
    /// Tauri ([`ORIGENES_APLICACION`]) y el ejecutable web ([`origenes_ejecutable_web`]).
    pub cors_origenes: Vec<String>,
    /// Trae el simulador del reparto (`AMASON_SIMULADOR=si`, ADR-0023). Aunque lo traiga, arranca
    /// apagado: se enciende desde «Tráfico» (`simulador.activo`). Por defecto, no.
    pub simulador: bool,
}

/// Orígenes de las aplicaciones Tauri: `tauri://localhost` en macOS e iOS y
/// `http(s)://tauri.localhost` en Windows y Android (ADR-0014).
pub const ORIGENES_APLICACION: [&str; 3] = [
    "tauri://localhost",
    "http://tauri.localhost",
    "https://tauri.localhost",
];

/// Orígenes del ejecutable web de `frontend/ejecutable-web`, que se sirve en el propio equipo
/// del 4300 al 4320 (ADR-0014).
pub fn origenes_ejecutable_web() -> Vec<String> {
    (4300..=4320)
        .flat_map(|p| {
            [
                format!("http://127.0.0.1:{p}"),
                format!("http://localhost:{p}"),
            ]
        })
        .collect()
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

        let simulador = match leer("AMASON_SIMULADOR") {
            None | Some("no" | "false" | "0") => false,
            Some("si" | "true" | "1") => true,
            Some(_) => {
                return Err(ErrorNucleo::validacion(
                    "AMASON_SIMULADOR",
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
            seguimiento_por_minuto: limite(
                "AMASON_LIMITE_SEGUIMIENTO_MINUTO",
                por_defecto.seguimiento_por_minuto,
            )?,
            marketplace_por_minuto: limite(
                "AMASON_LIMITE_MARKETPLACE_MINUTO",
                por_defecto.marketplace_por_minuto,
            )?,
            marketplace_compras_por_minuto: limite(
                "AMASON_LIMITE_MARKETPLACE_COMPRAS_MINUTO",
                por_defecto.marketplace_compras_por_minuto,
            )?,
            marketplace_compras_por_hora: limite(
                "AMASON_LIMITE_MARKETPLACE_COMPRAS_HORA",
                por_defecto.marketplace_compras_por_hora,
            )?,
            contenidos_fallos_por_minuto: limite(
                "AMASON_LIMITE_CONTENIDOS_FALLOS_MINUTO",
                por_defecto.contenidos_fallos_por_minuto,
            )?,
        };
        let directorio_documentos =
            PathBuf::from(leer("AMASON_DOCS_DIRECTORIO").unwrap_or("datos/documentos"));
        let directorio_actualizaciones = PathBuf::from(
            leer("AMASON_ACTUALIZACIONES_DIRECTORIO").unwrap_or("datos/actualizaciones"),
        );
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

        let cors_origenes = match leer("AMASON_CORS_ORIGENES") {
            None => ORIGENES_APLICACION
                .iter()
                .map(|o| o.to_string())
                .chain(origenes_ejecutable_web())
                .collect(),
            Some("no") => Vec::new(),
            Some(t) => {
                let lista: Vec<String> = t
                    .split(',')
                    .map(|o| o.trim().trim_end_matches('/').to_string())
                    .filter(|o| !o.is_empty())
                    .collect();
                if let Some(malo) = lista.iter().find(|o| *o == "*" || !o.contains("://")) {
                    return Err(ErrorNucleo::validacion(
                        "AMASON_CORS_ORIGENES",
                        format!(
                            "«{malo}» no es un origen (esquema://equipo[:puerto]); «*» no se admite"
                        ),
                    ));
                }
                lista
            }
        };

        let servidor_correo = |prefijo: &str,
                               puerto_defecto: u16,
                               puerto_tls: u16|
         -> Resultado<Option<ConfigServidorCorreo>> {
            let clave_de = |sufijo: &str| format!("AMASON_{prefijo}_{sufijo}");
            let Some(servidor) = leer(&clave_de("SERVIDOR")) else {
                return Ok(None);
            };
            let seguridad = match leer(&clave_de("SEGURIDAD")).unwrap_or("ninguna") {
                "ninguna" => SeguridadCorreo::Ninguna,
                "starttls" => SeguridadCorreo::StartTls,
                "tls" => SeguridadCorreo::Tls,
                _ => {
                    return Err(ErrorNucleo::validacion(
                        clave_de("SEGURIDAD"),
                        "debe ser ninguna, starttls o tls",
                    ));
                }
            };
            // Sin cifrar viajarían en claro la contraseña y el correo: solo con el propio equipo
            // (Mailpit), como pide RNF-17 (ADR-0013).
            let local = servidor.eq_ignore_ascii_case("localhost")
                || servidor
                    .trim_matches(['[', ']'])
                    .parse::<std::net::IpAddr>()
                    .is_ok_and(|ip| ip.is_loopback());
            if seguridad == SeguridadCorreo::Ninguna && !local {
                return Err(ErrorNucleo::validacion(
                    clave_de("SEGURIDAD"),
                    "sin cifrar solo con un servidor del propio equipo (127.0.0.1, ::1 o localhost); usa starttls o tls",
                ));
            }
            let defecto = if seguridad == SeguridadCorreo::Tls {
                puerto_tls
            } else {
                puerto_defecto
            };
            let puerto = u16::try_from(numero(&clave_de("PUERTO"), u64::from(defecto))?)
                .ok()
                .filter(|p| *p > 0)
                .ok_or_else(|| ErrorNucleo::validacion(clave_de("PUERTO"), "puerto no válido"))?;
            Ok(Some(ConfigServidorCorreo {
                servidor: servidor.to_string(),
                puerto,
                seguridad,
                usuario: leer(&clave_de("USUARIO")).map(str::to_string),
                clave: leer(&clave_de("CLAVE")).map(str::to_string),
            }))
        };
        let intervalo_segundos = numero("AMASON_CORREO_INTERVALO", 30)?;
        if intervalo_segundos == 0 || intervalo_segundos > 86_400 {
            return Err(ErrorNucleo::validacion(
                "AMASON_CORREO_INTERVALO",
                "debe estar entre 1 y 86400 segundos",
            ));
        }
        let correo_externo = ConfigCorreoExterno {
            smtp: servidor_correo("SMTP", 1025, 465)?,
            pop3: servidor_correo("POP3", 1110, 995)?,
            imap: servidor_correo("IMAP", 143, 993)?,
            imap_carpeta: leer("AMASON_IMAP_CARPETA").unwrap_or("INBOX").to_string(),
            intervalo_segundos,
            cuenta: leer("AMASON_CORREO_CUENTA").map(str::to_string),
            general: leer("AMASON_CORREO_GENERAL").map(str::to_string),
        };

        let escucha = |clave: &str, defecto: Option<&str>| -> Resultado<Option<SocketAddr>> {
            match leer(clave).or(defecto) {
                None | Some("no") => Ok(None),
                Some(t) => t
                    .parse()
                    .map(Some)
                    .map_err(|_| ErrorNucleo::validacion(clave, "debe ser IP:puerto o «no»")),
            }
        };
        let tls = match (
            leer("AMASON_BUZON_CERTIFICADO"),
            leer("AMASON_BUZON_CLAVE_TLS"),
        ) {
            (Some(c), Some(k)) => Some((PathBuf::from(c), PathBuf::from(k))),
            (None, None) => None,
            _ => {
                return Err(ErrorNucleo::validacion(
                    "AMASON_BUZON_CERTIFICADO",
                    "hacen falta a la vez AMASON_BUZON_CERTIFICADO y AMASON_BUZON_CLAVE_TLS",
                ));
            }
        };
        let buzones = ConfigBuzones {
            pop3: escucha("AMASON_BUZON_POP3", Some("127.0.0.1:1100"))?,
            imap: escucha("AMASON_BUZON_IMAP", Some("127.0.0.1:1430"))?,
            pop3s: escucha("AMASON_BUZON_POP3S", None)?,
            imaps: escucha("AMASON_BUZON_IMAPS", None)?,
            smtp: escucha("AMASON_BUZON_SMTP", Some("127.0.0.1:1587"))?,
            smtps: escucha("AMASON_BUZON_SMTPS", None)?,
            tls,
        };
        if buzones.tls.is_none() {
            for (clave, dir) in [
                ("AMASON_BUZON_POP3", buzones.pop3),
                ("AMASON_BUZON_IMAP", buzones.imap),
                ("AMASON_BUZON_SMTP", buzones.smtp),
            ] {
                if dir.is_some_and(|d| !d.ip().is_loopback()) {
                    return Err(ErrorNucleo::validacion(
                        clave,
                        "sin certificado (AMASON_BUZON_CERTIFICADO) solo puede escuchar en 127.0.0.1 o ::1",
                    ));
                }
            }
            for (clave, dir) in [
                ("AMASON_BUZON_POP3S", buzones.pop3s),
                ("AMASON_BUZON_IMAPS", buzones.imaps),
                ("AMASON_BUZON_SMTPS", buzones.smtps),
            ] {
                if dir.is_some() {
                    return Err(ErrorNucleo::validacion(
                        clave,
                        "necesita AMASON_BUZON_CERTIFICADO y AMASON_BUZON_CLAVE_TLS",
                    ));
                }
            }
        }

        // Avisos de Logística al Marketplace ([PROVISIONAL · PI-122]): solo http:// y en la red
        // local (RNF-18); sin dirección, la del propio servidor.
        let avisos_url = match leer("AMASON_AVISOS_LOGISTICA_URL") {
            None => None,
            Some("no") => Some("no".to_string()),
            Some(u) if u.starts_with("http://") => Some(u.to_string()),
            Some(_) => {
                return Err(ErrorNucleo::validacion(
                    "AMASON_AVISOS_LOGISTICA_URL",
                    "debe empezar por http:// (red local) o ser «no»",
                ));
            }
        };
        let avisos_secreto = leer("AMASON_AVISOS_LOGISTICA_SECRETO").map(str::to_string);
        if avisos_secreto.as_ref().is_some_and(|s| s.len() < 16) {
            return Err(ErrorNucleo::validacion(
                "AMASON_AVISOS_LOGISTICA_SECRETO",
                "debe tener al menos 16 caracteres",
            ));
        }
        let avisos_logistica = ConfigAvisosLogistica {
            url: avisos_url,
            secreto: avisos_secreto,
            intervalo_segundos: numero("AMASON_AVISOS_LOGISTICA_SEGUNDOS", 5)?.max(1),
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
            directorio_actualizaciones,
            sftp_direccion,
            sftp_clave_host,
            consola_telnet,
            avisos_logistica,
            cors_origenes,
            correo_externo,
            buzones,
            simulador,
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
        assert_eq!(c.correo_externo, ConfigCorreoExterno::default());
        assert_eq!(c.buzones, ConfigBuzones::default());
    }

    #[test]
    fn buzones_sin_certificado_solo_en_el_equipo() {
        let base = [("AMASON_BD_URL", "mysql://h/db")];
        let con = |extra: &[(&'static str, &'static str)]| {
            let mut pares = base.to_vec();
            pares.extend_from_slice(extra);
            Configuracion::desde_mapa(&mapa(&pares))
        };
        assert!(con(&[("AMASON_BUZON_IMAP", "0.0.0.0:1430")]).is_err());
        assert!(con(&[("AMASON_BUZON_IMAPS", "127.0.0.1:9993")]).is_err());
        assert!(con(&[("AMASON_BUZON_CERTIFICADO", "c.pem")]).is_err());
        let c = con(&[
            ("AMASON_BUZON_IMAP", "0.0.0.0:1430"),
            ("AMASON_BUZON_POP3", "no"),
            ("AMASON_BUZON_IMAPS", "0.0.0.0:993"),
            ("AMASON_BUZON_CERTIFICADO", "c.pem"),
            ("AMASON_BUZON_CLAVE_TLS", "k.pem"),
        ])
        .expect("válida");
        assert!(c.buzones.pop3.is_none());
        assert_eq!(c.buzones.imaps.map(|d| d.port()), Some(993));
        assert!(c.buzones.tls.is_some());
    }

    #[test]
    fn correo_externo_configurable() {
        let c = Configuracion::desde_mapa(&mapa(&[
            ("AMASON_BD_URL", "mysql://h/db"),
            ("AMASON_SMTP_SERVIDOR", "smtp.example.org"),
            ("AMASON_SMTP_SEGURIDAD", "tls"),
            ("AMASON_SMTP_USUARIO", "amason"),
            ("AMASON_SMTP_CLAVE", "muy-secreta"),
            ("AMASON_POP3_SERVIDOR", "localhost"),
            ("AMASON_IMAP_SERVIDOR", "imap.example.org"),
            ("AMASON_IMAP_SEGURIDAD", "tls"),
            ("AMASON_CORREO_INTERVALO", "10"),
            ("AMASON_CORREO_CUENTA", "amason.erp@gmail.com"),
        ]))
        .expect("configuración válida");
        assert_eq!(
            c.correo_externo.cuenta.as_deref(),
            Some("amason.erp@gmail.com")
        );
        assert_eq!(c.correo_externo.general, None);
        let smtp = c.correo_externo.smtp.clone().expect("smtp");
        assert_eq!(smtp.puerto, 465);
        assert_eq!(smtp.seguridad, SeguridadCorreo::Tls);
        let pop3 = c.correo_externo.pop3.clone().expect("pop3");
        assert_eq!(
            (pop3.puerto, pop3.seguridad),
            (1110, SeguridadCorreo::Ninguna)
        );
        let imap = c.correo_externo.imap.clone().expect("imap");
        assert_eq!((imap.puerto, imap.seguridad), (993, SeguridadCorreo::Tls));
        assert_eq!(c.correo_externo.imap_carpeta, "INBOX");
        assert_eq!(c.correo_externo.intervalo_segundos, 10);
        assert!(!format!("{c:?}").contains("muy-secreta"));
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
            ("AMASON_LIMITE_MARKETPLACE_COMPRAS_HORA", "0"),
        ]))
        .expect("configuración válida");
        assert_eq!(c.limites.sesion_por_minuto, 0);
        assert_eq!(c.limites.correo_entrada_por_minuto, 5);
        assert_eq!(c.limites.correo_entrada_por_hora, 100);
        assert_eq!(c.limites.seguimiento_por_minuto, 30);
        assert_eq!(c.limites.marketplace_por_minuto, 60);
        assert_eq!(c.limites.marketplace_compras_por_minuto, 10);
        assert_eq!(c.limites.marketplace_compras_por_hora, 0);
        assert_eq!(c.limites.contenidos_fallos_por_minuto, 60);
        assert_eq!(c.directorio_documentos, PathBuf::from("datos/documentos"));
        assert_eq!(
            c.directorio_actualizaciones,
            PathBuf::from("datos/actualizaciones")
        );
    }

    #[test]
    fn avisos_de_logistica_solo_por_http_en_la_red_local() {
        let base = [("AMASON_BD_URL", "mysql://u:p@localhost/amason")];
        let c = Configuracion::desde_mapa(&mapa(&base)).expect("válida");
        assert_eq!(c.avisos_logistica.url, None);
        assert_eq!(c.avisos_logistica.intervalo_segundos, 5);
        let mut con = base.to_vec();
        con.push((
            "AMASON_AVISOS_LOGISTICA_URL",
            "http://192.168.1.10:8080/api/v1/marketplace/logistica/avisos",
        ));
        con.push((
            "AMASON_AVISOS_LOGISTICA_SECRETO",
            "una-clave-de-prueba-larga",
        ));
        let c = Configuracion::desde_mapa(&mapa(&con)).expect("válida");
        assert!(c.avisos_logistica.url.is_some());
        assert!(!format!("{:?}", c.avisos_logistica).contains("una-clave"));
        let mut nube = base.to_vec();
        nube.push(("AMASON_AVISOS_LOGISTICA_URL", "https://nube.example/avisos"));
        assert!(Configuracion::desde_mapa(&mapa(&nube)).is_err());
        let mut corta = base.to_vec();
        corta.push(("AMASON_AVISOS_LOGISTICA_SECRETO", "corta"));
        assert!(Configuracion::desde_mapa(&mapa(&corta)).is_err());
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
    fn cors_para_las_aplicaciones_por_defecto() {
        let base = ("AMASON_BD_URL", "mysql://h/db");
        let c = Configuracion::desde_mapa(&mapa(&[base])).expect("configuración válida");
        assert!(c.cors_origenes.iter().any(|o| o == "tauri://localhost"));
        assert!(c.cors_origenes.iter().any(|o| o == "http://127.0.0.1:4300"));
        let c = Configuracion::desde_mapa(&mapa(&[base, ("AMASON_CORS_ORIGENES", "no")]))
            .expect("configuración válida");
        assert!(c.cors_origenes.is_empty());
        let c = Configuracion::desde_mapa(&mapa(&[
            base,
            (
                "AMASON_CORS_ORIGENES",
                "http://192.168.1.20:4200/, tauri://localhost",
            ),
        ]))
        .expect("configuración válida");
        assert_eq!(
            c.cors_origenes,
            ["http://192.168.1.20:4200", "tauri://localhost"]
        );
        for malo in ["*", "192.168.1.20"] {
            assert!(
                Configuracion::desde_mapa(&mapa(&[base, ("AMASON_CORS_ORIGENES", malo)])).is_err()
            );
        }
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
        assert!(!c.simulador);
    }

    #[test]
    fn simulador_del_reparto() {
        let base = ("AMASON_BD_URL", "mysql://u:p@h/db");
        let c = Configuracion::desde_mapa(&mapa(&[base, ("AMASON_SIMULADOR", "si")]))
            .expect("configuración válida");
        assert!(c.simulador);
        let e = Configuracion::desde_mapa(&mapa(&[base, ("AMASON_SIMULADOR", "quizá")]))
            .expect_err("valor no válido");
        assert!(e.to_string().contains("AMASON_SIMULADOR"));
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
            ("AMASON_CORREO_INTERVALO", "0"),
            ("AMASON_SMTP_SERVIDOR", "smtp.example.org"),
            ("AMASON_POP3_SERVIDOR", "192.168.1.10"),
        ] {
            let r = Configuracion::desde_mapa(&mapa(&[("AMASON_BD_URL", "mysql://h/db"), (k, v)]));
            assert!(r.is_err(), "{k}={v} debería rechazarse");
        }
    }
}
