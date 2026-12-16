//! Correo con el exterior a través de una sola cuenta real (RF-95, RF-96, RNF-17).
//!
//! Las direcciones corporativas de los trabajadores (su nombre de acceso, por ejemplo
//! `ana@amason.example`) no existen en Internet. Para que el correo de fuera llegue de verdad sin
//! tener un dominio propio, amaSón usa una sola cuenta real (`AMASON_CORREO_CUENTA`, por ejemplo
//! una de Gmail) y le da a cada buzón una dirección pública con el «+» que admiten Gmail y la
//! mayoría de proveedores:
//!
//! - `ana@amason.example` → `amason.erp+ana@gmail.com`;
//! - un buzón de departamento `ventas@amason.example` → `amason.erp+ventas@gmail.com`;
//! - lo que llega a `amason.erp@gmail.com` sin «+» va al buzón general
//!   (`AMASON_CORREO_GENERAL`), si se ha configurado.
//!
//! Al salir, el correo va «De:» la cuenta real con el nombre del trabajador (el proveedor no deja
//! poner otra dirección) y «Responder a:» su dirección pública, así que las respuestas vuelven a
//! su buzón. Al entrar, la etiqueta tras el «+» dice a qué buzón va; luego se aplican las mismas
//! reglas que siempre (RN-19, RN-20, RF-98).
//!
//! Lo pidió el usuario el 15 dic 2026 («que lleguen los externos, funcionamiento real») y el
//! Product Owner decidió el 16 dic 2026 mantenerlo: el correo debe poder hablar con el exterior
//! (PI-86, RNF-18). Sin `AMASON_CORREO_CUENTA` todo funciona como antes. Con un dominio propio que entregue todo su correo en una cuenta (buzón comodín)
//! no hace falta: basta con que los nombres de acceso sean de ese dominio.

use nucleo::{ErrorNucleo, Resultado};

use crate::dominio;

/// La cuenta real por la que entra y sale el correo de fuera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuentaPublica {
    /// Dirección completa, en minúsculas.
    cuenta: String,
    usuario: String,
    servidor: String,
    /// Dirección interna a la que va lo que llega a la cuenta sin etiqueta.
    general: Option<String>,
}

/// A qué buzón va un correo que llega a la cuenta pública.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DestinoPublico {
    /// Al buzón cuya dirección interna empieza por esta etiqueta (`etiqueta@…`).
    Etiqueta(String),
    /// A la cuenta sin etiqueta: al buzón general, si lo hay.
    General(Option<String>),
}

/// Proveedores que no distinguen los puntos del nombre de usuario.
const SIN_PUNTOS: [&str; 2] = ["gmail.com", "googlemail.com"];

impl CuentaPublica {
    /// `cuenta` es la dirección real; `general`, la dirección interna (de un trabajador o de un
    /// buzón de departamento) que recibe lo que llega sin etiqueta.
    pub fn new(cuenta: &str, general: Option<&str>) -> Resultado<Self> {
        let cuenta = dominio::direccion("AMASON_CORREO_CUENTA", cuenta)?;
        let (usuario, servidor) = cuenta.split_once('@').expect("dirección validada");
        if usuario.contains('+') {
            return Err(ErrorNucleo::validacion(
                "AMASON_CORREO_CUENTA",
                "pon la dirección de la cuenta sin «+»",
            ));
        }
        let general = general
            .map(|g| dominio::direccion("AMASON_CORREO_GENERAL", g))
            .transpose()?;
        Ok(Self {
            usuario: usuario.to_string(),
            servidor: servidor.to_string(),
            cuenta,
            general,
        })
    }

    /// La dirección real de la cuenta.
    pub fn cuenta(&self) -> &str {
        &self.cuenta
    }

    /// Dirección pública de un buzón a partir de su dirección interna.
    pub fn direccion_de(&self, interna: &str) -> String {
        format!("{}+{}@{}", self.usuario, etiqueta(interna), self.servidor)
    }

    /// Si `recibida` es de la cuenta pública, a qué buzón va. `None` si es otra dirección.
    pub fn destino(&self, recibida: &str) -> Option<DestinoPublico> {
        let (usuario, servidor) = recibida.split_once('@')?;
        if !servidor.eq_ignore_ascii_case(&self.servidor) {
            return None;
        }
        let (base, marca) = match usuario.split_once('+') {
            Some((b, m)) => (b, Some(m)),
            None => (usuario, None),
        };
        let igual = if SIN_PUNTOS.contains(&self.servidor.as_str()) {
            base.replace('.', "")
                .eq_ignore_ascii_case(&self.usuario.replace('.', ""))
        } else {
            base.eq_ignore_ascii_case(&self.usuario)
        };
        if !igual {
            return None;
        }
        Some(match marca.map(str::to_ascii_lowercase) {
            Some(m) if !m.is_empty() => DestinoPublico::Etiqueta(m),
            _ => DestinoPublico::General(self.general.clone()),
        })
    }
}

/// Etiqueta de una dirección interna: lo que va antes de la arroba, en minúsculas, con solo
/// letras, cifras, `.`, `_` y `-` (lo demás se cambia por `-`).
pub fn etiqueta(interna: &str) -> String {
    let usuario = interna.split_once('@').map_or(interna, |(u, _)| u);
    usuario
        .chars()
        .map(|c| {
            let c = c.to_ascii_lowercase();
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '-'
            }
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn gmail() -> CuentaPublica {
        CuentaPublica::new(
            "Amason.ERP@gmail.com",
            Some("administracion@amason.example"),
        )
        .expect("válida")
    }

    #[test]
    fn da_a_cada_buzon_su_direccion_publica() {
        let c = gmail();
        assert_eq!(c.cuenta(), "amason.erp@gmail.com");
        assert_eq!(
            c.direccion_de("Ana.Garcia@amason.example"),
            "amason.erp+ana.garcia@gmail.com"
        );
        assert_eq!(
            c.direccion_de("josé@amason.example"),
            "amason.erp+jos-@gmail.com"
        );
    }

    #[test]
    fn reconoce_a_que_buzon_va_lo_que_llega() {
        let c = gmail();
        assert_eq!(
            c.destino("amason.erp+ana.garcia@gmail.com"),
            Some(DestinoPublico::Etiqueta("ana.garcia".into()))
        );
        // Gmail no distingue los puntos ni las mayúsculas.
        assert_eq!(
            c.destino("AmasonERP+Ventas@Gmail.com"),
            Some(DestinoPublico::Etiqueta("ventas".into()))
        );
        assert_eq!(
            c.destino("amason.erp@gmail.com"),
            Some(DestinoPublico::General(Some(
                "administracion@amason.example".into()
            )))
        );
        assert_eq!(c.destino("otro@gmail.com"), None);
        assert_eq!(c.destino("amason.erp@outlook.com"), None);
    }

    #[test]
    fn fuera_de_gmail_los_puntos_cuentan() {
        let c = CuentaPublica::new("amason.erp@correo.example", None).expect("válida");
        assert_eq!(c.destino("amasonerp+ana@correo.example"), None);
        assert_eq!(
            c.destino("amason.erp@correo.example"),
            Some(DestinoPublico::General(None))
        );
    }

    #[test]
    fn rechaza_una_cuenta_con_mas() {
        assert!(CuentaPublica::new("amason+x@gmail.com", None).is_err());
        assert!(CuentaPublica::new("no es correo", None).is_err());
    }
}
