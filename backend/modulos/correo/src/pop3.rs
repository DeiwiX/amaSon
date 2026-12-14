//! Cliente POP3 mínimo (RFC 1939, con STLS de RFC 2595) para recoger el correo de fuera.
//!
//! Solo lo que hace falta para leer un buzón y borrar lo ya recogido: `USER`/`PASS`, `UIDL`,
//! `LIST`, `RETR`, `DELE` y `QUIT`. Admite conexión sin cifrar (servidor de pruebas local),
//! STARTTLS (`STLS`) y TLS directo (puerto 995).

use nucleo::config::{ConfigServidorCorreo, SeguridadCorreo};
use nucleo::{ErrorNucleo, Resultado};

use crate::conexion::Conexion;
use crate::entrada::{FuenteCorreo, Pendiente};

/// Sesión abierta con el servidor POP3.
pub(crate) struct Pop3 {
    conexion: Conexion,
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
        let mut sesion = Self {
            conexion: Conexion::abrir("POP3", cfg).await?,
        };
        sesion.respuesta().await?;
        if cfg.seguridad == SeguridadCorreo::StartTls {
            sesion.orden("STLS").await?;
            sesion.conexion = sesion.conexion.cifrar(&cfg.servidor).await?;
        }
        sesion.orden(&format!("USER {usuario}")).await?;
        sesion
            .orden(&format!("PASS {clave}"))
            .await
            .map_err(|_| sesion.conexion.caido("usuario o contraseña no aceptados"))?;
        Ok(sesion)
    }

    /// Lee una respuesta de una línea: `+OK …` o `-ERR …`.
    async fn respuesta(&mut self) -> Resultado<String> {
        let linea = String::from_utf8_lossy(&self.conexion.linea().await?).into_owned();
        match linea.strip_prefix("+OK") {
            Some(resto) => Ok(resto.trim().to_string()),
            None => Err(self.conexion.caido(linea.trim())),
        }
    }

    async fn orden(&mut self, orden: &str) -> Resultado<String> {
        self.conexion.escribir(orden).await?;
        self.respuesta().await
    }

    /// Lee el cuerpo de una respuesta de varias líneas, hasta la línea con un solo punto.
    async fn varias_lineas(&mut self, maximo: usize) -> Resultado<Vec<u8>> {
        let mut todo = Vec::new();
        loop {
            let linea = self.conexion.linea().await?;
            if linea == b"." {
                return Ok(todo);
            }
            // Las líneas que empiezan por punto llevan otro delante (RFC 1939, §3).
            let linea = linea.strip_prefix(b".").unwrap_or(&linea);
            if todo.len() + linea.len() > maximo {
                return Err(self.conexion.caido("respuesta demasiado grande"));
            }
            todo.extend_from_slice(linea);
            todo.extend_from_slice(b"\r\n");
        }
    }

    /// Pares «número valor» de `UIDL` o `LIST`.
    async fn pares(&mut self, orden: &str) -> Resultado<Vec<(u32, String)>> {
        self.orden(orden).await?;
        let texto =
            String::from_utf8_lossy(&self.varias_lineas(16 * 1024 * 1024).await?).into_owned();
        Ok(texto
            .lines()
            .filter_map(|l| {
                let (n, valor) = l.trim().split_once(' ')?;
                Some((n.parse().ok()?, valor.trim().to_string()))
            })
            .collect())
    }
}

impl FuenteCorreo for Pop3 {
    async fn pendientes(&mut self) -> Resultado<Vec<Pendiente>> {
        let tamanos = self.pares("LIST").await?;
        Ok(self
            .pares("UIDL")
            .await?
            .into_iter()
            .map(|(numero, uid)| Pendiente {
                numero,
                tamano: tamanos
                    .iter()
                    .find(|(n, _)| *n == numero)
                    .and_then(|(_, t)| t.parse().ok())
                    .unwrap_or(0),
                clave: uid,
            })
            .collect())
    }

    async fn descargar(&mut self, numero: u32, maximo: usize) -> Resultado<Vec<u8>> {
        self.orden(&format!("RETR {numero}")).await?;
        self.varias_lineas(maximo).await
    }

    /// Marca un correo para borrarlo al cerrar la sesión.
    async fn borrar(&mut self, numero: u32) -> Resultado<()> {
        self.orden(&format!("DELE {numero}")).await.map(|_| ())
    }

    /// Cierra la sesión: el servidor borra entonces los correos marcados.
    async fn cerrar(mut self) -> Resultado<()> {
        self.orden("QUIT").await.map(|_| ())
    }
}
