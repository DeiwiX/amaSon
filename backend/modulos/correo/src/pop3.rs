//! Cliente POP3 mínimo (RFC 1939, con STLS de RFC 2595) para recoger el correo de fuera.
//!
//! Solo lo que hace falta para leer un buzón y borrar lo ya recogido: `USER`/`PASS`, `UIDL`,
//! `LIST`, `RETR`, `DELE` y `QUIT`. Admite conexión sin cifrar (servidor de pruebas local),
//! STARTTLS (`STLS`) y TLS directo (puerto 995). Cada respuesta tiene un tiempo máximo, para que
//! un servidor colgado no deje parada la recogida.

use std::sync::Arc;
use std::time::Duration;

use nucleo::config::{ConfigServidorCorreo, SeguridadCorreo};
use nucleo::{ErrorNucleo, Resultado};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::rustls::pki_types::ServerName;
use tokio_rustls::rustls::{ClientConfig, RootCertStore};

/// Tiempo máximo de espera de cada respuesta del servidor.
const ESPERA: Duration = Duration::from_secs(30);
/// Longitud máxima de una línea de respuesta (RFC 1939 pide 512; se deja margen).
const LINEA_MAXIMA: usize = 64 * 1024;

trait Flujo: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Flujo for T {}

/// Sesión abierta con el servidor POP3.
pub(crate) struct Pop3 {
    conexion: BufReader<Box<dyn Flujo>>,
}

fn caido(e: impl std::fmt::Display) -> ErrorNucleo {
    ErrorNucleo::NoDisponible(format!("servidor POP3: {e}"))
}

fn conector_tls() -> Resultado<TlsConnector> {
    let raices = RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    // Con el proveedor criptográfico que ya usan sqlx y lettre (ring), el único compilado.
    let config = ClientConfig::builder()
        .with_root_certificates(raices)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

async fn cifrar(
    flujo: TcpStream,
    servidor: &str,
) -> Resultado<tokio_rustls::client::TlsStream<TcpStream>> {
    let nombre = ServerName::try_from(servidor.to_string()).map_err(caido)?;
    timeout(ESPERA, conector_tls()?.connect(nombre, flujo))
        .await
        .map_err(|_| caido("no responde al cifrar la conexión"))?
        .map_err(caido)
}

impl Pop3 {
    /// Conecta, cifra si toca e inicia sesión.
    pub(crate) async fn conectar(cfg: &ConfigServidorCorreo) -> Resultado<Self> {
        let (Some(usuario), Some(clave)) = (&cfg.usuario, &cfg.clave) else {
            return Err(ErrorNucleo::validacion(
                "AMASON_POP3_USUARIO",
                "el servidor POP3 necesita usuario y contraseña",
            ));
        };
        let tcp = timeout(
            ESPERA,
            TcpStream::connect((cfg.servidor.as_str(), cfg.puerto)),
        )
        .await
        .map_err(|_| caido("no responde"))?
        .map_err(caido)?;
        let flujo: Box<dyn Flujo> = match cfg.seguridad {
            SeguridadCorreo::Tls => Box::new(cifrar(tcp, &cfg.servidor).await?),
            _ => Box::new(tcp),
        };
        let mut sesion = Self {
            conexion: BufReader::new(flujo),
        };
        sesion.respuesta().await?;
        if cfg.seguridad == SeguridadCorreo::StartTls {
            sesion.orden("STLS").await?;
            sesion = sesion.pasar_a_tls(&cfg.servidor).await?;
        }
        sesion.orden(&format!("USER {usuario}")).await?;
        sesion
            .orden(&format!("PASS {clave}"))
            .await
            .map_err(|_| caido("usuario o contraseña no aceptados"))?;
        Ok(sesion)
    }

    /// Tras `STLS`, cifra la conexión ya abierta.
    async fn pasar_a_tls(self, servidor: &str) -> Resultado<Self> {
        let flujo = self.conexion.into_inner();
        let nombre = ServerName::try_from(servidor.to_string()).map_err(caido)?;
        let cifrado = timeout(ESPERA, conector_tls()?.connect(nombre, flujo))
            .await
            .map_err(|_| caido("no responde al cifrar la conexión"))?
            .map_err(caido)?;
        Ok(Self {
            conexion: BufReader::new(Box::new(cifrado)),
        })
    }

    async fn linea(&mut self) -> Resultado<Vec<u8>> {
        let mut linea = Vec::new();
        let leidos = timeout(ESPERA, self.conexion.read_until(b'\n', &mut linea))
            .await
            .map_err(|_| caido("no responde"))?
            .map_err(caido)?;
        if leidos == 0 {
            return Err(caido("ha cerrado la conexión"));
        }
        if linea.len() > LINEA_MAXIMA {
            return Err(caido("línea demasiado larga"));
        }
        while matches!(linea.last(), Some(b'\n' | b'\r')) {
            linea.pop();
        }
        Ok(linea)
    }

    /// Lee una respuesta de una línea: `+OK …` o `-ERR …`.
    async fn respuesta(&mut self) -> Resultado<String> {
        let linea = String::from_utf8_lossy(&self.linea().await?).into_owned();
        match linea.strip_prefix("+OK") {
            Some(resto) => Ok(resto.trim().to_string()),
            None => Err(caido(linea.trim())),
        }
    }

    async fn orden(&mut self, orden: &str) -> Resultado<String> {
        self.conexion
            .get_mut()
            .write_all(format!("{orden}\r\n").as_bytes())
            .await
            .map_err(caido)?;
        self.conexion.get_mut().flush().await.map_err(caido)?;
        self.respuesta().await
    }

    /// Lee el cuerpo de una respuesta de varias líneas, hasta la línea con un solo punto.
    async fn varias_lineas(&mut self, maximo: usize) -> Resultado<Vec<u8>> {
        let mut todo = Vec::new();
        loop {
            let linea = self.linea().await?;
            if linea == b"." {
                return Ok(todo);
            }
            // Las líneas que empiezan por punto llevan otro delante (RFC 1939, §3).
            let linea = linea.strip_prefix(b".").unwrap_or(&linea);
            if todo.len() + linea.len() > maximo {
                return Err(caido("respuesta demasiado grande"));
            }
            todo.extend_from_slice(linea);
            todo.extend_from_slice(b"\r\n");
        }
    }

    /// Número e identificador único (`UIDL`) de cada correo del buzón.
    pub(crate) async fn identificadores(&mut self) -> Resultado<Vec<(u32, String)>> {
        self.orden("UIDL").await?;
        let texto =
            String::from_utf8_lossy(&self.varias_lineas(16 * 1024 * 1024).await?).into_owned();
        Ok(texto
            .lines()
            .filter_map(|l| {
                let (n, uid) = l.trim().split_once(' ')?;
                Some((n.parse().ok()?, uid.trim().to_string()))
            })
            .collect())
    }

    /// Tamaño en bytes de cada correo del buzón.
    pub(crate) async fn tamanos(&mut self) -> Resultado<Vec<(u32, u64)>> {
        self.orden("LIST").await?;
        let texto =
            String::from_utf8_lossy(&self.varias_lineas(16 * 1024 * 1024).await?).into_owned();
        Ok(texto
            .lines()
            .filter_map(|l| {
                let (n, tam) = l.trim().split_once(' ')?;
                Some((n.parse().ok()?, tam.trim().parse().ok()?))
            })
            .collect())
    }

    /// El correo entero, tal como llegó.
    pub(crate) async fn descargar(&mut self, numero: u32, maximo: usize) -> Resultado<Vec<u8>> {
        self.orden(&format!("RETR {numero}")).await?;
        self.varias_lineas(maximo).await
    }

    /// Marca un correo para borrarlo al cerrar la sesión.
    pub(crate) async fn borrar(&mut self, numero: u32) -> Resultado<()> {
        self.orden(&format!("DELE {numero}")).await.map(|_| ())
    }

    /// Cierra la sesión: el servidor borra entonces los correos marcados.
    pub(crate) async fn cerrar(mut self) -> Resultado<()> {
        self.orden("QUIT").await.map(|_| ())
    }
}
