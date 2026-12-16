//! Dominio de las órdenes de envío: estados, origen de la mercancía y destino (HU-17, RL2 §4).
//!
//! Aquí no hay base de datos ni HTTP, para que las reglas se prueben con pruebas unitarias
//! rápidas. Los errores se devuelven como `nucleo::ErrorNucleo`.
//!
//! Lenguaje de Logística (RL2 §6.3): admisión, transporte, ruteo y entrega. Una orden de envío
//! no es una venta ni un pedido comercial: cita al pedido, pero es otro documento (RF-18, RF-20,
//! RN-22).

use chrono::NaiveDate;
use nucleo::{ErrorNucleo, Resultado};

/// De dónde sale la mercancía (RL2 §5, §6.2).
///
/// **[PROVISIONAL] PI-120:** de él y del almacén asignado sale el camino de salida
/// ([`RutaSalida`]); el cálculo de rutas de reparto sigue en HU-19.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origen {
    /// En un almacén propio de amaSón.
    AlmacenPropio,
    /// En las instalaciones del vendedor (dropshipping).
    Vendedor,
}

impl Origen {
    pub const TODOS: [Origen; 2] = [Origen::AlmacenPropio, Origen::Vendedor];

    pub fn como_texto(self) -> &'static str {
        match self {
            Origen::AlmacenPropio => "almacen_propio",
            Origen::Vendedor => "vendedor",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|o| o.como_texto() == texto)
    }
}

/// Cómo sale la mercancía de una orden hacia el reparto (RL2 §6.2) **[PROVISIONAL · PI-120]**.
///
/// Regla provisional, hasta que se decida quién elige el camino (PI-120):
/// - Mercancía en almacén propio → **expedición desde el almacén**.
/// - Mercancía en el vendedor con almacén de amaSón asignado → **cross-docking**: se recoge en el
///   vendedor, se consolida en el almacén y sale con el resto del reparto.
/// - Mercancía en el vendedor sin almacén asignado (vendedores externos del Marketplace) →
///   **recogida en el vendedor**: el repartidor la recoge en su local y la lleva al destino.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RutaSalida {
    ExpedicionAlmacen,
    CrossDocking,
    RecogidaVendedor,
}

impl RutaSalida {
    pub fn como_texto(self) -> &'static str {
        match self {
            RutaSalida::ExpedicionAlmacen => "expedicion_almacen",
            RutaSalida::CrossDocking => "cross_docking",
            RutaSalida::RecogidaVendedor => "recogida_vendedor",
        }
    }

    /// Camino de salida según el origen del stock y el almacén asignado.
    pub fn de(origen: Origen, almacen_id: Option<u64>) -> Self {
        match (origen, almacen_id) {
            (Origen::AlmacenPropio, _) => RutaSalida::ExpedicionAlmacen,
            (Origen::Vendedor, Some(_)) => RutaSalida::CrossDocking,
            (Origen::Vendedor, None) => RutaSalida::RecogidaVendedor,
        }
    }
}

/// Estado de una orden de envío.
///
/// Camino normal: admitida (`recibida`) → en preparación → en tránsito → en reparto →
/// entregada; además `incidencia` y `cancelada`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoOrden {
    /// Orden admitida por Logística.
    Recibida,
    EnPreparacion,
    EnTransito,
    EnReparto,
    Entregada,
    Incidencia,
    Cancelada,
}

impl EstadoOrden {
    pub const TODOS: [EstadoOrden; 7] = [
        EstadoOrden::Recibida,
        EstadoOrden::EnPreparacion,
        EstadoOrden::EnTransito,
        EstadoOrden::EnReparto,
        EstadoOrden::Entregada,
        EstadoOrden::Incidencia,
        EstadoOrden::Cancelada,
    ];

    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoOrden::Recibida => "recibida",
            EstadoOrden::EnPreparacion => "en_preparacion",
            EstadoOrden::EnTransito => "en_transito",
            EstadoOrden::EnReparto => "en_reparto",
            EstadoOrden::Entregada => "entregada",
            EstadoOrden::Incidencia => "incidencia",
            EstadoOrden::Cancelada => "cancelada",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|e| e.como_texto() == texto)
    }

    /// Nombre para el usuario (avisos al cliente).
    pub fn nombre(self) -> &'static str {
        match self {
            EstadoOrden::Recibida => "Recibida",
            EstadoOrden::EnPreparacion => "En preparación",
            EstadoOrden::EnTransito => "En tránsito",
            EstadoOrden::EnReparto => "En reparto",
            EstadoOrden::Entregada => "Entregada",
            EstadoOrden::Incidencia => "Incidencia",
            EstadoOrden::Cancelada => "Cancelada",
        }
    }

    /// Ya no admite cambios.
    pub fn es_final(self) -> bool {
        matches!(self, EstadoOrden::Entregada | EstadoOrden::Cancelada)
    }

    /// Indica si la orden puede pasar de este estado a `destino` a mano.
    ///
    /// **[PROVISIONAL] PI-122, PI-12:** recibida → en preparación → en tránsito → en reparto →
    /// entregada. Desde cualquier estado abierto se puede abrir una incidencia, y desde ella se
    /// vuelve a preparación, tránsito o reparto. Se puede cancelar mientras la mercancía no ha
    /// salido (recibida, en preparación o con incidencia); en tránsito o en reparto, la vuelta al
    /// almacén pasa por una incidencia (RN-10).
    pub fn puede_pasar_a(self, destino: EstadoOrden) -> bool {
        use EstadoOrden::*;
        matches!(
            (self, destino),
            (Recibida, EnPreparacion | Incidencia | Cancelada)
                | (EnPreparacion, EnTransito | Incidencia | Cancelada)
                | (EnTransito, EnReparto | Incidencia)
                | (EnReparto, Entregada | Incidencia)
                | (
                    Incidencia,
                    EnPreparacion | EnTransito | EnReparto | Cancelada
                )
        )
    }
}

/// Dirección de entrega copiada en la orden tal y como estaba al admitirla (RNF-08): si el
/// cliente cambia luego su libreta de direcciones, la orden conserva a dónde se mandó.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DireccionDestino<'a> {
    /// Persona o empresa que recibe.
    pub destinatario: &'a str,
    /// Calle y número.
    pub linea1: &'a str,
    /// Piso, puerta…
    pub linea2: Option<&'a str>,
    pub codigo_postal: &'a str,
    pub localidad: &'a str,
    pub provincia: &'a str,
    /// ISO 3166-1 alfa-2 (`ES`).
    pub pais: &'a str,
}

/// Dirección de destino ya comprobada, con los textos recortados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DestinoValido {
    pub destinatario: String,
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    pub pais: String,
}

/// Número máximo de unidades de una orden.
pub const MAXIMO_UNIDADES: u32 = 1_000_000;

/// Longitud máxima de la nota de un cambio de estado.
pub const MAXIMO_NOTA: usize = 255;

fn obligatorio(campo: &str, valor: &str, maximo: usize) -> Resultado<String> {
    let valor = valor.trim();
    if valor.is_empty() {
        return Err(ErrorNucleo::validacion(campo, "es obligatorio"));
    }
    if valor.chars().count() > maximo {
        return Err(ErrorNucleo::validacion(
            campo,
            format!("admite hasta {maximo} caracteres"),
        ));
    }
    Ok(valor.to_string())
}

/// Comprueba la dirección de destino (mismas reglas que `terceros_direccion`, PI-97).
pub fn validar_destino(d: &DireccionDestino<'_>) -> Resultado<DestinoValido> {
    let pais = obligatorio("destino.pais", d.pais, 2)?.to_ascii_uppercase();
    if pais.len() != 2 || !pais.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(ErrorNucleo::validacion(
            "destino.pais",
            "debe ser un código de país de dos letras (ES)",
        ));
    }
    let codigo_postal = obligatorio("destino.codigo_postal", d.codigo_postal, 10)?;
    if pais == "ES"
        && !(codigo_postal.len() == 5 && codigo_postal.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(ErrorNucleo::validacion(
            "destino.codigo_postal",
            "en España son cinco dígitos",
        ));
    }
    let linea2 = match d.linea2.map(str::trim).filter(|t| !t.is_empty()) {
        None => None,
        Some(t) => Some(obligatorio("destino.linea2", t, 150)?),
    };
    Ok(DestinoValido {
        destinatario: obligatorio("destino.destinatario", d.destinatario, 150)?,
        linea1: obligatorio("destino.linea1", d.linea1, 150)?,
        linea2,
        codigo_postal,
        localidad: obligatorio("destino.localidad", d.localidad, 100)?,
        provincia: obligatorio("destino.provincia", d.provincia, 100)?,
        pais,
    })
}

/// Comprueba el origen de la mercancía: desde almacén propio hay que decir de cuál; desde el
/// vendedor no hay almacén de amaSón (**[PROVISIONAL] PI-120**).
pub fn validar_origen(origen: Origen, almacen_id: Option<u64>) -> Resultado<()> {
    match (origen, almacen_id) {
        (Origen::AlmacenPropio, None) => Err(ErrorNucleo::validacion(
            "almacen_id",
            "es obligatorio si la mercancía sale de un almacén propio",
        )),
        (Origen::Vendedor, Some(_)) => Err(ErrorNucleo::validacion(
            "almacen_id",
            "no se indica si la mercancía está en el vendedor",
        )),
        _ => Ok(()),
    }
}

/// Comprueba las unidades a transportar.
pub fn validar_unidades(unidades: u32) -> Resultado<u32> {
    if (1..=MAXIMO_UNIDADES).contains(&unidades) {
        Ok(unidades)
    } else {
        Err(ErrorNucleo::validacion(
            "unidades",
            format!("debe estar entre 1 y {MAXIMO_UNIDADES}"),
        ))
    }
}

/// Comprueba el plazo de entrega: no puede ser anterior a hoy.
pub fn validar_plazo(plazo: NaiveDate, hoy: NaiveDate) -> Resultado<NaiveDate> {
    if plazo < hoy {
        Err(ErrorNucleo::validacion(
            "plazo_entrega",
            "no puede ser anterior a hoy",
        ))
    } else {
        Ok(plazo)
    }
}

/// Comprueba la nota de un cambio de estado: opcional, hasta [`MAXIMO_NOTA`] caracteres.
/// En una incidencia es obligatoria, para que se sepa qué ha pasado.
pub fn validar_nota(nota: Option<&str>, destino: EstadoOrden) -> Resultado<Option<String>> {
    let nota = nota.map(str::trim).filter(|t| !t.is_empty());
    match nota {
        None if destino == EstadoOrden::Incidencia => Err(ErrorNucleo::validacion(
            "nota",
            "explica qué ha pasado al abrir una incidencia",
        )),
        None => Ok(None),
        Some(t) if t.chars().count() > MAXIMO_NOTA => Err(ErrorNucleo::validacion(
            "nota",
            format!("admite hasta {MAXIMO_NOTA} caracteres"),
        )),
        Some(t) => Ok(Some(t.to_string())),
    }
}

/// Código visible de una orden de envío: `ENV-2026-000123`.
pub fn codigo_orden(anio: i32, id: u64) -> String {
    format!("ENV-{anio}-{id:06}")
}

/// Comprueba el formato de un número de pedido para el seguimiento público (`PED-2026-000123`):
/// así una búsqueda con basura no llega a la base de datos.
pub fn numero_pedido_valido(numero: &str) -> bool {
    let numero = numero.trim();
    numero.len() <= 20
        && !numero.is_empty()
        && numero
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn destino() -> DireccionDestino<'static> {
        DireccionDestino {
            destinatario: "Prueba Ficticia",
            linea1: "Calle Falsa 123",
            linea2: None,
            codigo_postal: "29001",
            localidad: "Málaga",
            provincia: "Málaga",
            pais: "es",
        }
    }

    #[test]
    fn el_camino_normal_avanza_de_uno_en_uno() {
        use EstadoOrden::*;
        assert!(Recibida.puede_pasar_a(EnPreparacion));
        assert!(EnPreparacion.puede_pasar_a(EnTransito));
        assert!(EnTransito.puede_pasar_a(EnReparto));
        assert!(EnReparto.puede_pasar_a(Entregada));
        assert!(!Recibida.puede_pasar_a(Entregada));
        assert!(!EnTransito.puede_pasar_a(Cancelada));
        assert!(!Recibida.puede_pasar_a(Recibida));
    }

    #[test]
    fn los_estados_finales_no_cambian() {
        for destino in EstadoOrden::TODOS {
            assert!(!EstadoOrden::Entregada.puede_pasar_a(destino));
            assert!(!EstadoOrden::Cancelada.puede_pasar_a(destino));
        }
        assert!(EstadoOrden::Entregada.es_final());
    }

    #[test]
    fn de_la_incidencia_se_vuelve_al_camino() {
        use EstadoOrden::*;
        assert!(EnReparto.puede_pasar_a(Incidencia));
        assert!(Incidencia.puede_pasar_a(EnReparto));
        assert!(Incidencia.puede_pasar_a(Cancelada));
        assert!(!Incidencia.puede_pasar_a(Entregada));
    }

    #[test]
    fn textos_de_ida_y_vuelta() {
        for e in EstadoOrden::TODOS {
            assert_eq!(EstadoOrden::desde_texto(e.como_texto()), Some(e));
        }
        for o in Origen::TODOS {
            assert_eq!(Origen::desde_texto(o.como_texto()), Some(o));
        }
        assert_eq!(EstadoOrden::desde_texto("vendida"), None);
    }

    #[test]
    fn el_destino_se_valida_y_se_normaliza() {
        let v = validar_destino(&destino()).expect("válido");
        assert_eq!(v.pais, "ES");
        let mut mal = destino();
        mal.codigo_postal = "2900";
        assert!(validar_destino(&mal).is_err());
        let mut vacio = destino();
        vacio.linea1 = "  ";
        assert!(validar_destino(&vacio).is_err());
        let mut fuera = destino();
        fuera.pais = "FR";
        fuera.codigo_postal = "75001";
        assert!(validar_destino(&fuera).is_ok());
    }

    #[test]
    fn el_origen_y_el_almacen_casan() {
        assert!(validar_origen(Origen::AlmacenPropio, Some(1)).is_ok());
        assert!(validar_origen(Origen::AlmacenPropio, None).is_err());
        assert!(validar_origen(Origen::Vendedor, None).is_ok());
        assert!(validar_origen(Origen::Vendedor, Some(1)).is_err());
    }

    #[test]
    fn la_incidencia_exige_nota() {
        assert!(validar_nota(None, EstadoOrden::Incidencia).is_err());
        assert_eq!(
            validar_nota(Some("  "), EstadoOrden::EnReparto).expect("válida"),
            None
        );
        assert!(validar_nota(Some(&"x".repeat(256)), EstadoOrden::EnReparto).is_err());
    }

    #[test]
    fn plazo_y_unidades() {
        let hoy = NaiveDate::from_ymd_opt(2026, 12, 15).expect("fecha");
        assert!(validar_plazo(hoy, hoy).is_ok());
        assert!(validar_plazo(hoy.pred_opt().expect("ayer"), hoy).is_err());
        assert!(validar_unidades(0).is_err());
        assert!(validar_unidades(3).is_ok());
    }

    #[test]
    fn codigos() {
        assert_eq!(codigo_orden(2026, 123), "ENV-2026-000123");
        assert!(numero_pedido_valido("PED-2026-000123"));
        assert!(!numero_pedido_valido("PED' OR 1=1"));
        assert!(!numero_pedido_valido(""));
    }

    #[test]
    fn la_ruta_de_salida_depende_del_origen_y_del_almacen() {
        assert_eq!(
            RutaSalida::de(Origen::AlmacenPropio, Some(1)),
            RutaSalida::ExpedicionAlmacen
        );
        assert_eq!(
            RutaSalida::de(Origen::Vendedor, Some(1)),
            RutaSalida::CrossDocking
        );
        assert_eq!(
            RutaSalida::de(Origen::Vendedor, None),
            RutaSalida::RecogidaVendedor
        );
        assert_eq!(RutaSalida::CrossDocking.como_texto(), "cross_docking");
    }
}
