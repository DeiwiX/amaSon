//! Dominio del catálogo: reglas de las fichas de artículos y de los tipos de impuesto (PI-04,
//! PI-97, PI-104).
//!
//! Aquí no hay base de datos ni HTTP. Cada función comprueba un dato y lo devuelve en su forma
//! canónica, o un error de validación con el nombre del campo.

use nucleo::importe::Moneda;
use nucleo::{ErrorNucleo, Resultado};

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

/// Prefijo de los códigos que pone el sistema (`ART-000123`, PI-97).
pub const PREFIJO_CODIGO: &str = "ART-";

/// Importe máximo admitido en un precio: diez mil millones de euros, en céntimos.
pub const PRECIO_MAXIMO: i64 = 1_000_000_000_000;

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

/// Comprueba un texto opcional de una línea: vacío equivale a no indicarlo.
pub fn texto_opcional(
    campo: &str,
    valor: Option<&str>,
    maximo: usize,
) -> Resultado<Option<String>> {
    match valor.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => texto(campo, t, maximo).map(Some),
        None => Ok(None),
    }
}

/// Comprueba un texto largo opcional (admite saltos de línea): vacío equivale a no indicarlo.
pub fn texto_largo(campo: &str, valor: Option<&str>, maximo: usize) -> Resultado<Option<String>> {
    match valor.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.chars().count() <= maximo => Ok(Some(t.to_string())),
        Some(_) => Err(ErrorNucleo::validacion(
            campo,
            format!("admite hasta {maximo} caracteres"),
        )),
    }
}

/// Comprueba el código (SKU) que se da a un artículo (PI-97).
///
/// Hasta 20 caracteres: letras sin tilde, cifras, guiones, puntos y guiones bajos; se guarda en
/// mayúsculas. Los códigos `ART-…` los pone el sistema y no se pueden elegir.
pub fn codigo_articulo(valor: &str) -> Resultado<String> {
    let codigo = valor.trim().to_ascii_uppercase();
    let valido = (1..=20).contains(&codigo.len())
        && codigo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if !valido {
        return Err(ErrorNucleo::validacion(
            "codigo",
            "admite hasta 20 letras sin tilde, cifras, guiones, puntos o guiones bajos",
        ));
    }
    if codigo.starts_with(PREFIJO_CODIGO) {
        return Err(ErrorNucleo::validacion(
            "codigo",
            "los códigos que empiezan por ART- los pone el sistema; deja el código vacío",
        ));
    }
    Ok(codigo)
}

/// Comprueba un código de barras EAN/GTIN de 8, 12, 13 o 14 cifras con su dígito de control.
pub fn ean(valor: &str) -> Resultado<String> {
    let codigo: String = valor.trim().to_string();
    let error = || {
        ErrorNucleo::validacion(
            "ean",
            "debe tener 8, 12, 13 o 14 cifras con su dígito de control",
        )
    };
    if ![8, 12, 13, 14].contains(&codigo.len()) || !codigo.bytes().all(|b| b.is_ascii_digit()) {
        return Err(error());
    }
    let cifras: Vec<u32> = codigo.bytes().map(|b| u32::from(b - b'0')).collect();
    let (control, resto) = cifras.split_last().ok_or_else(error)?;
    // Desde la derecha (sin el control), las posiciones impares pesan 3 y las pares 1.
    let suma: u32 = resto
        .iter()
        .rev()
        .enumerate()
        .map(|(i, c)| if i % 2 == 0 { c * 3 } else { *c })
        .sum();
    if (10 - suma % 10) % 10 == *control {
        Ok(codigo)
    } else {
        Err(error())
    }
}

/// Comprueba un precio en céntimos: de cero a [`PRECIO_MAXIMO`] (PI-97).
pub fn precio(campo: &str, centimos: i64) -> Resultado<i64> {
    if (0..=PRECIO_MAXIMO).contains(&centimos) {
        Ok(centimos)
    } else {
        Err(ErrorNucleo::validacion(
            campo,
            "debe ser un importe en céntimos mayor o igual que cero",
        ))
    }
}

/// Comprueba el código de moneda ISO 4217 de un precio (ADR-0007).
///
/// **[PROVISIONAL] PI-113:** se admite cualquier código bien formado; qué monedas se usan y cómo
/// se convierten está pendiente. La primera versión trabaja en euros.
pub fn moneda(campo: &str, valor: &str) -> Resultado<String> {
    let codigo = valor.trim().to_ascii_uppercase();
    Moneda::nueva(&codigo)
        .map(|m| m.codigo().to_string())
        .map_err(|_| ErrorNucleo::validacion(campo, "debe ser un código ISO 4217, por ejemplo EUR"))
}

/// Comprueba una medida opcional (peso en gramos o lado en milímetros): mayor que cero.
pub fn medida(campo: &str, valor: Option<u32>) -> Resultado<Option<u32>> {
    match valor {
        Some(0) => Err(ErrorNucleo::validacion(campo, "debe ser mayor que cero")),
        otro => Ok(otro),
    }
}

/// Comprueba un porcentaje entre 0 y 100 con dos decimales como mucho (PI-104) y lo devuelve en
/// centésimas (21 % → 2100).
pub fn porcentaje(campo: &str, valor: f64) -> Resultado<u32> {
    let error = || {
        ErrorNucleo::validacion(
            campo,
            "debe estar entre 0 y 100, con dos decimales como mucho",
        )
    };
    if !valor.is_finite() || !(0.0..=100.0).contains(&valor) {
        return Err(error());
    }
    let centesimas = (valor * 100.0).round();
    if (valor * 100.0 - centesimas).abs() > 1e-6 {
        return Err(error());
    }
    // Entre 0 y 10 000: cabe sin pérdida.
    Ok(centesimas as u32)
}

/// Pasa un porcentaje en centésimas a número (2150 → 21.5).
pub fn porcentaje_como_numero(centesimas: i64) -> f64 {
    centesimas as f64 / 100.0
}

/// Comprueba el código de un tipo de impuesto: hasta 20 letras sin tilde o cifras, en mayúsculas.
pub fn codigo_impuesto(valor: &str) -> Resultado<String> {
    let codigo = valor.trim().to_ascii_uppercase();
    if (1..=20).contains(&codigo.len())
        && codigo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        Ok(codigo)
    } else {
        Err(ErrorNucleo::validacion(
            "codigo",
            "admite hasta 20 letras sin tilde, cifras o guiones bajos, por ejemplo IVA21",
        ))
    }
}

/// Mercancía guardada en un almacén propio de amaSón (RL2 §5).
pub const ORIGEN_ALMACEN_PROPIO: &str = "almacen_propio";
/// Mercancía que custodia el vendedor en sus instalaciones (RL2 §5).
pub const ORIGEN_VENDEDOR: &str = "vendedor";

/// Comprueba el origen de la mercancía de un artículo (HU-21, RF-143).
///
/// **[PROVISIONAL · PI-120]:** el origen es un atributo del artículo y la orden de envío lo
/// copia; mientras no se decida qué es un vendedor (PI-119), el vendedor es el proveedor
/// preferente del artículo.
pub fn origen_stock(valor: &str) -> Resultado<&'static str> {
    match valor.trim() {
        ORIGEN_ALMACEN_PROPIO => Ok(ORIGEN_ALMACEN_PROPIO),
        ORIGEN_VENDEDOR => Ok(ORIGEN_VENDEDOR),
        _ => Err(ErrorNucleo::validacion(
            "origen_stock",
            "debe ser almacen_propio o vendedor",
        )),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    // T-CAT-A02
    #[test]
    fn pi97_el_codigo_de_articulo_respeta_el_formato() {
        assert_eq!(
            codigo_articulo(" sku-12.a_b ").expect("válido"),
            "SKU-12.A_B"
        );
        for malo in [
            "",
            "con espacio",
            "ñandú",
            "A23456789012345678901",
            "art-000001",
        ] {
            assert!(codigo_articulo(malo).is_err(), "{malo}");
        }
    }

    #[test]
    fn codigos_de_barras() {
        // Datos ficticios (RF-06): códigos de ejemplo con el control bien calculado.
        for bueno in [
            "4006381333931",
            "96385074",
            "036000291452",
            "10012345678902",
        ] {
            assert_eq!(ean(bueno).expect("válido"), bueno);
        }
        for malo in ["4006381333932", "1234567", "40063813339a1", ""] {
            assert!(ean(malo).is_err(), "{malo}");
        }
    }

    // T-CAT-A01
    #[test]
    fn rf05_valida_precio_en_centimos_y_moneda() {
        assert_eq!(precio("precio", 0).expect("válido"), 0);
        assert!(precio("precio", -1).is_err());
        assert!(precio("precio", PRECIO_MAXIMO + 1).is_err());
        assert_eq!(moneda("moneda", "eur").expect("válido"), "EUR");
        assert!(moneda("moneda", "EURO").is_err());
    }

    // T-CAT-A04
    #[test]
    fn pi104_el_porcentaje_va_de_cero_a_cien() {
        assert_eq!(porcentaje("p", 21.0).expect("válido"), 2100);
        assert_eq!(porcentaje("p", 10.5).expect("válido"), 1050);
        assert_eq!(porcentaje("p", 0.0).expect("válido"), 0);
        assert_eq!(porcentaje("p", 100.0).expect("válido"), 10000);
        for malo in [-1.0, 100.01, 21.005, f64::NAN] {
            assert!(porcentaje("p", malo).is_err(), "{malo}");
        }
        assert!((porcentaje_como_numero(2150) - 21.5).abs() < f64::EPSILON);
    }

    #[test]
    fn medidas_y_textos() {
        assert!(medida("peso_g", Some(0)).is_err());
        assert_eq!(medida("peso_g", Some(250)).expect("válido"), Some(250));
        assert_eq!(texto_opcional("f", Some("  "), 10).expect("válido"), None);
        assert!(texto("nombre", "", 10).is_err());
        assert!(texto_largo("d", Some(&"x".repeat(11)), 10).is_err());
    }

    // T-CAT-A01
    #[test]
    fn rf05_el_codigo_de_impuesto_es_obligatorio() {
        assert_eq!(codigo_impuesto("iva21").expect("válido"), "IVA21");
        for invalido in ["", "  ", "IVA 21"] {
            assert!(codigo_impuesto(invalido).is_err());
        }
    }

    #[test]
    fn origen_de_la_mercancia() {
        assert_eq!(origen_stock(" vendedor ").expect("válido"), ORIGEN_VENDEDOR);
        assert_eq!(
            origen_stock("almacen_propio").expect("válido"),
            ORIGEN_ALMACEN_PROPIO
        );
        assert!(origen_stock("tienda").is_err());
    }
}
