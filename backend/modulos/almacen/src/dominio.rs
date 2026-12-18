//! Reglas de negocio puras del almacén: códigos, tipos de ubicación y de movimiento, cantidades
//! y umbral de existencias bajas. Sin BD ni HTTP.

use nucleo::{ErrorNucleo, Resultado};

/// Cantidad máxima de un movimiento.
pub const MAXIMO_CANTIDAD: i64 = 1_000_000;

/// Umbral de existencias bajas si el artículo no tiene uno propio ni hay parámetro (PI-100).
pub const UMBRAL_POR_DEFECTO: u32 = 50;

/// Clave del parámetro con el umbral por defecto (PI-100).
pub const PARAMETRO_UMBRAL: &str = "stock.minimo_defecto";

/// Estado de una ficha (PI-98).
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

/// Uso de una ubicación (PI-17, PI-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoUbicacion {
    Articulos,
    Paquetes,
    Devoluciones,
    Cancelados,
    Muelle,
}

impl TipoUbicacion {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoUbicacion::Articulos => "articulos",
            TipoUbicacion::Paquetes => "paquetes",
            TipoUbicacion::Devoluciones => "devoluciones",
            TipoUbicacion::Cancelados => "cancelados",
            TipoUbicacion::Muelle => "muelle",
        }
    }
}

/// Tipo de movimiento de existencias (PI-19, PI-22).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoMovimiento {
    /// Llega mercancía (compra o reposición).
    Entrada,
    /// Sale mercancía (por orden de ruta, PI-19).
    Salida,
    /// Corrección a mano, en positivo o en negativo.
    Ajuste,
    /// Vuelve mercancía de un cliente.
    Devolucion,
    /// Recuento: se indica lo contado y el movimiento es la diferencia (PI-22).
    Inventario,
    /// Rotura, pérdida o caducidad.
    Merma,
}

impl TipoMovimiento {
    pub const TODOS: [TipoMovimiento; 6] = [
        TipoMovimiento::Entrada,
        TipoMovimiento::Salida,
        TipoMovimiento::Ajuste,
        TipoMovimiento::Devolucion,
        TipoMovimiento::Inventario,
        TipoMovimiento::Merma,
    ];

    pub fn como_texto(self) -> &'static str {
        match self {
            TipoMovimiento::Entrada => "entrada",
            TipoMovimiento::Salida => "salida",
            TipoMovimiento::Ajuste => "ajuste",
            TipoMovimiento::Devolucion => "devolucion",
            TipoMovimiento::Inventario => "inventario",
            TipoMovimiento::Merma => "merma",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|t| t.como_texto() == texto)
    }
}

/// Documento que origina un movimiento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigenMovimiento {
    /// Línea de compra (módulo `compras`).
    Compra(u64),
    /// Línea de albarán (módulo `facturacion`).
    Albaran(u64),
    /// Devolución (módulo `envios`).
    Devolucion(u64),
    /// Pedido comercial cuya reserva sale del almacén (módulo `envios`) **[PROVISIONAL · PI-120]**.
    Pedido(u64),
    Inventario,
    Manual,
}

impl OrigenMovimiento {
    pub fn tipo(self) -> &'static str {
        match self {
            OrigenMovimiento::Compra(_) => "compra",
            OrigenMovimiento::Albaran(_) => "albaran",
            OrigenMovimiento::Devolucion(_) => "devolucion",
            OrigenMovimiento::Pedido(_) => "pedido",
            OrigenMovimiento::Inventario => "inventario",
            OrigenMovimiento::Manual => "manual",
        }
    }

    pub fn id(self) -> Option<u64> {
        match self {
            OrigenMovimiento::Compra(id)
            | OrigenMovimiento::Albaran(id)
            | OrigenMovimiento::Devolucion(id)
            | OrigenMovimiento::Pedido(id) => Some(id),
            OrigenMovimiento::Inventario | OrigenMovimiento::Manual => None,
        }
    }
}

/// Comprueba un texto obligatorio de una línea.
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

/// Comprueba un código de almacén (hasta 20) o de ubicación (hasta 30, pasillo-estante-hueco):
/// letras sin tilde, cifras, guiones, puntos y guiones bajos; se guarda en mayúsculas.
pub fn codigo(campo: &str, valor: &str, maximo: usize) -> Resultado<String> {
    let codigo = valor.trim().to_ascii_uppercase();
    let valido = (1..=maximo).contains(&codigo.len())
        && codigo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if valido {
        Ok(codigo)
    } else {
        Err(ErrorNucleo::validacion(
            campo,
            format!(
                "admite hasta {maximo} letras sin tilde, cifras, guiones, puntos o guiones bajos"
            ),
        ))
    }
}

/// Variación con signo que produce un movimiento sobre las existencias que había.
///
/// - Entrada y devolución suman la cantidad indicada (positiva).
/// - Salida y merma restan la cantidad indicada (positiva).
/// - Ajuste suma la cantidad tal cual, positiva o negativa, nunca cero.
/// - Inventario recibe lo contado (cero o más) y la variación es la diferencia con lo que había;
///   puede ser cero si el recuento coincide.
///
/// Todas las cantidades son enteras (PI-97). Las existencias nunca quedan en negativo.
pub fn variacion(tipo: TipoMovimiento, cantidad: i64, existencias: u32) -> Resultado<i64> {
    let fuera = |texto: &str| Err(ErrorNucleo::validacion("cantidad", texto.to_string()));
    let variacion = match tipo {
        TipoMovimiento::Entrada | TipoMovimiento::Devolucion => {
            if !(1..=MAXIMO_CANTIDAD).contains(&cantidad) {
                return fuera("debe ser mayor que cero");
            }
            cantidad
        }
        TipoMovimiento::Salida | TipoMovimiento::Merma => {
            if !(1..=MAXIMO_CANTIDAD).contains(&cantidad) {
                return fuera("debe ser mayor que cero");
            }
            -cantidad
        }
        TipoMovimiento::Ajuste => {
            if cantidad == 0 || cantidad.abs() > MAXIMO_CANTIDAD {
                return fuera("un ajuste suma o resta: no puede ser cero");
            }
            cantidad
        }
        TipoMovimiento::Inventario => {
            if !(0..=MAXIMO_CANTIDAD).contains(&cantidad) {
                return fuera("lo contado no puede ser negativo");
            }
            cantidad - i64::from(existencias)
        }
    };
    if i64::from(existencias) + variacion < 0 {
        return Err(ErrorNucleo::Conflicto(format!(
            "no hay existencias suficientes: hay {existencias}"
        )));
    }
    Ok(variacion)
}

/// Umbral de existencias bajas de un artículo: el suyo o, si no tiene, el general (PI-100).
pub fn umbral(propio: Option<u32>, general: u32) -> u32 {
    propio.unwrap_or(general)
}

/// Indica si unas existencias están por debajo del umbral (PI-100: «menos de 50» es bajo).
pub fn bajo_minimo(existencias: u32, umbral: u32) -> bool {
    existencias < umbral
}

#[cfg(test)]
mod pruebas {
    use super::*;

    // T-ALM-A01
    #[test]
    fn pi22_la_variacion_lleva_el_signo_del_tipo() {
        assert_eq!(variacion(TipoMovimiento::Entrada, 5, 0).ok(), Some(5));
        assert_eq!(variacion(TipoMovimiento::Devolucion, 2, 1).ok(), Some(2));
        assert_eq!(variacion(TipoMovimiento::Salida, 3, 10).ok(), Some(-3));
        assert_eq!(variacion(TipoMovimiento::Merma, 1, 1).ok(), Some(-1));
        assert_eq!(variacion(TipoMovimiento::Ajuste, -4, 4).ok(), Some(-4));
        assert_eq!(variacion(TipoMovimiento::Ajuste, 4, 4).ok(), Some(4));
        assert_eq!(variacion(TipoMovimiento::Inventario, 12, 10).ok(), Some(2));
        assert_eq!(variacion(TipoMovimiento::Inventario, 7, 10).ok(), Some(-3));
        assert_eq!(variacion(TipoMovimiento::Inventario, 10, 10).ok(), Some(0));
    }

    // T-ALM-A02
    #[test]
    fn rf31_no_hay_cantidades_imposibles_ni_existencias_negativas() {
        assert!(variacion(TipoMovimiento::Entrada, 0, 0).is_err());
        assert!(variacion(TipoMovimiento::Salida, -3, 10).is_err());
        assert!(variacion(TipoMovimiento::Ajuste, 0, 10).is_err());
        assert!(variacion(TipoMovimiento::Inventario, -1, 10).is_err());
        assert!(variacion(TipoMovimiento::Entrada, MAXIMO_CANTIDAD + 1, 0).is_err());
        assert!(matches!(
            variacion(TipoMovimiento::Salida, 11, 10),
            Err(ErrorNucleo::Conflicto(_))
        ));
        assert!(matches!(
            variacion(TipoMovimiento::Ajuste, -11, 10),
            Err(ErrorNucleo::Conflicto(_))
        ));
    }

    // T-ALM-A03
    #[test]
    fn rf117_umbral_propio_o_general() {
        assert_eq!(umbral(Some(5), 50), 5);
        assert_eq!(umbral(None, 50), 50);
        assert_eq!(umbral(None, 8), 8);
        assert_eq!(umbral(Some(0), 50), 0);
        assert!(bajo_minimo(49, 50));
        assert!(!bajo_minimo(50, 50));
        assert!(!bajo_minimo(0, 0));
    }

    #[test]
    fn codigos_en_mayusculas() {
        assert_eq!(
            codigo("codigo", " a-01-03 ", 30).ok().as_deref(),
            Some("A-01-03")
        );
        assert!(codigo("codigo", "pasillo 1", 30).is_err());
        assert!(codigo("codigo", "", 20).is_err());
        assert!(codigo("codigo", &"A".repeat(21), 20).is_err());
    }

    #[test]
    fn tipos_ida_y_vuelta() {
        for t in TipoMovimiento::TODOS {
            assert_eq!(TipoMovimiento::desde_texto(t.como_texto()), Some(t));
        }
        assert_eq!(OrigenMovimiento::Compra(3).tipo(), "compra");
        assert_eq!(OrigenMovimiento::Compra(3).id(), Some(3));
        assert_eq!(OrigenMovimiento::Manual.id(), None);
    }
}
