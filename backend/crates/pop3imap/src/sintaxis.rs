//! Sintaxis de IMAP (RFC 3501, §9): órdenes, conjuntos de números y textos de las respuestas.

/// Marca que sustituye a un literal `{n}` en la línea de orden (el byte 0 no puede ir en una
/// orden IMAP).
pub(crate) const MARCA_LITERAL: u8 = 0;

/// Un valor de una orden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Valor {
    /// Átomo, número o `NIL`, tal cual (`BODY.PEEK[HEADER]<0.100>`, `\Seen`, `1:*`).
    Atomo(String),
    /// Texto entre comillas o literal.
    Texto(Vec<u8>),
    Lista(Vec<Valor>),
}

impl Valor {
    /// Texto de un átomo o de un texto (no de una lista).
    pub(crate) fn texto(&self) -> Option<String> {
        match self {
            Valor::Atomo(a) => Some(a.clone()),
            Valor::Texto(t) => Some(String::from_utf8_lossy(t).into_owned()),
            Valor::Lista(_) => None,
        }
    }

    pub(crate) fn atomo_mayus(&self) -> Option<String> {
        match self {
            Valor::Atomo(a) => Some(a.to_ascii_uppercase()),
            _ => None,
        }
    }
}

/// Separa una orden en valores. `literales` son, en orden, los que sustituyen a cada
/// [`MARCA_LITERAL`]. `None` si la sintaxis no es válida.
pub(crate) fn valores(
    linea: &[u8],
    literales: &mut impl Iterator<Item = Vec<u8>>,
) -> Option<Vec<Valor>> {
    let mut pos = 0;
    let lista = lista_hasta(linea, &mut pos, literales, false)?;
    Some(lista)
}

fn lista_hasta(
    linea: &[u8],
    pos: &mut usize,
    literales: &mut impl Iterator<Item = Vec<u8>>,
    cierra: bool,
) -> Option<Vec<Valor>> {
    let mut lista = Vec::new();
    loop {
        while linea.get(*pos) == Some(&b' ') {
            *pos += 1;
        }
        match linea.get(*pos) {
            None => return (!cierra).then_some(lista),
            Some(b')') => {
                *pos += 1;
                return cierra.then_some(lista);
            }
            Some(b'(') => {
                *pos += 1;
                lista.push(Valor::Lista(lista_hasta(linea, pos, literales, true)?));
            }
            Some(b'"') => {
                *pos += 1;
                let mut texto = Vec::new();
                loop {
                    match linea.get(*pos)? {
                        b'"' => {
                            *pos += 1;
                            break;
                        }
                        b'\\' => {
                            texto.push(*linea.get(*pos + 1)?);
                            *pos += 2;
                        }
                        b => {
                            texto.push(*b);
                            *pos += 1;
                        }
                    }
                }
                lista.push(Valor::Texto(texto));
            }
            Some(&MARCA_LITERAL) => {
                *pos += 1;
                lista.push(Valor::Texto(literales.next()?));
            }
            Some(_) => {
                let inicio = *pos;
                let mut corchetes = 0;
                while let Some(&b) = linea.get(*pos) {
                    match b {
                        b'[' => corchetes += 1,
                        b']' => corchetes -= 1,
                        b' ' | b'(' | b')' if corchetes == 0 => break,
                        MARCA_LITERAL | b'"' if corchetes == 0 => return None,
                        _ => {}
                    }
                    *pos += 1;
                }
                if corchetes != 0 {
                    return None;
                }
                lista.push(Valor::Atomo(
                    String::from_utf8_lossy(&linea[inicio..*pos]).into_owned(),
                ));
            }
        }
    }
}

/// Literal al final de una línea: `{n}` (hay que pedirlo con `+`) o `{n+}` (llega sin pedirlo).
pub(crate) fn literal_al_final(linea: &[u8]) -> Option<(usize, bool, usize)> {
    let sin_llave = linea.strip_suffix(b"}")?;
    let abre = sin_llave.iter().rposition(|b| *b == b'{')?;
    let numero = &sin_llave[abre + 1..];
    let (numero, sin_esperar) = match numero.strip_suffix(b"+") {
        Some(n) => (n, true),
        None => (numero, false),
    };
    if numero.is_empty() || !numero.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let n = std::str::from_utf8(numero).ok()?.parse().ok()?;
    Some((n, sin_esperar, abre))
}

/// Conjunto de números (`1:3,7,10:*`) ya resuelto contra el mayor que existe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Conjunto(Vec<(u32, u32)>);

impl Conjunto {
    /// `*` vale `mayor`. `None` si no es válido.
    pub(crate) fn leer(texto: &str, mayor: u32) -> Option<Self> {
        let numero = |t: &str| -> Option<u32> {
            if t == "*" {
                Some(mayor)
            } else {
                t.parse().ok().filter(|n| *n > 0)
            }
        };
        let mut rangos = Vec::new();
        for trozo in texto.split(',') {
            let (a, b) = match trozo.split_once(':') {
                Some((a, b)) => (numero(a)?, numero(b)?),
                None => {
                    let n = numero(trozo)?;
                    (n, n)
                }
            };
            rangos.push((a.min(b), a.max(b)));
        }
        Some(Self(rangos))
    }

    /// El mayor número del conjunto.
    pub(crate) fn maximo(&self) -> u32 {
        self.0.iter().map(|(_, b)| *b).max().unwrap_or(0)
    }

    pub(crate) fn contiene(&self, n: u32) -> bool {
        self.0.iter().any(|(a, b)| (*a..=*b).contains(&n))
    }
}

/// Un texto de respuesta: entre comillas si se puede y como literal si no.
pub(crate) fn texto(t: &str) -> String {
    let sencillo = t.len() < 1000 && t.bytes().all(|b| (0x20..0x7f).contains(&b));
    if sencillo {
        format!("\"{}\"", t.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        format!("{{{}}}\r\n{t}", t.len())
    }
}

/// Como [`texto`], o `NIL`.
pub(crate) fn texto_o_nil(t: Option<&str>) -> String {
    t.map_or_else(|| "NIL".to_string(), texto)
}

/// Texto de una respuesta sin tildes ni eñes: POP3 e IMAP4rev1 solo admiten ASCII en los
/// textos de sus respuestas (RFC 1939, RFC 3501 §9 TEXT-CHAR). Los datos del correo no pasan
/// por aquí: van codificados ([`correo::formato`]) o como literales.
pub(crate) fn ascii(texto: &str) -> String {
    texto
        .chars()
        .filter_map(|c| {
            Some(match c {
                'á' | 'à' | 'ä' => 'a',
                'é' | 'è' | 'ë' => 'e',
                'í' | 'ì' | 'ï' => 'i',
                'ó' | 'ò' | 'ö' => 'o',
                'ú' | 'ù' | 'ü' => 'u',
                'Á' => 'A',
                'É' => 'E',
                'Í' => 'I',
                'Ó' => 'O',
                'Ú' | 'Ü' => 'U',
                'ñ' => 'n',
                'Ñ' => 'N',
                '¿' | '¡' => return None,
                // Los saltos de línea de la propia respuesta se quedan.
                c if c.is_ascii() && (!c.is_ascii_control() || c == '\r' || c == '\n') => c,
                _ => '?',
            })
        })
        .collect()
}

/// Decodifica `base64` (AUTHENTICATE PLAIN). `None` si no es válido.
/// Valor de la primera cabecera `nombre` de un correo en formato estándar, con las líneas de
/// continuación unidas. `None` si no la tiene.
pub(crate) fn cabecera(correo: &[u8], nombre: &str) -> Option<String> {
    let mut valor: Option<String> = None;
    for linea in correo.split(|b| *b == b'\n') {
        let linea = linea.strip_suffix(b"\r").unwrap_or(linea);
        if linea.is_empty() {
            break;
        }
        let texto = String::from_utf8_lossy(linea);
        if texto.starts_with([' ', '\t']) {
            if let Some(v) = valor.as_mut() {
                v.push(' ');
                v.push_str(texto.trim());
            }
            continue;
        }
        if valor.is_some() {
            break;
        }
        if let Some((k, v)) = texto.split_once(':')
            && k.trim().eq_ignore_ascii_case(nombre)
        {
            valor = Some(v.trim().to_string());
        }
    }
    valor.map(|v| v.trim().to_string())
}

pub(crate) fn de_base64(texto: &str) -> Option<Vec<u8>> {
    let valor = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let limpio: Vec<u8> = texto.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if limpio.len() % 4 != 0 {
        return None;
    }
    let mut salida = Vec::with_capacity(limpio.len() / 4 * 3);
    for trozo in limpio.chunks(4) {
        let relleno = trozo.iter().rev().take_while(|b| **b == b'=').count();
        if relleno > 2 {
            return None;
        }
        let mut n = 0u32;
        for (i, b) in trozo.iter().enumerate() {
            let v = if i >= 4 - relleno { 0 } else { valor(*b)? };
            n = (n << 6) | v;
        }
        let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        salida.extend_from_slice(&bytes[..3 - relleno]);
    }
    Some(salida)
}

/// Compara un nombre de carpeta con un patrón de `LIST` (`*` cualquier cosa, `%` cualquier cosa
/// salvo el separador).
pub(crate) fn encaja(patron: &str, nombre: &str) -> bool {
    fn paso(p: &[char], n: &[char]) -> bool {
        match p.first() {
            None => n.is_empty(),
            Some('*') => (0..=n.len()).any(|i| paso(&p[1..], &n[i..])),
            Some('%') => (0..=n.len())
                .take_while(|i| *i == 0 || n[*i - 1] != '/')
                .any(|i| paso(&p[1..], &n[i..])),
            Some(c) => {
                n.first().is_some_and(|m| m.eq_ignore_ascii_case(c)) && paso(&p[1..], &n[1..])
            }
        }
    }
    let p: Vec<char> = patron.chars().collect();
    let n: Vec<char> = nombre.chars().collect();
    paso(&p, &n)
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn lee_una_cabecera_con_continuacion() {
        let correo =
            b"Subject: hola\r\nMessage-ID:\r\n <a@b.example>\r\nTo: x\r\n\r\nMessage-ID: <c@d>\r\n";
        assert_eq!(
            super::cabecera(correo, "message-id").as_deref(),
            Some("<a@b.example>")
        );
        assert_eq!(super::cabecera(correo, "Cc"), None);
    }

    use super::*;

    fn atomo(t: &str) -> Valor {
        Valor::Atomo(t.into())
    }

    #[test]
    fn separa_ordenes_con_listas_secciones_y_literales() {
        let linea = b"a1 UID FETCH 1:* (FLAGS BODY.PEEK[HEADER.FIELDS (FROM TO)]<0.200>)";
        let v = valores(linea, &mut std::iter::empty()).expect("válida");
        assert_eq!(
            v,
            vec![
                atomo("a1"),
                atomo("UID"),
                atomo("FETCH"),
                atomo("1:*"),
                Valor::Lista(vec![
                    atomo("FLAGS"),
                    atomo("BODY.PEEK[HEADER.FIELDS (FROM TO)]<0.200>")
                ]),
            ]
        );
        let linea = [
            b"a2 LOGIN \"ana@amason.example\" ".as_slice(),
            &[MARCA_LITERAL],
        ]
        .concat();
        let v = valores(&linea, &mut vec![b"cla\"ve".to_vec()].into_iter()).expect("válida");
        assert_eq!(v[2], Valor::Texto(b"ana@amason.example".to_vec()));
        assert_eq!(v[3], Valor::Texto(b"cla\"ve".to_vec()));
        assert!(valores(b"a3 FETCH (FLAGS", &mut std::iter::empty()).is_none());
    }

    #[test]
    fn literales_y_conjuntos() {
        assert_eq!(literal_al_final(b"a LOGIN {5}"), Some((5, false, 8)));
        assert_eq!(literal_al_final(b"a LOGIN {12+}"), Some((12, true, 8)));
        assert_eq!(literal_al_final(b"a LOGIN {x}"), None);
        let c = Conjunto::leer("1:3,7,10:*", 12).expect("válido");
        assert!(c.contiene(2) && c.contiene(7) && c.contiene(12));
        assert!(!c.contiene(5) && !c.contiene(13));
        // «n:*» con n mayor que el último incluye el último (RFC 3501, §6.4.8).
        assert!(Conjunto::leer("20:*", 12).expect("válido").contiene(12));
        assert!(Conjunto::leer("0", 12).is_none());
    }

    #[test]
    fn textos_base64_y_patrones() {
        assert_eq!(texto("Hola \"Ana\""), "\"Hola \\\"Ana\\\"\"");
        assert_eq!(texto("año"), "{4}\r\naño");
        assert_eq!(
            de_base64("AGFuYQBjbGF2ZQ=="),
            Some(b"\0ana\0clave".to_vec())
        );
        assert_eq!(de_base64("Zg=="), Some(b"f".to_vec()));
        assert_eq!(de_base64("!!!"), None);
        assert!(encaja("*", "Enviados"));
        assert!(encaja("INBOX", "inbox"));
        assert!(encaja("%", "Papelera"));
        assert!(!encaja("E%", "Papelera"));
        assert_eq!(
            ascii("¿Sesión de amaSón? Contraseña"),
            "Sesion de amaSon? Contrasena"
        );
    }
}
