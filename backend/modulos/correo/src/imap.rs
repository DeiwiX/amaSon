//! Cliente IMAP mínimo (RFC 3501 / 9051) para recoger el correo de fuera.
//!
//! Hace lo mismo que el cliente POP3 ([`crate::pop3`]), por la otra vía que pide RNF-17:
//! `LOGIN`, `SELECT` de la carpeta configurada (`AMASON_IMAP_CARPETA`, por defecto `INBOX`),
//! `UID SEARCH`, `UID FETCH` del tamaño y del correo entero sin marcarlo como leído
//! (`BODY.PEEK[]`), y para lo recogido `UID STORE +FLAGS (\Deleted)` y `EXPUNGE` al cerrar.
//! Admite conexión sin cifrar (servidor de pruebas local), `STARTTLS` y TLS directo (993).

use nucleo::config::{ConfigServidorCorreo, SeguridadCorreo};
use nucleo::{ErrorNucleo, Resultado};

use crate::conexion::Conexion;
use crate::entrada::{FuenteCorreo, Pendiente};

/// Respuesta a una orden: líneas sin etiqueta (con los literales que traigan) y el texto del
/// final etiquetado.
#[derive(Debug, Default)]
struct Respuesta {
    lineas: Vec<(String, Vec<Vec<u8>>)>,
}

/// Sesión abierta con el servidor IMAP, con la carpeta ya seleccionada.
pub(crate) struct Imap {
    conexion: Conexion,
    siguiente: u32,
    /// `UIDVALIDITY` de la carpeta: si cambia, los UID antiguos ya no valen.
    validez: String,
    /// Carpeta abierta: forma parte de la clave de cada correo, porque dos carpetas pueden
    /// repetir UID y `UIDVALIDITY`.
    carpeta: String,
    /// Se ha marcado algo para borrar: al cerrar hay que hacer `EXPUNGE`.
    borrados: bool,
}

/// Texto entre comillas de IMAP. Sin saltos de línea ni bytes de fuera de ASCII, que exigirían
/// un literal.
fn entre_comillas(campo: &str, texto: &str) -> Resultado<String> {
    if texto
        .chars()
        .any(|c| !c.is_ascii() || c == '\r' || c == '\n' || c == '\0')
    {
        return Err(ErrorNucleo::validacion(
            campo,
            "solo admite caracteres ASCII, sin saltos de línea",
        ));
    }
    Ok(format!(
        "\"{}\"",
        texto.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}

/// Número que sigue a `clave` en una línea (`UID 12`, `RFC822.SIZE 345`, `[UIDVALIDITY 9]`).
fn numero_tras(linea: &str, clave: &str) -> Option<u64> {
    let mayus = linea.to_ascii_uppercase();
    let pos = mayus.find(clave)? + clave.len();
    let resto = linea[pos..].trim_start();
    let fin = resto
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(resto.len());
    resto[..fin].parse().ok()
}

impl Imap {
    /// Conecta, cifra si toca, inicia sesión y abre la carpeta.
    pub(crate) async fn conectar(cfg: &ConfigServidorCorreo, carpeta: &str) -> Resultado<Self> {
        let (Some(usuario), Some(clave)) = (&cfg.usuario, &cfg.clave) else {
            return Err(ErrorNucleo::validacion(
                "AMASON_IMAP_USUARIO",
                "el servidor IMAP necesita usuario y contraseña",
            ));
        };
        let mut sesion = Self {
            conexion: Conexion::abrir("IMAP", cfg).await?,
            siguiente: 1,
            validez: String::new(),
            carpeta: carpeta.to_string(),
            borrados: false,
        };
        let saludo = String::from_utf8_lossy(&sesion.conexion.linea().await?).into_owned();
        if !saludo.to_ascii_uppercase().starts_with("* OK") {
            return Err(sesion.conexion.caido(saludo.trim()));
        }
        if cfg.seguridad == SeguridadCorreo::StartTls {
            sesion.orden("STARTTLS").await?;
            sesion.conexion = sesion.conexion.cifrar(&cfg.servidor).await?;
        }
        let login = format!(
            "LOGIN {} {}",
            entre_comillas("AMASON_IMAP_USUARIO", usuario)?,
            entre_comillas("AMASON_IMAP_CLAVE", clave)?
        );
        sesion
            .orden(&login)
            .await
            .map_err(|_| sesion.conexion.caido("usuario o contraseña no aceptados"))?;
        let r = sesion
            .orden(&format!(
                "SELECT {}",
                entre_comillas("AMASON_IMAP_CARPETA", carpeta)?
            ))
            .await?;
        sesion.validez = r
            .lineas
            .iter()
            .find_map(|(l, _)| numero_tras(l, "[UIDVALIDITY"))
            .map(|v| v.to_string())
            .unwrap_or_default();
        Ok(sesion)
    }

    /// Envía una orden con su etiqueta y lee hasta la respuesta etiquetada. Error si no es `OK`.
    async fn orden(&mut self, orden: &str) -> Resultado<Respuesta> {
        let etiqueta = format!("a{}", self.siguiente);
        self.siguiente += 1;
        self.conexion
            .escribir(&format!("{etiqueta} {orden}"))
            .await?;
        let mut respuesta = Respuesta::default();
        loop {
            let mut linea = String::from_utf8_lossy(&self.conexion.linea().await?).into_owned();
            let mut literales = Vec::new();
            // Una línea que acaba en {n} sigue con n bytes y luego con el resto de la línea.
            while let Some(n) = linea
                .strip_suffix('}')
                .and_then(|l| l.rsplit_once('{'))
                .and_then(|(_, n)| n.trim_end_matches('+').parse::<usize>().ok())
            {
                if n > 64 * 1024 * 1024 {
                    return Err(self.conexion.caido("respuesta demasiado grande"));
                }
                literales.push(self.conexion.bytes(n).await?);
                linea.push_str(" \u{0}");
                linea.push_str(&String::from_utf8_lossy(&self.conexion.linea().await?));
            }
            if let Some(resto) = linea.strip_prefix(&format!("{etiqueta} ")) {
                return if resto.to_ascii_uppercase().starts_with("OK") {
                    Ok(respuesta)
                } else {
                    Err(self.conexion.caido(resto.trim()))
                };
            }
            // Un BYE que no sea la respuesta a LOGOUT es que el servidor corta.
            if linea.to_ascii_uppercase().starts_with("* BYE")
                && !orden.eq_ignore_ascii_case("LOGOUT")
            {
                return Err(self.conexion.caido(linea.trim()));
            }
            respuesta.lineas.push((linea, literales));
        }
    }
}

impl FuenteCorreo for Imap {
    async fn pendientes(&mut self) -> Resultado<Vec<Pendiente>> {
        let r = self.orden("UID SEARCH ALL").await?;
        let hay = r.lineas.iter().any(|(l, _)| {
            l.to_ascii_uppercase()
                .strip_prefix("* SEARCH")
                .is_some_and(|resto| !resto.trim().is_empty())
        });
        if !hay {
            return Ok(Vec::new());
        }
        let r = self.orden("UID FETCH 1:* (UID RFC822.SIZE)").await?;
        Ok(r.lineas
            .iter()
            .filter(|(l, _)| l.to_ascii_uppercase().contains(" FETCH "))
            .filter_map(|(l, _)| {
                let uid = u32::try_from(numero_tras(l, "UID ")?).ok()?;
                Some(Pendiente {
                    numero: uid,
                    clave: format!("imap:{}:{}:{uid}", self.carpeta, self.validez),
                    tamano: numero_tras(l, "RFC822.SIZE ").unwrap_or(0),
                })
            })
            .collect())
    }

    async fn descargar(&mut self, uid: u32, maximo: usize) -> Resultado<Vec<u8>> {
        let r = self
            .orden(&format!("UID FETCH {uid} (BODY.PEEK[])"))
            .await?;
        let correo = r
            .lineas
            .into_iter()
            .find_map(|(_, mut l)| (!l.is_empty()).then(|| l.swap_remove(0)))
            .ok_or_else(|| self.conexion.caido("no ha devuelto el correo"))?;
        if correo.len() > maximo {
            return Err(self.conexion.caido("respuesta demasiado grande"));
        }
        Ok(correo)
    }

    async fn borrar(&mut self, uid: u32) -> Resultado<()> {
        self.orden(&format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)"))
            .await?;
        self.borrados = true;
        Ok(())
    }

    async fn cerrar(mut self) -> Resultado<()> {
        if self.borrados {
            self.orden("EXPUNGE").await?;
        }
        self.orden("LOGOUT").await.map(|_| ())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_numeros_de_las_respuestas() {
        let l = "* 3 FETCH (UID 17 RFC822.SIZE 2048)";
        assert_eq!(numero_tras(l, "UID "), Some(17));
        assert_eq!(numero_tras(l, "RFC822.SIZE "), Some(2048));
        assert_eq!(
            numero_tras("* OK [UIDVALIDITY 3857529045] UIDs valid", "[UIDVALIDITY"),
            Some(3_857_529_045)
        );
    }

    #[test]
    fn comillas_escapadas_y_sin_saltos() {
        assert_eq!(
            entre_comillas("c", r#"a"b\c"#).expect("válido"),
            r#""a\"b\\c""#
        );
        assert!(entre_comillas("c", "a\r\nb").is_err());
    }
}
