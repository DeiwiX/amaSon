//! Reglas de negocio de facturación, sin BD ni HTTP.
//!
//! - Numeración (PI-66, 16 dic 2026): como en otros ERP, una serie por tipo de factura y año
//!   (`A2026` ordinarias, `R2026` rectificativas), con número correlativo y sin huecos dentro de
//!   cada serie, asignado al emitir. El código visible es `A2026-000123`.
//! - Periodos (PI-66, PI-103, RN-23): a los clientes con pagos acumulados o a plazos se les
//!   factura a periodo vencido. El periodo por defecto es el mes; se puede configurar hasta tres
//!   meses. Los periodos van por meses naturales desde enero: mensual (ene, feb…), bimestral
//!   (ene-feb, mar-abr…) y trimestral (ene-mar, abr-jun…).
//! - Importes en céntimos (ADR-0007), con el IVA por línea (PI-104).

use chrono::{Datelike, Days, NaiveDate};
use nucleo::{ErrorNucleo, Resultado};

/// Departamento responsable de los datos de facturación (matriz de permisos).
pub const DEPARTAMENTO_CONTABILIDAD: &str = "CONT";
/// Departamento de los pedidos: Ventas ve los albaranes de sus pedidos (P-09).
pub const DEPARTAMENTO_VENTAS: &str = "VENT";

/// Letra de la serie de las facturas ordinarias.
pub const LETRA_ORDINARIA: &str = "A";
/// Letra de la serie de las facturas rectificativas (PI-104).
pub const LETRA_RECTIFICATIVA: &str = "R";

/// Tipo de factura, que decide su serie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoFactura {
    Ordinaria,
    Rectificativa,
}

impl TipoFactura {
    pub fn letra(self) -> &'static str {
        match self {
            TipoFactura::Ordinaria => LETRA_ORDINARIA,
            TipoFactura::Rectificativa => LETRA_RECTIFICATIVA,
        }
    }

    /// Tipo de una serie (`A2026` → ordinaria).
    pub fn de_serie(serie: &str) -> Self {
        if serie.starts_with(LETRA_RECTIFICATIVA) {
            TipoFactura::Rectificativa
        } else {
            TipoFactura::Ordinaria
        }
    }

    pub fn como_texto(self) -> &'static str {
        match self {
            TipoFactura::Ordinaria => "ordinaria",
            TipoFactura::Rectificativa => "rectificativa",
        }
    }
}

/// Serie de un tipo de factura en un año: `A2026`, `R2026`.
pub fn serie(tipo: TipoFactura, anio: i32) -> String {
    format!("{}{anio}", tipo.letra())
}

/// Código visible de una factura: `A2026-000123`.
pub fn codigo_factura(serie: &str, numero: u32) -> String {
    format!("{serie}-{numero:06}")
}

/// Código visible de un albarán: `ALB-2026-000123`.
pub fn codigo_albaran(anio: i32, id: u64) -> String {
    format!("ALB-{anio}-{id:06}")
}

/// Código visible de una reclamación: `REC-2026-000123`.
pub fn codigo_reclamacion(anio: i32, id: u64) -> String {
    format!("REC-{anio}-{id:06}")
}

/// Cómo factura un cliente según su modalidad de pago (PI-66).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modalidad {
    Efectivo,
    Tarjeta,
    Plazos,
    Acumulado,
}

impl Modalidad {
    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "efectivo" => Some(Modalidad::Efectivo),
            "tarjeta" => Some(Modalidad::Tarjeta),
            "plazos" => Some(Modalidad::Plazos),
            "acumulado" => Some(Modalidad::Acumulado),
            _ => None,
        }
    }

    pub fn como_texto(self) -> &'static str {
        match self {
            Modalidad::Efectivo => "efectivo",
            Modalidad::Tarjeta => "tarjeta",
            Modalidad::Plazos => "plazos",
            Modalidad::Acumulado => "acumulado",
        }
    }

    /// Pagos aplazados: se factura a periodo vencido, no al pagar cada pedido (PI-66).
    pub fn es_periodica(self) -> bool {
        matches!(self, Modalidad::Plazos | Modalidad::Acumulado)
    }

    /// Se puede usar para cobrar en el momento (un pedido o una factura).
    pub fn de_cobro(t: &str) -> Resultado<Self> {
        match Self::desde_texto(t.trim()) {
            Some(m @ (Modalidad::Efectivo | Modalidad::Tarjeta)) => Ok(m),
            _ => Err(ErrorNucleo::validacion(
                "modalidad",
                "debe ser «efectivo» o «tarjeta»",
            )),
        }
    }
}

/// Periodo de facturación de un cliente (RN-23, PI-103).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Periodo {
    /// Una factura por pago. Para los clientes con pagos aplazados se toma el mes, que es el
    /// periodo por defecto (PI-66).
    PorEnvio,
    Mensual,
    Bimestral,
    Trimestral,
}

impl Periodo {
    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "por_envio" => Some(Periodo::PorEnvio),
            "mensual" => Some(Periodo::Mensual),
            "bimestral" => Some(Periodo::Bimestral),
            "trimestral" => Some(Periodo::Trimestral),
            _ => None,
        }
    }

    pub fn como_texto(self) -> &'static str {
        match self {
            Periodo::PorEnvio => "por_envio",
            Periodo::Mensual => "mensual",
            Periodo::Bimestral => "bimestral",
            Periodo::Trimestral => "trimestral",
        }
    }

    /// Meses que agrupa una factura periódica: el mes por defecto, hasta tres (RN-23).
    pub fn meses(self) -> u32 {
        match self {
            Periodo::PorEnvio | Periodo::Mensual => 1,
            Periodo::Bimestral => 2,
            Periodo::Trimestral => 3,
        }
    }
}

/// Último periodo ya cerrado antes de `hoy`, con su primer y su último día: lo que se factura a
/// periodo vencido (PI-66). Con el mes, el 3 de marzo da del 1 al 28 de febrero.
pub fn ultimo_periodo_cerrado(hoy: NaiveDate, periodo: Periodo) -> (NaiveDate, NaiveDate) {
    let n = periodo.meses();
    let inicio_actual_mes = (hoy.month0() / n) * n + 1;
    let inicio_actual = NaiveDate::from_ymd_opt(hoy.year(), inicio_actual_mes, 1).unwrap_or(hoy);
    let hasta = inicio_actual.pred_opt().unwrap_or(inicio_actual);
    let inicio_mes = (hasta.month0() / n) * n + 1;
    let desde = NaiveDate::from_ymd_opt(hasta.year(), inicio_mes, 1).unwrap_or(hasta);
    (desde, hasta)
}

/// Fecha de vencimiento: la de emisión más los días del cliente (PI-103).
pub fn vencimiento(emision: NaiveDate, dias: u16) -> NaiveDate {
    emision
        .checked_add_days(Days::new(u64::from(dias)))
        .unwrap_or(emision)
}

/// Base y cuota de una línea de factura, en céntimos: base = cantidad × precio × (1 −
/// descuento), cuota = base × impuesto, cada una redondeada al céntimo (como el pedido, RF-18).
pub fn importes_linea(
    cantidad: u32,
    precio_unitario_cent: i64,
    descuento_centesimas: i64,
    porcentaje_centesimas: i64,
) -> (i64, i64) {
    let i = pedidos::dominio::importes_linea(
        cantidad,
        precio_unitario_cent,
        descuento_centesimas,
        porcentaje_centesimas,
    );
    (i.base, i.impuesto)
}

/// Parte de una línea de factura en un reembolso parcial: índice de la línea original y base y
/// cuota (positivas) que se rectifican.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParteReembolso {
    pub indice: usize,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// Reparte un reembolso parcial (IVA incluido) entre las líneas de la factura, en proporción a lo
/// que suma cada una (base + cuota), para la rectificativa que lo documenta (PI-104, decisión del
/// 18 dic 2026). `lineas` son `(total_cent, porcentaje_centesimas)` de cada línea. La última
/// línea con importe se lleva el resto del redondeo, así que las partes suman exactamente
/// `importe_cent`. En cada parte el IVA se separa del total con el tipo de su línea.
pub fn repartir_reembolso(importe_cent: i64, lineas: &[(i64, i64)]) -> Vec<ParteReembolso> {
    let total: i64 = lineas.iter().map(|l| l.0.max(0)).sum();
    if importe_cent <= 0 || total <= 0 {
        return Vec::new();
    }
    let importe = importe_cent.min(total);
    let ultima = lineas.iter().rposition(|l| l.0 > 0).unwrap_or(0);
    let mut repartido = 0i64;
    let mut partes = Vec::new();
    for (indice, &(total_linea, porcentaje)) in lineas.iter().enumerate() {
        if total_linea <= 0 {
            continue;
        }
        let parte = if indice == ultima {
            importe - repartido
        } else {
            (i128::from(importe) * i128::from(total_linea) / i128::from(total)) as i64
        };
        repartido += parte;
        if parte <= 0 {
            continue;
        }
        let divisor = 10_000 + i128::from(porcentaje.max(0));
        let base = ((i128::from(parte) * 10_000 + divisor / 2) / divisor) as i64;
        partes.push(ParteReembolso {
            indice,
            base_cent: base,
            cuota_cent: parte - base,
        });
    }
    partes
}

/// Importe en céntimos como texto para un documento: `1.234,56 EUR`.
pub fn formatear_importe(centimos: i64, moneda: &str) -> String {
    let signo = if centimos < 0 { "-" } else { "" };
    let absoluto = centimos.unsigned_abs();
    let enteros = (absoluto / 100).to_string();
    let mut con_puntos = String::new();
    for (i, c) in enteros.chars().enumerate() {
        if i > 0 && (enteros.len() - i) % 3 == 0 {
            con_puntos.push('.');
        }
        con_puntos.push(c);
    }
    format!("{signo}{con_puntos},{:02} {moneda}", absoluto % 100)
}

/// Porcentaje en centésimas como texto: 2100 → `21`, 1050 → `10,5`.
pub fn formatear_porcentaje(centesimas: i64) -> String {
    let enteros = centesimas / 100;
    let resto = (centesimas % 100).abs();
    match resto {
        0 => enteros.to_string(),
        r if r % 10 == 0 => format!("{enteros},{}", r / 10),
        r => format!("{enteros},{r:02}"),
    }
}

/// Tipo de una reclamación (RF-127).
pub fn tipo_reclamacion(t: &str) -> Resultado<&'static str> {
    match t.trim() {
        "reclamacion" => Ok("reclamacion"),
        "reembolso" => Ok("reembolso"),
        "cancelacion" => Ok("cancelacion"),
        "pago_pendiente" => Ok("pago_pendiente"),
        _ => Err(ErrorNucleo::validacion(
            "tipo",
            "debe ser reclamacion, reembolso, cancelacion o pago_pendiente",
        )),
    }
}

/// Estado de una reclamación.
pub fn estado_reclamacion(t: &str) -> Resultado<&'static str> {
    match t.trim() {
        "abierta" => Ok("abierta"),
        "en_revision" => Ok("en_revision"),
        "resuelta" => Ok("resuelta"),
        "rechazada" => Ok("rechazada"),
        _ => Err(ErrorNucleo::validacion(
            "estado",
            "debe ser abierta, en_revision, resuelta o rechazada",
        )),
    }
}

/// Una reclamación cerrada (resuelta o rechazada) ya no cambia de estado.
pub fn reclamacion_cerrada(estado: &str) -> bool {
    matches!(estado, "resuelta" | "rechazada")
}

/// Texto obligatorio, sin espacios alrededor y con longitud máxima.
pub fn texto(campo: &str, valor: &str, maximo: usize) -> Resultado<String> {
    let t = valor.trim();
    if t.is_empty() {
        return Err(ErrorNucleo::validacion(campo, "es obligatorio"));
    }
    if t.chars().count() > maximo {
        return Err(ErrorNucleo::validacion(
            campo,
            format!("no puede pasar de {maximo} caracteres"),
        ));
    }
    Ok(t.to_string())
}

/// Importe positivo en céntimos.
pub fn importe_positivo(campo: &str, centimos: i64) -> Resultado<i64> {
    if centimos <= 0 {
        return Err(ErrorNucleo::validacion(campo, "debe ser mayor que cero"));
    }
    Ok(centimos)
}

/// Días de vencimiento: de 0 a 365.
pub fn dias_vencimiento(dias: u16) -> Resultado<u16> {
    if dias > 365 {
        return Err(ErrorNucleo::validacion(
            "vencimiento_dias",
            "debe estar entre 0 y 365",
        ));
    }
    Ok(dias)
}

/// Referencia del cobro con tarjeta. Sin pasarela de pago todavía, el cobro es ficticio y la
/// referencia la pone la aplicación **[PROVISIONAL · PI-112]**.
pub fn referencia_ficticia(prefijo: &str, momento_ms: i64) -> String {
    format!("FICTICIO-{prefijo}-{momento_ms}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reembolso_parcial_repartido_entre_lineas() {
        // Una línea de 30,25 € al 21 %: 5 € son 4,13 de base y 0,87 de IVA.
        assert_eq!(
            repartir_reembolso(500, &[(3025, 2100)]),
            vec![ParteReembolso {
                indice: 0,
                base_cent: 413,
                cuota_cent: 87
            }]
        );
        // Dos líneas (12,10 € al 21 % y 11,00 € al 10 %): suman exactamente lo reembolsado.
        let partes = repartir_reembolso(1001, &[(1210, 2100), (0, 2100), (1100, 1000)]);
        assert_eq!(partes.len(), 2);
        assert_eq!(partes[0].indice, 0);
        assert_eq!(partes[1].indice, 2);
        let suma: i64 = partes.iter().map(|p| p.base_cent + p.cuota_cent).sum();
        assert_eq!(suma, 1001);
        assert_eq!(partes[0].base_cent + partes[0].cuota_cent, 524);
        // Sin nada que repartir no hay partes; nunca se reparte más que el total.
        assert!(repartir_reembolso(0, &[(1000, 2100)]).is_empty());
        assert!(repartir_reembolso(100, &[(0, 2100)]).is_empty());
        let todo = repartir_reembolso(5000, &[(1000, 0)]);
        assert_eq!(todo[0].base_cent, 1000);
        assert_eq!(todo[0].cuota_cent, 0);
    }

    fn d(a: i32, m: u32, dia: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, dia).expect("fecha")
    }

    #[test]
    fn pi66_serie_por_tipo_y_anio() {
        // T-FACT-A01, T-FACT-A02
        assert_eq!(serie(TipoFactura::Ordinaria, 2026), "A2026");
        assert_eq!(serie(TipoFactura::Rectificativa, 2026), "R2026");
        assert_eq!(serie(TipoFactura::Ordinaria, 2027), "A2027");
        assert_eq!(serie(TipoFactura::Rectificativa, 2027), "R2027");
        assert_eq!(codigo_factura("A2026", 7), "A2026-000007");
        assert_eq!(TipoFactura::de_serie("R2026"), TipoFactura::Rectificativa);
        assert_eq!(codigo_albaran(2026, 12), "ALB-2026-000012");
    }

    #[test]
    fn rn23_periodo_mensual_por_defecto_y_maximo_trimestral() {
        // T-FACT-A05
        assert_eq!(Periodo::PorEnvio.meses(), 1);
        assert_eq!(Periodo::Trimestral.meses(), 3);
        assert_eq!(Periodo::desde_texto("cuatrimestral"), None);
        assert_eq!(
            ultimo_periodo_cerrado(d(2027, 3, 3), Periodo::Mensual),
            (d(2027, 2, 1), d(2027, 2, 28))
        );
        assert_eq!(
            ultimo_periodo_cerrado(d(2027, 1, 1), Periodo::Mensual),
            (d(2026, 12, 1), d(2026, 12, 31))
        );
        // El mes es el valor por defecto (PI-66).
        assert_eq!(
            ultimo_periodo_cerrado(d(2027, 3, 3), Periodo::PorEnvio),
            (d(2027, 2, 1), d(2027, 2, 28))
        );
        assert_eq!(
            ultimo_periodo_cerrado(d(2027, 4, 15), Periodo::Bimestral),
            (d(2027, 1, 1), d(2027, 2, 28))
        );
        assert_eq!(
            ultimo_periodo_cerrado(d(2027, 2, 10), Periodo::Trimestral),
            (d(2026, 10, 1), d(2026, 12, 31))
        );
    }

    #[test]
    fn modalidades() {
        assert!(Modalidad::Acumulado.es_periodica());
        assert!(!Modalidad::Tarjeta.es_periodica());
        assert!(Modalidad::de_cobro("plazos").is_err());
        assert_eq!(
            Modalidad::de_cobro(" efectivo ").ok(),
            Some(Modalidad::Efectivo)
        );
    }

    #[test]
    fn importes_y_textos() {
        assert_eq!(importes_linea(3, 1000, 0, 2100), (3000, 630));
        assert_eq!(importes_linea(1, 999, 1000, 2100), (899, 189));
        assert_eq!(formatear_importe(123_456, "EUR"), "1.234,56 EUR");
        assert_eq!(formatear_importe(-5, "EUR"), "-0,05 EUR");
        assert_eq!(formatear_importe(100_000_000, "EUR"), "1.000.000,00 EUR");
        assert_eq!(formatear_porcentaje(2100), "21");
        assert_eq!(formatear_porcentaje(1050), "10,5");
        assert_eq!(vencimiento(d(2027, 1, 31), 30), d(2027, 3, 2));
    }

    #[test]
    fn pi101_calcula_base_y_cuota_segun_el_tipo_de_iva() {
        // T-FACT-A06
        assert_eq!(importes_linea(2, 1_000, 0, 1_000), (2_000, 200));
        assert_eq!(importes_linea(2, 1_000, 0, 2_100), (2_000, 420));
    }

    #[test]
    fn reclamaciones() {
        assert!(tipo_reclamacion("otro").is_err());
        assert_eq!(estado_reclamacion("resuelta").ok(), Some("resuelta"));
        assert!(reclamacion_cerrada("rechazada"));
        assert!(!reclamacion_cerrada("abierta"));
    }
}
