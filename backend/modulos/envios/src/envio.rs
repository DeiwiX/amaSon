//! Reglas puras de los envíos que contrata un particular (HU-87, HU-59, HU-60; RF-19, RF-23,
//! RF-24, RF-28; RL2 §3) **[PROPUESTA · RL2]**.
//!
//! Sin base de datos ni HTTP, para probarlas con pruebas unitarias rápidas. El envío es el
//! servicio de transporte: no es un pedido comercial (RF-20, RN-22) y lleva la etiqueta
//! `particular` (PI-14).

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use nucleo::{ErrorNucleo, Resultado};

/// Etiqueta del envío (PI-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Etiqueta {
    Comercial,
    Particular,
    Devolucion,
}

impl Etiqueta {
    pub fn como_texto(self) -> &'static str {
        match self {
            Etiqueta::Comercial => "comercial",
            Etiqueta::Particular => "particular",
            Etiqueta::Devolucion => "devolucion",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        [
            Etiqueta::Comercial,
            Etiqueta::Particular,
            Etiqueta::Devolucion,
        ]
        .into_iter()
        .find(|e| e.como_texto() == texto)
    }
}

/// Estado de un envío y de sus paquetes (tabla `envios_estado`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoEnvio {
    Solicitado,
    Recogido,
    EnAlmacen,
    EnTransito,
    EnReparto,
    Entregado,
    Incidencia,
    Cancelado,
}

impl EstadoEnvio {
    pub const TODOS: [EstadoEnvio; 8] = [
        EstadoEnvio::Solicitado,
        EstadoEnvio::Recogido,
        EstadoEnvio::EnAlmacen,
        EstadoEnvio::EnTransito,
        EstadoEnvio::EnReparto,
        EstadoEnvio::Entregado,
        EstadoEnvio::Incidencia,
        EstadoEnvio::Cancelado,
    ];

    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoEnvio::Solicitado => "solicitado",
            EstadoEnvio::Recogido => "recogido",
            EstadoEnvio::EnAlmacen => "en_almacen",
            EstadoEnvio::EnTransito => "en_transito",
            EstadoEnvio::EnReparto => "en_reparto",
            EstadoEnvio::Entregado => "entregado",
            EstadoEnvio::Incidencia => "incidencia",
            EstadoEnvio::Cancelado => "cancelado",
        }
    }

    pub fn desde_texto(texto: &str) -> Option<Self> {
        Self::TODOS.into_iter().find(|e| e.como_texto() == texto)
    }

    /// Nombre para el usuario.
    pub fn nombre(self) -> &'static str {
        match self {
            EstadoEnvio::Solicitado => "Solicitado",
            EstadoEnvio::Recogido => "Recogido",
            EstadoEnvio::EnAlmacen => "En almacén",
            EstadoEnvio::EnTransito => "En tránsito",
            EstadoEnvio::EnReparto => "En reparto",
            EstadoEnvio::Entregado => "Entregado",
            EstadoEnvio::Incidencia => "Incidencia",
            EstadoEnvio::Cancelado => "Cancelado",
        }
    }

    /// Ya no admite cambios.
    pub fn es_final(self) -> bool {
        matches!(self, EstadoEnvio::Entregado | EstadoEnvio::Cancelado)
    }

    /// Indica si el envío puede pasar de este estado a `destino` a mano (RN-16).
    ///
    /// **[PROVISIONAL] PI-122, PI-12:** solicitado → recogido → en almacén → en tránsito → en
    /// reparto → entregado. Desde cualquier estado abierto se abre una incidencia y desde ella se
    /// vuelve al camino. Se cancela mientras no se ha recogido, o desde una incidencia (RN-10).
    pub fn puede_pasar_a(self, destino: EstadoEnvio) -> bool {
        use EstadoEnvio::*;
        matches!(
            (self, destino),
            (Solicitado, Recogido | Incidencia | Cancelado)
                | (Recogido, EnAlmacen | Incidencia)
                | (EnAlmacen, EnTransito | EnReparto | Incidencia)
                | (EnTransito, EnAlmacen | EnReparto | Incidencia)
                | (EnReparto, Entregado | Incidencia)
                | (
                    Incidencia,
                    Recogido | EnAlmacen | EnTransito | EnReparto | Cancelado
                )
        )
    }
}

/// Peso máximo que se admite en cualquier envío (30 kg), por si un tipo no lo dice.
pub const PESO_MAXIMO_G: u32 = 30_000;

/// Comprueba el peso declarado: más de 0 g y no más que el máximo del tipo de paquete.
pub fn validar_peso(peso_g: u32, maximo_del_tipo: Option<u32>) -> Resultado<u32> {
    let maximo = maximo_del_tipo.unwrap_or(PESO_MAXIMO_G);
    if peso_g == 0 {
        return Err(ErrorNucleo::validacion("peso_g", "debe ser mayor que 0"));
    }
    if peso_g > maximo {
        return Err(ErrorNucleo::validacion(
            "peso_g",
            format!("este tipo admite hasta {maximo} g"),
        ));
    }
    Ok(peso_g)
}

/// Comprueba un código postal español (cinco dígitos) o, fuera de España, que no esté vacío.
pub fn validar_codigo_postal(campo: &str, codigo_postal: &str, pais: &str) -> Resultado<String> {
    let cp = codigo_postal.trim();
    let valido = if pais.eq_ignore_ascii_case("ES") {
        cp.len() == 5 && cp.bytes().all(|b| b.is_ascii_digit())
    } else {
        !cp.is_empty() && cp.len() <= 10
    };
    if valido {
        Ok(cp.to_string())
    } else {
        Err(ErrorNucleo::validacion(
            campo,
            "no es un código postal válido (en España son cinco dígitos)",
        ))
    }
}

/// Días laborables de transporte según la distancia (PI-31: «por distancia»).
///
/// **[PROVISIONAL] PI-31, RF-28:** sin geolocalización real, la distancia se aproxima por el
/// código postal: misma provincia (dos primeras cifras), 1 día; resto de España, 2 días; fuera de
/// España, 5 días. Los valores pasarán a parámetros configurables.
pub fn dias_de_transporte(cp_origen: &str, cp_destino: &str, pais_destino: &str) -> u32 {
    if !pais_destino.eq_ignore_ascii_case("ES") {
        return 5;
    }
    if cp_origen.get(..2).is_some() && cp_origen.get(..2) == cp_destino.get(..2) {
        1
    } else {
        2
    }
}

/// Fecha estimada de entrega: `dias` laborables después de `desde`, sin sábados ni domingos
/// (RF-28). Los festivos no se tienen en cuenta todavía ([PROVISIONAL] PI-31).
pub fn fecha_estimada(desde: NaiveDate, dias: u32) -> NaiveDate {
    let mut fecha = desde;
    let mut quedan = dias;
    while quedan > 0 {
        fecha += Duration::days(1);
        if !matches!(fecha.weekday(), Weekday::Sat | Weekday::Sun) {
            quedan -= 1;
        }
    }
    fecha
}

/// Código público de seguimiento de un envío (RN-11): `AMS-2026-000123`.
pub fn codigo_seguimiento(anio: i32, id: u64) -> String {
    format!("AMS-{anio}-{id:06}")
}

/// Código QR de un paquete, único en todo el sistema: `PAQ-2026-000123`.
pub fn codigo_qr(anio: i32, id: u64) -> String {
    format!("PAQ-{anio}-{id:06}")
}

/// Comprueba la forma de un código de seguimiento antes de buscarlo, para que la basura no
/// llegue a la base de datos.
pub fn codigo_seguimiento_valido(codigo: &str) -> bool {
    let c = codigo.trim();
    !c.is_empty() && c.len() <= 20 && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Texto obligatorio, recortado y con longitud máxima.
pub fn texto_obligatorio(campo: &str, valor: &str, maximo: usize) -> Resultado<String> {
    let v = valor.trim();
    if v.is_empty() {
        return Err(ErrorNucleo::validacion(campo, "es obligatorio"));
    }
    if v.chars().count() > maximo {
        return Err(ErrorNucleo::validacion(
            campo,
            format!("admite hasta {maximo} caracteres"),
        ));
    }
    Ok(v.to_string())
}

/// Texto opcional: vacío es `None`.
pub fn texto_opcional(
    campo: &str,
    valor: Option<&str>,
    maximo: usize,
) -> Resultado<Option<String>> {
    match valor.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => texto_obligatorio(campo, t, maximo).map(Some),
    }
}

/// Teléfono de nueve dígitos o con prefijo internacional (PI-97).
pub fn validar_telefono(telefono: Option<&str>) -> Resultado<Option<String>> {
    let Some(t) = telefono.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let limpio: String = t.chars().filter(|c| !c.is_whitespace()).collect();
    let digitos = limpio.strip_prefix('+').unwrap_or(&limpio);
    let valido = digitos.bytes().all(|b| b.is_ascii_digit())
        && if limpio.starts_with('+') {
            (8..=15).contains(&digitos.len())
        } else {
            digitos.len() == 9
        };
    if valido {
        Ok(Some(limpio))
    } else {
        Err(ErrorNucleo::validacion(
            "destinatario.telefono",
            "debe tener 9 dígitos o empezar por + y el prefijo del país",
        ))
    }
}

/// Correo con forma razonable (PI-97); la comprobación de verdad es que llegue.
pub fn validar_email(email: Option<&str>) -> Resultado<Option<String>> {
    let Some(e) = email.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(None);
    };
    let valido = e.len() <= 254
        && e.split_once('@').is_some_and(|(u, d)| {
            !u.is_empty() && d.contains('.') && !d.starts_with('.') && !d.ends_with('.')
        })
        && !e.contains(char::is_whitespace);
    if valido {
        Ok(Some(e.to_ascii_lowercase()))
    } else {
        Err(ErrorNucleo::validacion(
            "destinatario.email",
            "no es un correo válido",
        ))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dia(a: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(a, m, d).expect("fecha")
    }

    #[test]
    fn camino_del_envio() {
        use EstadoEnvio::*;
        assert!(Solicitado.puede_pasar_a(Recogido));
        assert!(Recogido.puede_pasar_a(EnAlmacen));
        assert!(EnAlmacen.puede_pasar_a(EnTransito));
        assert!(EnTransito.puede_pasar_a(EnReparto));
        assert!(EnReparto.puede_pasar_a(Entregado));
        assert!(!Solicitado.puede_pasar_a(Entregado));
        assert!(!Recogido.puede_pasar_a(Cancelado));
        assert!(Incidencia.puede_pasar_a(Cancelado));
        for e in EstadoEnvio::TODOS {
            assert!(!Entregado.puede_pasar_a(e));
            assert!(!Cancelado.puede_pasar_a(e));
            assert_eq!(EstadoEnvio::desde_texto(e.como_texto()), Some(e));
        }
    }

    #[test]
    fn peso() {
        assert!(validar_peso(0, Some(500)).is_err());
        assert!(validar_peso(501, Some(500)).is_err());
        assert_eq!(validar_peso(500, Some(500)).expect("válido"), 500);
        assert!(validar_peso(30_001, None).is_err());
    }

    #[test]
    fn dias_y_fecha() {
        assert_eq!(dias_de_transporte("29001", "29600", "ES"), 1);
        assert_eq!(dias_de_transporte("29001", "28001", "ES"), 2);
        assert_eq!(dias_de_transporte("29001", "75001", "FR"), 5);
        // Viernes 18 dic 2026 + 1 laborable = lunes 21.
        assert_eq!(fecha_estimada(dia(2026, 12, 18), 1), dia(2026, 12, 21));
        assert_eq!(fecha_estimada(dia(2026, 12, 16), 2), dia(2026, 12, 18));
    }

    #[test]
    fn codigos_y_contacto() {
        assert_eq!(codigo_seguimiento(2026, 7), "AMS-2026-000007");
        assert_eq!(codigo_qr(2026, 7), "PAQ-2026-000007");
        assert!(codigo_seguimiento_valido("AMS-2026-000007"));
        assert!(!codigo_seguimiento_valido("AMS' OR 1"));
        assert!(validar_codigo_postal("cp", "2900", "ES").is_err());
        assert!(validar_codigo_postal("cp", "75001", "FR").is_ok());
        assert_eq!(
            validar_telefono(Some("600 123 123")).expect("válido"),
            Some("600123123".into())
        );
        assert!(validar_telefono(Some("123")).is_err());
        assert!(validar_email(Some("a@b")).is_err());
        assert_eq!(
            validar_email(Some("Ana@Ejemplo.es")).expect("válido"),
            Some("ana@ejemplo.es".into())
        );
        assert_eq!(
            Etiqueta::desde_texto("particular"),
            Some(Etiqueta::Particular)
        );
    }
}
