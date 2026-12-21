//! Rutas del árbol que ve el cliente SFTP y tipo de contenido por extensión.
//!
//! El árbol es `/<DEPARTAMENTO>/<carpeta>/<subcarpeta>/…/<documento>`: el primer nivel son los
//! códigos de los departamentos de las carpetas de primer nivel que el usuario ve por sus
//! privilegios (RF-149); debajo, esas carpetas. Las carpetas de primer nivel sin departamento,
//! como «Clientes y empresas» (RF-150), salen también en el primer nivel, junto a los
//! departamentos.

/// Normaliza una ruta del cliente (absoluta o relativa a `/`) a sus partes, resolviendo `.` y
/// `..`. `None` si la ruta no es texto UTF-8 válido.
pub fn partes(ruta: &[u8]) -> Option<Vec<String>> {
    let texto = std::str::from_utf8(ruta).ok()?;
    let mut partes: Vec<String> = Vec::new();
    for p in texto.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                partes.pop();
            }
            otra => partes.push(otra.to_string()),
        }
    }
    Some(partes)
}

/// Ruta absoluta a partir de sus partes.
pub fn absoluta(partes: &[String]) -> String {
    format!("/{}", partes.join("/"))
}

/// Tipo de contenido según la extensión del nombre; `None` si no se conoce (se guardará como
/// `application/octet-stream`, PI-96).
pub fn tipo_por_extension(nombre: &str) -> Option<&'static str> {
    let ext = nombre.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match ext.as_str() {
        "pdf" => "application/pdf",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "csv" => "text/csv",
        "txt" => "text/plain",
        "xml" => "application/xml",
        "json" => "application/json",
        "zip" => "application/zip",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn normaliza_rutas() {
        assert_eq!(partes(b"/").expect("válida"), Vec::<String>::new());
        assert_eq!(partes(b".").expect("válida"), Vec::<String>::new());
        assert_eq!(
            partes(b"/VENT/Contratos/./2026/../2027/a.pdf").expect("válida"),
            vec!["VENT", "Contratos", "2027", "a.pdf"]
        );
        assert_eq!(partes(b"VENT//x").expect("válida"), vec!["VENT", "x"]);
        assert_eq!(partes(b"/../..").expect("válida"), Vec::<String>::new());
        assert!(partes(&[0xff, 0xfe]).is_none());
        assert_eq!(absoluta(&["VENT".into(), "x".into()]), "/VENT/x");
        assert_eq!(absoluta(&[]), "/");
    }

    #[test]
    fn tipos_por_extension() {
        assert_eq!(tipo_por_extension("Informe.PDF"), Some("application/pdf"));
        assert_eq!(
            tipo_por_extension("hoja.xlsx"),
            Some("application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
        );
        assert_eq!(tipo_por_extension("sin_extension"), None);
        assert_eq!(tipo_por_extension("raro.xyz"), None);
    }
}
