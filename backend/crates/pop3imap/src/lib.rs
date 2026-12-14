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
//! - **Enviar** no se hace por aquí: el programa de correo no tiene servidor SMTP de salida, y
//!   los correos se escriben en la aplicación. **[PROPUESTA]** Queda para más adelante, igual
//!   que los buzones de departamento.
//!
//! La capa no tiene reglas de negocio, igual que `api` y `sftp` (ADR-0004): todo pasa por
//! [`correo::remoto`].

mod canal;
mod cuenta;
pub mod imap;
pub mod pop3;
mod sintaxis;

use std::path::Path;
use std::sync::Arc;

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

/// Conexiones abiertas a la vez como mucho, entre POP3 e IMAP (RNF-03).
const MAXIMO_CONEXIONES: usize = 64;

/// Protocolo de un puerto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocolo {
    Pop3,
    Imap,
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

/// Servidor de los buzones, compartido por todos los puertos.
#[derive(Clone)]
pub struct ServidorBuzones {
    pool: MySqlPool,
    almacen: Almacen,
    tls: Option<TlsAcceptor>,
    huecos: Arc<Semaphore>,
}

impl ServidorBuzones {
    pub fn new(pool: MySqlPool, almacen: Almacen, tls: Option<TlsAcceptor>) -> Self {
        Self {
            pool,
            almacen,
            tls,
            huecos: Arc::new(Semaphore::new(MAXIMO_CONEXIONES)),
        }
    }

    /// Atiende conexiones en el socket hasta que el proceso termina. Con `tls_directo`, cada
    /// conexión se cifra nada más abrirse (puertos 995 y 993).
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
                };
                if let Err(e) = resultado {
                    tracing::debug!(error = %e, ?protocolo, "conexión terminada con error");
                }
                drop(hueco);
            });
        }
    }
}
