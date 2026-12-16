//! Dominio del Marketplace: líneas de la compra, disponibilidad, origen de la mercancía y plazo
//! de entrega (RF-142, RF-143; RL2 §4, §5).
//!
//! Aquí no hay base de datos ni HTTP. Todo lo que no está acordado va marcado
//! **[PROVISIONAL]** con su PI.

use std::collections::BTreeMap;

use chrono::{Datelike, Days, NaiveDate, Weekday};
use nucleo::{ErrorNucleo, Resultado};

/// Número máximo de líneas distintas de una compra.
pub const MAXIMO_LINEAS: usize = 50;

/// Cantidad máxima de un artículo en una compra.
pub const MAXIMO_CANTIDAD: u32 = 999;

/// Elementos por página del escaparate: por defecto y como mucho (ADR-0010).
pub const TAM_ESCAPARATE: u32 = 24;
pub const TAM_MAXIMO: u32 = 200;

/// La mercancía sale de un almacén propio de amaSón.
pub const ORIGEN_ALMACEN_PROPIO: &str = "almacen_propio";
/// La mercancía la custodia el vendedor (dropshipping).
pub const ORIGEN_VENDEDOR: &str = "vendedor";

/// Línea pedida por el comprador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineaCompra {
    pub articulo_id: u64,
    pub cantidad: u32,
}

/// Comprueba las líneas de una compra y junta las del mismo artículo sumando sus cantidades
/// (el carrito puede repetir un artículo). Conserva el orden de la primera aparición.
pub fn normalizar_lineas(lineas: &[LineaCompra]) -> Resultado<Vec<LineaCompra>> {
    if lineas.is_empty() {
        return Err(ErrorNucleo::validacion(
            "lineas",
            "el carrito está vacío: añade al menos un artículo",
        ));
    }
    let mut juntas: Vec<LineaCompra> = Vec::new();
    for l in lineas {
        if l.cantidad == 0 {
            return Err(ErrorNucleo::validacion(
                "lineas",
                "la cantidad de cada artículo debe ser al menos 1",
            ));
        }
        match juntas.iter_mut().find(|j| j.articulo_id == l.articulo_id) {
            Some(j) => j.cantidad = j.cantidad.saturating_add(l.cantidad),
            None => juntas.push(*l),
        }
    }
    if juntas.len() > MAXIMO_LINEAS {
        return Err(ErrorNucleo::validacion(
            "lineas",
            format!("una compra lleva como mucho {MAXIMO_LINEAS} artículos distintos"),
        ));
    }
    if juntas.iter().any(|l| l.cantidad > MAXIMO_CANTIDAD) {
        return Err(ErrorNucleo::validacion(
            "lineas",
            format!("se pueden comprar como mucho {MAXIMO_CANTIDAD} unidades de cada artículo"),
        ));
    }
    Ok(juntas)
}

/// Indica si amaSón lleva la cuenta de las existencias del artículo en sus almacenes: gestiona
/// stock (PI-16) y la mercancía sale de un almacén propio. Si la custodia el vendedor, amaSón no
/// conoce sus existencias **[PROVISIONAL · PI-120]**.
pub fn cuenta_existencias(gestiona_stock: bool, origen_stock: &str) -> bool {
    gestiona_stock && origen_stock != ORIGEN_VENDEDOR
}

/// Existencias disponibles (sin las reservadas) de un artículo en cada almacén.
pub fn disponibles_por_almacen(existencias: &[(u64, u32, u32)]) -> BTreeMap<u64, u64> {
    let mut por_almacen = BTreeMap::new();
    for &(almacen, cantidad, reservada) in existencias {
        *por_almacen.entry(almacen).or_insert(0) += u64::from(cantidad.saturating_sub(reservada));
    }
    por_almacen
}

/// Origen de la mercancía de la orden de envío: del vendedor si algún artículo sale de él; si
/// no, de un almacén propio.
///
/// **[PROVISIONAL · PI-120, HU-19]** Una compra genera una sola orden. El enrutado real (almacén
/// propio, recogida en el vendedor o cross-docking) no está acordado: aquí solo se guarda el
/// origen para que Logística lo vea.
pub fn origen_de_la_orden<'a>(origenes: impl IntoIterator<Item = &'a str>) -> &'static str {
    if origenes.into_iter().any(|o| o == ORIGEN_VENDEDOR) {
        ORIGEN_VENDEDOR
    } else {
        ORIGEN_ALMACEN_PROPIO
    }
}

/// Almacén del que sale la orden: el primero (por identificador) que tiene, él solo, todas las
/// unidades de las líneas cuyo stock lleva amaSón. `None` si no hay ninguna línea así o si ningún
/// almacén las cubre todas. **[PROVISIONAL · PI-120, HU-19]**
pub fn almacen_que_cubre(necesidades: &[(u64, BTreeMap<u64, u64>)]) -> Option<u64> {
    let (cantidad, primera) = necesidades.first().map(|(c, m)| (*c, m))?;
    primera
        .iter()
        .filter(|(_, disponible)| **disponible >= cantidad)
        .map(|(almacen, _)| *almacen)
        .find(|almacen| {
            necesidades.iter().all(|(cantidad, por_almacen)| {
                por_almacen.get(almacen).copied().unwrap_or(0) >= *cantidad
            })
        })
}

/// Días laborables de plazo según el origen de la mercancía.
///
/// **[PROVISIONAL · PI-120, RL2 §4]** RL2 habla de «plazos acordados» sin fijarlos: se usan 2 días
/// laborables desde un almacén propio y 4 si la mercancía la custodia el vendedor, hasta que
/// Logística los acuerde.
pub fn dias_de_plazo(origen: &str) -> u32 {
    if origen == ORIGEN_VENDEDOR { 4 } else { 2 }
}

/// Fecha de entrega comprometida: `dias` laborables (de lunes a viernes) después de `hoy`. Los
/// festivos no se tienen en cuenta **[PROVISIONAL · PI-120]**.
pub fn plazo_entrega(hoy: NaiveDate, dias: u32) -> NaiveDate {
    let mut fecha = hoy;
    let mut quedan = dias;
    while quedan > 0 {
        fecha = fecha.checked_add_days(Days::new(1)).unwrap_or(fecha);
        if !matches!(fecha.weekday(), Weekday::Sat | Weekday::Sun) {
            quedan -= 1;
        }
    }
    fecha
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn l(articulo_id: u64, cantidad: u32) -> LineaCompra {
        LineaCompra {
            articulo_id,
            cantidad,
        }
    }

    #[test]
    fn junta_las_lineas_del_mismo_articulo() {
        let juntas = normalizar_lineas(&[l(3, 1), l(5, 2), l(3, 4)]).expect("válidas");
        assert_eq!(juntas, vec![l(3, 5), l(5, 2)]);
    }

    #[test]
    fn rechaza_carrito_vacio_cantidad_cero_y_excesos() {
        assert!(normalizar_lineas(&[]).is_err());
        assert!(normalizar_lineas(&[l(1, 0)]).is_err());
        assert!(normalizar_lineas(&[l(1, MAXIMO_CANTIDAD), l(1, 1)]).is_err());
        let muchas: Vec<_> = (1..=MAXIMO_LINEAS as u64 + 1).map(|i| l(i, 1)).collect();
        assert!(normalizar_lineas(&muchas).is_err());
    }

    #[test]
    fn solo_cuenta_existencias_del_stock_propio() {
        assert!(cuenta_existencias(true, ORIGEN_ALMACEN_PROPIO));
        assert!(!cuenta_existencias(false, ORIGEN_ALMACEN_PROPIO));
        assert!(!cuenta_existencias(true, ORIGEN_VENDEDOR));
    }

    #[test]
    fn disponibles_descuentan_lo_reservado() {
        let d = disponibles_por_almacen(&[(1, 10, 3), (2, 2, 5), (1, 1, 0)]);
        assert_eq!(d.get(&1), Some(&8));
        assert_eq!(d.get(&2), Some(&0));
    }

    #[test]
    fn origen_vendedor_si_alguna_linea_sale_de_el() {
        assert_eq!(
            origen_de_la_orden(["almacen_propio", "vendedor"]),
            ORIGEN_VENDEDOR
        );
        assert_eq!(
            origen_de_la_orden(["almacen_propio"]),
            ORIGEN_ALMACEN_PROPIO
        );
        assert_eq!(origen_de_la_orden([]), ORIGEN_ALMACEN_PROPIO);
    }

    #[test]
    fn elige_el_almacen_que_cubre_todas_las_lineas() {
        let a: BTreeMap<u64, u64> = [(1, 5), (2, 10)].into();
        let b: BTreeMap<u64, u64> = [(1, 1), (2, 3)].into();
        assert_eq!(
            almacen_que_cubre(&[(4, a.clone()), (2, b.clone())]),
            Some(2)
        );
        assert_eq!(almacen_que_cubre(&[(4, a), (4, b)]), None);
        assert_eq!(almacen_que_cubre(&[]), None);
    }

    #[test]
    fn el_plazo_salta_los_fines_de_semana() {
        let viernes = NaiveDate::from_ymd_opt(2026, 12, 18).expect("fecha");
        assert_eq!(
            plazo_entrega(viernes, 2),
            NaiveDate::from_ymd_opt(2026, 12, 22).expect("fecha")
        );
        let martes = NaiveDate::from_ymd_opt(2026, 12, 15).expect("fecha");
        assert_eq!(
            plazo_entrega(martes, dias_de_plazo(ORIGEN_ALMACEN_PROPIO)),
            NaiveDate::from_ymd_opt(2026, 12, 17).expect("fecha")
        );
        assert_eq!(dias_de_plazo(ORIGEN_VENDEDOR), 4);
    }
}

// ---------------------------------------------------------------------------------------------
// Vendedores externos, comisiones y valoraciones (RL2 §3, §5) [PROPUESTA · RL2]
// ---------------------------------------------------------------------------------------------

/// Plazo, en días laborables, de una orden que sale de un vendedor externo
/// **[PROVISIONAL · PI-120]**.
pub const DIAS_PLAZO_VENDEDOR: u32 = 4;

/// Estado de un vendedor. Solo opera (publica ofertas y vende) el `activo`
/// (**[PROVISIONAL · PI-123]**: la cuenta no sirve hasta que Ventas aprueba el alta a mano).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoVendedor {
    Pendiente,
    Activo,
    Rechazado,
    Suspendido,
}

impl EstadoVendedor {
    pub fn como_texto(self) -> &'static str {
        match self {
            Self::Pendiente => "pendiente",
            Self::Activo => "activo",
            Self::Rechazado => "rechazado",
            Self::Suspendido => "suspendido",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        [
            Self::Pendiente,
            Self::Activo,
            Self::Rechazado,
            Self::Suspendido,
        ]
        .into_iter()
        .find(|e| e.como_texto() == t)
    }

    /// Cambios que puede hacer Ventas: aprobar o rechazar una solicitud, suspender a un vendedor
    /// activo y reactivar a uno suspendido.
    pub fn puede_pasar_a(self, destino: Self) -> bool {
        matches!(
            (self, destino),
            (Self::Pendiente, Self::Activo | Self::Rechazado)
                | (Self::Activo, Self::Suspendido)
                | (Self::Suspendido, Self::Activo)
        )
    }
}

/// Comprueba un CIF o NIF: nueve caracteres, letras y números (PI-97). Lo devuelve en mayúsculas.
pub fn validar_documento_fiscal(cif: &str) -> Resultado<String> {
    let c = cif.trim().to_ascii_uppercase();
    if c.len() == 9 && c.bytes().all(|b| b.is_ascii_alphanumeric()) {
        Ok(c)
    } else {
        Err(ErrorNucleo::validacion(
            "documento_fiscal",
            "debe tener nueve letras o números (B12345678)",
        ))
    }
}

/// Comisión de amaSón en porcentaje (0 a 100, dos decimales) a centésimas de punto.
pub fn comision_en_centesimas(porcentaje: f64) -> Resultado<u32> {
    let c = (porcentaje * 100.0).round();
    if !(0.0..=10_000.0).contains(&c) || (porcentaje * 100.0 - c).abs() > 1e-6 {
        return Err(ErrorNucleo::validacion(
            "comision_pct",
            "debe estar entre 0 y 100, con dos decimales como mucho",
        ));
    }
    Ok(c as u32)
}

/// Comisión de una venta en céntimos, redondeada al céntimo más cercano.
pub fn comision(total_cent: i64, centesimas: u32) -> i64 {
    (total_cent * i64::from(centesimas) + 5_000) / 10_000
}

/// Comprueba una valoración: de 1 a 5 y comentario de hasta 500 caracteres.
pub fn validar_valoracion(puntuacion: u8, comentario: Option<&str>) -> Resultado<Option<String>> {
    if !(1..=5).contains(&puntuacion) {
        return Err(ErrorNucleo::validacion("puntuacion", "va de 1 a 5"));
    }
    match comentario.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.chars().count() > 500 => Err(ErrorNucleo::validacion(
            "comentario",
            "admite hasta 500 caracteres",
        )),
        Some(t) => Ok(Some(t.to_string())),
    }
}

#[cfg(test)]
mod pruebas_vendedores {
    use super::*;

    #[test]
    fn estados_del_vendedor() {
        use EstadoVendedor::*;
        assert!(Pendiente.puede_pasar_a(Activo));
        assert!(Pendiente.puede_pasar_a(Rechazado));
        assert!(Activo.puede_pasar_a(Suspendido));
        assert!(Suspendido.puede_pasar_a(Activo));
        assert!(!Rechazado.puede_pasar_a(Activo));
        assert!(!Activo.puede_pasar_a(Pendiente));
        assert_eq!(EstadoVendedor::desde_texto("activo"), Some(Activo));
    }

    #[test]
    fn cif_comision_y_valoracion() {
        assert_eq!(
            validar_documento_fiscal(" b12345678 ").expect("válido"),
            "B12345678"
        );
        assert!(validar_documento_fiscal("B123").is_err());
        assert_eq!(comision_en_centesimas(12.5).expect("válida"), 1250);
        assert!(comision_en_centesimas(100.01).is_err());
        assert!(comision_en_centesimas(1.234).is_err());
        assert_eq!(comision(12_100, 1000), 1210);
        assert_eq!(comision(999, 1250), 125);
        assert!(validar_valoracion(0, None).is_err());
        assert!(validar_valoracion(6, None).is_err());
        assert_eq!(validar_valoracion(5, Some("  ")).expect("válida"), None);
    }
}
