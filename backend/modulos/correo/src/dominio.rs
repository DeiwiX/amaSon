//! Dominio de «Correo corporativo»: tipos y reglas de negocio puras.
//!
//! Aquí no hay base de datos ni HTTP, para que las reglas se prueben con pruebas unitarias
//! rápidas. Los errores se devuelven como `nucleo::ErrorNucleo`.

use nucleo::{ErrorNucleo, Resultado};

/// Longitud máxima del asunto.
pub const MAXIMO_ASUNTO: usize = 255;
/// Longitud máxima del texto de un correo.
pub const MAXIMO_CUERPO: usize = 100_000;
/// Destinatarios que admite un correo, entre «para» y «cc».
pub const MAXIMO_DESTINATARIOS: usize = 50;
/// Caracteres del texto que se muestran en los listados.
pub const LARGO_EXTRACTO: usize = 140;

/// Carpetas de un buzón (PI-88).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Carpeta {
    Entrada,
    Enviados,
    Borradores,
    /// Correo externo que el filtro considera spam (RF-99).
    Spam,
    /// Correo quitado de la bandeja de entrada o de enviados sin borrarlo (RF-93, validado el 16 dic 2026).
    Archivo,
    Papelera,
}

impl Carpeta {
    /// Todas las carpetas, en el orden en que se muestran.
    pub const TODAS: [Carpeta; 6] = [
        Carpeta::Entrada,
        Carpeta::Enviados,
        Carpeta::Borradores,
        Carpeta::Archivo,
        Carpeta::Spam,
        Carpeta::Papelera,
    ];

    /// Valor de la columna `carpeta`.
    pub fn como_texto(self) -> &'static str {
        match self {
            Carpeta::Entrada => "entrada",
            Carpeta::Enviados => "enviados",
            Carpeta::Borradores => "borradores",
            Carpeta::Spam => "spam",
            Carpeta::Archivo => "archivo",
            Carpeta::Papelera => "papelera",
        }
    }

    /// Carpeta a partir del valor de la columna.
    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODAS.into_iter().find(|c| c.como_texto() == texto)
    }
}

/// Normaliza una dirección de correo: sin espacios alrededor y en minúsculas.
///
/// Solo comprueba la forma (`alguien@dominio`); si existe o no lo decide el servicio.
pub fn direccion(campo: &'static str, texto: &str) -> Resultado<String> {
    let d = texto.trim().to_lowercase();
    let valida = d.len() <= 254
        && !d.chars().any(|c| c.is_whitespace() || c.is_control())
        && matches!(d.split_once('@'), Some((usuario, dominio))
            if !usuario.is_empty() && !dominio.is_empty() && !dominio.contains('@'));
    if valida {
        Ok(d)
    } else {
        Err(ErrorNucleo::validacion(
            campo,
            format!("«{}» no es una dirección de correo", texto.trim()),
        ))
    }
}

/// Asunto de un correo: puede ir vacío.
pub fn asunto(texto: &str) -> Resultado<String> {
    let a = texto.trim();
    if a.chars().count() > MAXIMO_ASUNTO || a.chars().any(|c| c.is_control()) {
        return Err(ErrorNucleo::validacion(
            "asunto",
            format!("admite hasta {MAXIMO_ASUNTO} caracteres en una sola línea"),
        ));
    }
    Ok(a.to_string())
}

/// Identificador estándar de un correo que llega de fuera (`Message-ID`, `In-Reply-To`), con
/// los ángulos: `<algo@dominio>`. `None` si no tiene esa forma o no cabe en la columna.
pub fn message_id(texto: &str) -> Option<String> {
    let t = texto.trim();
    let t = t.strip_prefix('<').unwrap_or(t);
    let t = t.strip_suffix('>').unwrap_or(t);
    let valido = !t.is_empty()
        && t.len() <= 250
        && t.contains('@')
        && !t
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '<' || c == '>');
    valido.then(|| format!("<{t}>"))
}

/// Texto de un correo: obligatorio.
pub fn cuerpo(texto: &str) -> Resultado<String> {
    let c = texto.trim_end();
    if c.trim().is_empty() {
        return Err(ErrorNucleo::validacion("cuerpo", "escribe el mensaje"));
    }
    if c.chars().count() > MAXIMO_CUERPO {
        return Err(ErrorNucleo::validacion(
            "cuerpo",
            format!("admite hasta {MAXIMO_CUERPO} caracteres"),
        ));
    }
    Ok(c.to_string())
}

/// Comienzo del texto en una sola línea, para los listados.
pub fn extracto(cuerpo: &str) -> String {
    let mut limpio = String::new();
    for palabra in cuerpo.split_whitespace() {
        if !limpio.is_empty() {
            limpio.push(' ');
        }
        limpio.push_str(palabra);
        if limpio.chars().count() >= LARGO_EXTRACTO {
            break;
        }
    }
    if limpio.chars().count() > LARGO_EXTRACTO {
        limpio = limpio.chars().take(LARGO_EXTRACTO).collect::<String>() + "…";
    }
    limpio
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn direcciones() {
        assert_eq!(
            direccion("para", " Ana.Prueba@Amason.example ")
                .ok()
                .as_deref(),
            Some("ana.prueba@amason.example")
        );
        for mala in ["", "sin-arroba", "@dominio", "ana@", "a b@c.d", "a@b@c"] {
            assert!(direccion("para", mala).is_err(), "{mala}");
        }
    }

    #[test]
    fn asunto_y_cuerpo() {
        assert_eq!(asunto("  Hola  ").ok().as_deref(), Some("Hola"));
        assert_eq!(asunto("").ok().as_deref(), Some(""));
        assert!(asunto(&"x".repeat(MAXIMO_ASUNTO + 1)).is_err());
        assert!(asunto("dos\nlíneas").is_err());
        assert!(cuerpo("  \n ").is_err());
        assert_eq!(cuerpo("Hola.\n\n").ok().as_deref(), Some("Hola."));
        assert!(cuerpo(&"x".repeat(MAXIMO_CUERPO + 1)).is_err());
    }

    #[test]
    fn identificadores_de_correo() {
        assert_eq!(
            message_id(" <abc.1@correo.example> ").as_deref(),
            Some("<abc.1@correo.example>")
        );
        assert_eq!(message_id("abc@x").as_deref(), Some("<abc@x>"));
        for malo in ["", "<>", "sin-arroba", "<a b@c>", "<a@b><c@d>"] {
            assert_eq!(message_id(malo), None, "{malo}");
        }
        assert_eq!(message_id(&format!("<{}@x>", "a".repeat(300))), None);
    }

    #[test]
    fn carpetas_ida_y_vuelta() {
        for c in Carpeta::TODAS {
            assert_eq!(Carpeta::desde_texto(c.como_texto()), Some(c));
        }
        assert_eq!(Carpeta::desde_texto("otra"), None);
    }

    #[test]
    fn extractos() {
        assert_eq!(extracto("Hola,\n\n  ¿qué tal?"), "Hola, ¿qué tal?");
        let largo = extracto(&"palabra ".repeat(100));
        assert_eq!(largo.chars().count(), LARGO_EXTRACTO + 1);
        assert!(largo.ends_with('…'));
    }
}
