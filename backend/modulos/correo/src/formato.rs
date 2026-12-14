//! Un correo del buzón en formato estándar (RFC 5322 y MIME), para los programas de correo que
//! leen el buzón por POP3 o IMAP (RNF-17).
//!
//! El texto va en `quoted-printable` y cada adjunto en `base64` con líneas de 76 caracteres.
//! Así el tamaño de cada parte se conoce sin leer los ficheros: el programa de correo puede pedir
//! la lista, las cabeceras y la estructura sin que se carguen los adjuntos, que solo se leen de
//! la gestión documental cuando pide el correo entero o esa parte ([`Rfc822::bytes`]).

use std::fmt::Write as _;

use chrono::{DateTime, Utc};

use crate::mensajes::{Mensaje, Persona};

/// Contenido de una parte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contenido {
    /// Ya codificado.
    Bytes(Vec<u8>),
    /// Un adjunto de la gestión documental: se codifica en `base64` al pedirlo.
    Adjunto { documento_id: u64, tamano: u64 },
}

impl Contenido {
    /// Bytes que ocupa ya codificado.
    pub fn tamano(&self) -> u64 {
        match self {
            Contenido::Bytes(b) => b.len() as u64,
            Contenido::Adjunto { tamano, .. } => tamano_base64(*tamano),
        }
    }
}

/// Una parte MIME del correo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parte {
    /// Cabecera MIME de la parte, con la línea en blanco final. En un correo de una sola parte
    /// va vacía: su cabecera es la del correo.
    pub cabecera: Vec<u8>,
    pub contenido: Contenido,
    /// `TEXT`, `APPLICATION`…, en mayúsculas como los da IMAP.
    pub tipo: String,
    pub subtipo: String,
    /// Parámetros del tipo (`CHARSET`, `NAME`).
    pub parametros: Vec<(String, String)>,
    /// `QUOTED-PRINTABLE` o `BASE64`.
    pub codificacion: &'static str,
    /// Nombre del fichero, si es un adjunto.
    pub fichero: Option<String>,
    /// Líneas del contenido (solo se usa en las de texto).
    pub lineas: u64,
}

/// Un correo listo para un programa de correo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rfc822 {
    /// Cabecera del correo, con la línea en blanco final.
    pub cabecera: Vec<u8>,
    /// Separador de partes si es `multipart/mixed` (lleva adjuntos).
    pub separador: Option<String>,
    pub partes: Vec<Parte>,
    // Datos del sobre, para `ENVELOPE` de IMAP.
    pub fecha: String,
    pub asunto: String,
    pub de: Vec<(Option<String>, String)>,
    pub para: Vec<(Option<String>, String)>,
    pub cc: Vec<(Option<String>, String)>,
    pub message_id: String,
    pub responde_a: Option<String>,
}

const ALFABETO: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
/// Caracteres por línea en `base64`, sin el salto (RFC 2045).
const LINEA_BASE64: u64 = 76;

/// `base64` sin saltos de línea.
pub fn base64(datos: &[u8]) -> String {
    let mut salida = String::with_capacity(datos.len().div_ceil(3) * 4);
    for trozo in datos.chunks(3) {
        let b = [
            trozo[0],
            trozo.get(1).copied().unwrap_or(0),
            trozo.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= trozo.len() {
                salida.push(char::from(ALFABETO[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                salida.push('=');
            }
        }
    }
    salida
}

/// `base64` en líneas de 76 caracteres, cada una con su CRLF.
pub fn base64_en_lineas(datos: &[u8]) -> Vec<u8> {
    let texto = base64(datos);
    let mut salida = Vec::with_capacity(texto.len() + texto.len() / 38 + 2);
    for linea in texto.as_bytes().chunks(LINEA_BASE64 as usize) {
        salida.extend_from_slice(linea);
        salida.extend_from_slice(b"\r\n");
    }
    salida
}

/// Lo que ocupa [`base64_en_lineas`] de un fichero de `tamano` bytes.
pub fn tamano_base64(tamano: u64) -> u64 {
    let caracteres = tamano.div_ceil(3) * 4;
    caracteres + 2 * caracteres.div_ceil(LINEA_BASE64)
}

/// Texto en `quoted-printable` (RFC 2045), con líneas CRLF de 76 caracteres como mucho.
pub fn quoted_printable(texto: &str) -> Vec<u8> {
    let mut salida = Vec::with_capacity(texto.len() + texto.len() / 8);
    let normalizado = texto.replace("\r\n", "\n");
    for linea in normalizado.split('\n') {
        let bytes = linea.as_bytes();
        let mut ancho = 0usize;
        for (i, &b) in bytes.iter().enumerate() {
            let ultimo = i + 1 == bytes.len();
            let literal =
                ((33..=126).contains(&b) && b != b'=') || ((b == b' ' || b == b'\t') && !ultimo);
            let trozo: Vec<u8> = if literal {
                vec![b]
            } else {
                format!("={b:02X}").into_bytes()
            };
            // Salto suave: «=» al final de la línea, que no cuenta como texto.
            if ancho + trozo.len() > 75 {
                salida.extend_from_slice(b"=\r\n");
                ancho = 0;
            }
            ancho += trozo.len();
            salida.extend_from_slice(&trozo);
        }
        salida.extend_from_slice(b"\r\n");
    }
    salida
}

/// Texto de una cabecera: tal cual si es ASCII sencillo; si no, en palabras codificadas
/// `=?UTF-8?B?…?=` (RFC 2047) separadas por un espacio.
pub fn palabra_codificada(texto: &str) -> String {
    let sencillo =
        texto.chars().all(|c| c.is_ascii() && !c.is_ascii_control()) && !texto.contains("=?");
    if sencillo {
        return texto.to_string();
    }
    let mut trozos = Vec::new();
    let mut actual = String::new();
    for c in texto.chars().filter(|c| !c.is_control()) {
        if actual.len() + c.len_utf8() > 45 {
            trozos.push(std::mem::take(&mut actual));
        }
        actual.push(c);
    }
    if !actual.is_empty() {
        trozos.push(actual);
    }
    trozos
        .iter()
        .map(|t| format!("=?UTF-8?B?{}?=", base64(t.as_bytes())))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Nombre a la vista en una dirección: entre comillas si es ASCII, codificado si no.
fn nombre_visible(nombre: &str) -> String {
    if nombre.is_ascii() {
        format!(
            "\"{}\"",
            nombre
                .chars()
                .filter(|c| !c.is_ascii_control())
                .collect::<String>()
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
        )
    } else {
        palabra_codificada(nombre)
    }
}

fn direcciones(personas: &[Persona]) -> Vec<(Option<String>, String)> {
    personas
        .iter()
        .map(|p| {
            (
                p.nombre
                    .as_deref()
                    .map(str::trim)
                    .filter(|n| !n.is_empty() && *n != p.correo)
                    .map(str::to_string),
                p.correo.clone(),
            )
        })
        .collect()
}

fn lista_de_direcciones(lista: &[(Option<String>, String)]) -> String {
    lista
        .iter()
        .map(|(nombre, correo)| match nombre {
            Some(n) => format!("{} <{correo}>", nombre_visible(n)),
            None => format!("<{correo}>"),
        })
        .collect::<Vec<_>>()
        .join(",\r\n ")
}

/// Fecha como en la cabecera `Date` (RFC 5322).
pub fn fecha_rfc5322(momento: DateTime<Utc>) -> String {
    momento.format("%a, %d %b %Y %H:%M:%S +0000").to_string()
}

/// Fecha como en `INTERNALDATE` de IMAP.
pub fn fecha_imap(momento: DateTime<Utc>) -> String {
    momento.format("%d-%b-%Y %H:%M:%S +0000").to_string()
}

/// Nombre de fichero para un parámetro MIME: palabras codificadas si no es ASCII (lo que
/// entienden Thunderbird, Outlook y Apple Mail).
fn parametro(texto: &str) -> String {
    let limpio: String = texto
        .chars()
        .filter(|c| !c.is_control() && *c != '"' && *c != '\\')
        .collect();
    palabra_codificada(&limpio)
}

/// Prepara un correo del buzón. `mensaje` tiene que venir con su texto completo.
pub fn rfc822(mensaje: &Mensaje) -> Rfc822 {
    let de = direcciones(mensaje.de.as_slice());
    let para = direcciones(&mensaje.para);
    let cc = direcciones(&mensaje.cc);
    let fecha = fecha_rfc5322(mensaje.momento);
    let asunto = palabra_codificada(&mensaje.asunto);
    let responde_a = (mensaje.hilo != mensaje.message_id && mensaje.hilo.starts_with('<'))
        .then(|| mensaje.hilo.clone());

    let mut cabecera = String::new();
    let _ = write!(cabecera, "Date: {fecha}\r\n");
    if !de.is_empty() {
        let _ = write!(cabecera, "From: {}\r\n", lista_de_direcciones(&de));
    }
    if !para.is_empty() {
        let _ = write!(cabecera, "To: {}\r\n", lista_de_direcciones(&para));
    }
    if !cc.is_empty() {
        let _ = write!(cabecera, "Cc: {}\r\n", lista_de_direcciones(&cc));
    }
    let _ = write!(
        cabecera,
        "Subject: {}\r\n",
        asunto.replace(" =?", "\r\n =?")
    );
    let _ = write!(cabecera, "Message-ID: {}\r\n", mensaje.message_id);
    if let Some(r) = &responde_a {
        let _ = write!(cabecera, "In-Reply-To: {r}\r\nReferences: {r}\r\n");
    }
    cabecera.push_str("MIME-Version: 1.0\r\n");

    let texto = quoted_printable(mensaje.cuerpo.as_deref().unwrap_or(""));
    let lineas = texto.iter().filter(|b| **b == b'\n').count() as u64;
    let mut parte_texto = Parte {
        cabecera: Vec::new(),
        contenido: Contenido::Bytes(texto),
        tipo: "TEXT".into(),
        subtipo: "PLAIN".into(),
        parametros: vec![("CHARSET".into(), "UTF-8".into())],
        codificacion: "QUOTED-PRINTABLE",
        fichero: None,
        lineas,
    };
    let tipo_texto = "Content-Type: text/plain; charset=utf-8\r\n\
                      Content-Transfer-Encoding: quoted-printable\r\n";

    if mensaje.adjuntos.is_empty() {
        cabecera.push_str(tipo_texto);
        cabecera.push_str("\r\n");
        return Rfc822 {
            cabecera: cabecera.into_bytes(),
            separador: None,
            partes: vec![parte_texto],
            fecha,
            asunto,
            de,
            para,
            cc,
            message_id: mensaje.message_id.clone(),
            responde_a,
        };
    }

    // El separador no puede aparecer en el contenido: el texto en quoted-printable no lleva
    // «--=_» al principio de línea y el base64 no tiene «_».
    let separador = format!("=_amason_{}", mensaje.id);
    let _ = write!(
        cabecera,
        "Content-Type: multipart/mixed; boundary=\"{separador}\"\r\n\r\n"
    );
    parte_texto.cabecera = format!("{tipo_texto}\r\n").into_bytes();
    let mut partes = vec![parte_texto];
    for a in &mensaje.adjuntos {
        // Un correo o un «multipart» adjunto no se puede mandar en base64 con su tipo (RFC
        // 2046): va como fichero sin más.
        let (tipo, subtipo) = a
            .tipo_mime
            .split_once('/')
            .filter(|(t, _)| {
                !t.eq_ignore_ascii_case("message") && !t.eq_ignore_ascii_case("multipart")
            })
            .unwrap_or(("application", "octet-stream"));
        let nombre = parametro(&a.nombre);
        partes.push(Parte {
            cabecera: format!(
                "Content-Type: {tipo}/{subtipo}; name=\"{nombre}\"\r\n\
                 Content-Disposition: attachment; filename=\"{nombre}\"\r\n\
                 Content-Transfer-Encoding: base64\r\n\r\n"
            )
            .into_bytes(),
            contenido: Contenido::Adjunto {
                documento_id: a.documento_id,
                tamano: a.tamano_bytes,
            },
            tipo: tipo.to_ascii_uppercase(),
            subtipo: subtipo.to_ascii_uppercase(),
            parametros: vec![("NAME".into(), nombre.clone())],
            codificacion: "BASE64",
            fichero: Some(nombre),
            lineas: 0,
        });
    }
    Rfc822 {
        cabecera: cabecera.into_bytes(),
        separador: Some(separador),
        partes,
        fecha,
        asunto,
        de,
        para,
        cc,
        message_id: mensaje.message_id.clone(),
        responde_a,
    }
}

impl Rfc822 {
    /// Bytes que ocupa el cuerpo (todo lo que va tras la cabecera).
    pub fn tamano_cuerpo(&self) -> u64 {
        match &self.separador {
            None => self.partes.iter().map(|p| p.contenido.tamano()).sum(),
            Some(s) => {
                let delimitador = 2 + s.len() as u64 + 2; // «--sep» + CRLF
                let partes: u64 = self
                    .partes
                    .iter()
                    .map(|p| delimitador + p.cabecera.len() as u64 + p.contenido.tamano() + 2)
                    .sum();
                partes + 2 + s.len() as u64 + 4 // «--sep--» + CRLF
            }
        }
    }

    /// Bytes que ocupa el correo entero.
    pub fn tamano(&self) -> u64 {
        self.cabecera.len() as u64 + self.tamano_cuerpo()
    }

    /// Lleva adjuntos que hay que leer de la gestión documental para dar el correo entero.
    pub fn necesita_adjuntos(&self) -> bool {
        self.partes
            .iter()
            .any(|p| matches!(p.contenido, Contenido::Adjunto { .. }))
    }

    /// El cuerpo, con los adjuntos que da `leer` (en el orden de las partes que los llevan).
    pub fn cuerpo(&self, adjuntos: &[Vec<u8>]) -> Vec<u8> {
        let mut pendientes = adjuntos.iter();
        let mut contenido = |c: &Contenido| -> Vec<u8> {
            match c {
                Contenido::Bytes(b) => b.clone(),
                Contenido::Adjunto { .. } => pendientes
                    .next()
                    .map(|d| base64_en_lineas(d))
                    .unwrap_or_default(),
            }
        };
        match &self.separador {
            None => self
                .partes
                .iter()
                .flat_map(|p| contenido(&p.contenido))
                .collect(),
            Some(s) => {
                let mut salida = Vec::new();
                for p in &self.partes {
                    salida.extend_from_slice(format!("--{s}\r\n").as_bytes());
                    salida.extend_from_slice(&p.cabecera);
                    salida.extend_from_slice(&contenido(&p.contenido));
                    salida.extend_from_slice(b"\r\n");
                }
                salida.extend_from_slice(format!("--{s}--\r\n").as_bytes());
                salida
            }
        }
    }

    /// El correo entero.
    pub fn bytes(&self, adjuntos: &[Vec<u8>]) -> Vec<u8> {
        let mut salida = self.cabecera.clone();
        salida.extend_from_slice(&self.cuerpo(adjuntos));
        salida
    }

    /// Documentos que hay que leer para [`Self::bytes`], en orden.
    pub fn documentos(&self) -> Vec<u64> {
        self.partes
            .iter()
            .filter_map(|p| match p.contenido {
                Contenido::Adjunto { documento_id, .. } => Some(documento_id),
                Contenido::Bytes(_) => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::mensajes::Adjunto;

    fn mensaje(adjuntos: Vec<Adjunto>) -> Mensaje {
        Mensaje {
            id: 7,
            message_id: "<abc@amason>".into(),
            uid_imap: Some(7),
            hilo: "<raiz@amason>".into(),
            saliente: false,
            de: Some(Persona {
                correo: "ana@amason.example".into(),
                nombre: Some("Ana Pérez".into()),
            }),
            para: vec![Persona {
                correo: "luis@amason.example".into(),
                nombre: Some("Luis".into()),
            }],
            cc: Vec::new(),
            asunto: "Revisión de envíos".into(),
            extracto: String::new(),
            cuerpo: Some("Hola, Luis:\n¿Revisas el albarán?\n.\nUn saludo".into()),
            momento: DateTime::from_timestamp(1_797_000_000, 0).expect("fecha"),
            carpeta: "entrada".into(),
            borrador: false,
            leido: false,
            destacado: false,
            adjuntos,
            envio_externo: None,
        }
    }

    #[test]
    fn base64_como_el_estandar() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        for n in [1u64, 2, 3, 56, 57, 58, 114, 1000] {
            let datos = vec![7u8; n as usize];
            assert_eq!(
                base64_en_lineas(&datos).len() as u64,
                tamano_base64(n),
                "{n}"
            );
        }
    }

    #[test]
    fn quoted_printable_con_lineas_cortas() {
        let qp = String::from_utf8(quoted_printable("año = 2026 \nfin")).expect("ascii");
        assert_eq!(qp, "a=C3=B1o =3D 2026=20\r\nfin\r\n");
        let largo = String::from_utf8(quoted_printable(&"é".repeat(60))).expect("ascii");
        assert!(largo.lines().all(|l| l.trim_end().len() <= 76), "{largo}");
    }

    #[test]
    fn correo_de_texto_lo_lee_mail_parser() {
        let r = rfc822(&mensaje(Vec::new()));
        assert!(!r.necesita_adjuntos());
        let bytes = r.bytes(&[]);
        assert_eq!(bytes.len() as u64, r.tamano());
        let leido = mail_parser::MessageParser::default()
            .parse(&bytes)
            .expect("correo válido");
        assert_eq!(leido.subject(), Some("Revisión de envíos"));
        assert_eq!(
            leido.from().and_then(|f| f.first()).and_then(|a| a.name()),
            Some("Ana Pérez")
        );
        assert_eq!(
            leido
                .body_text(0)
                .as_deref()
                .map(|t| t.replace("\r\n", "\n")),
            Some("Hola, Luis:\n¿Revisas el albarán?\n.\nUn saludo\n".into())
        );
        assert_eq!(leido.in_reply_to().as_text(), Some("raiz@amason"));
    }

    #[test]
    fn correo_con_adjuntos_y_tamano_exacto() {
        let contenido = vec![0xABu8; 1000];
        let r = rfc822(&mensaje(vec![Adjunto {
            documento_id: 3,
            nombre: "presupuesto año.pdf".into(),
            tipo_mime: "application/pdf".into(),
            tamano_bytes: 1000,
        }]));
        assert!(r.necesita_adjuntos());
        assert_eq!(r.documentos(), vec![3]);
        let bytes = r.bytes(std::slice::from_ref(&contenido));
        assert_eq!(bytes.len() as u64, r.tamano());
        let leido = mail_parser::MessageParser::default()
            .parse(&bytes)
            .expect("correo válido");
        let adjunto = leido.attachment(0).expect("adjunto");
        use mail_parser::MimeHeaders;
        assert_eq!(adjunto.attachment_name(), Some("presupuesto año.pdf"));
        assert_eq!(adjunto.contents(), &contenido[..]);
        assert!(leido.body_text(0).is_some_and(|t| t.contains("albarán")));
    }
}
