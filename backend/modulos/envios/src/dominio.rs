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

/// De dónde sale la mercancía (RL2 §5, §6.2). Decide el recorrido de la orden ([`Recorrido`]).
///
/// **[PROVISIONAL] PI-120:** el origen lo da el artículo y la orden lo copia; desde el vendedor
/// hay que ir a recogerla a su local. No hay consolidación previa en almacén (cross-docking).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origen {
    /// En un almacén propio de amaSón.
    AlmacenPropio,
    /// En las instalaciones del vendedor (dropshipping).
    Vendedor,
    /// En casa del comprador: es una devolución (RF-75).
    Cliente,
}

impl Origen {
    pub const TODOS: [Origen; 3] = [Origen::AlmacenPropio, Origen::Vendedor, Origen::Cliente];

    pub fn como_texto(self) -> &'static str {
        match self {
            Origen::AlmacenPropio => "almacen_propio",
            Origen::Vendedor => "vendedor",
            Origen::Cliente => "cliente",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|o| o.como_texto() == texto)
    }
}

/// Clase de orden: la entrega de una compra o la devolución que la trae de vuelta (RN-07: las
/// devoluciones son envíos independientes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoOrden {
    Entrega,
    Devolucion,
    /// Envío que contrata un cliente (particular o empresa) sin pasar por el Marketplace: no
    /// cita ningún pedido, se recoge donde dice el cliente y se entrega donde indica (RF-145
    /// [PROPUESTA · RL2]).
    Directo,
}

impl TipoOrden {
    pub const TODOS: [TipoOrden; 3] = [
        TipoOrden::Entrega,
        TipoOrden::Devolucion,
        TipoOrden::Directo,
    ];

    pub fn como_texto(self) -> &'static str {
        match self {
            TipoOrden::Entrega => "entrega",
            TipoOrden::Devolucion => "devolucion",
            TipoOrden::Directo => "directo",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|t| t.como_texto() == texto)
    }
}

/// Estado de una orden de envío. Qué estados recorre cada orden y en qué orden lo dice su
/// [`Recorrido`]; además, cualquier orden abierta puede tener una `incidencia` y algunas se
/// pueden `cancelar`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoOrden {
    /// Orden admitida por Logística.
    Recibida,
    /// Preparación en el almacén propio.
    EnPreparacion,
    /// La mercancía espera a que Logística vaya a recogerla (al local del vendedor).
    RecogidaPendiente,
    /// Logística ya tiene la mercancía que fue a recoger.
    Recogida,
    EnTransito,
    EnReparto,
    /// La mercancía espera en el punto de recogida a que el cliente la recoja (RF-64, PI-45).
    EnPunto,
    Entregada,
    /// La devolución ha llegado al centro logístico (RN-08).
    EnCentro,
    /// La devolución ha terminado: la mercancía está en su destino de vuelta (RF-75).
    Devuelta,
    Incidencia,
    Cancelada,
}

impl EstadoOrden {
    pub const TODOS: [EstadoOrden; 12] = [
        EstadoOrden::Recibida,
        EstadoOrden::EnPreparacion,
        EstadoOrden::RecogidaPendiente,
        EstadoOrden::Recogida,
        EstadoOrden::EnTransito,
        EstadoOrden::EnReparto,
        EstadoOrden::EnPunto,
        EstadoOrden::Entregada,
        EstadoOrden::EnCentro,
        EstadoOrden::Devuelta,
        EstadoOrden::Incidencia,
        EstadoOrden::Cancelada,
    ];

    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoOrden::Recibida => "recibida",
            EstadoOrden::EnPreparacion => "en_preparacion",
            EstadoOrden::RecogidaPendiente => "recogida_pendiente",
            EstadoOrden::Recogida => "recogida",
            EstadoOrden::EnTransito => "en_transito",
            EstadoOrden::EnReparto => "en_reparto",
            EstadoOrden::EnPunto => "en_punto",
            EstadoOrden::Entregada => "entregada",
            EstadoOrden::EnCentro => "en_centro",
            EstadoOrden::Devuelta => "devuelta",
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
            EstadoOrden::RecogidaPendiente => "Pendiente de recogida",
            EstadoOrden::Recogida => "Recogida",
            EstadoOrden::EnTransito => "En tránsito",
            EstadoOrden::EnReparto => "En reparto",
            EstadoOrden::EnPunto => "En el punto de recogida",
            EstadoOrden::Entregada => "Entregada",
            EstadoOrden::EnCentro => "En el centro logístico",
            EstadoOrden::Devuelta => "Devuelta",
            EstadoOrden::Incidencia => "Incidencia",
            EstadoOrden::Cancelada => "Cancelada",
        }
    }
}

/// Recorrido de una orden: los estados por los que pasa, en orden, según de dónde sale la
/// mercancía (RL2 §6.2, RF-143).
///
/// **[PROVISIONAL] PI-120, PI-122:**
/// - Desde un almacén propio: recibida → en preparación → en tránsito → en reparto → entregada.
/// - Desde el vendedor: recibida → pendiente de recogida → recogida → en tránsito → en reparto →
///   entregada. Logística va a buscar la mercancía al local del vendedor (las direcciones de
///   recogida van en la orden) y la lleva al destino sin consolidarla antes en un almacén.
/// - A un punto de recogida (RF-64): igual que a domicilio, pero tras el reparto la mercancía
///   queda «en el punto de recogida» hasta que el cliente la recoge (entregada) o vence el plazo
///   de custodia (PI-45) y Logística abre una incidencia para devolverla al almacén (PI-46).
/// - Devolución (RF-75, RN-07, RN-08): recibida → pendiente de recogida → recogida → en
///   tránsito → en el centro logístico → devuelta. Se recoge en casa del comprador.
///
/// Además, desde cualquier estado abierto se puede abrir una incidencia, y desde ella se vuelve a
/// cualquier paso intermedio del recorrido. Se puede cancelar mientras la mercancía no ha salido
/// (recibida, en preparación, pendiente de recogida o con incidencia) y, en una entrega, también
/// en tránsito o en reparto: se anula la parada y la mercancía vuelve con la furgoneta (RN-10,
/// RF-74, ADR-0023). Los cambia Logística a mano o el reparto automático (ADR-0023).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorrido {
    DesdeAlmacen,
    DesdeVendedor,
    Devolucion,
    /// Desde un almacén propio hasta un punto de recogida (RF-64).
    DesdeAlmacenAPunto,
    /// Desde el vendedor hasta un punto de recogida (RF-64).
    DesdeVendedorAPunto,
}

impl Recorrido {
    pub const TODOS: [Recorrido; 5] = [
        Recorrido::DesdeAlmacen,
        Recorrido::DesdeVendedor,
        Recorrido::Devolucion,
        Recorrido::DesdeAlmacenAPunto,
        Recorrido::DesdeVendedorAPunto,
    ];

    /// Recorrido de una orden a domicilio según de dónde sale la mercancía (del comprador, una
    /// devolución).
    pub fn de_origen(origen: Origen) -> Self {
        Self::de_orden(origen, false)
    }

    /// Recorrido de una orden según de dónde sale la mercancía y si va a un punto de recogida
    /// (RF-64). Una devolución nunca va a un punto.
    pub fn de_orden(origen: Origen, a_punto: bool) -> Self {
        match (origen, a_punto) {
            (Origen::AlmacenPropio, false) => Recorrido::DesdeAlmacen,
            (Origen::AlmacenPropio, true) => Recorrido::DesdeAlmacenAPunto,
            (Origen::Vendedor, false) => Recorrido::DesdeVendedor,
            (Origen::Vendedor, true) => Recorrido::DesdeVendedorAPunto,
            (Origen::Cliente, _) => Recorrido::Devolucion,
        }
    }

    /// Recorrido de una orden según su tipo: un envío directo (RF-145) se recoge donde dice el
    /// cliente y se lleva al destino, como la mercancía de un vendedor; el resto, según el origen.
    pub fn de_tipo(tipo: TipoOrden, origen: Origen, a_punto: bool) -> Self {
        match (tipo, a_punto) {
            (TipoOrden::Directo, false) => Recorrido::DesdeVendedor,
            (TipoOrden::Directo, true) => Recorrido::DesdeVendedorAPunto,
            _ => Self::de_orden(origen, a_punto),
        }
    }

    /// Indica si el recorrido termina en un punto de recogida (RF-64).
    pub fn a_punto(self) -> bool {
        matches!(
            self,
            Recorrido::DesdeAlmacenAPunto | Recorrido::DesdeVendedorAPunto
        )
    }

    pub fn como_texto(self) -> &'static str {
        match self {
            Recorrido::DesdeAlmacen => "desde_almacen",
            Recorrido::DesdeVendedor => "desde_vendedor",
            Recorrido::Devolucion => "devolucion",
            Recorrido::DesdeAlmacenAPunto => "desde_almacen_a_punto",
            Recorrido::DesdeVendedorAPunto => "desde_vendedor_a_punto",
        }
    }

    /// Estados del recorrido, del primero al último (sin incidencia ni cancelación).
    pub fn pasos(self) -> &'static [EstadoOrden] {
        use EstadoOrden::*;
        match self {
            Recorrido::DesdeAlmacen => &[Recibida, EnPreparacion, EnTransito, EnReparto, Entregada],
            Recorrido::DesdeVendedor => &[
                Recibida,
                RecogidaPendiente,
                Recogida,
                EnTransito,
                EnReparto,
                Entregada,
            ],
            Recorrido::DesdeAlmacenAPunto => &[
                Recibida,
                EnPreparacion,
                EnTransito,
                EnReparto,
                EnPunto,
                Entregada,
            ],
            Recorrido::DesdeVendedorAPunto => &[
                Recibida,
                RecogidaPendiente,
                Recogida,
                EnTransito,
                EnReparto,
                EnPunto,
                Entregada,
            ],
            Recorrido::Devolucion => &[
                Recibida,
                RecogidaPendiente,
                Recogida,
                EnTransito,
                EnCentro,
                Devuelta,
            ],
        }
    }

    /// Estado final del recorrido cuando todo va bien.
    pub fn ultimo(self) -> EstadoOrden {
        *self.pasos().last().unwrap_or(&EstadoOrden::Entregada)
    }

    /// Indica si una orden de este recorrido está ya cerrada en ese estado.
    pub fn es_final(self, estado: EstadoOrden) -> bool {
        estado == EstadoOrden::Cancelada || estado == self.ultimo()
    }

    fn cancelable(self, estado: EstadoOrden) -> bool {
        use EstadoOrden::*;
        let antes_de_salir = matches!(estado, Recibida | EnPreparacion | RecogidaPendiente)
            && self.pasos().contains(&estado);
        // En reparto solo se cancela una entrega (RF-74); una devolución en camino al centro no.
        let en_reparto =
            matches!(estado, EnTransito | EnReparto) && self.pasos().contains(&EnReparto);
        estado == Incidencia || antes_de_salir || en_reparto
    }

    /// Indica si una orden de este recorrido puede pasar a mano de `desde` a `hasta`.
    pub fn permite(self, desde: EstadoOrden, hasta: EstadoOrden) -> bool {
        if self.es_final(desde) || desde == hasta {
            return false;
        }
        let pasos = self.pasos();
        match hasta {
            EstadoOrden::Incidencia => true,
            EstadoOrden::Cancelada => self.cancelable(desde),
            _ if desde == EstadoOrden::Incidencia => {
                // Vuelta a cualquier paso intermedio: ni el primero ni el último.
                pasos.len() > 2 && pasos[1..pasos.len() - 1].contains(&hasta)
            }
            _ => match pasos.iter().position(|e| *e == desde) {
                Some(i) => pasos.get(i + 1) == Some(&hasta),
                None => false,
            },
        }
    }

    /// Estados a los que puede pasar una orden de este recorrido desde `desde`, en el orden en
    /// que conviene ofrecerlos: primero el paso siguiente, después incidencia y cancelación.
    pub fn siguientes(self, desde: EstadoOrden) -> Vec<EstadoOrden> {
        let mut candidatos: Vec<EstadoOrden> = self.pasos().to_vec();
        candidatos.push(EstadoOrden::Incidencia);
        candidatos.push(EstadoOrden::Cancelada);
        candidatos
            .into_iter()
            .filter(|h| self.permite(desde, *h))
            .collect()
    }
}

/// Indica si cancelar en este estado es cancelar durante el reparto: la mercancía ya va en la
/// furgoneta y vuelve al almacén al cerrar la ruta (RN-10, RF-74).
pub fn cancelacion_durante_reparto(estado: EstadoOrden) -> bool {
    matches!(estado, EstadoOrden::EnTransito | EstadoOrden::EnReparto)
}

/// Quién provoca un cambio de estado (`envios_evento.origen`, `envios_orden_evento.origen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrigenCambio {
    /// Una persona desde el panel de Logística.
    Panel,
    /// El repartidor desde su aplicación.
    AppRepartidor,
    /// El propio sistema: planificación, simulador o avance automático (ADR-0023).
    Sistema,
    /// El comercio del punto de recogida desde «Mi punto» (RF-64).
    PuntoRecogida,
    /// El propio cliente desde su cuenta: cancelación de su envío (RF-74).
    Cliente,
}

impl OrigenCambio {
    pub fn como_texto(self) -> &'static str {
        match self {
            OrigenCambio::Panel => "panel",
            OrigenCambio::AppRepartidor => "app_repartidor",
            OrigenCambio::Sistema => "sistema",
            OrigenCambio::PuntoRecogida => "punto_recogida",
            OrigenCambio::Cliente => "cliente",
        }
    }
}

/// Tipo de paquete disponible: su id y el peso máximo que admite (`envios_tipo_paquete`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TipoPaquete {
    pub id: u64,
    pub peso_max_g: u32,
}

/// Reparte el peso de una orden en paquetes (RN-01): uno solo, del tipo más pequeño que lo
/// admite; si pesa más que el mayor tipo, varios de ese tipo y el resto en el que le toque.
/// Devuelve `(tipo_id, peso_g)` por paquete. Sin tipos, error interno.
pub fn repartir_en_paquetes(peso_g: u32, tipos: &[TipoPaquete]) -> Resultado<Vec<(u64, u32)>> {
    let mut tipos: Vec<TipoPaquete> = tipos.iter().copied().filter(|t| t.peso_max_g > 0).collect();
    tipos.sort_by_key(|t| t.peso_max_g);
    let mayor = *tipos
        .last()
        .ok_or_else(|| ErrorNucleo::Interno("no hay tipos de paquete".into()))?;
    let tipo_para = |peso: u32| {
        tipos
            .iter()
            .find(|t| t.peso_max_g >= peso)
            .map_or(mayor.id, |t| t.id)
    };
    let mut paquetes = Vec::new();
    let mut resto = peso_g.max(1);
    while resto > mayor.peso_max_g {
        paquetes.push((mayor.id, mayor.peso_max_g));
        resto -= mayor.peso_max_g;
    }
    paquetes.push((tipo_para(resto), resto));
    Ok(paquetes)
}

/// Punto de recogida de la mercancía en el local del vendedor (RL2 §6.2), copiado en la orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DatosRecogida<'a> {
    /// Proveedor (vendedor) al que se recoge (**[PROVISIONAL] PI-119**).
    pub proveedor_id: Option<u64>,
    /// Quién entrega la mercancía y dónde (en `destinatario`, el nombre del vendedor).
    pub direccion: DireccionDestino<'a>,
    pub telefono: Option<&'a str>,
    /// Unidades que se recogen allí.
    pub unidades: u32,
}

/// Recogida ya comprobada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecogidaValida {
    pub proveedor_id: Option<u64>,
    pub direccion: DestinoValido,
    pub telefono: Option<String>,
    pub unidades: u32,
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
    validar_direccion("destino", d)
}

/// Comprueba una dirección; `prefijo` es el nombre del campo en los errores (`destino`…).
fn validar_direccion(prefijo: &str, d: &DireccionDestino<'_>) -> Resultado<DestinoValido> {
    let campo = |nombre: &str| format!("{prefijo}.{nombre}");
    let pais = obligatorio(&campo("pais"), d.pais, 2)?.to_ascii_uppercase();
    if pais.len() != 2 || !pais.bytes().all(|b| b.is_ascii_uppercase()) {
        return Err(ErrorNucleo::validacion(
            campo("pais"),
            "debe ser un código de país de dos letras (ES)",
        ));
    }
    let codigo_postal = obligatorio(&campo("codigo_postal"), d.codigo_postal, 10)?;
    if pais == "ES"
        && !(codigo_postal.len() == 5 && codigo_postal.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(ErrorNucleo::validacion(
            campo("codigo_postal"),
            "en España son cinco dígitos",
        ));
    }
    let linea2 = match d.linea2.map(str::trim).filter(|t| !t.is_empty()) {
        None => None,
        Some(t) => Some(obligatorio(&campo("linea2"), t, 150)?),
    };
    Ok(DestinoValido {
        destinatario: obligatorio(&campo("destinatario"), d.destinatario, 150)?,
        linea1: obligatorio(&campo("linea1"), d.linea1, 150)?,
        linea2,
        codigo_postal,
        localidad: obligatorio(&campo("localidad"), d.localidad, 100)?,
        provincia: obligatorio(&campo("provincia"), d.provincia, 100)?,
        pais,
    })
}

/// Comprueba las recogidas de una orden según su origen (**[PROVISIONAL] PI-120**): desde el
/// vendedor hace falta al menos un sitio donde recoger; desde un almacén propio, ninguno.
pub fn validar_recogidas(
    origen: Origen,
    recogidas: &[DatosRecogida<'_>],
) -> Resultado<Vec<RecogidaValida>> {
    match (origen, recogidas.is_empty()) {
        (Origen::Vendedor | Origen::Cliente, true) => {
            return Err(ErrorNucleo::validacion(
                "recogidas",
                "indica dónde recoger la mercancía",
            ));
        }
        (Origen::AlmacenPropio, false) => {
            return Err(ErrorNucleo::validacion(
                "recogidas",
                "la mercancía de un almacén propio no se recoge fuera",
            ));
        }
        _ => {}
    }
    recogidas
        .iter()
        .map(|r| {
            let telefono = match r.telefono.map(str::trim).filter(|t| !t.is_empty()) {
                None => None,
                Some(t) => Some(obligatorio("recogida.telefono", t, 20)?),
            };
            Ok(RecogidaValida {
                proveedor_id: r.proveedor_id,
                direccion: validar_direccion("recogida", &r.direccion)?,
                telefono,
                unidades: validar_unidades(r.unidades)?,
            })
        })
        .collect()
}

/// Comprueba el origen de la mercancía: desde almacén propio hay que decir de cuál; desde el
/// vendedor no hay almacén de amaSón (**[PROVISIONAL] PI-120**); una devolución dice a qué
/// almacén vuelve (RN-08).
pub fn validar_origen(origen: Origen, almacen_id: Option<u64>) -> Resultado<()> {
    match (origen, almacen_id) {
        (Origen::AlmacenPropio, None) => Err(ErrorNucleo::validacion(
            "almacen_id",
            "es obligatorio si la mercancía sale de un almacén propio",
        )),
        (Origen::Cliente, None) => Err(ErrorNucleo::validacion(
            "almacen_id",
            "una devolución vuelve a un almacén propio",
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

/// Código visible de una orden de envío: `ENV-2026-000123`; el de una devolución,
/// `DEV-2026-000123`.
pub fn codigo_orden(anio: i32, id: u64) -> String {
    format!("ENV-{anio}-{id:06}")
}

/// Código visible de una orden según su tipo.
pub fn codigo_de_tipo(tipo: TipoOrden, anio: i32, id: u64) -> String {
    match tipo {
        TipoOrden::Entrega | TipoOrden::Directo => codigo_orden(anio, id),
        TipoOrden::Devolucion => format!("DEV-{anio}-{id:06}"),
    }
}

/// Comprueba el motivo de una devolución: opcional, hasta [`MAXIMO_NOTA`] caracteres.
pub fn validar_motivo(motivo: Option<&str>) -> Resultado<Option<String>> {
    match motivo.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.chars().count() > MAXIMO_NOTA => Err(ErrorNucleo::validacion(
            "motivo",
            format!("admite hasta {MAXIMO_NOTA} caracteres"),
        )),
        Some(t) => Ok(Some(t.to_string())),
    }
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

// ---------------------------------------------------------------------------------------------
// Entrega en un punto de recogida (RF-64, PI-45, PI-48)

/// Días de custodia si el punto no dice otra cosa (PI-45).
pub const DIAS_CUSTODIA_DEFECTO: u8 = 3;

/// Tamaño máximo de la firma (imagen PNG en data URL): 300 KB.
pub const MAXIMO_FIRMA: usize = 300_000;

/// Hasta cuándo guarda el punto un paquete que llegó en `llegada` (PI-45). Pasado ese momento
/// vuelve al almacén (PI-46).
pub fn vence_custodia(
    llegada: chrono::DateTime<chrono::Utc>,
    dias: u8,
) -> chrono::DateTime<chrono::Utc> {
    let dias = if dias == 0 {
        DIAS_CUSTODIA_DEFECTO
    } else {
        dias
    };
    llegada + chrono::Duration::days(i64::from(dias))
}

/// Datos de quien recoge un paquete en el punto, ya comprobados (PI-48).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecogidaEnPunto {
    pub nombre: String,
    /// DNI o NIE en mayúsculas y sin espacios ni guiones.
    pub documento: String,
    /// Imagen PNG en data URL.
    pub firma: String,
}

/// Letra de control del DNI: la del resto de dividir el número entre 23.
const LETRAS_DNI: &[u8; 23] = b"TRWAGMYFPDXBNJZSQVHLCKE";

/// Indica si el texto es un DNI (8 cifras y letra) o un NIE (X, Y o Z, 7 cifras y letra) con la
/// letra de control correcta.
pub fn documento_identidad_valido(documento: &str) -> bool {
    let d = documento.as_bytes();
    if d.len() != 9 || !d[8].is_ascii_uppercase() {
        return false;
    }
    let prefijo = match d[0] {
        b'X' => b'0',
        b'Y' => b'1',
        b'Z' => b'2',
        c if c.is_ascii_digit() => c,
        _ => return false,
    };
    let mut cifras = vec![prefijo];
    cifras.extend_from_slice(&d[1..8]);
    if !cifras.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let numero: u32 = cifras.iter().fold(0, |n, c| n * 10 + u32::from(c - b'0'));
    LETRAS_DNI[(numero % 23) as usize] == d[8]
}

/// Comprueba los datos de quien recoge el paquete (PI-48): nombre, DNI o NIE válido y firma.
/// **[PROVISIONAL] PI-112:** el tratamiento de estos datos está pendiente de validación legal.
pub fn validar_recogida_en_punto(
    nombre: &str,
    documento: &str,
    firma: &str,
) -> Resultado<RecogidaEnPunto> {
    let nombre = obligatorio("nombre", nombre, 150)?;
    let documento: String = documento
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_uppercase();
    if !documento_identidad_valido(&documento) {
        return Err(ErrorNucleo::validacion(
            "documento",
            "no es un DNI ni un NIE válido",
        ));
    }
    let firma = firma.trim();
    if !firma.starts_with("data:image/png;base64,") || firma.len() <= 22 {
        return Err(ErrorNucleo::validacion(
            "firma",
            "falta la firma de quien recoge",
        ));
    }
    if firma.len() > MAXIMO_FIRMA {
        return Err(ErrorNucleo::validacion(
            "firma",
            "la imagen de la firma es demasiado grande",
        ));
    }
    Ok(RecogidaEnPunto {
        nombre,
        documento,
        firma: firma.to_string(),
    })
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
    fn el_camino_desde_el_almacen_avanza_de_uno_en_uno() {
        use EstadoOrden::*;
        let r = Recorrido::DesdeAlmacen;
        assert!(r.permite(Recibida, EnPreparacion));
        assert!(r.permite(EnPreparacion, EnTransito));
        assert!(r.permite(EnTransito, EnReparto));
        assert!(r.permite(EnReparto, Entregada));
        assert!(!r.permite(Recibida, Entregada));
        // Cancelar en reparto: la parada se anula y la mercancía vuelve (RF-74, ADR-0023).
        assert!(r.permite(EnTransito, Cancelada));
        assert!(r.permite(EnReparto, Cancelada));
        assert!(cancelacion_durante_reparto(EnReparto));
        assert!(!cancelacion_durante_reparto(EnPreparacion));
        assert!(!r.permite(Recibida, Recibida));
        // La recogida es del recorrido del vendedor.
        assert!(!r.permite(Recibida, RecogidaPendiente));
    }

    #[test]
    fn desde_el_vendedor_primero_se_recoge() {
        use EstadoOrden::*;
        let r = Recorrido::de_origen(Origen::Vendedor);
        assert_eq!(r, Recorrido::DesdeVendedor);
        assert!(r.permite(Recibida, RecogidaPendiente));
        assert!(r.permite(RecogidaPendiente, Recogida));
        assert!(r.permite(Recogida, EnTransito));
        assert!(!r.permite(Recibida, EnPreparacion));
        assert!(!r.permite(RecogidaPendiente, EnTransito));
        assert!(r.permite(RecogidaPendiente, Cancelada));
        assert!(!r.permite(Recogida, Cancelada));
        assert_eq!(
            r.siguientes(Recibida),
            vec![RecogidaPendiente, Incidencia, Cancelada]
        );
        assert_eq!(
            r.siguientes(Incidencia),
            vec![
                RecogidaPendiente,
                Recogida,
                EnTransito,
                EnReparto,
                Cancelada
            ]
        );
    }

    #[test]
    fn la_devolucion_pasa_por_el_centro_logistico() {
        use EstadoOrden::*;
        let r = Recorrido::de_origen(Origen::Cliente);
        assert_eq!(r, Recorrido::Devolucion);
        assert!(r.permite(Recibida, RecogidaPendiente));
        assert!(r.permite(EnTransito, EnCentro));
        assert!(r.permite(EnCentro, Devuelta));
        assert!(!r.permite(EnTransito, EnReparto));
        assert!(!r.permite(EnTransito, Devuelta));
        assert!(r.es_final(Devuelta));
        assert!(!r.es_final(Entregada));
        assert!(r.permite(RecogidaPendiente, Cancelada));
        assert!(!r.permite(EnCentro, Cancelada));
        // La devolución que ya vuelve al centro no se cancela.
        assert!(!r.permite(EnTransito, Cancelada));
        assert_eq!(
            codigo_de_tipo(TipoOrden::Devolucion, 2026, 7),
            "DEV-2026-000007"
        );
        assert!(validar_origen(Origen::Cliente, None).is_err());
        assert!(validar_origen(Origen::Cliente, Some(1)).is_ok());
        assert!(validar_motivo(Some(&"x".repeat(256))).is_err());
        assert_eq!(validar_motivo(Some("  ")).expect("vacío"), None);
    }

    #[test]
    fn los_estados_finales_no_cambian() {
        for r in Recorrido::TODOS {
            for destino in EstadoOrden::TODOS {
                assert!(!r.permite(r.ultimo(), destino));
                assert!(!r.permite(EstadoOrden::Cancelada, destino));
            }
            assert!(r.es_final(r.ultimo()));
            assert!(r.siguientes(r.ultimo()).is_empty());
        }
    }

    #[test]
    fn el_peso_se_reparte_en_paquetes() {
        let tipos = [
            TipoPaquete {
                id: 3,
                peso_max_g: 10_000,
            },
            TipoPaquete {
                id: 1,
                peso_max_g: 500,
            },
            TipoPaquete {
                id: 4,
                peso_max_g: 30_000,
            },
            TipoPaquete {
                id: 2,
                peso_max_g: 2_000,
            },
        ];
        assert_eq!(
            repartir_en_paquetes(300, &tipos).expect("ok"),
            vec![(1, 300)]
        );
        assert_eq!(
            repartir_en_paquetes(1_000, &tipos).expect("ok"),
            vec![(2, 1_000)]
        );
        assert_eq!(repartir_en_paquetes(0, &tipos).expect("ok"), vec![(1, 1)]);
        assert_eq!(
            repartir_en_paquetes(65_000, &tipos).expect("ok"),
            vec![(4, 30_000), (4, 30_000), (3, 5_000)]
        );
        assert!(repartir_en_paquetes(1, &[]).is_err());
    }

    #[test]
    fn de_la_incidencia_se_vuelve_al_camino() {
        use EstadoOrden::*;
        let r = Recorrido::DesdeAlmacen;
        assert!(r.permite(EnReparto, Incidencia));
        assert!(r.permite(Incidencia, EnReparto));
        assert!(r.permite(Incidencia, Cancelada));
        assert!(!r.permite(Incidencia, Entregada));
        assert!(!r.permite(Incidencia, Recibida));
        assert!(!r.permite(Incidencia, Recogida));
    }

    #[test]
    fn las_recogidas_dependen_del_origen() {
        let recogida = DatosRecogida {
            proveedor_id: Some(4),
            direccion: destino(),
            telefono: Some(" 600000000 "),
            unidades: 2,
        };
        assert!(validar_recogidas(Origen::Vendedor, &[]).is_err());
        assert!(validar_recogidas(Origen::AlmacenPropio, &[recogida]).is_err());
        assert!(validar_recogidas(Origen::AlmacenPropio, &[]).is_ok());
        let v = validar_recogidas(Origen::Vendedor, &[recogida]).expect("válida");
        assert_eq!(v[0].telefono.as_deref(), Some("600000000"));
        let mut mala = recogida;
        mala.direccion.codigo_postal = "1";
        let e = validar_recogidas(Origen::Vendedor, &[mala]).expect_err("cp");
        assert!(format!("{e:?}").contains("recogida.codigo_postal"));
    }

    #[test]
    fn textos_de_ida_y_vuelta() {
        for e in EstadoOrden::TODOS {
            assert_eq!(EstadoOrden::desde_texto(e.como_texto()), Some(e));
        }
        for o in Origen::TODOS {
            assert_eq!(Origen::desde_texto(o.como_texto()), Some(o));
        }
        assert_eq!(Recorrido::DesdeVendedor.como_texto(), "desde_vendedor");
        for t in TipoOrden::TODOS {
            assert_eq!(TipoOrden::desde_texto(t.como_texto()), Some(t));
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
    fn a_un_punto_el_reparto_deja_la_mercancia_en_el_punto() {
        use EstadoOrden::*;
        let r = Recorrido::de_orden(Origen::AlmacenPropio, true);
        assert_eq!(r, Recorrido::DesdeAlmacenAPunto);
        assert!(r.a_punto());
        assert!(r.permite(EnReparto, EnPunto));
        assert!(!r.permite(EnReparto, Entregada));
        assert!(r.permite(EnPunto, Entregada));
        assert!(!r.permite(EnPunto, Cancelada));
        assert!(r.permite(EnPunto, Incidencia));
        assert!(r.permite(Incidencia, EnPunto));
        assert_eq!(r.ultimo(), Entregada);
        let v = Recorrido::de_orden(Origen::Vendedor, true);
        assert_eq!(v.siguientes(EnReparto)[0], EnPunto);
        assert_eq!(
            Recorrido::de_orden(Origen::Cliente, true),
            Recorrido::Devolucion
        );
        assert!(!Recorrido::DesdeAlmacen.permite(EnReparto, EnPunto));
    }

    #[test]
    fn la_custodia_vence_a_los_dias_del_punto() {
        let llegada = chrono::DateTime::parse_from_rfc3339("2026-12-17T10:00:00Z")
            .expect("fecha")
            .with_timezone(&chrono::Utc);
        assert_eq!(
            vence_custodia(llegada, 3).to_rfc3339(),
            "2026-12-20T10:00:00+00:00"
        );
        assert_eq!(vence_custodia(llegada, 0), vence_custodia(llegada, 3));
    }

    #[test]
    fn quien_recoge_da_nombre_dni_y_firma() {
        assert!(documento_identidad_valido("12345678Z"));
        assert!(documento_identidad_valido("X1234567L"));
        assert!(!documento_identidad_valido("12345678A"));
        assert!(!documento_identidad_valido("1234567Z"));
        let firma = "data:image/png;base64,iVBORw0KGgo=";
        let r = validar_recogida_en_punto(" Ana Ficticia ", "12345678-z", firma).expect("válido");
        assert_eq!(r.nombre, "Ana Ficticia");
        assert_eq!(r.documento, "12345678Z");
        assert!(validar_recogida_en_punto("", "12345678Z", firma).is_err());
        assert!(validar_recogida_en_punto("Ana", "12345678A", firma).is_err());
        assert!(validar_recogida_en_punto("Ana", "12345678Z", "").is_err());
        assert!(
            validar_recogida_en_punto("Ana", "12345678Z", "data:image/jpeg;base64,AAAA").is_err()
        );
    }
}

/// Casos del plan de pruebas, bloque de Kenneth (T-ENV-A).
#[cfg(test)]
mod casos_qa {
    use super::*;
    use EstadoOrden::*;

    // T-ENV-A01 · RF-20, PI-12, ADR-0023
    #[test]
    fn pi12_cada_recorrido_admite_sus_transiciones() {
        // Los recorridos, fijados aquí: si cambia un paso, la prueba lo dice.
        let esperados: [(Recorrido, &[EstadoOrden]); 5] = [
            (
                Recorrido::DesdeAlmacen,
                &[Recibida, EnPreparacion, EnTransito, EnReparto, Entregada],
            ),
            (
                Recorrido::DesdeVendedor,
                &[
                    Recibida,
                    RecogidaPendiente,
                    Recogida,
                    EnTransito,
                    EnReparto,
                    Entregada,
                ],
            ),
            (
                Recorrido::DesdeAlmacenAPunto,
                &[
                    Recibida,
                    EnPreparacion,
                    EnTransito,
                    EnReparto,
                    EnPunto,
                    Entregada,
                ],
            ),
            (
                Recorrido::DesdeVendedorAPunto,
                &[
                    Recibida,
                    RecogidaPendiente,
                    Recogida,
                    EnTransito,
                    EnReparto,
                    EnPunto,
                    Entregada,
                ],
            ),
            (
                Recorrido::Devolucion,
                &[
                    Recibida,
                    RecogidaPendiente,
                    Recogida,
                    EnTransito,
                    EnCentro,
                    Devuelta,
                ],
            ),
        ];
        for (r, pasos) in esperados {
            assert_eq!(r.pasos(), pasos, "{r:?}");
        }
        // Lo que se ofrece desde cada estado, completo y en orden.
        assert_eq!(
            Recorrido::DesdeAlmacen.siguientes(Recibida),
            vec![EnPreparacion, Incidencia, Cancelada]
        );
        assert_eq!(
            Recorrido::DesdeAlmacen.siguientes(EnReparto),
            vec![Entregada, Incidencia, Cancelada]
        );
        assert_eq!(
            Recorrido::Devolucion.siguientes(EnTransito),
            vec![EnCentro, Incidencia]
        );
        assert_eq!(
            Recorrido::DesdeVendedor.siguientes(Incidencia),
            vec![
                RecogidaPendiente,
                Recogida,
                EnTransito,
                EnReparto,
                Cancelada
            ]
        );
        for r in Recorrido::TODOS {
            let pasos = r.pasos();
            // Avanza de uno en uno y no se salta pasos.
            for par in pasos.windows(2) {
                assert!(
                    r.permite(par[0], par[1]),
                    "{r:?}: {:?} → {:?}",
                    par[0],
                    par[1]
                );
            }
            for (i, desde) in pasos.iter().enumerate() {
                for hasta in pasos.iter().skip(i + 2) {
                    assert!(
                        !r.permite(*desde, *hasta),
                        "{r:?}: salto {desde:?} → {hasta:?}"
                    );
                }
                // No se vuelve atrás sin pasar por una incidencia.
                for hasta in pasos.iter().take(i) {
                    assert!(
                        !r.permite(*desde, *hasta),
                        "{r:?}: atrás {desde:?} → {hasta:?}"
                    );
                }
            }
            // Desde una incidencia se vuelve a cualquier paso intermedio, ni al primero ni al último.
            let intermedios = &pasos[1..pasos.len() - 1];
            for e in intermedios {
                assert!(r.permite(Incidencia, *e), "{r:?}: incidencia → {e:?}");
            }
            assert!(!r.permite(Incidencia, pasos[0]));
            assert!(!r.permite(Incidencia, r.ultimo()));
            // Los estados finales no admiten cambios.
            assert!(r.siguientes(r.ultimo()).is_empty(), "{r:?}");
            assert!(r.siguientes(Cancelada).is_empty(), "{r:?}");
            // Lo que se ofrece es exactamente lo que se permite, con el paso siguiente primero.
            assert_eq!(r.siguientes(pasos[0]).first(), Some(&pasos[1]));
        }
        assert_eq!(Recorrido::DesdeAlmacen.ultimo(), Entregada);
        assert_eq!(Recorrido::DesdeAlmacenAPunto.ultimo(), Entregada);
        assert_eq!(Recorrido::Devolucion.ultimo(), Devuelta);
    }

    // T-ENV-A02 · RF-74, RF-82, RN-10
    #[test]
    fn rn10_una_orden_cancelada_no_puede_entregarse() {
        let r = Recorrido::DesdeAlmacen;
        // Una entrega se cancela también en reparto: la mercancía vuelve con la furgoneta.
        assert!(r.permite(EnReparto, Cancelada));
        assert!(r.permite(EnTransito, Cancelada));
        assert!(cancelacion_durante_reparto(EnReparto));
        assert!(!cancelacion_durante_reparto(EnPreparacion));
        // Cancelada es final: ni se entrega ni se reabre.
        for hasta in [Entregada, EnReparto, Incidencia, Recibida] {
            assert!(!r.permite(Cancelada, hasta), "cancelada → {hasta:?}");
        }
        // Una devolución en camino al centro no se cancela.
        assert!(!Recorrido::Devolucion.permite(EnTransito, Cancelada));
        // Entregada ya no se cancela.
        assert!(!r.permite(Entregada, Cancelada));
    }

    // T-ENV-A03 · RF-143, PI-120 · [PROPUESTA · RL2] [PROVISIONAL · PI-120]; la variante del
    // envío directo, RF-145 [PROPUESTA · RL2]
    #[test]
    fn pi120_el_origen_determina_si_se_prepara_o_se_recoge() {
        let almacen = Recorrido::de_orden(Origen::AlmacenPropio, false);
        let vendedor = Recorrido::de_orden(Origen::Vendedor, false);
        assert!(almacen.pasos().contains(&EnPreparacion));
        assert!(!almacen.pasos().contains(&RecogidaPendiente));
        assert!(vendedor.pasos().contains(&RecogidaPendiente));
        assert!(!vendedor.pasos().contains(&EnPreparacion));
        assert_eq!(
            Recorrido::de_orden(Origen::Cliente, true),
            Recorrido::Devolucion
        );
        assert_eq!(
            Recorrido::de_tipo(TipoOrden::Directo, Origen::Cliente, false),
            Recorrido::DesdeVendedor
        );
        // Almacén: hay que decir cuál y no se recoge fuera; vendedor: sin almacén y con recogida.
        assert!(validar_origen(Origen::AlmacenPropio, Some(1)).is_ok());
        assert!(validar_origen(Origen::AlmacenPropio, None).is_err());
        assert!(validar_origen(Origen::Vendedor, Some(1)).is_err());
        assert!(validar_origen(Origen::Vendedor, None).is_ok());
        assert!(validar_origen(Origen::Cliente, None).is_err());
        let recogida = DatosRecogida {
            proveedor_id: None,
            direccion: DireccionDestino {
                destinatario: "Vendedor",
                linea1: "Polígono 1",
                linea2: None,
                codigo_postal: "29590",
                localidad: "Campanillas",
                provincia: "Málaga",
                pais: "ES",
            },
            telefono: None,
            unidades: 1,
        };
        assert!(validar_recogidas(Origen::Vendedor, &[]).is_err());
        assert!(validar_recogidas(Origen::AlmacenPropio, &[recogida]).is_err());
        assert_eq!(
            validar_recogidas(Origen::Vendedor, &[recogida])
                .expect("recogida")
                .len(),
            1
        );
    }

    // T-ENV-A06 · RF-20, RF-23
    #[test]
    fn rf23_el_peso_se_reparte_en_bultos_validos() {
        let tipos = [
            TipoPaquete {
                id: 1,
                peso_max_g: 2_000,
            },
            TipoPaquete {
                id: 2,
                peso_max_g: 10_000,
            },
            TipoPaquete {
                id: 3,
                peso_max_g: 30_000,
            },
        ];
        // Justo en el límite: un bulto del tipo que lo admite.
        assert_eq!(
            repartir_en_paquetes(2_000, &tipos).expect("bultos"),
            vec![(1, 2_000)]
        );
        assert_eq!(
            repartir_en_paquetes(2_001, &tipos).expect("bultos"),
            vec![(2, 2_001)]
        );
        // Más que el mayor: varios del mayor y el resto en el que le toque, sin perder peso.
        let bultos = repartir_en_paquetes(65_000, &tipos).expect("bultos");
        assert_eq!(bultos, vec![(3, 30_000), (3, 30_000), (2, 5_000)]);
        assert_eq!(bultos.iter().map(|b| b.1).sum::<u32>(), 65_000);
        assert!(
            bultos
                .iter()
                .all(|(t, p)| tipos.iter().any(|x| x.id == *t && *p <= x.peso_max_g))
        );
        // Sin tipos utilizables, error.
        assert!(repartir_en_paquetes(100, &[]).is_err());
        assert!(
            repartir_en_paquetes(
                100,
                &[TipoPaquete {
                    id: 9,
                    peso_max_g: 0
                }]
            )
            .is_err()
        );
    }

    // T-ENV-A07 · RF-25
    #[test]
    fn rf25_una_incidencia_exige_una_nota_valida() {
        assert!(validar_nota(None, Incidencia).is_err());
        assert!(validar_nota(Some("   "), Incidencia).is_err());
        assert_eq!(
            validar_nota(Some("  Caja rota  "), Incidencia).expect("nota"),
            Some("Caja rota".to_string())
        );
        assert_eq!(validar_nota(None, EnReparto).expect("sin nota"), None);
        let larga = "x".repeat(MAXIMO_NOTA + 1);
        assert!(validar_nota(Some(&larga), EnReparto).is_err());
        let justa = "ñ".repeat(MAXIMO_NOTA);
        assert!(
            validar_nota(Some(&justa), Incidencia).is_ok(),
            "cuenta caracteres, no bytes"
        );
    }

    // T-ENV-A08 · RF-64, RN-02, PI-45, PI-48 · [PROVISIONAL · PI-112]
    #[test]
    fn rf64_la_recogida_valida_identidad_firma_y_custodia() {
        let llegada = chrono::DateTime::parse_from_rfc3339("2026-12-14T10:00:00Z")
            .expect("fecha")
            .with_timezone(&chrono::Utc);
        assert_eq!(
            vence_custodia(llegada, 5),
            llegada + chrono::Duration::days(5)
        );
        // Sin días del punto, los tres de PI-45.
        assert_eq!(
            vence_custodia(llegada, 0),
            llegada + chrono::Duration::days(3)
        );
        assert!(documento_identidad_valido("12345678Z"));
        assert!(documento_identidad_valido("X1234567L"));
        assert!(!documento_identidad_valido("12345678A"), "letra de control");
        assert!(!documento_identidad_valido("1234567Z"));
        let firma = "data:image/png;base64,iVBORw0KGgo=";
        let r = validar_recogida_en_punto(" Ana ", "x-1234567 l", firma).expect("recogida");
        assert_eq!(r.documento, "X1234567L");
        assert_eq!(r.nombre, "Ana");
        assert!(validar_recogida_en_punto("", "12345678Z", firma).is_err());
        assert!(validar_recogida_en_punto("Ana", "12345678Z", "").is_err());
        let enorme = format!("data:image/png;base64,{}", "A".repeat(MAXIMO_FIRMA));
        assert!(validar_recogida_en_punto("Ana", "12345678Z", &enorme).is_err());
    }
}
