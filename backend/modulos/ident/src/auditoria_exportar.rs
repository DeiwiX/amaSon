//! Exportación de la auditoría a CSV y PDF (hoja del cliente, 21 dic 2026; RF-106, RNF-01).
//!
//! - **CSV** separado por `;` y en UTF-8 con BOM, para que Excel lo abra bien en español
//!   (RNF-01). Un valor que empieza por `=`, `+`, `-`, `@` o un tabulador se escapa con `'`
//!   delante, para que la hoja de cálculo no lo ejecute como fórmula.
//! - **PDF** apaisado, en Helvetica y sin librerías externas (RNF-03), con una fila por apunte.
//!   Los valores antes y después no caben en el PDF: van solo en el CSV.
//!
//! Las fechas van en UTC, como las guarda la auditoría.

use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::auditoria::ApunteAuditoria;

/// Cabecera de las columnas del CSV.
const COLUMNAS_CSV: [&str; 12] = [
    "id",
    "momento_utc",
    "usuario_id",
    "usuario",
    "modulo",
    "accion",
    "entidad",
    "entidad_id",
    "departamento",
    "resultado",
    "ip",
    "valores",
];

/// Una celda de CSV: entre comillas si hace falta y sin riesgo de fórmula.
fn celda(texto: &str) -> String {
    let seguro = if texto.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{texto}")
    } else {
        texto.to_string()
    };
    if seguro.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", seguro.replace('"', "\"\""))
    } else {
        seguro
    }
}

fn momento(t: &DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M:%S").to_string()
}

fn autor(a: &ApunteAuditoria) -> String {
    a.autor
        .as_ref()
        .map(|u| {
            u.nombre_visible
                .clone()
                .or_else(|| u.login.clone())
                .unwrap_or_else(|| format!("usuario {}", u.id))
        })
        .unwrap_or_else(|| "sistema".into())
}

/// Valores antes y después en una sola celda, como JSON compacto.
fn valores(a: &ApunteAuditoria) -> String {
    if a.valores_antes.is_none() && a.valores_despues.is_none() {
        return String::new();
    }
    let mut v = serde_json::Map::new();
    if let Some(antes) = &a.valores_antes {
        v.insert("antes".into(), antes.clone());
    }
    if let Some(despues) = &a.valores_despues {
        v.insert("despues".into(), despues.clone());
    }
    Value::Object(v).to_string()
}

/// CSV de los apuntes, con BOM y fin de línea CRLF.
pub fn csv(apuntes: &[ApunteAuditoria]) -> Vec<u8> {
    let mut salida = String::from("\u{FEFF}");
    salida.push_str(&COLUMNAS_CSV.join(";"));
    salida.push_str("\r\n");
    for a in apuntes {
        let fila = [
            a.id.to_string(),
            momento(&a.momento),
            a.autor
                .as_ref()
                .map(|u| u.id.to_string())
                .unwrap_or_default(),
            if a.autor.is_some() {
                autor(a)
            } else {
                String::new()
            },
            a.modulo.clone(),
            a.accion.clone(),
            a.entidad.clone(),
            a.entidad_id.clone().unwrap_or_default(),
            a.departamento.clone().unwrap_or_default(),
            a.resultado.clone(),
            a.ip.clone().unwrap_or_default(),
            valores(a),
        ];
        let fila: Vec<String> = fila.iter().map(|c| celda(c)).collect();
        salida.push_str(&fila.join(";"));
        salida.push_str("\r\n");
    }
    salida.into_bytes()
}

// --- PDF ---------------------------------------------------------------------------------------

/// Página A4 apaisada.
const ANCHO: f32 = 842.0;
const ALTO: f32 = 595.0;
const MARGEN: f32 = 36.0;
const INTERLINEA: f32 = 12.0;
const TAMANO: f32 = 8.0;

/// Columnas del PDF: título, posición x y caracteres que caben.
const COLUMNAS_PDF: [(&str, f32, usize); 9] = [
    ("Fecha y hora (UTC)", 36.0, 19),
    ("Usuario", 128.0, 28),
    ("Módulo", 262.0, 12),
    ("Acción", 322.0, 14),
    ("Entidad", 392.0, 26),
    ("ID", 518.0, 12),
    ("Dpto.", 578.0, 8),
    ("Resultado", 620.0, 10),
    ("IP", 680.0, 30),
];

struct Texto {
    x: f32,
    y: f32,
    negrita: bool,
    tamano: f32,
    contenido: String,
}

/// Texto a WinAnsi (Latin-1 más el euro); lo que no cabe sale como `?`.
fn win_ansi(texto: &str) -> Vec<u8> {
    texto
        .chars()
        .map(|c| match c {
            '€' => 0x80,
            '…' => 0x85,
            '\u{2013}' | '\u{2014}' => b'-',
            c if (c as u32) < 0x20 => b' ',
            c if (c as u32) < 0x80 => c as u8,
            c if (0xA0..=0xFF).contains(&(c as u32)) => c as u32 as u8,
            _ => b'?',
        })
        .collect()
}

fn literal(texto: &str) -> Vec<u8> {
    let mut salida = vec![b'('];
    for b in win_ansi(texto) {
        if matches!(b, b'(' | b')' | b'\\') {
            salida.push(b'\\');
        }
        salida.push(b);
    }
    salida.push(b')');
    salida
}

fn recortar(texto: &str, n: usize) -> String {
    if texto.chars().count() <= n {
        texto.to_string()
    } else {
        let mut t: String = texto.chars().take(n.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

/// PDF de los apuntes. `total` es cuántos cumplían el filtro: si son más que los exportados,
/// el PDF lo dice. `filtro` describe en una línea el filtro aplicado.
pub fn pdf(
    apuntes: &[ApunteAuditoria],
    total: u64,
    filtro: &str,
    generado: DateTime<Utc>,
) -> Vec<u8> {
    let mut paginas: Vec<Vec<Texto>> = Vec::new();
    let mut y = 0.0;
    let nueva_pagina = |paginas: &mut Vec<Vec<Texto>>, y: &mut f32, primera: bool| {
        let mut p = Vec::new();
        *y = ALTO - MARGEN;
        if primera {
            p.push(Texto {
                x: MARGEN,
                y: *y,
                negrita: true,
                tamano: 14.0,
                contenido: "amaSón · Auditoría".into(),
            });
            *y -= INTERLINEA * 1.6;
            let resumen = if total > apuntes.len() as u64 {
                format!(
                    "Generado el {} UTC · {} de {} apuntes (se exportan como mucho {})",
                    momento(&generado),
                    apuntes.len(),
                    total,
                    apuntes.len()
                )
            } else {
                format!(
                    "Generado el {} UTC · {} apuntes",
                    momento(&generado),
                    apuntes.len()
                )
            };
            for linea in [resumen, format!("Filtro: {filtro}")] {
                p.push(Texto {
                    x: MARGEN,
                    y: *y,
                    negrita: false,
                    tamano: 9.0,
                    contenido: recortar(&linea, 160),
                });
                *y -= INTERLINEA;
            }
            *y -= INTERLINEA * 0.5;
        }
        for (titulo, x, _) in COLUMNAS_PDF {
            p.push(Texto {
                x,
                y: *y,
                negrita: true,
                tamano: TAMANO,
                contenido: titulo.into(),
            });
        }
        *y -= INTERLINEA;
        paginas.push(p);
    };
    nueva_pagina(&mut paginas, &mut y, true);
    for a in apuntes {
        if y < MARGEN {
            nueva_pagina(&mut paginas, &mut y, false);
        }
        let valores = [
            momento(&a.momento),
            autor(a),
            a.modulo.clone(),
            a.accion.clone(),
            a.entidad.clone(),
            a.entidad_id.clone().unwrap_or_default(),
            a.departamento.clone().unwrap_or_default(),
            a.resultado.clone(),
            a.ip.clone().unwrap_or_default(),
        ];
        let pagina = paginas.last_mut().expect("siempre hay una página");
        for ((_, x, cabe), v) in COLUMNAS_PDF.iter().zip(valores) {
            pagina.push(Texto {
                x: *x,
                y,
                negrita: a.resultado != "ok",
                tamano: TAMANO,
                contenido: recortar(&v, *cabe),
            });
        }
        y -= INTERLINEA;
    }
    let n = paginas.len();
    for (i, p) in paginas.iter_mut().enumerate() {
        p.push(Texto {
            x: ANCHO - MARGEN - 60.0,
            y: MARGEN / 2.0,
            negrita: false,
            tamano: 8.0,
            contenido: format!("Página {} de {n}", i + 1),
        });
    }
    ensamblar(&paginas)
}

fn ensamblar(paginas: &[Vec<Texto>]) -> Vec<u8> {
    let mut objetos: Vec<Vec<u8>> = Vec::new();
    let n = paginas.len();
    let primera = 5;
    let hijos: Vec<String> = (0..n).map(|i| format!("{} 0 R", primera + i * 2)).collect();
    objetos.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objetos.push(format!("<< /Type /Pages /Kids [{}] /Count {n} >>", hijos.join(" ")).into_bytes());
    objetos.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    objetos.push(
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
            .to_vec(),
    );
    for (i, pagina) in paginas.iter().enumerate() {
        let contenido_id = primera + i * 2 + 1;
        objetos.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {ANCHO} {ALTO}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {contenido_id} 0 R >>"
            )
            .into_bytes(),
        );
        let mut flujo: Vec<u8> = Vec::new();
        for t in pagina {
            let fuente = if t.negrita { "F2" } else { "F1" };
            flujo.extend_from_slice(
                format!("BT /{fuente} {} Tf {:.1} {:.1} Td ", t.tamano, t.x, t.y).as_bytes(),
            );
            flujo.extend_from_slice(&literal(&t.contenido));
            flujo.extend_from_slice(b" Tj ET\n");
        }
        let mut objeto = format!("<< /Length {} >>\nstream\n", flujo.len()).into_bytes();
        objeto.extend_from_slice(&flujo);
        objeto.extend_from_slice(b"\nendstream");
        objetos.push(objeto);
    }
    let mut pdf: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut posiciones = Vec::with_capacity(objetos.len());
    for (i, o) in objetos.iter().enumerate() {
        posiciones.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(o);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).as_bytes(),
    );
    for p in posiciones {
        pdf.extend_from_slice(format!("{p:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objetos.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::auditoria::Autor;
    use serde_json::json;

    fn apunte(id: u64, entidad: &str) -> ApunteAuditoria {
        ApunteAuditoria {
            id,
            momento: DateTime::parse_from_rfc3339("2026-12-21T10:00:00Z")
                .expect("fecha")
                .with_timezone(&Utc),
            autor: Some(Autor {
                id: 7,
                login: Some("irene.vidal@amason.es".into()),
                nombre_visible: Some("Irene Vidal".into()),
            }),
            modulo: "docs".into(),
            accion: "baja".into(),
            entidad: entidad.into(),
            entidad_id: Some("12".into()),
            departamento: Some("LOG".into()),
            valores_antes: None,
            valores_despues: Some(json!({ "estado": "papelera; ya" })),
            ip: Some("192.168.1.10".into()),
            resultado: "ok".into(),
        }
    }

    #[test]
    fn el_csv_lleva_bom_cabecera_y_escapa_formulas() {
        let texto = String::from_utf8(csv(&[apunte(1, "=HYPERLINK(\"x\")")])).expect("utf-8");
        assert!(texto.starts_with('\u{FEFF}'));
        let lineas: Vec<&str> = texto.trim_start_matches('\u{FEFF}').split("\r\n").collect();
        assert_eq!(lineas[0], COLUMNAS_CSV.join(";"));
        assert!(lineas[1].starts_with("1;2026-12-21 10:00:00;7;Irene Vidal;docs;baja;"));
        // La fórmula sale con ' delante y entre comillas por llevar comillas.
        assert!(lineas[1].contains("\"'=HYPERLINK(\"\"x\"\")\""));
        // El ; dentro de los valores va entre comillas.
        assert!(lineas[1].contains("\"{\"\"despues\"\":{\"\"estado\"\":\"\"papelera; ya\"\"}}\""));
    }

    #[test]
    fn el_pdf_es_un_pdf_y_pagina() {
        let muchos: Vec<ApunteAuditoria> = (1..=120).map(|i| apunte(i, "docs_documento")).collect();
        let p = pdf(&muchos, 130, "sin filtro", Utc::now());
        assert!(p.starts_with(b"%PDF-1.4"));
        assert!(p.ends_with(b"%%EOF\n"));
        let texto = String::from_utf8_lossy(&p);
        assert!(texto.contains("/Count 3"));
        assert!(texto.contains("120 de 130 apuntes"));
        let vacio = pdf(&[], 0, "sin filtro", Utc::now());
        assert!(String::from_utf8_lossy(&vacio).contains("/Count 1"));
    }
}
