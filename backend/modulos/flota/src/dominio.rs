//! Dominio de «Flota»: tipos y reglas de negocio puras.
//!
//! Aquí no hay base de datos ni HTTP, para que las reglas se prueben con pruebas unitarias
//! rápidas. Los errores se devuelven como `nucleo::ErrorNucleo`.

use chrono::NaiveDate;
use nucleo::{ErrorNucleo, Resultado};

/// Departamento al que pertenecen los datos de flota (matriz de permisos: «Su dpto.» es
/// Logística).
pub const DEPARTAMENTO_LOGISTICA: &str = "LOG";

/// Parámetro con la capacidad de carga por defecto de una furgoneta (PI-25).
pub const PARAMETRO_CAPACIDAD: &str = "flota.capacidad_kg_defecto";
/// Parámetro con los días de antelación del aviso de revisión e ITV (RF-137).
pub const PARAMETRO_DIAS_AVISO: &str = "flota.dias_aviso_mantenimiento";
/// Días de antelación si el parámetro falta o no es válido.
pub const DIAS_AVISO_DEFECTO: i64 = 15;
/// Capacidad por defecto si el parámetro falta o no es válido (PI-25).
pub const CAPACIDAD_DEFECTO_KG: f64 = 500.0;
/// Carga máxima que admite la columna `carga_max_kg` (`DECIMAL(7,2)`).
pub const CARGA_MAXIMA_KG: f64 = 99_999.99;
/// Volumen máximo que admite la columna `volumen_max_m3` (`DECIMAL(5,2)`).
pub const VOLUMEN_MAXIMO_M3: f64 = 999.99;

/// Situación de alta o baja (baja lógica, PI-98).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Alta,
    Baja,
}

impl Estado {
    pub fn como_texto(self) -> &'static str {
        match self {
            Estado::Alta => "alta",
            Estado::Baja => "baja",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "alta" => Some(Estado::Alta),
            "baja" => Some(Estado::Baja),
            _ => None,
        }
    }
}

/// Estado de un vehículo (PI-26).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situacion {
    Disponible,
    /// Lo pondrá el módulo de reparto cuando el vehículo salga a ruta; de momento se cambia a
    /// mano. [PROVISIONAL] hasta que exista reparto.
    EnRuta,
    /// Lo pone y lo quita el registro de mantenimiento.
    EnTaller,
}

impl Situacion {
    pub fn como_texto(self) -> &'static str {
        match self {
            Situacion::Disponible => "disponible",
            Situacion::EnRuta => "en_ruta",
            Situacion::EnTaller => "en_taller",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "disponible" => Some(Situacion::Disponible),
            "en_ruta" => Some(Situacion::EnRuta),
            "en_taller" => Some(Situacion::EnTaller),
            _ => None,
        }
    }
}

/// Clase de entrada en el taller (RF-137).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoMantenimiento {
    Revision,
    Averia,
    Itv,
    Otro,
}

impl TipoMantenimiento {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoMantenimiento::Revision => "revision",
            TipoMantenimiento::Averia => "averia",
            TipoMantenimiento::Itv => "itv",
            TipoMantenimiento::Otro => "otro",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "revision" => Some(TipoMantenimiento::Revision),
            "averia" => Some(TipoMantenimiento::Averia),
            "itv" => Some(TipoMantenimiento::Itv),
            "otro" => Some(TipoMantenimiento::Otro),
            _ => None,
        }
    }
}

/// Características especiales de un vehículo (columna `SET`).
pub const CARACTERISTICAS: [&str; 3] = ["refrigerado", "rampa", "isotermo"];

/// Matrícula en mayúsculas, sin espacios ni guiones: de 4 a 10 letras y cifras. Admite la
/// matrícula actual (`1234 BCD`) y las antiguas provinciales (`MA-1234-AB`).
pub fn matricula(texto: &str) -> Resultado<String> {
    let limpia: String = texto
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .flat_map(char::to_uppercase)
        .collect();
    let valida = (4..=10).contains(&limpia.chars().count())
        && limpia.chars().all(|c| c.is_ascii_alphanumeric())
        && limpia.chars().any(|c| c.is_ascii_digit());
    if valida {
        Ok(limpia)
    } else {
        Err(ErrorNucleo::validacion(
            "matricula",
            "debe tener de 4 a 10 letras y cifras, con al menos una cifra",
        ))
    }
}

/// Redondea a dos decimales, como se guarda en la base de datos.
fn a_centesimas(valor: f64) -> f64 {
    (valor * 100.0).round() / 100.0
}

/// Carga máxima en kilos: mayor que cero una vez redondeada a dos decimales (PI-25, QA-42).
pub fn carga_kg(valor: f64) -> Resultado<f64> {
    let redondeada = a_centesimas(valor);
    if redondeada.is_finite() && redondeada > 0.0 && redondeada <= CARGA_MAXIMA_KG {
        Ok(redondeada)
    } else {
        Err(ErrorNucleo::validacion(
            "carga_max_kg",
            format!("debe ser mayor que 0 y como mucho {CARGA_MAXIMA_KG}"),
        ))
    }
}

/// Volumen de carga en metros cúbicos, opcional; mayor que cero una vez redondeado (QA-42).
pub fn volumen_m3(valor: Option<f64>) -> Resultado<Option<f64>> {
    match valor.map(a_centesimas) {
        None => Ok(None),
        Some(v) if v.is_finite() && v > 0.0 && v <= VOLUMEN_MAXIMO_M3 => Ok(Some(v)),
        Some(_) => Err(ErrorNucleo::validacion(
            "volumen_max_m3",
            format!("debe ser mayor que 0 y como mucho {VOLUMEN_MAXIMO_M3}"),
        )),
    }
}

/// Características sin repetir y en el orden del catálogo, como las guarda la columna `SET`
/// (`refrigerado,rampa`). Vacío = `None`.
pub fn caracteristicas(lista: &[&str]) -> Resultado<Option<String>> {
    let mut elegidas = Vec::new();
    for c in lista.iter().map(|c| c.trim().to_lowercase()) {
        if c.is_empty() {
            continue;
        }
        if !CARACTERISTICAS.contains(&c.as_str()) {
            return Err(ErrorNucleo::validacion(
                "caracteristicas",
                format!("admite solo {}", CARACTERISTICAS.join(", ")),
            ));
        }
        if !elegidas.contains(&c) {
            elegidas.push(c);
        }
    }
    let ordenadas: Vec<&str> = CARACTERISTICAS
        .iter()
        .copied()
        .filter(|c| elegidas.iter().any(|e| e == c))
        .collect();
    Ok((!ordenadas.is_empty()).then(|| ordenadas.join(",")))
}

/// Tipos de vehículo que admite la flota (regla del enunciado; amplía PI-24).
pub const TIPOS: [&str; 2] = ["furgoneta", "monovolumen"];

/// Base por defecto de los vehículos: el único centro logístico, Málaga (PI-34, ADR-0023).
pub const BASE_DEFECTO: &str = "MLG";

/// Tipo de vehículo comprobado: `furgoneta` o `monovolumen`.
pub fn tipo_vehiculo(valor: &str) -> Resultado<&'static str> {
    let v = valor.trim().to_lowercase();
    TIPOS
        .iter()
        .copied()
        .find(|t| *t == v)
        .ok_or_else(|| ErrorNucleo::validacion("tipo", "admite solo furgoneta o monovolumen"))
}

/// Código de la base del vehículo: de 2 a 10 letras o cifras, en mayúsculas (`MLG`).
pub fn base(valor: &str) -> Resultado<String> {
    let v = valor.trim().to_uppercase();
    if (2..=10).contains(&v.len()) && v.chars().all(|c| c.is_ascii_alphanumeric()) {
        Ok(v)
    } else {
        Err(ErrorNucleo::validacion(
            "base",
            "debe tener de 2 a 10 letras o cifras, sin espacios",
        ))
    }
}

/// Lista de características guardada en la columna `SET`.
pub fn lista_caracteristicas(guardadas: Option<&str>) -> Vec<String> {
    guardadas
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(str::to_string)
        .collect()
}

/// Indica si un vehículo es adecuado para una carga (RN-01): aguanta el peso y tiene todas las
/// características que pide.
pub fn es_adecuado(
    carga_max_kg: f64,
    caracteristicas: &[String],
    peso_kg: f64,
    necesarias: &[&str],
) -> bool {
    peso_kg <= carga_max_kg
        && necesarias
            .iter()
            .all(|n| caracteristicas.iter().any(|c| c == n))
}

/// Días de antelación del aviso leídos del parámetro: un entero de 0 a 365; si no, el valor por
/// defecto.
pub fn dias_de_aviso(valor: Option<&str>) -> i64 {
    valor
        .and_then(|v| v.trim().parse::<i64>().ok())
        .filter(|d| (0..=365).contains(d))
        .unwrap_or(DIAS_AVISO_DEFECTO)
}

/// Capacidad por defecto leída del parámetro (PI-25).
pub fn capacidad_por_defecto(valor: Option<&str>) -> f64 {
    valor
        .and_then(|v| v.trim().parse::<f64>().ok())
        .and_then(|v| carga_kg(v).ok())
        .unwrap_or(CAPACIDAD_DEFECTO_KG)
}

/// Indica si hay que avisar de una fecha de revisión o de ITV (RF-137): falta como mucho `dias`
/// (o ya ha pasado) y no se ha avisado ya de esa misma fecha.
pub fn toca_avisar(
    proxima: Option<NaiveDate>,
    avisada: Option<NaiveDate>,
    hoy: NaiveDate,
    dias: i64,
) -> bool {
    match proxima {
        Some(fecha) => (fecha - hoy).num_days() <= dias && avisada != Some(fecha),
        None => false,
    }
}

/// Texto del aviso de revisión o ITV, según los días que faltan.
pub fn texto_de_aviso(que: &str, matricula: &str, fecha: NaiveDate, hoy: NaiveDate) -> String {
    let dias = (fecha - hoy).num_days();
    let cuando = match dias {
        d if d < 0 => format!("venció el {}", fecha.format("%d/%m/%Y")),
        0 => "es hoy".to_string(),
        1 => "es mañana".to_string(),
        d => format!("es el {} (dentro de {d} días)", fecha.format("%d/%m/%Y")),
    };
    format!("La {que} del vehículo {matricula} {cuando}.")
}

/// Comprueba que la salida del taller no es anterior a la entrada.
pub fn fechas_de_taller(entrada: NaiveDate, salida: Option<NaiveDate>) -> Resultado<()> {
    match salida {
        Some(s) if s < entrada => Err(ErrorNucleo::validacion(
            "salida",
            "no puede ser anterior a la entrada",
        )),
        _ => Ok(()),
    }
}

/// Coste en céntimos: no negativo.
pub fn coste(cent: Option<i64>) -> Resultado<Option<i64>> {
    match cent {
        Some(c) if c < 0 => Err(ErrorNucleo::validacion(
            "coste_cent",
            "no puede ser negativo",
        )),
        otro => Ok(otro),
    }
}

/// Moneda en tres letras mayúsculas (ADR-0007). Por defecto, euros.
pub fn moneda(texto: Option<&str>) -> Resultado<String> {
    let m = texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or("EUR")
        .to_uppercase();
    if m.len() == 3 && m.chars().all(|c| c.is_ascii_uppercase()) {
        Ok(m)
    } else {
        Err(ErrorNucleo::validacion(
            "moneda",
            "debe ser un código de tres letras (EUR)",
        ))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dia(t: &str) -> NaiveDate {
        NaiveDate::parse_from_str(t, "%Y-%m-%d").expect("fecha")
    }

    #[test]
    fn la_matricula_se_limpia_y_se_comprueba() {
        assert_eq!(matricula(" 1234 bcd ").expect("válida"), "1234BCD");
        assert_eq!(matricula("ma-1234-ab").expect("antigua"), "MA1234AB");
        assert!(matricula("ABC").is_err());
        assert!(matricula("ABCDEF").is_err());
        assert!(matricula("1234 BCÑ").is_err());
    }

    #[test]
    fn la_carga_y_el_volumen_son_positivos() {
        assert_eq!(carga_kg(500.0).expect("válida"), 500.0);
        assert!(carga_kg(0.0).is_err());
        assert!(carga_kg(f64::NAN).is_err());
        assert_eq!(volumen_m3(None).expect("válido"), None);
        assert!(volumen_m3(Some(-1.0)).is_err());
    }

    #[test]
    fn el_tipo_y_la_base_se_comprueban() {
        assert_eq!(
            tipo_vehiculo(" Monovolumen").expect("válido"),
            "monovolumen"
        );
        assert_eq!(tipo_vehiculo("furgoneta").expect("válido"), "furgoneta");
        assert!(tipo_vehiculo("camión").is_err());
        assert_eq!(base(" mlg ").expect("válida"), "MLG");
        assert!(base("M").is_err());
        assert!(base("ML G").is_err());
    }

    #[test]
    fn las_caracteristicas_van_en_orden_y_sin_repetir() {
        assert_eq!(
            caracteristicas(&["Rampa", "refrigerado", "rampa"]).expect("válidas"),
            Some("refrigerado,rampa".into())
        );
        assert_eq!(caracteristicas(&[]).expect("vacías"), None);
        assert!(caracteristicas(&["grúa"]).is_err());
        assert_eq!(
            lista_caracteristicas(Some("refrigerado,rampa")),
            vec!["refrigerado", "rampa"]
        );
    }

    #[test]
    fn un_vehiculo_es_adecuado_si_aguanta_y_tiene_lo_que_hace_falta() {
        let refrigerado = vec!["refrigerado".to_string()];
        assert!(es_adecuado(500.0, &refrigerado, 120.0, &["refrigerado"]));
        assert!(!es_adecuado(500.0, &refrigerado, 501.0, &[]));
        assert!(!es_adecuado(500.0, &refrigerado, 10.0, &["rampa"]));
    }

    #[test]
    fn se_avisa_una_vez_por_fecha_dentro_del_plazo() {
        let hoy = dia("2026-12-16");
        let fecha = dia("2026-12-30");
        assert!(toca_avisar(Some(fecha), None, hoy, 15));
        assert!(!toca_avisar(Some(fecha), Some(fecha), hoy, 15));
        assert!(toca_avisar(Some(fecha), Some(dia("2026-06-30")), hoy, 15));
        assert!(!toca_avisar(Some(dia("2027-02-01")), None, hoy, 15));
        assert!(toca_avisar(Some(dia("2026-12-01")), None, hoy, 15));
        assert!(!toca_avisar(None, None, hoy, 15));
    }

    #[test]
    fn el_texto_del_aviso_dice_cuanto_falta() {
        let hoy = dia("2026-12-16");
        assert_eq!(
            texto_de_aviso("ITV", "1234BCD", dia("2026-12-17"), hoy),
            "La ITV del vehículo 1234BCD es mañana."
        );
        assert!(texto_de_aviso("revisión", "1234BCD", dia("2026-12-01"), hoy).contains("venció"));
    }

    #[test]
    fn los_dias_de_aviso_tienen_valor_por_defecto() {
        assert_eq!(dias_de_aviso(Some("7")), 7);
        assert_eq!(dias_de_aviso(Some("-1")), DIAS_AVISO_DEFECTO);
        assert_eq!(dias_de_aviso(None), DIAS_AVISO_DEFECTO);
        assert_eq!(capacidad_por_defecto(Some("650.5")), 650.5);
        assert_eq!(capacidad_por_defecto(Some("x")), CAPACIDAD_DEFECTO_KG);
    }

    #[test]
    fn la_moneda_y_el_coste_se_comprueban() {
        assert_eq!(moneda(None).expect("por defecto"), "EUR");
        assert!(moneda(Some("euro")).is_err());
        assert!(coste(Some(-1)).is_err());
        assert!(fechas_de_taller(dia("2026-12-16"), Some(dia("2026-12-15"))).is_err());
    }
}

/// Casos del plan de pruebas de flota (bloque de Kenneth, T-FLO-A).
#[cfg(test)]
mod casos_qa {
    use super::*;

    fn dia(t: &str) -> NaiveDate {
        NaiveDate::parse_from_str(t, "%Y-%m-%d").expect("fecha")
    }

    // T-FLO-A01 · RF-35, PI-26
    #[test]
    fn pi26_la_matricula_se_normaliza_y_valida() {
        assert_eq!(matricula(" 1234 bcd ").expect("actual"), "1234BCD");
        assert_eq!(matricula("ma-1234-ab").expect("provincial"), "MA1234AB");
        assert_eq!(matricula("A123").expect("4"), "A123");
        assert_eq!(matricula("AB12345678").expect("10"), "AB12345678");
        for mala in ["A12", "AB123456789", "1234·BCD", "ABCD", "", "12 34_B"] {
            assert!(matricula(mala).is_err(), "{mala:?}");
        }
    }

    // T-FLO-A02 · RF-35, RF-38, PI-25
    #[test]
    fn pi25_la_capacidad_valida_limites_y_respaldo() {
        assert_eq!(carga_kg(0.01).expect("mínimo"), 0.01);
        assert_eq!(carga_kg(CARGA_MAXIMA_KG).expect("máximo"), CARGA_MAXIMA_KG);
        assert_eq!(carga_kg(1.005).expect("redondeo"), 1.0);
        for mala in [0.0, -1.0, CARGA_MAXIMA_KG + 0.01, f64::NAN, f64::INFINITY] {
            assert!(carga_kg(mala).is_err(), "{mala}");
        }
        assert_eq!(volumen_m3(None).expect("sin volumen"), None);
        assert_eq!(
            volumen_m3(Some(VOLUMEN_MAXIMO_M3)).expect("máximo"),
            Some(VOLUMEN_MAXIMO_M3)
        );
        assert!(volumen_m3(Some(0.0)).is_err());
        assert!(volumen_m3(Some(f64::NAN)).is_err());
        assert_eq!(capacidad_por_defecto(None), CAPACIDAD_DEFECTO_KG);
        assert_eq!(capacidad_por_defecto(Some("abc")), CAPACIDAD_DEFECTO_KG);
        assert_eq!(capacidad_por_defecto(Some("-5")), CAPACIDAD_DEFECTO_KG);
        assert_eq!(capacidad_por_defecto(Some(" 750 ")), 750.0);
    }

    // T-FLO-A02 · QA-42 · PI-25: un valor positivo que se redondea a cero no es una capacidad.
    #[test]
    fn pi25_la_capacidad_sigue_siendo_positiva_tras_redondear() {
        assert!(carga_kg(0.004).is_err(), "carga {:?}", carga_kg(0.004).ok());
        assert!(
            volumen_m3(Some(0.004)).is_err(),
            "volumen {:?}",
            volumen_m3(Some(0.004)).ok()
        );
        assert!(capacidad_por_defecto(Some("0.004")) > 0.0);
    }

    // T-FLO-A03 · RF-38, RN-01 · [PROVISIONAL · RF-38, catálogo definitivo de compatibilidad]
    #[test]
    fn rn01_el_vehiculo_soporta_el_peso_y_tiene_el_equipamiento_requerido() {
        assert_eq!(
            caracteristicas(&[" Rampa", "refrigerado", "rampa", ""]).expect("válidas"),
            Some("refrigerado,rampa".to_string())
        );
        assert_eq!(caracteristicas(&[]).expect("vacío"), None);
        assert!(caracteristicas(&["grua"]).is_err());
        let tiene = lista_caracteristicas(Some("refrigerado, rampa"));
        assert_eq!(tiene, vec!["refrigerado", "rampa"]);
        assert!(lista_caracteristicas(None).is_empty());
        assert!(es_adecuado(100.0, &tiene, 100.0, &["rampa"]), "al límite");
        assert!(!es_adecuado(100.0, &tiene, 100.01, &[]), "exceso");
        assert!(!es_adecuado(100.0, &tiene, 10.0, &["isotermo"]), "le falta");
    }

    // T-FLO-A04 · RF-137, PI-111, RNF-16 · [PROVISIONAL · PI-113, monedas adicionales]
    #[test]
    fn rf137_el_mantenimiento_valida_fechas_coste_y_moneda() {
        for t in ["revision", "itv", "averia", "otro"] {
            let tipo = TipoMantenimiento::desde_texto(t);
            assert_eq!(tipo.map(TipoMantenimiento::como_texto), Some(t), "{t}");
        }
        assert!(TipoMantenimiento::desde_texto("lavado").is_none());
        let hoy = dia("2026-12-18");
        assert!(fechas_de_taller(hoy, None).is_ok());
        assert!(fechas_de_taller(hoy, Some(hoy)).is_ok());
        assert!(fechas_de_taller(hoy, Some(dia("2026-12-17"))).is_err());
        assert_eq!(coste(Some(0)).expect("cero"), Some(0));
        assert_eq!(coste(None).expect("sin coste"), None);
        assert!(coste(Some(-1)).is_err());
        assert_eq!(moneda(None).expect("defecto"), "EUR");
        assert_eq!(moneda(Some(" usd ")).expect("tres letras"), "USD");
        assert!(moneda(Some("EURO")).is_err());
    }

    // T-FLO-A06 · RF-137, PI-111
    #[test]
    fn rf137_el_aviso_respeta_el_umbral_y_la_fecha_ya_avisada() {
        let hoy = dia("2026-12-18");
        let n = 10;
        let en = |d: u64| hoy + chrono::Days::new(d);
        assert!(toca_avisar(Some(en(9)), None, hoy, n), "N-1");
        assert!(toca_avisar(Some(en(10)), None, hoy, n), "N");
        assert!(!toca_avisar(Some(en(11)), None, hoy, n), "N+1");
        assert!(toca_avisar(Some(hoy), None, hoy, n), "hoy");
        assert!(
            toca_avisar(Some(dia("2026-12-01")), None, hoy, n),
            "vencida"
        );
        assert!(!toca_avisar(None, None, hoy, n), "sin fecha");
        assert!(!toca_avisar(Some(en(5)), Some(en(5)), hoy, n), "ya avisada");
        assert!(toca_avisar(Some(en(5)), Some(en(4)), hoy, n), "otra fecha");
        assert_eq!(dias_de_aviso(Some("0")), 0);
        assert_eq!(dias_de_aviso(Some("365")), 365);
        for malo in ["366", "-1", "x"] {
            assert_eq!(dias_de_aviso(Some(malo)), DIAS_AVISO_DEFECTO, "{malo}");
        }
        assert!(texto_de_aviso("ITV", "1234BCD", hoy, hoy).contains("es hoy"));
        assert!(texto_de_aviso("ITV", "1234BCD", en(1), hoy).contains("mañana"));
        assert!(texto_de_aviso("ITV", "1234BCD", dia("2026-12-01"), hoy).contains("venció"));
    }
}
