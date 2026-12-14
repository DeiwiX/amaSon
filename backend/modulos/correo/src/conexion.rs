//! Conexión de cliente con un servidor de correo (POP3 o IMAP): TCP, TLS directo o STARTTLS.
//!
//! Lo comparten [`crate::pop3`] y [`crate::imap`]. Cada espera tiene un tiempo máximo, para que
//! un servidor colgado no deje parada la recogida.

use std::sync::Arc;
use std::time::Duration;

use nucleo::config::{ConfigServidorCorreo, SeguridadCorreo};
use nucleo::{ErrorNucleo, Resultado};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};

/// Tiempo máximo de espera de cada respuesta del servidor.
pub(crate) const ESPERA: Duration = Duration::from_secs(30);
/// Longitud máxima de una línea de respuesta.
const LINEA_MAXIMA: usize = 64 * 1024;

pub(crate) trait Flujo: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Flujo for T {}

/// Conexión abierta, con lectura por líneas.
pub(crate) struct Conexion {
    /// Protocolo, para los mensajes de error («servidor POP3: …»).
    protocolo: &'static str,
    flujo: BufReader<Box<dyn Flujo>>,
}

fn conector_tls() -> TlsConnector {
    let raices = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    // Con el proveedor criptográfico que ya usan sqlx y lettre (ring), el único compilado.
    let config = ClientConfig::builder()
        .with_root_certificates(raices)
        .with_no_client_auth();
    TlsConnector::from(Arc::new(config))
}

impl Conexion {
    /// Conecta y, con `SEGURIDAD=tls`, cifra desde el principio.
    pub(crate) async fn abrir(
        protocolo: &'static str,
        cfg: &ConfigServidorCorreo,
    ) -> Resultado<Self> {
        let caido = |e: &dyn std::fmt::Display| {
            ErrorNucleo::NoDisponible(format!("servidor {protocolo}: {e}"))
        };
        let tcp = timeout(
            ESPERA,
            TcpStream::connect((cfg.servidor.as_str(), cfg.puerto)),
        )
        .await
        .map_err(|_| caido(&"no responde"))?
        .map_err(|e| caido(&e))?;
        let mut conexion = Self {
            protocolo,
            flujo: BufReader::new(Box::new(tcp)),
        };
        if cfg.seguridad == SeguridadCorreo::Tls {
            conexion = conexion.cifrar(&cfg.servidor).await?;
        }
        Ok(conexion)
    }

    pub(crate) fn caido(&self, e: impl std::fmt::Display) -> ErrorNucleo {
        ErrorNucleo::NoDisponible(format!("servidor {}: {e}", self.protocolo))
    }

    /// Cifra la conexión ya abierta (al principio o tras STARTTLS).
    pub(crate) async fn cifrar(self, servidor: &str) -> Resultado<Self> {
        let protocolo = self.protocolo;
        let nombre = ServerName::try_from(servidor.to_string()).map_err(|e| self.caido(e))?;
        let flujo = self.flujo.into_inner();
        let cifrado = timeout(ESPERA, conector_tls().connect(nombre, flujo))
            .await
            .map_err(|_| {
                ErrorNucleo::NoDisponible(format!(
                    "servidor {protocolo}: no responde al cifrar la conexión"
                ))
            })?
            .map_err(|e| ErrorNucleo::NoDisponible(format!("servidor {protocolo}: {e}")))?;
        Ok(Self {
            protocolo,
            flujo: BufReader::new(Box::new(cifrado)),
        })
    }

    /// Una línea, sin el salto final.
    pub(crate) async fn linea(&mut self) -> Resultado<Vec<u8>> {
        let mut linea = Vec::new();
        let leidos = timeout(
            ESPERA,
            (&mut self.flujo)
                .take(LINEA_MAXIMA as u64 + 1)
                .read_until(b'\n', &mut linea),
        )
        .await
        .map_err(|_| self.caido("no responde"))?
        .map_err(|e| self.caido(e))?;
        if leidos == 0 {
            return Err(self.caido("ha cerrado la conexión"));
        }
        if linea.len() > LINEA_MAXIMA {
            return Err(self.caido("línea demasiado larga"));
        }
        while matches!(linea.last(), Some(b'\n' | b'\r')) {
            linea.pop();
        }
        Ok(linea)
    }

    /// Exactamente `n` bytes (literales de IMAP).
    pub(crate) async fn bytes(&mut self, n: usize) -> Resultado<Vec<u8>> {
        let mut datos = vec![0u8; n];
        timeout(ESPERA, self.flujo.read_exact(&mut datos))
            .await
            .map_err(|_| self.caido("no responde"))?
            .map_err(|e| self.caido(e))?;
        Ok(datos)
    }

    /// Envía una orden terminada en CRLF.
    pub(crate) async fn escribir(&mut self, orden: &str) -> Resultado<()> {
        let flujo = self.flujo.get_mut();
        flujo
            .write_all(format!("{orden}\r\n").as_bytes())
            .await
            .map_err(|e| ErrorNucleo::NoDisponible(format!("servidor {}: {e}", self.protocolo)))?;
        flujo
            .flush()
            .await
            .map_err(|e| ErrorNucleo::NoDisponible(format!("servidor {}: {e}", self.protocolo)))
    }
}
