//! Dominio de «Gestión documental»: tipos y reglas de negocio puras.
//!
//! Aquí no hay base de datos ni HTTP, para que las reglas se prueben con pruebas unitarias
//! rápidas. Los errores se devuelven como `nucleo::ErrorNucleo`.

use chrono::{DateTime, Duration, Utc};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};

/// Longitud máxima del nombre de una carpeta (columna `docs_carpeta.nombre`).
pub const MAXIMO_NOMBRE_CARPETA: usize = 150;
/// Longitud máxima del nombre de un documento (columna `docs_documento.nombre`).
pub const MAXIMO_NOMBRE_DOCUMENTO: usize = 255;
/// Longitud máxima de la nota de una versión.
pub const MAXIMO_COMENTARIO: usize = 500;
/// Propiedades libres que admite un documento (PI-91).
pub const MAXIMO_PROPIEDADES: usize = 30;
/// Tipo de contenido cuando no se sabe cuál es (PI-96: se admiten todos los formatos).
pub const TIPO_DESCONOCIDO: &str = "application/octet-stream";
/// Días de papelera si el parámetro `docs.papelera_dias` falta o no es válido (PI-93).
pub const PAPELERA_DIAS_POR_DEFECTO: i64 = 7;

/// Estado de una carpeta o de un documento: activo o en la papelera (PI-93).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Activo,
    Papelera,
}

/// Nombre de carpeta o de documento: sin espacios sobrantes, sin barras ni caracteres de
/// control, y sin ser `.` ni `..`, para que se pueda guardar con ese nombre en cualquier equipo.
/// Nombres que Windows reserva para dispositivos, con o sin extensión (`CON`, `con.txt`,
/// `LPT1.pdf`): no se pueden guardar en un equipo Windows (QA-54).
pub fn es_nombre_reservado(nombre: &str) -> bool {
    let base = nombre
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4
            && (base.starts_with("COM") || base.starts_with("LPT"))
            && base.as_bytes()[3].is_ascii_digit()
            && base.as_bytes()[3] != b'0')
}

/// Si el nombre está reservado en Windows, le antepone un guion bajo (`CON.txt` → `_CON.txt`).
/// Para los ficheros que llegan de otros módulos (adjuntos de correo de fuera, por ejemplo),
/// que no deben perderse por su nombre (RNF-08).
pub fn nombre_sin_reservar(nombre: &str) -> String {
    if es_nombre_reservado(nombre) {
        format!("_{nombre}")
    } else {
        nombre.to_string()
    }
}

fn nombre(campo: &'static str, texto: &str, maximo: usize) -> Resultado<String> {
    // Solo se recortan espacios: un tabulador o un salto de línea en los extremos se rechaza
    // como en el resto del nombre (QA-56).
    let t = texto.trim_matches(' ');
    if t.is_empty() {
        return Err(ErrorNucleo::validacion(campo, "no puede estar vacío"));
    }
    if t.chars().count() > maximo {
        return Err(ErrorNucleo::validacion(
            campo,
            format!("admite hasta {maximo} caracteres"),
        ));
    }
    if t == "." || t == ".." {
        return Err(ErrorNucleo::validacion(campo, "no es un nombre válido"));
    }
    if t.chars().any(|c| c.is_control() || c == '/' || c == '\\') {
        return Err(ErrorNucleo::validacion(
            campo,
            "no puede llevar barras ni caracteres de control",
        ));
    }
    if es_nombre_reservado(t) {
        return Err(ErrorNucleo::validacion(
            campo,
            "es un nombre reservado de Windows (CON, PRN, AUX, NUL, COM1…, LPT1…)",
        ));
    }
    Ok(t.to_string())
}

/// Nombre de una carpeta.
pub fn nombre_carpeta(texto: &str) -> Resultado<String> {
    nombre("nombre", texto, MAXIMO_NOMBRE_CARPETA)
}

/// Nombre visible de un documento, normalmente el del fichero con su extensión.
pub fn nombre_documento(texto: &str) -> Resultado<String> {
    nombre("nombre", texto, MAXIMO_NOMBRE_DOCUMENTO)
}

/// Tipo de contenido (`tipo/subtipo`), en minúsculas y sin parámetros (`; charset=…`).
/// Vacío o ausente: [`TIPO_DESCONOCIDO`]. Se admiten todos los formatos (PI-96).
pub fn tipo_mime(texto: Option<&str>) -> Resultado<String> {
    let t = texto
        .and_then(|t| t.split(';').next())
        .map(str::trim)
        .unwrap_or("");
    if t.is_empty() {
        return Ok(TIPO_DESCONOCIDO.to_string());
    }
    let valido = t.len() <= 127
        && matches!(t.split_once('/'), Some((a, b)) if !a.is_empty() && !b.is_empty() && !b.contains('/'))
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '+' | '.' | '_'));
    if valido {
        Ok(t.to_ascii_lowercase())
    } else {
        Err(ErrorNucleo::validacion(
            "tipo_mime",
            "debe tener la forma tipo/subtipo, por ejemplo application/pdf",
        ))
    }
}

/// Nota opcional de una versión: vacía equivale a ninguna.
pub fn comentario(texto: Option<&str>) -> Resultado<Option<String>> {
    match texto.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.chars().count() > MAXIMO_COMENTARIO => Err(ErrorNucleo::validacion(
            "comentario",
            format!("admite hasta {MAXIMO_COMENTARIO} caracteres"),
        )),
        Some(t) => Ok(Some(t.to_string())),
    }
}

/// Clave en minúsculas ASCII, dígitos y guion bajo, empezando por letra.
fn clave_ascii(t: &str, maximo: usize) -> bool {
    !t.is_empty()
        && t.len() <= maximo
        && t.starts_with(|c: char| c.is_ascii_lowercase())
        && t.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Tipo de registro de negocio al que se vincula un documento: el nombre de su tabla
/// (`terceros_cliente`, `pedidos_pedido`…). `docs` no comprueba que el registro exista: no lee
/// tablas de otros módulos (ADR-0004).
pub fn entidad(texto: &str) -> Resultado<String> {
    let t = texto.trim();
    if clave_ascii(t, 64) && t.contains('_') {
        Ok(t.to_string())
    } else {
        Err(ErrorNucleo::validacion(
            "entidad",
            "debe ser el nombre de la tabla del registro, como terceros_cliente",
        ))
    }
}

/// Nombre de una propiedad libre (PI-91), para guardarla y para buscar por ella.
pub fn clave_propiedad(texto: &str) -> Resultado<String> {
    let t = texto.trim();
    if clave_ascii(t, 64) {
        Ok(t.to_string())
    } else {
        Err(ErrorNucleo::validacion(
            "propiedad",
            "el nombre de una propiedad va en minúsculas, sin tildes ni espacios (por ejemplo, anio_fiscal)",
        ))
    }
}

/// Propiedades libres de un documento (PI-91): un objeto JSON plano cuyos valores son texto,
/// número o verdadero/falso. Un objeto vacío o `null` equivale a ninguna.
pub fn propiedades(valor: &Value) -> Resultado<Option<Value>> {
    let objeto = match valor {
        Value::Null => return Ok(None),
        Value::Object(o) => o,
        _ => {
            return Err(ErrorNucleo::validacion(
                "propiedades",
                "debe ser un objeto con pares nombre: valor",
            ));
        }
    };
    if objeto.is_empty() {
        return Ok(None);
    }
    if objeto.len() > MAXIMO_PROPIEDADES {
        return Err(ErrorNucleo::validacion(
            "propiedades",
            format!("admite hasta {MAXIMO_PROPIEDADES} propiedades"),
        ));
    }
    let mut limpio = Map::new();
    for (clave, v) in objeto {
        let clave = clave_propiedad(clave)?;
        match v {
            Value::String(s) if s.chars().count() <= 255 => {
                limpio.insert(clave, Value::String(s.trim().to_string()));
            }
            Value::Number(_) | Value::Bool(_) => {
                limpio.insert(clave, v.clone());
            }
            _ => {
                return Err(ErrorNucleo::validacion(
                    "propiedades",
                    format!(
                        "«{clave}» debe ser un texto de hasta 255 caracteres, un número o sí/no"
                    ),
                ));
            }
        }
    }
    Ok(Some(Value::Object(limpio)))
}

/// Huella SHA-256 en hexadecimal, para comprobar la integridad del fichero (RNF-08).
pub fn huella(contenido: &[u8]) -> String {
    Sha256::digest(contenido)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Clave del fichero de una versión en el almacén: única por documento y número, y con parte
/// de la huella para que no se confunda con la de un documento ya eliminado.
pub fn clave_objeto(documento_id: u64, numero: u32, huella: &str) -> String {
    let corta: String = huella.chars().take(16).collect();
    format!("documentos/{documento_id}/v{numero}-{corta}")
}

/// Días de papelera del parámetro `docs.papelera_dias` (PI-93). Si falta o no es un número
/// positivo se usan los 7 días acordados.
pub fn dias_de_papelera(valor: Option<&str>) -> i64 {
    valor
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|d| *d > 0 && *d <= 3650)
        .unwrap_or(PAPELERA_DIAS_POR_DEFECTO)
}

/// Momento en que vence el plazo de recuperación de algo enviado a la papelera.
pub fn fin_del_plazo(en_papelera_desde: DateTime<Utc>, dias: i64) -> DateTime<Utc> {
    en_papelera_desde + Duration::days(dias)
}

/// Indica si ya ha pasado el plazo de recuperación (PI-93).
pub fn plazo_vencido(en_papelera_desde: DateTime<Utc>, dias: i64, ahora: DateTime<Utc>) -> bool {
    ahora >= fin_del_plazo(en_papelera_desde, dias)
}

#[cfg(test)]
mod pruebas {
    //! QA-54: se admiten los nombres reservados de Windows.
    //! QA-56: los caracteres de control en los extremos se recortan antes de validar.
    use super::*;
    use serde_json::json;

    #[test]
    fn rf102_valida_nombres_de_carpetas_y_documentos() {
        // T-DOCS-A01
        assert_eq!(
            nombre_documento("  Contrato 2026.docx ").expect("válido"),
            "Contrato 2026.docx"
        );
        for malo in ["", "   ", ".", "..", "a/b", "a\\b", "a\nb", "a\0b", "a\tb"] {
            assert!(nombre_documento(malo).is_err(), "{malo:?}");
            assert!(nombre_carpeta(malo).is_err(), "{malo:?}");
        }
        assert!(nombre_carpeta(&"x".repeat(150)).is_ok());
        assert!(nombre_carpeta(&"x".repeat(151)).is_err());
        assert!(nombre_carpeta("Facturas recibidas").is_ok());
    }

    #[test]
    fn rf102_los_reservados_de_otros_modulos_se_renombran() {
        assert_eq!(nombre_sin_reservar("CON.txt"), "_CON.txt");
        assert_eq!(nombre_sin_reservar("com1"), "_com1");
        assert_eq!(nombre_sin_reservar("contrato.pdf"), "contrato.pdf");
        assert_eq!(nombre_sin_reservar("COM10.txt"), "COM10.txt");
        assert_eq!(nombre_sin_reservar("LPT0"), "LPT0");
        assert!(nombre_documento(&nombre_sin_reservar("nul.pdf")).is_ok());
    }

    #[test]
    fn rf102_rechaza_nombres_reservados_de_windows() {
        // T-DOCS-A01
        let mut admitidos = Vec::new();
        for nombre in ["CON", "PRN", "AUX", "NUL", "COM1", "LPT1", "con.txt"] {
            if nombre_carpeta(nombre).is_ok() || nombre_documento(nombre).is_ok() {
                admitidos.push(nombre);
            }
        }
        assert!(
            admitidos.is_empty(),
            "nombres reservados admitidos: {admitidos:?}"
        );
    }

    #[test]
    fn rf102_rechaza_controles_en_los_extremos_del_nombre() {
        // T-DOCS-A01
        let admitidos: Vec<_> = [
            "\ncontrato.pdf",
            "contrato.pdf\r\n",
            "\tFacturas",
            "Facturas\t",
        ]
        .into_iter()
        .filter(|nombre| nombre_carpeta(nombre).is_ok() || nombre_documento(nombre).is_ok())
        .collect();
        assert!(admitidos.is_empty(), "controles admitidos: {admitidos:?}");
    }

    #[test]
    fn rf02_valida_los_tipos_de_contenido() {
        // T-DOCS-A02
        // El límite de tamaño se aplica al recibir el cuerpo HTTP (T-DOCS-D06).
        assert_eq!(tipo_mime(None).expect("vacío"), TIPO_DESCONOCIDO);
        assert_eq!(tipo_mime(Some("  ")).expect("vacío"), TIPO_DESCONOCIDO);
        assert_eq!(
            tipo_mime(Some("Text/Plain; charset=utf-8")).expect("válido"),
            "text/plain"
        );
        assert!(
            tipo_mime(Some(
                "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
            ))
            .is_ok()
        );
        for tipo in [
            "application/msword",
            "application/pdf",
            "image/png",
            "image/jpeg",
        ] {
            assert_eq!(tipo_mime(Some(tipo)).expect("tipo admitido"), tipo);
        }
        for malo in ["texto", "a/", "/b", "a/b/c", "a b/c"] {
            assert!(tipo_mime(Some(malo)).is_err(), "{malo}");
        }
    }

    #[test]
    fn entidades_y_propiedades() {
        assert!(entidad("terceros_cliente").is_ok());
        for malo in ["", "cliente", "Terceros_cliente", "terceros-cliente", "1_a"] {
            assert!(entidad(malo).is_err(), "{malo}");
        }
        assert_eq!(propiedades(&json!(null)).expect("nada"), None);
        assert_eq!(propiedades(&json!({})).expect("nada"), None);
        assert_eq!(
            propiedades(&json!({ "anio": 2026, "tipo": " contrato ", "firmado": true }))
                .expect("válidas"),
            Some(json!({ "anio": 2026, "tipo": "contrato", "firmado": true }))
        );
        assert!(propiedades(&json!([1])).is_err());
        assert!(propiedades(&json!({ "Año": 1 })).is_err());
        assert!(propiedades(&json!({ "a": { "b": 1 } })).is_err());
        assert!(propiedades(&json!({ "a": "x".repeat(256) })).is_err());
    }

    #[test]
    fn huella_y_clave() {
        let h = huella(b"hola");
        assert_eq!(
            h,
            "b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79"
        );
        assert_eq!(clave_objeto(7, 2, &h), "documentos/7/v2-b221d9dbb083a7f3");
    }

    #[test]
    fn pi93_la_papelera_caduca_a_la_semana() {
        // T-DOCS-A03
        assert_eq!(dias_de_papelera(Some("7")), 7);
        assert_eq!(dias_de_papelera(Some("0")), 7);
        assert_eq!(dias_de_papelera(Some("x")), 7);
        assert_eq!(dias_de_papelera(None), 7);
        assert_eq!(dias_de_papelera(Some("10")), 10);
        let desde = DateTime::parse_from_rfc3339("2026-01-01T10:30:00Z")
            .expect("fecha de baja")
            .with_timezone(&Utc);
        let vence = DateTime::parse_from_rfc3339("2026-01-08T10:30:00Z")
            .expect("fecha de caducidad")
            .with_timezone(&Utc);
        let dias = dias_de_papelera(None);
        assert_eq!(fin_del_plazo(desde, dias), vence);
        assert!(!plazo_vencido(desde, dias, vence - Duration::seconds(1)));
        assert!(plazo_vencido(desde, dias, vence));
    }
}
