//! Dominio de los pedidos comerciales: estados (PI-12), canales (PI-10) e importes (RF-18).
//!
//! Aquí no hay base de datos ni HTTP. Los importes son céntimos enteros y los porcentajes,
//! centésimas enteras (21 % → 2100), para no perder precisión (ADR-0007).

use nucleo::{ErrorNucleo, Resultado};

/// Por dónde llegó el pedido. Todos se registran igual (PI-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Canal {
    Portal,
    Telefono,
    Correo,
    Otro,
    /// Compra confirmada en el escaparate del Marketplace (RF-143) **[PROPUESTA · RL2]**.
    Marketplace,
}

impl Canal {
    pub fn como_texto(self) -> &'static str {
        match self {
            Canal::Portal => "portal",
            Canal::Telefono => "telefono",
            Canal::Correo => "correo",
            Canal::Otro => "otro",
            Canal::Marketplace => "marketplace",
        }
    }
}

/// Estado de un pedido: los de PI-12 y la cancelación (RF-74).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoPedido {
    EnPreparacion,
    Preparado,
    Enviado,
    EnReparto,
    Recibido,
    /// Problema o fallo (PI-12).
    Problema,
    Cancelado,
}

impl EstadoPedido {
    pub const TODOS: [EstadoPedido; 7] = [
        EstadoPedido::EnPreparacion,
        EstadoPedido::Preparado,
        EstadoPedido::Enviado,
        EstadoPedido::EnReparto,
        EstadoPedido::Recibido,
        EstadoPedido::Problema,
        EstadoPedido::Cancelado,
    ];

    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoPedido::EnPreparacion => "en_preparacion",
            EstadoPedido::Preparado => "preparado",
            EstadoPedido::Enviado => "enviado",
            EstadoPedido::EnReparto => "en_reparto",
            EstadoPedido::Recibido => "recibido",
            EstadoPedido::Problema => "problema",
            EstadoPedido::Cancelado => "cancelado",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|e| e.como_texto() == texto)
    }

    /// Se pueden cambiar sus líneas, su dirección y sus observaciones: aún no se ha preparado.
    pub fn editable(self) -> bool {
        self == EstadoPedido::EnPreparacion
    }

    /// Se puede cancelar (RF-74): todo salvo lo ya recibido o cancelado, también en reparto.
    pub fn cancelable(self) -> bool {
        !matches!(self, EstadoPedido::Recibido | EstadoPedido::Cancelado)
    }

    /// Indica si el pedido puede pasar de este estado a `destino` a mano.
    ///
    /// **[PROVISIONAL] PI-12:** el orden de los estados sale de PI-12 (en preparación → preparado →
    /// enviado → en reparto → recibido) más «problema», al que se llega desde cualquier estado
    /// abierto y del que se vuelve a cualquiera de ellos. Los pedidos del Marketplace siguen a su
    /// orden de envío ([`EstadoPedido::desde_estado_envio`]) y no se avanzan a mano desde la
    /// pantalla. La cancelación va aparte (RF-74).
    pub fn puede_pasar_a(self, destino: EstadoPedido) -> bool {
        use EstadoPedido::*;
        match (self, destino) {
            (a, b) if a == b => false,
            (_, Cancelado) | (Recibido | Cancelado, _) => false,
            (EnPreparacion, Preparado)
            | (Preparado, EnPreparacion | Enviado)
            | (Enviado, EnReparto)
            | (EnReparto, Recibido)
            | (_, Problema) => true,
            (Problema, EnPreparacion | Preparado | Enviado | EnReparto | Recibido) => true,
            _ => false,
        }
    }
}

impl EstadoPedido {
    /// Estado del pedido que corresponde al estado de su orden de envío de entrega (PI-12,
    /// equivalencia del 16 dic 2026, ADR-0023). `None` si el texto no es un estado de entrega.
    ///
    /// Mientras Logística no ha preparado la mercancía (`recibida`, `en_preparacion`,
    /// `recogida_pendiente`, `recogida`), el pedido sigue en preparación; `en_transito` es
    /// «preparado» (preparado y asignado a ruta); `en_reparto` es «en reparto»; `entregada`,
    /// «recibido»; `incidencia`, «problema»; y `cancelada`, «cancelado» (RF-74).
    /// **[PROVISIONAL · PI-12]** `en_punto` (espera en el punto de recogida, RF-64) no está en
    /// la equivalencia: cuenta como «en reparto» porque el cliente todavía no lo tiene.
    pub fn desde_estado_envio(estado: &str) -> Option<Self> {
        use EstadoPedido::*;
        Some(match estado {
            "recibida" | "en_preparacion" | "recogida_pendiente" | "recogida" => EnPreparacion,
            "en_transito" => Preparado,
            "en_reparto" | "en_punto" => EnReparto,
            "entregada" => Recibido,
            "incidencia" => Problema,
            "cancelada" => Cancelado,
            _ => return None,
        })
    }
}

/// Número máximo de líneas de un pedido.
pub const MAXIMO_LINEAS: usize = 500;

/// Cantidad máxima de una línea.
pub const MAXIMO_CANTIDAD: u32 = 1_000_000;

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

/// Comprueba un descuento entre 0 y 100 % con dos decimales como mucho y lo devuelve en
/// centésimas (12,5 % → 1250).
pub fn descuento(valor: f64) -> Resultado<u32> {
    let error = || {
        ErrorNucleo::validacion(
            "descuento_pct",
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

/// Divide redondeando la mitad hacia arriba (importes no negativos).
fn dividir_redondeando(a: i128, b: i128) -> i128 {
    (a + b / 2) / b
}

/// Importes de una línea, en céntimos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportesLinea {
    /// Cantidad × precio, menos el descuento, sin impuestos.
    pub base: i64,
    pub impuesto: i64,
    pub total: i64,
}

/// Calcula los importes de una línea: base = cantidad × precio × (1 − descuento), redondeada al
/// céntimo; impuesto = base × porcentaje, redondeado al céntimo (RF-18).
pub fn importes_linea(
    cantidad: u32,
    precio_unitario_cent: i64,
    descuento_centesimas: i64,
    porcentaje_centesimas: i64,
) -> ImportesLinea {
    let bruto = i128::from(cantidad) * i128::from(precio_unitario_cent);
    let base = dividir_redondeando(bruto * i128::from(10_000 - descuento_centesimas), 10_000);
    let impuesto = dividir_redondeando(base * i128::from(porcentaje_centesimas), 10_000);
    let a_i64 = |v: i128| i64::try_from(v).unwrap_or(i64::MAX);
    ImportesLinea {
        base: a_i64(base),
        impuesto: a_i64(impuesto),
        total: a_i64(base + impuesto),
    }
}

/// Suma los importes de varias líneas.
pub fn sumar(lineas: &[ImportesLinea]) -> ImportesLinea {
    lineas
        .iter()
        .fold(ImportesLinea::default(), |a, l| ImportesLinea {
            base: a.base.saturating_add(l.base),
            impuesto: a.impuesto.saturating_add(l.impuesto),
            total: a.total.saturating_add(l.total),
        })
}

/// Código visible de un pedido: `PED-2026-000123`.
pub fn codigo_pedido(anio: i32, id: u64) -> String {
    format!("PED-{anio}-{id:06}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_estado_del_envio_se_traduce_al_del_pedido() {
        use EstadoPedido::*;
        for (envio, pedido) in [
            ("recibida", EnPreparacion),
            ("en_preparacion", EnPreparacion),
            ("recogida", EnPreparacion),
            ("en_transito", Preparado),
            ("en_reparto", EnReparto),
            ("en_punto", EnReparto),
            ("entregada", Recibido),
            ("incidencia", Problema),
            ("cancelada", Cancelado),
        ] {
            assert_eq!(
                EstadoPedido::desde_estado_envio(envio),
                Some(pedido),
                "{envio}"
            );
        }
        assert_eq!(EstadoPedido::desde_estado_envio("devuelta"), None);
        assert_eq!(EstadoPedido::desde_estado_envio("en_centro"), None);
    }

    #[test]
    fn pi12_solo_admite_las_transiciones_previstas() {
        // T-PED-A03
        // [PROVISIONAL · PI-12] Transiciones manuales del pedido comercial.
        use EstadoPedido::*;
        for e in EstadoPedido::TODOS {
            assert_eq!(EstadoPedido::desde_texto(e.como_texto()), Some(e));
        }
        let transiciones: [(EstadoPedido, &[EstadoPedido]); 7] = [
            (EnPreparacion, &[Preparado, Problema]),
            (Preparado, &[EnPreparacion, Enviado, Problema]),
            (Enviado, &[EnReparto, Problema]),
            (EnReparto, &[Recibido, Problema]),
            (Recibido, &[]),
            (
                Problema,
                &[EnPreparacion, Preparado, Enviado, EnReparto, Recibido],
            ),
            (Cancelado, &[]),
        ];
        for (origen, permitidos) in transiciones {
            for destino in EstadoPedido::TODOS {
                assert_eq!(
                    origen.puede_pasar_a(destino),
                    permitidos.contains(&destino),
                    "{origen:?} → {destino:?}"
                );
            }
        }
        assert!(EnReparto.cancelable());
        assert!(!Recibido.cancelable());
        assert!(!Cancelado.cancelable());
        assert!(EnPreparacion.editable());
        assert!(!Preparado.editable());
    }

    #[test]
    fn rf18_suma_los_impuestos_redondeados_de_tipos_distintos() {
        // T-PED-A02
        // 3 × 12,50 € con IVA del 21 %: 37,50 + 7,88 (7,875 redondeado) = 45,38.
        let l = importes_linea(3, 1250, 0, 2100);
        assert_eq!(
            l,
            ImportesLinea {
                base: 3750,
                impuesto: 788,
                total: 4538
            }
        );
        // 2 × 9,99 € con un 12,5 % de descuento: 17,4825 → 17,48; IVA 10 %: 1,748 → 1,75.
        let l2 = importes_linea(2, 999, 1250, 1000);
        assert_eq!(
            l2,
            ImportesLinea {
                base: 1748,
                impuesto: 175,
                total: 1923
            }
        );
        assert_eq!(
            sumar(&[l, l2]),
            ImportesLinea {
                base: 5498,
                impuesto: 963,
                total: 6461
            }
        );
        assert_eq!(importes_linea(5, 1000, 10_000, 2100).total, 0);
    }

    #[test]
    fn rf18_redondea_cada_linea_antes_de_sumar_el_pedido() {
        // T-PED-A01
        // Cada línea: 3 × 5 céntimos, con 50 % de descuento → 8 céntimos de base.
        // Su IVA al 21 % redondea a 2 céntimos. Redondear el pedido entero da otro total.
        let linea = importes_linea(3, 5, 5000, 2100);
        assert_eq!(
            sumar(&[linea, linea]),
            ImportesLinea {
                base: 16,
                impuesto: 4,
                total: 20,
            }
        );
    }

    #[test]
    fn rn22_valida_la_cantidad_y_el_precio_de_catalogo() {
        // T-PED-A04. La cantidad negativa no cabe en `u32`; Pedidos copia el precio validado
        // por Catálogo. El rechazo de una cantidad negativa en el cuerpo se cubre en HTTP.
        assert!(matches!(
            cantidad(0),
            Err(ErrorNucleo::Validacion { campo, .. }) if campo == "cantidad"
        ));
        assert!(cantidad(MAXIMO_CANTIDAD + 1).is_err());
        assert!(matches!(
            ::catalogo::dominio::precio("precio_venta", -1),
            Err(ErrorNucleo::Validacion { campo, .. }) if campo == "precio_venta"
        ));
    }

    #[test]
    fn cantidades_descuentos_y_codigos() {
        assert_eq!(cantidad(3).expect("válida"), 3);
        assert_eq!(descuento(12.5).expect("válido"), 1250);
        assert!(descuento(100.5).is_err());
        assert!(descuento(1.001).is_err());
        assert_eq!(codigo_pedido(2026, 123), "PED-2026-000123");
    }
}
