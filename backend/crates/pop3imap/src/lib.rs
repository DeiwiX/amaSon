//! Servidor POP3 e IMAP para leer el buzón corporativo con un programa de correo (RNF-17,
//! RF-95, RF-100; ADR-0013).
//!
//! Cada trabajador configura en Thunderbird, Outlook, Apple Mail o el correo del móvil su cuenta
//! corporativa de siempre y ve su buzón personal:
//!
//! - **POP3** ([`pop3`]): descarga la bandeja de entrada. Borrar un correo desde el programa lo
//!   manda a la papelera; nada se borra de verdad (RNF-08).
//! - **IMAP** ([`imap`]): ve todas las carpetas (entrada, enviados, borradores, archivo, spam y
//!   papelera), marca leído y destacado y mueve correos, con las mismas reglas que la aplicación.
//!   La papelera no se vacía desde el programa (RNF-08).
//! - **Entrada:** correo corporativo y contraseña, comprobados por `ident` como en la aplicación
//!   y en SFTP ([`cuenta`]). Hace falta el permiso `correo.mi_buzon_usar`.
//! - **Cifrado:** la contraseña solo se acepta por una conexión cifrada (STARTTLS o TLS directo)
//!   o desde el propio equipo (RNF-05). Sin certificado, el servidor solo escucha en 127.0.0.1.
//! - **SMTP de envío** ([`smtp`]): solo para quien tiene `correo.programa_enviar`
//!   (administración, superadministración y jefes de departamento, pedido del usuario el 14 dic 2026), desde su buzón
//!   personal y con las mismas reglas que la aplicación. La copia que el programa guarda luego en
//!   «Enviados» por IMAP no se duplica: amaSón ya la tiene. Los demás escriben desde la
//!   aplicación. Los buzones de departamento no se ven desde el programa (RF-93, validado el
//!   16 dic 2026).
//!
//! - **Entrega del correo de la aplicación** ([`smtp`], decisión del 16 dic 2026): el correo
//!   entre trabajadores que se envía desde la aplicación también viaja por SMTP. La aplicación
//!   entra en el mismo puerto con una cuenta de servicio, solo desde el propio equipo y con una
//!   clave que se genera en cada arranque, y este servidor deja la copia en cada buzón
//!   ([`correo::interna`]).
//!
//! La capa no tiene reglas de negocio, igual que `api` y `sftp` (ADR-0004): todo pasa por
//! [`correo::remoto`].

mod canal;
mod cuenta;
pub mod imap;
pub mod pop3;
mod sintaxis;
pub mod smtp;

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use correo::interna::ClaveEntrega;
use docs::almacen::Almacen;
use nucleo::{ErrorNucleo, Resultado};
use sqlx::MySqlPool;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::pem::PemObject;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer};

use crate::canal::Canal;

/// Tiempo durante el que se reconoce la copia en «Enviados» de un correo enviado por SMTP.
const RECUERDO_ENVIADOS: Duration = Duration::from_secs(60 * 60);
/// Envíos recordados por trabajador como mucho.
const ENVIADOS_RECORDADOS: usize = 50;

/// Conexiones abiertas a la vez como mucho, entre POP3, IMAP y SMTP (RNF-03).
const MAXIMO_CONEXIONES: usize = 64;

/// Protocolo de un puerto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocolo {
    Pop3,
    Imap,
    Smtp,
}

/// Crea un certificado propio (autofirmado) y su clave, en PEM, si no existe ninguno de los dos
/// ficheros. Es el certificado de los servidores de correo en la red local, sin autoridades de
/// fuera (requisito del cliente de no usar servicios externos, RNF-18): cada programa de correo lo
/// acepta una vez como excepción. Devuelve `true` si lo ha creado. Si solo existe uno de los dos
/// no toca nada: [`cargar_tls`] dirá cuál falta.
pub fn crear_certificado_si_falta(
    certificado: &Path,
    clave: &Path,
    nombres: &[String],
) -> Resultado<bool> {
    if certificado.exists() || clave.exists() {
        return Ok(false);
    }
    let error = |e: &dyn std::fmt::Display| {
        ErrorNucleo::validacion(
            "AMASON_BUZON_CERTIFICADO",
            format!("no se puede crear el certificado propio: {e}"),
        )
    };
    let mut nombres = nombres.to_vec();
    if nombres.is_empty() {
        nombres.push("localhost".to_string());
    }
    let generado = rcgen::generate_simple_self_signed(nombres).map_err(|e| error(&e))?;
    for (ruta, contenido) in [
        (certificado, generado.cert.pem()),
        (clave, generado.signing_key.serialize_pem()),
    ] {
        if let Some(carpeta) = ruta.parent().filter(|c| !c.as_os_str().is_empty()) {
            std::fs::create_dir_all(carpeta).map_err(|e| error(&e))?;
        }
        std::fs::write(ruta, contenido).map_err(|e| error(&e))?;
    }
    Ok(true)
}

/// Lee el certificado y la clave privada TLS (PEM) del servidor.
pub fn cargar_tls(certificado: &Path, clave: &Path) -> Resultado<TlsAcceptor> {
    let error = |que: &str, e: &dyn std::fmt::Display| {
        ErrorNucleo::validacion(
            "AMASON_BUZON_CERTIFICADO",
            format!("no se puede leer {que}: {e}"),
        )
    };
    let cadena = CertificateDer::pem_file_iter(certificado)
        .map_err(|e| error("el certificado", &e))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| error("el certificado", &e))?;
    if cadena.is_empty() {
        return Err(error("el certificado", &"no tiene ningún certificado"));
    }
    let clave = PrivateKeyDer::from_pem_file(clave).map_err(|e| error("la clave", &e))?;
    let config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(cadena, clave)
        .map_err(|e| error("el certificado", &e))?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}

/// `Message-ID` enviados hace poco por SMTP, con su momento, por usuario.
type EnviadosRecientes = HashMap<u64, Vec<(String, Instant)>>;

/// Servidor de los buzones, compartido por todos los puertos.
#[derive(Clone)]
pub struct ServidorBuzones {
    pool: MySqlPool,
    almacen: Almacen,
    tls: Option<TlsAcceptor>,
    huecos: Arc<Semaphore>,
    /// `Message-ID` de lo enviado por SMTP hace poco, por trabajador: cuando el programa guarda
    /// su copia en «Enviados» por IMAP se le contesta que ya está, sin guardarla otra vez.
    enviados: Arc<Mutex<EnviadosRecientes>>,
    /// Clave de la cuenta de servicio con la que la aplicación entrega por SMTP el correo de
    /// dentro ([`correo::interna`]). `None`: no se admite esa cuenta.
    entrega: Option<ClaveEntrega>,
}

impl ServidorBuzones {
    pub fn new(pool: MySqlPool, almacen: Almacen, tls: Option<TlsAcceptor>) -> Self {
        Self {
            pool,
            almacen,
            tls,
            huecos: Arc::new(Semaphore::new(MAXIMO_CONEXIONES)),
            enviados: Arc::default(),
            entrega: None,
        }
    }

    /// Admite por SMTP, solo desde el propio equipo, la cuenta de servicio con la que la
    /// aplicación entrega el correo entre trabajadores ([`correo::interna`]).
    pub fn con_entrega(mut self, clave: ClaveEntrega) -> Self {
        self.entrega = Some(clave);
        self
    }

    /// Recuerda un correo que el trabajador acaba de enviar por SMTP.
    pub(crate) fn apuntar_enviado(&self, usuario_id: u64, message_id: &str) {
        let Ok(mut enviados) = self.enviados.lock() else {
            return;
        };
        let lista = enviados.entry(usuario_id).or_default();
        lista.retain(|(_, cuando)| cuando.elapsed() < RECUERDO_ENVIADOS);
        if lista.len() >= ENVIADOS_RECORDADOS {
            lista.remove(0);
        }
        lista.push((message_id.to_string(), Instant::now()));
    }

    /// Indica si el trabajador envió hace poco por SMTP el correo con ese `Message-ID`.
    pub(crate) fn fue_enviado(&self, usuario_id: u64, message_id: &str) -> bool {
        self.enviados.lock().is_ok_and(|e| {
            e.get(&usuario_id).is_some_and(|l| {
                l.iter()
                    .any(|(m, cuando)| m == message_id && cuando.elapsed() < RECUERDO_ENVIADOS)
            })
        })
    }

    /// Atiende conexiones en el socket hasta que el proceso termina. Con `tls_directo`, cada
    /// conexión se cifra nada más abrirse (puertos 995, 993 y 465).
    pub async fn servir(self, oyente: TcpListener, protocolo: Protocolo, tls_directo: bool) {
        loop {
            let (tcp, _) = match oyente.accept().await {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!(error = %e, ?protocolo, "no se pudo aceptar la conexión");
                    continue;
                }
            };
            let Ok(hueco) = self.huecos.clone().try_acquire_owned() else {
                tracing::warn!(?protocolo, "demasiadas conexiones de programas de correo");
                drop(tcp);
                continue;
            };
            let servidor = self.clone();
            tokio::spawn(async move {
                let mut canal = Canal::new(tcp);
                if tls_directo {
                    let Some(tls) = &servidor.tls else { return };
                    canal = match canal.cifrar(tls).await {
                        Ok(c) => c,
                        Err(e) => {
                            tracing::debug!(error = %e, "conexión TLS fallida");
                            return;
                        }
                    };
                }
                let resultado = match protocolo {
                    Protocolo::Pop3 => pop3::atender(&servidor, canal).await,
                    Protocolo::Imap => imap::atender(&servidor, canal).await,
                    Protocolo::Smtp => smtp::atender(&servidor, canal).await,
                };
                if let Err(e) = resultado {
                    tracing::debug!(error = %e, ?protocolo, "conexión terminada con error");
                }
                drop(hueco);
            });
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn crea_el_certificado_propio_una_sola_vez_y_se_puede_cargar() {
        let carpeta = std::env::temp_dir().join(format!(
            "amason-cert-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let certificado = carpeta.join("buzon.pem");
        let clave = carpeta.join("buzon-clave.pem");
        let nombres = vec!["equipo".to_string(), "192.168.1.20".to_string()];

        assert!(crear_certificado_si_falta(&certificado, &clave, &nombres).expect("crear"));
        let primero = std::fs::read(&certificado).expect("leer");
        assert!(cargar_tls(&certificado, &clave).is_ok());
        // La segunda vez no lo cambia: los programas de correo ya lo aceptaron.
        assert!(!crear_certificado_si_falta(&certificado, &clave, &nombres).expect("crear"));
        assert_eq!(std::fs::read(&certificado).expect("leer"), primero);
        let _ = std::fs::remove_dir_all(&carpeta);
    }
}
