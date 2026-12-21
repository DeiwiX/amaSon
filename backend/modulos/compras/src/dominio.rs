//! Dominio de las compras a proveedores: estados del pedido de compra, importes y código.
//!
//! Aquí no hay base de datos ni HTTP. Los importes son céntimos enteros y los porcentajes,
//! centésimas enteras (21 % → 2100), para no perder precisión (ADR-0007).

use chrono::NaiveDate;
use nucleo::{ErrorNucleo, Resultado};

/// Estado de un pedido de compra (modelo de datos, `compras_pedido.estado`).
///
/// ```text
/// borrador ──enviar──► enviado ──confirmar──► confirmado ──recibir──► recibido_parcial ──► recibido
///     │                   │                       │
///     └───────────────────┴───────cancelar────────┴──► cancelado ──reactivar──► borrador
/// ```
///
/// La recepción (`recibido_parcial`, `recibido`) llega con la segunda entrega de HU-49.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoCompra {
    Borrador,
    /// Se ha mandado al proveedor. Se marca a mano: mandarlo por correo está pendiente
    /// **[PROPUESTA · D-04]** (PI-86, ADR-0017).
    Enviado,
    /// El proveedor lo ha confirmado.
    Confirmado,
    RecibidoParcial,
    Recibido,
    /// La baja del pedido (PI-98): se puede reactivar.
    Cancelado,
}

impl EstadoCompra {
    pub const TODOS: [EstadoCompra; 6] = [
        EstadoCompra::Borrador,
        EstadoCompra::Enviado,
        EstadoCompra::Confirmado,
        EstadoCompra::RecibidoParcial,
        EstadoCompra::Recibido,
        EstadoCompra::Cancelado,
    ];

    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoCompra::Borrador => "borrador",
            EstadoCompra::Enviado => "enviado",
            EstadoCompra::Confirmado => "confirmado",
            EstadoCompra::RecibidoParcial => "recibido_parcial",
            EstadoCompra::Recibido => "recibido",
            EstadoCompra::Cancelado => "cancelado",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|e| e.como_texto() == texto)
    }

    /// Se pueden cambiar su cabecera y sus líneas: aún no se ha mandado al proveedor.
    pub fn editable(self) -> bool {
        self == EstadoCompra::Borrador
    }

    /// Se puede cancelar (dar de baja, PI-98): mientras no haya llegado nada.
    pub fn cancelable(self) -> bool {
        matches!(
            self,
            EstadoCompra::Borrador | EstadoCompra::Enviado | EstadoCompra::Confirmado
        )
    }

    /// Se puede eliminar definitivamente (PI-98, P-08): solo un borrador o un pedido cancelado,
    /// que nunca han recibido mercancía (RNF-08).
    pub fn eliminable(self) -> bool {
        matches!(self, EstadoCompra::Borrador | EstadoCompra::Cancelado)
    }

    /// Se puede recibir mercancía: el pedido se ha mandado al proveedor y aún falta algo.
    pub fn admite_recepcion(self) -> bool {
        matches!(
            self,
            EstadoCompra::Enviado | EstadoCompra::Confirmado | EstadoCompra::RecibidoParcial
        )
    }

    /// Indica si el pedido puede pasar de este estado a `destino` a mano, sin recepción.
    ///
    /// Solo `enviar` (borrador → enviado) y `confirmar` (enviado → confirmado). La cancelación y la
    /// reactivación van aparte, y los estados de recepción los pone la recepción.
    pub fn puede_pasar_a(self, destino: EstadoCompra) -> bool {
        matches!(
            (self, destino),
            (EstadoCompra::Borrador, EstadoCompra::Enviado)
                | (EstadoCompra::Enviado, EstadoCompra::Confirmado)
        )
    }
}

/// Estado de un pedido tras una recepción, según lo pedido y lo recibido en cada línea
/// (`(cantidad, cantidad_recibida)`): `recibido` si ha llegado todo y `recibido_parcial` si no.
pub fn estado_tras_recepcion(lineas: &[(u32, u32)]) -> EstadoCompra {
    if lineas.iter().all(|(pedida, recibida)| recibida >= pedida) {
        EstadoCompra::Recibido
    } else {
        EstadoCompra::RecibidoParcial
    }
}

/// Longitud máxima del número de albarán del proveedor.
pub const MAXIMO_ALBARAN: usize = 60;

/// Comprueba el número de albarán del proveedor: obligatorio, hasta [`MAXIMO_ALBARAN`]
/// caracteres y en una sola línea.
pub fn albaran_proveedor(valor: &str) -> Resultado<String> {
    let valor = valor.trim();
    if valor.is_empty() || valor.chars().count() > MAXIMO_ALBARAN || valor.contains(['\n', '\r']) {
        return Err(ErrorNucleo::validacion(
            "albaran_proveedor",
            format!(
                "indica el número del albarán del proveedor, hasta {MAXIMO_ALBARAN} caracteres"
            ),
        ));
    }
    Ok(valor.to_string())
}

/// Número máximo de líneas de un pedido de compra.
pub const MAXIMO_LINEAS: usize = 500;

/// Cantidad máxima de una línea.
pub const MAXIMO_CANTIDAD: u32 = 1_000_000;

/// Precio unitario máximo de una línea: un millón de euros.
pub const MAXIMO_PRECIO_CENT: i64 = 100_000_000;

/// Moneda de las compras. **[PROVISIONAL · PI-113]:** la primera versión trabaja solo en euros
/// (RNF-16); la moneda se guarda, pero no se convierte.
pub const MONEDA: &str = "EUR";

/// Comprueba la cantidad de una línea: entera y mayor que cero (PI-97).
pub fn cantidad(valor: u32) -> Resultado<u32> {
    if (1..=MAXIMO_CANTIDAD).contains(&valor) {
        Ok(valor)
    } else {
        Err(ErrorNucleo::validacion(
            "cantidad",
            format!("debe estar entre 1 y {MAXIMO_CANTIDAD}"),
        ))
    }
}

/// Comprueba un precio de compra: céntimos enteros, mayor o igual que cero (PI-97).
pub fn precio(centimos: i64) -> Resultado<i64> {
    if (0..=MAXIMO_PRECIO_CENT).contains(&centimos) {
        Ok(centimos)
    } else {
        Err(ErrorNucleo::validacion(
            "precio_unitario",
            format!("debe estar entre 0 y {MAXIMO_PRECIO_CENT} céntimos"),
        ))
    }
}

/// Divide redondeando la mitad hacia arriba (importes no negativos).
fn dividir_redondeando(a: i128, b: i128) -> i128 {
    (a + b / 2) / b
}

/// Importes de una línea o de un pedido, en céntimos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Importes {
    /// Cantidad × precio, sin impuestos.
    pub base: i64,
    /// IVA soportado.
    pub impuesto: i64,
    pub total: i64,
}

/// Calcula los importes de una línea: base = cantidad × precio; impuesto = base × porcentaje,
/// redondeado al céntimo.
pub fn importes_linea(
    cantidad: u32,
    precio_unitario_cent: i64,
    porcentaje_centesimas: i64,
) -> Importes {
    let base = i128::from(cantidad) * i128::from(precio_unitario_cent);
    let impuesto = dividir_redondeando(base * i128::from(porcentaje_centesimas), 10_000);
    let a_i64 = |v: i128| i64::try_from(v).unwrap_or(i64::MAX);
    Importes {
        base: a_i64(base),
        impuesto: a_i64(impuesto),
        total: a_i64(base + impuesto),
    }
}

/// Suma los importes de varias líneas.
pub fn sumar(lineas: &[Importes]) -> Importes {
    lineas.iter().fold(Importes::default(), |a, l| Importes {
        base: a.base.saturating_add(l.base),
        impuesto: a.impuesto.saturating_add(l.impuesto),
        total: a.total.saturating_add(l.total),
    })
}

/// Código visible de un pedido de compra: `COM-2026-000123` (PI-97).
pub fn codigo_compra(anio: i32, id: u64) -> String {
    format!("COM-{anio}-{id:06}")
}

/// Origen de las existencias de un artículo cuya mercancía guarda el vendedor (HU-21).
pub const ORIGEN_VENDEDOR: &str = "vendedor";

/// Comprueba que un artículo se puede comprar a un proveedor.
///
/// - Tiene que gestionar existencias propias (PI-16): lo comprado entra en el almacén.
/// - **[PROVISIONAL · PI-120]:** un artículo con origen `vendedor` no se compra; Logística
///   recoge la mercancía en el local del vendedor (RL2).
pub fn se_puede_comprar(gestiona_stock: bool, origen_stock: &str) -> Result<(), &'static str> {
    if !gestiona_stock {
        return Err("no lleva existencias en el almacén, así que no se compra");
    }
    if origen_stock == ORIGEN_VENDEDOR {
        return Err(
            "su mercancía la guarda el vendedor y la recoge Logística: no se compra (PI-120)",
        );
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Facturas de proveedor y pagos (HU-49, tercera parte; PI-101)
// ---------------------------------------------------------------------------------------------

/// Largo máximo del número que pone el proveedor en su factura (modelo de datos).
pub const MAXIMO_NUMERO_FACTURA: usize = 40;

/// Tipos de impuesto distintos como mucho en una factura de proveedor.
pub const MAXIMO_TIPOS_IMPUESTO: usize = 10;

/// Total máximo de una factura de proveedor: un millón de euros.
pub const MAXIMO_TOTAL_FACTURA_CENT: i64 = 100_000_000;

/// Diferencia máxima, en céntimos, entre el total y la suma del desglose (redondeos).
pub const TOLERANCIA_DESGLOSE_CENT: i64 = 1;

/// Largo máximo de la referencia de un pago (modelo de datos).
pub const MAXIMO_REFERENCIA_PAGO: usize = 80;

/// Métodos de pago a proveedores del modelo de datos (`compras_pago.metodo`).
pub const METODOS_PAGO: [&str; 4] = ["transferencia", "tarjeta", "efectivo", "domiciliacion"];

/// Comprueba el número de la factura del proveedor: obligatorio y de hasta 40 caracteres.
pub fn numero_factura(valor: &str) -> Resultado<String> {
    let valor = valor.trim();
    if valor.is_empty() || valor.chars().count() > MAXIMO_NUMERO_FACTURA {
        return Err(ErrorNucleo::validacion(
            "numero_proveedor",
            format!(
                "indica el número de la factura del proveedor (hasta {MAXIMO_NUMERO_FACTURA} caracteres)"
            ),
        ));
    }
    Ok(valor.to_string())
}

/// Comprueba el método de pago.
pub fn metodo_pago(valor: &str) -> Resultado<&'static str> {
    METODOS_PAGO
        .iter()
        .find(|m| **m == valor.trim())
        .copied()
        .ok_or_else(|| {
            ErrorNucleo::validacion(
                "metodo",
                "debe ser transferencia, tarjeta, efectivo o domiciliacion",
            )
        })
}

/// Una fila del desglose de IVA de una factura de proveedor, en céntimos y centésimas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TipoImpuesto {
    /// Porcentaje en centésimas (21 % → 2100).
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// Comprueba el total y el desglose de IVA de una factura de proveedor (PI-101):
///
/// - el total está entre 1 céntimo y [`MAXIMO_TOTAL_FACTURA_CENT`];
/// - hay entre 1 y [`MAXIMO_TIPOS_IMPUESTO`] tipos, sin repetir, entre 0 % y 100 %;
/// - bases y cuotas no son negativas;
/// - la suma de bases y cuotas es el total, con [`TOLERANCIA_DESGLOSE_CENT`] de margen.
pub fn validar_desglose(total_cent: i64, desglose: &[TipoImpuesto]) -> Resultado<()> {
    if total_cent <= 0 || total_cent > MAXIMO_TOTAL_FACTURA_CENT {
        return Err(ErrorNucleo::validacion(
            "total",
            format!("debe estar entre 1 y {MAXIMO_TOTAL_FACTURA_CENT} céntimos"),
        ));
    }
    if desglose.is_empty() || desglose.len() > MAXIMO_TIPOS_IMPUESTO {
        return Err(ErrorNucleo::validacion(
            "impuestos",
            format!("indica entre 1 y {MAXIMO_TIPOS_IMPUESTO} tipos de IVA"),
        ));
    }
    let mut porcentajes: Vec<i64> = desglose.iter().map(|t| t.porcentaje_centesimas).collect();
    porcentajes.sort_unstable();
    if porcentajes.windows(2).any(|w| w[0] == w[1]) {
        return Err(ErrorNucleo::validacion(
            "impuestos",
            "cada tipo de IVA solo puede aparecer una vez",
        ));
    }
    let mut suma: i64 = 0;
    for t in desglose {
        if !(0..=10_000).contains(&t.porcentaje_centesimas) {
            return Err(ErrorNucleo::validacion(
                "impuestos",
                "el porcentaje debe estar entre 0 y 100",
            ));
        }
        if t.base_cent < 0 || t.cuota_cent < 0 {
            return Err(ErrorNucleo::validacion(
                "impuestos",
                "las bases y las cuotas no pueden ser negativas",
            ));
        }
        suma = suma
            .saturating_add(t.base_cent)
            .saturating_add(t.cuota_cent);
    }
    if (suma - total_cent).abs() > TOLERANCIA_DESGLOSE_CENT {
        return Err(ErrorNucleo::validacion(
            "impuestos",
            format!("las bases más las cuotas suman {suma} céntimos y el total es {total_cent}"),
        ));
    }
    Ok(())
}

/// Estado de pago de una factura de proveedor, calculado a partir de sus pagos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoPago {
    Pendiente,
    Parcial,
    Pagada,
    /// Vencida y sin pagar del todo.
    Vencida,
}

impl EstadoPago {
    pub const TODOS: [EstadoPago; 4] = [
        EstadoPago::Pendiente,
        EstadoPago::Parcial,
        EstadoPago::Pagada,
        EstadoPago::Vencida,
    ];

    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoPago::Pendiente => "pendiente",
            EstadoPago::Parcial => "parcial",
            EstadoPago::Pagada => "pagada",
            EstadoPago::Vencida => "vencida",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|e| e.como_texto() == texto)
    }
}

/// Calcula el estado de pago: pagada si lo pagado cubre el total; vencida si no y el
/// vencimiento ya pasó; parcial si hay algo pagado; pendiente si no.
pub fn estado_pago(
    total_cent: i64,
    pagado_cent: i64,
    vencimiento: Option<chrono::NaiveDate>,
    hoy: chrono::NaiveDate,
) -> EstadoPago {
    if pagado_cent >= total_cent {
        EstadoPago::Pagada
    } else if vencimiento.is_some_and(|v| v < hoy) {
        EstadoPago::Vencida
    } else if pagado_cent > 0 {
        EstadoPago::Parcial
    } else {
        EstadoPago::Pendiente
    }
}

// ---------------------------------------------------------------------------------------------
// Pedido de compra automático (HU-49, cuarta parte; PI-99)
// ---------------------------------------------------------------------------------------------

/// Lo que pide una línea de un pedido de venta en preparación, o lo que le falta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Demanda {
    pub pedido_venta_id: u64,
    pub articulo_id: u64,
    pub cantidad: u32,
}

/// Calcula qué falta comprar para servir los pedidos de venta (PI-99).
///
/// - `demanda` va del pedido más antiguo al más nuevo: las existencias se reparten por
///   antigüedad.
/// - `libre` dice, por artículo, lo que hay en el almacén sin reservar más lo que falta por
///   recibir de compras abiertas que no son de ningún pedido de venta.
/// - `cubiertos` son los pares (pedido de venta, artículo) que ya tienen su compra abierta: no
///   gastan existencias ni se vuelven a pedir (así, revisar dos veces no duplica).
///
/// **[PROVISIONAL]:** es aproximado mientras pedidos y Marketplace no reserven existencias.
pub fn faltas(
    demanda: &[Demanda],
    libre: &std::collections::BTreeMap<u64, i64>,
    cubiertos: &std::collections::BTreeSet<(u64, u64)>,
) -> Vec<Demanda> {
    let mut libre = libre.clone();
    let mut faltas: Vec<Demanda> = Vec::new();
    for d in demanda {
        if cubiertos.contains(&(d.pedido_venta_id, d.articulo_id)) {
            continue;
        }
        let queda = libre.entry(d.articulo_id).or_insert(0);
        let usa = (*queda).clamp(0, i64::from(d.cantidad));
        *queda -= usa;
        let falta = u32::try_from(i64::from(d.cantidad) - usa).unwrap_or(0);
        if falta == 0 {
            continue;
        }
        match faltas
            .iter_mut()
            .find(|f| f.pedido_venta_id == d.pedido_venta_id && f.articulo_id == d.articulo_id)
        {
            Some(f) => f.cantidad = f.cantidad.saturating_add(falta),
            None => faltas.push(Demanda {
                cantidad: falta,
                ..*d
            }),
        }
    }
    faltas
}

// ---------------------------------------------------------------------------------------------
// Exportación para la gestoría (PI-101) [PROVISIONAL · D-06]
// ---------------------------------------------------------------------------------------------

/// Importe en céntimos como lo escribe Excel en español: `1234,56` (sin separador de miles).
pub fn importe_csv(centimos: i64) -> String {
    let signo = if centimos < 0 { "-" } else { "" };
    let absoluto = centimos.unsigned_abs();
    format!("{signo}{},{:02}", absoluto / 100, absoluto % 100)
}

/// Fecha como la lee Excel en español: `dd/mm/aaaa`.
pub fn fecha_csv(fecha: NaiveDate) -> String {
    fecha.format("%d/%m/%Y").to_string()
}

/// Un campo de CSV: entre comillas si lleva `;`, comillas o saltos de línea, y con un apóstrofo
/// delante si empieza como una fórmula (`=`, `+`, `-`, `@`), para que Excel no la ejecute. Los
/// importes no pasan por aquí: los números negativos se escriben tal cual.
fn campo_csv(texto: &str) -> String {
    let texto = if texto.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{texto}")
    } else {
        texto.to_string()
    };
    if texto.contains([';', '"', '\n', '\r']) {
        format!("\"{}\"", texto.replace('"', "\"\""))
    } else {
        texto
    }
}

/// Celda de una exportación: texto (se protege) o número ya formateado (va tal cual).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Celda {
    Texto(String),
    Numero(String),
}

impl Celda {
    pub fn texto(valor: impl Into<String>) -> Self {
        Self::Texto(valor.into())
    }

    pub fn importe(centimos: i64) -> Self {
        Self::Numero(importe_csv(centimos))
    }

    pub fn fecha(fecha: NaiveDate) -> Self {
        Self::Numero(fecha_csv(fecha))
    }
}

/// CSV que abre Excel en español sin preguntar: UTF-8 con BOM, separado por `;` y con saltos de
/// línea `\r\n` [PROVISIONAL · D-06: CSV en vez de .xlsx, sin dependencias nuevas (RNF-03)].
pub fn csv(cabecera: &[&str], filas: &[Vec<Celda>]) -> Vec<u8> {
    let mut salida = String::from("\u{feff}");
    let linea = |celdas: Vec<String>| celdas.join(";") + "\r\n";
    salida.push_str(&linea(cabecera.iter().map(|c| campo_csv(c)).collect()));
    for fila in filas {
        salida.push_str(&linea(
            fila.iter()
                .map(|c| match c {
                    Celda::Texto(t) => campo_csv(t),
                    Celda::Numero(n) => n.clone(),
                })
                .collect(),
        ));
    }
    salida.into_bytes()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    // T-COMP-A02
    #[test]
    fn estados_y_transiciones() {
        use EstadoCompra::*;
        for e in EstadoCompra::TODOS {
            assert_eq!(EstadoCompra::desde_texto(e.como_texto()), Some(e));
        }
        assert_eq!(EstadoCompra::desde_texto("otro"), None);
        assert!(Borrador.puede_pasar_a(Enviado));
        assert!(Enviado.puede_pasar_a(Confirmado));
        assert!(!Borrador.puede_pasar_a(Confirmado));
        assert!(!Confirmado.puede_pasar_a(Enviado));
        assert!(!Enviado.puede_pasar_a(Enviado));
        assert!(!Cancelado.puede_pasar_a(Enviado));
        assert!(!RecibidoParcial.puede_pasar_a(Recibido));
        assert!(Borrador.editable());
        assert!(!Enviado.editable());
        for e in [Borrador, Enviado, Confirmado] {
            assert!(e.cancelable());
        }
        for e in [RecibidoParcial, Recibido, Cancelado] {
            assert!(!e.cancelable());
        }
        assert!(Borrador.eliminable());
        assert!(Cancelado.eliminable());
        assert!(!Enviado.eliminable());
        assert!(!Recibido.eliminable());
    }

    // T-COMP-A02
    #[test]
    fn recepcion_parcial_y_total() {
        use EstadoCompra::*;
        for e in [Enviado, Confirmado, RecibidoParcial] {
            assert!(e.admite_recepcion());
        }
        for e in [Borrador, Recibido, Cancelado] {
            assert!(!e.admite_recepcion());
        }
        assert_eq!(estado_tras_recepcion(&[(3, 3), (2, 1)]), RecibidoParcial);
        assert_eq!(estado_tras_recepcion(&[(3, 3), (2, 2)]), Recibido);
        assert_eq!(albaran_proveedor("  ALB-77 ").expect("válido"), "ALB-77");
        assert!(albaran_proveedor(" ").is_err());
        assert!(albaran_proveedor("a\nb").is_err());
        assert!(albaran_proveedor(&"x".repeat(MAXIMO_ALBARAN + 1)).is_err());
    }

    #[test]
    fn cantidades_y_precios() {
        assert!(cantidad(0).is_err());
        assert_eq!(cantidad(3).expect("válida"), 3);
        assert!(cantidad(MAXIMO_CANTIDAD + 1).is_err());
        assert_eq!(precio(0).expect("válido"), 0);
        assert!(precio(-1).is_err());
        assert!(precio(MAXIMO_PRECIO_CENT + 1).is_err());
    }

    #[test]
    fn importes_con_iva() {
        // 3 × 4,99 € al 21 %: base 14,97 €, IVA 3,1437 → 3,14 €.
        let l = importes_linea(3, 499, 2100);
        assert_eq!(
            l,
            Importes {
                base: 1497,
                impuesto: 314,
                total: 1811
            }
        );
        // Redondeo de la mitad hacia arriba: 0,05 € al 10 % = 0,005 € → 0,01 €.
        assert_eq!(importes_linea(1, 5, 1000).impuesto, 1);
        let total = sumar(&[l, importes_linea(2, 1000, 400)]);
        assert_eq!(total.base, 1497 + 2000);
        assert_eq!(total.impuesto, 314 + 80);
        assert_eq!(total.total, total.base + total.impuesto);
    }

    // T-COMP-A01 (PI-97)
    #[test]
    fn codigo_con_prefijo_y_anio() {
        assert_eq!(codigo_compra(2026, 1), "COM-2026-000001");
        assert_eq!(codigo_compra(2027, 1_234_567), "COM-2027-1234567");
    }

    // T-COMP-D02 (PI-120)
    #[test]
    fn que_articulos_se_compran() {
        assert!(se_puede_comprar(true, "almacen_propio").is_ok());
        assert!(se_puede_comprar(false, "almacen_propio").is_err());
        assert!(se_puede_comprar(true, ORIGEN_VENDEDOR).is_err());
    }

    // T-COMP-A03 (PI-101)
    #[test]
    fn desglose_de_iva() {
        let t = |p, b, c| TipoImpuesto {
            porcentaje_centesimas: p,
            base_cent: b,
            cuota_cent: c,
        };
        assert!(validar_desglose(12_100, &[t(2100, 10_000, 2_100)]).is_ok());
        assert!(validar_desglose(12_101, &[t(2100, 10_000, 2_100)]).is_ok());
        assert!(validar_desglose(12_102, &[t(2100, 10_000, 2_100)]).is_err());
        assert!(validar_desglose(0, &[t(2100, 0, 0)]).is_err());
        assert!(validar_desglose(100, &[]).is_err());
        assert!(validar_desglose(200, &[t(2100, 100, 0), t(2100, 100, 0)]).is_err());
        assert!(validar_desglose(100, &[t(10_001, 100, 0)]).is_err());
        assert!(validar_desglose(11_500, &[t(2100, 5_000, 1_050), t(1000, 5_000, 350)]).is_err());
        assert!(validar_desglose(11_550, &[t(2100, 5_000, 1_050), t(1000, 5_000, 500)]).is_ok());
    }

    // T-COMP-A04
    #[test]
    fn estado_de_pago() {
        let hoy = chrono::NaiveDate::from_ymd_opt(2026, 12, 17).expect("fecha");
        let ayer = hoy.pred_opt();
        assert_eq!(estado_pago(100, 0, None, hoy), EstadoPago::Pendiente);
        assert_eq!(estado_pago(100, 40, Some(hoy), hoy), EstadoPago::Parcial);
        assert_eq!(estado_pago(100, 40, ayer, hoy), EstadoPago::Vencida);
        assert_eq!(estado_pago(100, 100, ayer, hoy), EstadoPago::Pagada);
        for e in EstadoPago::TODOS {
            assert_eq!(EstadoPago::desde_texto(e.como_texto()), Some(e));
        }
        assert!(metodo_pago("transferencia").is_ok());
        assert!(metodo_pago("bizum").is_err());
        assert!(numero_factura("  ").is_err());
        assert_eq!(numero_factura(" F-1 ").expect("válido"), "F-1");
    }

    // T-COMP-A05 (PI-99) [PROVISIONAL · D-02, PI-120]
    #[test]
    fn faltas_por_antiguedad() {
        use std::collections::{BTreeMap, BTreeSet};
        let d = |pedido_venta_id, articulo_id, cantidad| Demanda {
            pedido_venta_id,
            articulo_id,
            cantidad,
        };
        // Hay 5 tazas (artículo 1): el pedido 10 se sirve, al 11 le faltan 3 y al 12, 4.
        let demanda = [d(10, 1, 4), d(11, 1, 4), d(11, 2, 1), d(12, 1, 4)];
        let libre = BTreeMap::from([(1, 5), (2, 1)]);
        let f = faltas(&demanda, &libre, &BTreeSet::new());
        assert_eq!(f, vec![d(11, 1, 3), d(12, 1, 4)]);
        // El pedido 11 ya tiene su compra: no gasta existencias y el 12 se sirve en parte.
        let f = faltas(&demanda, &libre, &BTreeSet::from([(11, 1)]));
        assert_eq!(f, vec![d(12, 1, 3)]);
        // Sin existencias registradas falta todo; dos líneas del mismo artículo se suman.
        let f = faltas(
            &[d(20, 3, 2), d(20, 3, 1)],
            &BTreeMap::new(),
            &BTreeSet::new(),
        );
        assert_eq!(f, vec![d(20, 3, 3)]);
    }

    #[test]
    fn exportacion_csv() {
        assert_eq!(importe_csv(123_456), "1234,56");
        assert_eq!(importe_csv(5), "0,05");
        assert_eq!(importe_csv(-1_050), "-10,50");
        let fecha = NaiveDate::from_ymd_opt(2026, 12, 5).expect("fecha válida");
        assert_eq!(fecha_csv(fecha), "05/12/2026");
        let datos = csv(
            &["Número", "Total"],
            &[
                vec![Celda::texto("F;1"), Celda::importe(-100)],
                vec![Celda::texto("=SUMA(A1)"), Celda::importe(12_100)],
                vec![Celda::texto("dice \"hola\""), Celda::fecha(fecha)],
            ],
        );
        let texto = String::from_utf8(datos).expect("UTF-8");
        assert_eq!(
            texto,
            "\u{feff}Número;Total\r\n\"F;1\";-1,00\r\n'=SUMA(A1);121,00\r\n\"dice \"\"hola\"\"\";05/12/2026\r\n"
        );
    }
}
