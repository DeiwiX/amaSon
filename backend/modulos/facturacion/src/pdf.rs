//! PDF de una factura, sin librerías externas (RNF-03): texto en Helvetica sobre páginas A4.
//!
//! Se genera al pedirlo a partir de los datos guardados de la factura, que no cambian una vez
//! emitida (PI-104). **[PROVISIONAL · PI-112, PI-116]** Falta lo que debe validar el asesor:
//! los datos fiscales del emisor, las menciones legales y el diseño definitivo; mientras, el PDF
//! lleva solo el nombre de amaSón. Los textos fijos del documento no se pueden editar desde la
//! aplicación: los documentos con validez legal quedan fuera de los contenidos editables hasta
//! PI-112 (PI-116).

use nucleo::Resultado;
use sqlx::MySqlConnection;

use crate::dominio::{formatear_importe, formatear_porcentaje};
use crate::facturas::FacturaDetalle;

/// Alto de una línea de texto, en puntos.
const INTERLINEA: f32 = 14.0;
/// Margen superior e inferior.
const MARGEN: f32 = 50.0;
/// Alto de la página A4.
const ALTO: f32 = 842.0;
/// Caracteres del concepto que caben en su columna.
const ANCHO_CONCEPTO: usize = 52;

/// Texto en una posición, con o sin negrita.
struct Texto {
    x: f32,
    y: f32,
    negrita: bool,
    tamano: f32,
    contenido: String,
}

/// Páginas que se van llenando de arriba abajo.
struct Lienzo {
    paginas: Vec<Vec<Texto>>,
    y: f32,
}

impl Lienzo {
    fn new() -> Self {
        Self {
            paginas: vec![Vec::new()],
            y: ALTO - MARGEN,
        }
    }

    fn salto_si_hace_falta(&mut self, lineas: f32) {
        if self.y - lineas * INTERLINEA < MARGEN {
            self.paginas.push(Vec::new());
            self.y = ALTO - MARGEN;
        }
    }

    /// Escribe una fila de columnas (x, texto) y baja una línea.
    fn fila(&mut self, columnas: &[(f32, &str)], negrita: bool) {
        self.salto_si_hace_falta(1.0);
        let y = self.y;
        if let Some(pagina) = self.paginas.last_mut() {
            for (x, t) in columnas {
                pagina.push(Texto {
                    x: *x,
                    y,
                    negrita,
                    tamano: 10.0,
                    contenido: (*t).to_string(),
                });
            }
        }
        self.y -= INTERLINEA;
    }

    fn titulo(&mut self, texto: &str) {
        self.salto_si_hace_falta(2.0);
        let y = self.y;
        if let Some(pagina) = self.paginas.last_mut() {
            pagina.push(Texto {
                x: 50.0,
                y,
                negrita: true,
                tamano: 16.0,
                contenido: texto.to_string(),
            });
        }
        self.y -= INTERLINEA * 1.8;
    }

    fn espacio(&mut self) {
        self.y -= INTERLINEA * 0.6;
    }
}

/// Texto a bytes de WinAnsi (Latin-1 más el euro); lo que no cabe sale como `?`.
fn win_ansi(texto: &str) -> Vec<u8> {
    texto
        .chars()
        .map(|c| match c {
            '€' => 0x80,
            '…' => 0x85,
            '\u{2013}' | '\u{2014}' => b'-',
            c if (c as u32) < 0x80 => c as u8,
            c if (0xA0..=0xFF).contains(&(c as u32)) => c as u32 as u8,
            _ => b'?',
        })
        .collect()
}

/// Cadena literal de PDF con `(`, `)` y `\` escapados.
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

/// Recorta un texto a `n` caracteres.
fn recortar(texto: &str, n: usize) -> String {
    if texto.chars().count() <= n {
        texto.to_string()
    } else {
        let mut t: String = texto.chars().take(n.saturating_sub(1)).collect();
        t.push('…');
        t
    }
}

/// Monta el fichero PDF con las páginas dadas.
fn ensamblar(paginas: &[Vec<Texto>]) -> Vec<u8> {
    // Objetos: 1 catálogo, 2 páginas, 3 Helvetica, 4 Helvetica-Bold, y por cada página su
    // objeto y su contenido.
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
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] \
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

/// PDF de una factura: nombre del fichero y contenido.
pub(crate) async fn documento(
    conexion: &mut MySqlConnection,
    detalle: &FacturaDetalle,
) -> Resultado<(String, Vec<u8>)> {
    let f = &detalle.factura;
    let fiscales = terceros::interfaz::datos_fiscales(conexion, f.cliente_id).await?;
    Ok((
        format!("factura-{}.pdf", f.codigo),
        generar(detalle, fiscales.as_ref()),
    ))
}

/// Genera el PDF (sin BD, para poder probarlo).
pub(crate) fn generar(
    detalle: &FacturaDetalle,
    fiscales: Option<&terceros::interfaz::DatosFiscales>,
) -> Vec<u8> {
    let f = &detalle.factura;
    let importe = |c: i64| formatear_importe(c, &f.moneda);
    let mut l = Lienzo::new();
    l.titulo("amaSón");
    let titulo = if f.tipo == "rectificativa" {
        format!("Factura rectificativa {}", f.codigo)
    } else {
        format!("Factura {}", f.codigo)
    };
    l.titulo(&titulo);
    l.fila(
        &[
            (50.0, "Fecha de emisión:"),
            (170.0, &f.fecha_emision.format("%d/%m/%Y").to_string()),
        ],
        false,
    );
    l.fila(
        &[
            (50.0, "Vencimiento:"),
            (170.0, &f.fecha_vencimiento.format("%d/%m/%Y").to_string()),
        ],
        false,
    );
    if let (Some(d), Some(h)) = (f.periodo_desde, f.periodo_hasta) {
        l.fila(
            &[
                (50.0, "Periodo:"),
                (
                    170.0,
                    &format!("{} a {}", d.format("%d/%m/%Y"), h.format("%d/%m/%Y")),
                ),
            ],
            false,
        );
    }
    if let Some(p) = &detalle.pedido_codigo {
        l.fila(&[(50.0, "Pedido:"), (170.0, p)], false);
    }
    if let Some((_, original)) = &detalle.rectifica {
        l.fila(&[(50.0, "Rectifica a:"), (170.0, original)], false);
    }
    l.espacio();
    l.fila(&[(50.0, "Cliente")], true);
    match fiscales {
        Some(c) => {
            l.fila(&[(50.0, &format!("{} ({})", c.nombre, c.codigo))], false);
            l.fila(
                &[(50.0, &format!("NIF/CIF: {}", c.documento_fiscal))],
                false,
            );
            if let Some(d) = &c.direccion {
                let mut calle = d.linea1.clone();
                if let Some(l2) = &d.linea2 {
                    calle.push_str(", ");
                    calle.push_str(l2);
                }
                l.fila(&[(50.0, &calle)], false);
                l.fila(
                    &[(
                        50.0,
                        &format!("{} {} ({})", d.codigo_postal, d.localidad, d.provincia),
                    )],
                    false,
                );
            }
        }
        None => l.fila(
            &[(
                50.0,
                &format!("{} ({})", f.cliente_nombre, f.cliente_codigo),
            )],
            false,
        ),
    }
    l.espacio();
    l.fila(
        &[
            (50.0, "Concepto"),
            (330.0, "Cant."),
            (370.0, "Precio"),
            (445.0, "IVA"),
            (485.0, "Base"),
        ],
        true,
    );
    for linea in &detalle.lineas {
        l.fila(
            &[
                (50.0, &recortar(&linea.concepto, ANCHO_CONCEPTO)),
                (330.0, &linea.cantidad.to_string()),
                (370.0, &importe(linea.precio_unitario_cent)),
                (
                    445.0,
                    &format!("{} %", formatear_porcentaje(linea.porcentaje_centesimas)),
                ),
                (485.0, &importe(linea.base_cent)),
            ],
            false,
        );
    }
    l.espacio();
    l.fila(
        &[(370.0, "Base imponible:"), (485.0, &importe(f.base_cent))],
        false,
    );
    l.fila(
        &[(370.0, "Impuestos:"), (485.0, &importe(f.impuestos_cent))],
        false,
    );
    l.fila(&[(370.0, "Total:"), (485.0, &importe(f.total_cent))], true);
    if f.tipo == "ordinaria" {
        l.fila(
            &[(370.0, "Cobrado:"), (485.0, &importe(f.cobrado_cent))],
            false,
        );
        l.fila(
            &[(370.0, "Pendiente:"), (485.0, &importe(f.pendiente_cent))],
            false,
        );
    }
    if let Some((_, r)) = &detalle.rectificada_por {
        l.espacio();
        l.fila(
            &[(50.0, &format!("Anulada por la factura rectificativa {r}."))],
            false,
        );
    }
    for (_, r, total) in &detalle.rectificativas_parciales {
        l.fila(
            &[(
                50.0,
                &format!(
                    "Reembolso parcial documentado en la factura rectificativa {r} ({}).",
                    importe(*total)
                ),
            )],
            false,
        );
    }
    if f.estado_pago == "reembolsada" {
        l.fila(&[(50.0, "Importe reembolsado por completo.")], false);
    }
    l.espacio();
    l.fila(
        &[(
            50.0,
            "Documento de prueba con datos ficticios: pendiente de validación legal (PI-112).",
        )],
        false,
    );
    ensamblar(&l.paginas)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::facturas::{Factura, LineaFactura};
    use chrono::{NaiveDate, Utc};

    fn detalle(lineas: usize) -> FacturaDetalle {
        let d = NaiveDate::from_ymd_opt(2027, 1, 31).expect("fecha");
        FacturaDetalle {
            factura: Factura {
                id: 1,
                codigo: "A2027-000001".into(),
                serie: "A2027".into(),
                numero: 1,
                tipo: "ordinaria".into(),
                cliente_id: 1,
                cliente_codigo: "CLI-000001".into(),
                cliente_nombre: "Lucía Peña (ficticia)".into(),
                pedido_id: None,
                fecha_emision: d,
                periodo_desde: Some(d),
                periodo_hasta: Some(d),
                fecha_vencimiento: d,
                moneda: "EUR".into(),
                base_cent: 1000,
                impuestos_cent: 210,
                total_cent: 1210,
                cobrado_cent: 0,
                pendiente_cent: 1210,
                reembolsado_cent: None,
                estado_pago: "pendiente".into(),
                origen: "automatica".into(),
                rectifica_id: None,
                creada_en: Utc::now(),
            },
            pedido_codigo: None,
            lineas: (0..lineas)
                .map(|i| LineaFactura {
                    linea: u16::try_from(i + 1).unwrap_or(1),
                    concepto: "Caja (con «comillas») \\ € ñ".into(),
                    cantidad: 1,
                    precio_unitario_cent: 1000,
                    porcentaje_centesimas: 2100,
                    base_cent: 1000,
                    cuota_cent: 210,
                })
                .collect(),
            albaranes: vec![],
            cobros: vec![],
            rectificada_por: None,
            rectificativas_parciales: vec![],
            rectifica: None,
        }
    }

    #[test]
    fn genera_un_pdf_valido() {
        let pdf = generar(&detalle(2), None);
        assert!(pdf.starts_with(b"%PDF-1.4"));
        assert!(pdf.ends_with(b"%%EOF\n"));
        let texto = String::from_utf8_lossy(&pdf);
        assert!(texto.contains("A2027-000001"));
        assert!(texto.contains("/Count 1"));
        // Paréntesis y barra escapados; euro y eñe en WinAnsi.
        assert!(pdf.windows(2).any(|w| w == b"\\("));
        assert!(pdf.contains(&0x80));
        assert!(pdf.contains(&0xF1));
    }

    // [PROVISIONAL · PI-112]
    #[test]
    fn pi104_el_pdf_rectificativo_muestra_importes_negativos_y_la_original() {
        // T-FACT-A03
        let mut rectificativa = detalle(1);
        rectificativa.factura.codigo = "R2027-000002".into();
        rectificativa.factura.serie = "R2027".into();
        rectificativa.factura.tipo = "rectificativa".into();
        rectificativa.factura.base_cent = -1000;
        rectificativa.factura.impuestos_cent = -210;
        rectificativa.factura.total_cent = -1210;
        rectificativa.lineas[0].precio_unitario_cent = -1000;
        rectificativa.lineas[0].base_cent = -1000;
        rectificativa.lineas[0].cuota_cent = -210;
        rectificativa.rectifica = Some((1, "A2027-000001".into()));

        let pdf = generar(&rectificativa, None);
        let texto = String::from_utf8_lossy(&pdf);
        assert!(texto.contains("Factura rectificativa R2027-000002"));
        assert!(texto.contains("Rectifica a:"));
        assert!(texto.contains("A2027-000001"));
        for importe in ["-10,00 EUR", "-2,10 EUR", "-12,10 EUR"] {
            assert!(texto.contains(importe), "falta {importe}");
        }
    }

    #[test]
    fn muchas_lineas_ocupan_varias_paginas() {
        let pdf = generar(&detalle(120), None);
        assert!(String::from_utf8_lossy(&pdf).contains("/Count 3"));
    }
}
