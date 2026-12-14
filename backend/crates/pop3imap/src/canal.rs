//! Conexión con un programa de correo: lectura por líneas, literales de IMAP y paso a TLS.

use std::io;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsAcceptor;

/// Longitud máxima de una línea de orden.
pub(crate) const LINEA_MAXIMA: usize = 64 * 1024;

pub(crate) trait Flujo: AsyncRead + AsyncWrite + Unpin + Send + Sync {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send + Sync> Flujo for T {}

/// Lo que puede pasar al esperar una línea.
pub(crate) enum Lectura {
    Linea(Vec<u8>),
    /// El programa ha cerrado la conexión.
    Cerrada,
    /// Ha pasado el tiempo de espera.
    Espera,
}

pub(crate) struct Canal {
    flujo: BufReader<Box<dyn Flujo>>,
    /// Lo leído de una línea que aún no ha terminado. Se guarda aquí para que esperar una
    /// línea se pueda cancelar sin perder nada (IDLE de IMAP).
    pendiente: Vec<u8>,
    /// La conexión ya va cifrada.
    pub cifrado: bool,
    /// El programa está en el propio equipo (127.0.0.1 o ::1).
    pub local: bool,
    pub ip: String,
}

impl Canal {
    pub(crate) fn new(tcp: TcpStream) -> Self {
        let (ip, local) = match tcp.peer_addr() {
            Ok(d) => (d.ip().to_string(), d.ip().is_loopback()),
            Err(_) => (String::new(), false),
        };
        Self {
            flujo: BufReader::new(Box::new(tcp)),
            pendiente: Vec::new(),
            cifrado: false,
            local,
            ip,
        }
    }

    /// Canal sin conexión, que solo ocupa el sitio mientras se cifra el de verdad.
    pub(crate) fn sin_conexion() -> Self {
        let (extremo, _) = tokio::io::duplex(1);
        Self {
            flujo: BufReader::new(Box::new(extremo)),
            pendiente: Vec::new(),
            cifrado: false,
            local: false,
            ip: String::new(),
        }
    }

    /// Solo se acepta la contraseña si no viaja en claro fuera del equipo (RNF-05, ADR-0013).
    pub(crate) fn admite_clave(&self) -> bool {
        self.cifrado || self.local
    }

    /// Pasa la conexión a TLS (al conectar en los puertos de TLS directo, o tras STARTTLS).
    pub(crate) async fn cifrar(self, tls: &TlsAcceptor) -> io::Result<Self> {
        // Lo que el programa haya mandado antes de cifrar no se lee después: podría ser una
        // orden inyectada en claro (CVE-2011-0411 y similares).
        if !self.flujo.buffer().is_empty() || !self.pendiente.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "datos sin cifrar tras STARTTLS",
            ));
        }
        let flujo = self.flujo.into_inner();
        let cifrado = timeout(Duration::from_secs(30), tls.accept(flujo))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "TLS sin respuesta"))??;
        Ok(Self {
            flujo: BufReader::new(Box::new(cifrado)),
            pendiente: Vec::new(),
            cifrado: true,
            local: self.local,
            ip: self.ip,
        })
    }

    /// Una línea sin el salto final. Se puede cancelar sin perder lo leído.
    pub(crate) async fn linea(&mut self, espera: Duration) -> io::Result<Lectura> {
        let limite = (LINEA_MAXIMA + 2).saturating_sub(self.pendiente.len()) as u64;
        let lectura = timeout(
            espera,
            (&mut self.flujo)
                .take(limite)
                .read_until(b'\n', &mut self.pendiente),
        )
        .await;
        match lectura {
            Err(_) => Ok(Lectura::Espera),
            Ok(Err(e)) => Err(e),
            Ok(Ok(0)) => Ok(Lectura::Cerrada),
            Ok(Ok(_)) => {
                if self.pendiente.last() != Some(&b'\n') {
                    if self.pendiente.len() > LINEA_MAXIMA {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "línea demasiado larga",
                        ));
                    }
                    // Cerró a media línea.
                    return Ok(Lectura::Cerrada);
                }
                let mut linea = std::mem::take(&mut self.pendiente);
                while matches!(linea.last(), Some(b'\n' | b'\r')) {
                    linea.pop();
                }
                Ok(Lectura::Linea(linea))
            }
        }
    }

    /// Exactamente `n` bytes (un literal de IMAP).
    pub(crate) async fn bytes(&mut self, n: usize, espera: Duration) -> io::Result<Vec<u8>> {
        let mut datos = vec![0u8; n];
        timeout(espera, self.flujo.read_exact(&mut datos))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "literal sin terminar"))??;
        Ok(datos)
    }

    /// Escribe texto de respuesta, sin tildes ([`crate::sintaxis::ascii`]).
    pub(crate) async fn escribir_texto(&mut self, texto: &str) -> io::Result<()> {
        self.escribir(crate::sintaxis::ascii(texto).as_bytes())
            .await
    }

    pub(crate) async fn escribir(&mut self, datos: &[u8]) -> io::Result<()> {
        let flujo = self.flujo.get_mut();
        flujo.write_all(datos).await?;
        flujo.flush().await
    }
}
