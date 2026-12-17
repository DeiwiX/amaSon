//! Dominio de terceros: reglas de las fichas de clientes y proveedores (PI-02, PI-97).
//!
//! Aquí no hay base de datos ni HTTP. Cada función comprueba un dato y lo devuelve en su forma
//! canónica, o un error de validación con el nombre del campo.

use nucleo::{ErrorNucleo, Resultado};

/// Clase de cliente (`terceros_cliente.tipo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoCliente {
    Particular,
    Empresa,
}

impl TipoCliente {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoCliente::Particular => "particular",
            TipoCliente::Empresa => "empresa",
        }
    }
}

/// Estado de una ficha: la baja admite un alta posterior (PI-98).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoFicha {
    Alta,
    Baja,
}

impl EstadoFicha {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoFicha::Alta => "alta",
            EstadoFicha::Baja => "baja",
        }
    }
}

const LETRAS_DNI: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";
const LETRAS_CONTROL_CIF: &[u8; 10] = b"JABCDEFGHI";

fn solo_digitos(t: &str) -> bool {
    !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit())
}

fn letra_de_dni(numero: u32) -> u8 {
    LETRAS_DNI[(numero % 23) as usize]
}

fn es_dni(t: &[u8]) -> bool {
    t.len() == 9
        && std::str::from_utf8(&t[..8])
            .ok()
            .filter(|n| solo_digitos(n))
            .and_then(|n| n.parse::<u32>().ok())
            .is_some_and(|n| letra_de_dni(n) == t[8])
}

fn es_nie(t: &[u8]) -> bool {
    let prefijo = match t.first() {
        Some(b'X') => b'0',
        Some(b'Y') => b'1',
        Some(b'Z') => b'2',
        _ => return false,
    };
    let mut como_dni = t.to_vec();
    como_dni[0] = prefijo;
    es_dni(&como_dni)
}

fn es_cif(t: &[u8]) -> bool {
    if t.len() != 9 || !b"ABCDEFGHJNPQRSUVW".contains(&t[0]) {
        return false;
    }
    let cifras = &t[1..8];
    if !cifras.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let suma: u32 = cifras
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let n = u32::from(c - b'0');
            // Las posiciones impares (1.ª, 3.ª...) se doblan y se suman sus cifras.
            if i % 2 == 0 {
                (n * 2) / 10 + (n * 2) % 10
            } else {
                n
            }
        })
        .sum();
    let control = ((10 - suma % 10) % 10) as usize;
    t[8] == b'0' + control as u8 || t[8] == LETRAS_CONTROL_CIF[control]
}

/// Comprueba un DNI, NIE o CIF, con su letra o dígito de control (PI-97). Lo devuelve en
/// mayúsculas y sin espacios ni guiones.
pub fn documento_fiscal(texto: &str) -> Resultado<String> {
    let limpio: String = texto
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '.')
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let b = limpio.as_bytes();
    if es_dni(b) || es_nie(b) || es_cif(b) {
        Ok(limpio)
    } else {
        Err(ErrorNucleo::validacion(
            "documento_fiscal",
            "debe ser un DNI, NIE o CIF válido, con su letra o dígito de control",
        ))
    }
}

/// Comprueba una dirección de correo y la devuelve en minúsculas.
pub fn email(texto: &str) -> Resultado<String> {
    let limpio = texto.trim().to_lowercase();
    let valido = limpio.len() <= 254
        && !limpio.chars().any(|c| c.is_whitespace() || c.is_control())
        && limpio.split_once('@').is_some_and(|(usuario, dominio)| {
            !usuario.is_empty()
                && !dominio.contains('@')
                && dominio.contains('.')
                && !dominio.starts_with('.')
                && !dominio.ends_with('.')
        });
    if valido {
        Ok(limpio)
    } else {
        Err(ErrorNucleo::validacion(
            "email",
            "debe ser una dirección de correo",
        ))
    }
}

/// Comprueba un teléfono: 9 dígitos, o prefijo internacional con `+` y de 8 a 15 dígitos (PI-97).
/// Lo devuelve sin espacios ni guiones.
pub fn telefono(texto: &str) -> Resultado<String> {
    let limpio: String = texto
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect();
    let valido = match limpio.strip_prefix('+') {
        Some(resto) => solo_digitos(resto) && (8..=15).contains(&resto.len()),
        None => solo_digitos(&limpio) && limpio.len() == 9,
    };
    if valido {
        Ok(limpio)
    } else {
        Err(ErrorNucleo::validacion(
            "telefono",
            "debe tener 9 dígitos, o prefijo internacional con +",
        ))
    }
}

/// Comprueba un texto obligatorio de una línea y lo devuelve sin espacios alrededor.
pub fn texto(campo: &str, valor: &str, maximo: usize) -> Resultado<String> {
    let limpio = valor.trim();
    if limpio.is_empty() || limpio.chars().count() > maximo || limpio.chars().any(char::is_control)
    {
        Err(ErrorNucleo::validacion(
            campo,
            format!("es obligatorio y admite hasta {maximo} caracteres"),
        ))
    } else {
        Ok(limpio.to_string())
    }
}

/// Dirección postal ya comprobada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Direccion {
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    /// Código ISO 3166-1 de dos letras.
    pub pais: String,
}

/// Comprueba una dirección: el código postal español tiene 5 dígitos (PI-97).
pub fn direccion(
    linea1: &str,
    linea2: Option<&str>,
    codigo_postal: &str,
    localidad: &str,
    provincia: &str,
    pais: Option<&str>,
) -> Resultado<Direccion> {
    let pais = pais.unwrap_or("ES").trim().to_ascii_uppercase();
    if pais.len() != 2 || !pais.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(ErrorNucleo::validacion(
            "pais",
            "debe ser un código de país de dos letras, por ejemplo ES",
        ));
    }
    let codigo_postal = codigo_postal.trim().to_string();
    let cp_valido = if pais == "ES" {
        codigo_postal.len() == 5 && solo_digitos(&codigo_postal)
    } else {
        (1..=10).contains(&codigo_postal.len())
            && codigo_postal
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '-')
    };
    if !cp_valido {
        return Err(ErrorNucleo::validacion(
            "codigo_postal",
            "en España tiene 5 dígitos",
        ));
    }
    let linea2 = match linea2.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Some(texto("linea2", t, 150)?),
        None => None,
    };
    Ok(Direccion {
        linea1: texto("linea1", linea1, 150)?,
        linea2,
        codigo_postal,
        localidad: texto("localidad", localidad, 100)?,
        provincia: texto("provincia", provincia, 100)?,
        pais,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    // T-TERC-A01 (PI-02).
    #[test]
    fn documentos_fiscales() {
        // Datos ficticios (RF-06): números de ejemplo con el control bien calculado.
        for bueno in [
            "12345678Z",
            "00000000t",
            "X1234567L",
            "y-1234567-x",
            "A58818501",
            "P2800000H",
        ] {
            assert!(documento_fiscal(bueno).is_ok(), "{bueno}");
        }
        assert_eq!(
            documento_fiscal(" 12.345.678-z ").ok().as_deref(),
            Some("12345678Z")
        );
        for malo in [
            "12345678A",
            "1234567Z",
            "X1234567A",
            "A58818502",
            "I1234567X",
            "",
            "ZZZZZZZZZ",
        ] {
            assert!(documento_fiscal(malo).is_err(), "{malo}");
        }
    }

    // T-TERC-A02.
    #[test]
    fn correos_y_telefonos() {
        assert_eq!(
            email(" Ana@Ejemplo.Example ").ok().as_deref(),
            Some("ana@ejemplo.example")
        );
        for malo in [
            "ana",
            "ana@",
            "@x.example",
            "a b@x.example",
            "a@b",
            "a@b@c.example",
            "a@.example",
        ] {
            assert!(email(malo).is_err(), "{malo}");
        }
        assert_eq!(telefono("600 123 456").ok().as_deref(), Some("600123456"));
        assert_eq!(
            telefono("+34 600-123-456").ok().as_deref(),
            Some("+34600123456")
        );
        for malo in ["12345", "6001234567", "+34", "600a23456", ""] {
            assert!(telefono(malo).is_err(), "{malo}");
        }
    }

    // T-TERC-A02 (código postal).
    #[test]
    fn direcciones() {
        let d = direccion(
            " Calle Falsa 1 ",
            Some("  "),
            "28001",
            "Madrid",
            "Madrid",
            None,
        )
        .expect("válida");
        assert_eq!(
            (d.linea1.as_str(), d.linea2, d.pais.as_str()),
            ("Calle Falsa 1", None, "ES")
        );
        assert!(direccion("Calle 1", None, "2800", "Madrid", "Madrid", None).is_err());
        assert!(
            direccion(
                "Calle 1",
                None,
                "SW1A 1AA",
                "Londres",
                "Londres",
                Some("gb")
            )
            .is_ok()
        );
        assert!(direccion("", None, "28001", "Madrid", "Madrid", None).is_err());
        assert!(direccion("Calle 1", None, "28001", "Madrid", "Madrid", Some("España")).is_err());
    }
}
