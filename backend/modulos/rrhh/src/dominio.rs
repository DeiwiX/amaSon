//! Dominio de «Recursos humanos»: tipos y reglas de negocio puras.
//!
//! Aquí no hay base de datos ni HTTP, para que las reglas se prueben con pruebas unitarias
//! rápidas. Los errores se devuelven como `nucleo::ErrorNucleo`. Los datos de contacto, el
//! documento de identidad y la dirección se comprueban con las reglas de `terceros::dominio`,
//! que son las mismas para todas las fichas (PI-03: la ficha de empleado es la de un cliente más
//! sector y estado).

use chrono::{Datelike, NaiveDate, NaiveTime};
use nucleo::{ErrorNucleo, Resultado};

/// Turnos que admite un mismo día (mañana, tarde...).
pub const TURNOS_POR_DIA: usize = 4;

/// Días que, como mucho, abarca una ausencia (un año).
pub const DIAS_MAXIMOS_AUSENCIA: i64 = 366;

/// Situación de la ficha de un empleado (baja lógica, PI-98).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoEmpleado {
    Alta,
    Baja,
}

impl EstadoEmpleado {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoEmpleado::Alta => "alta",
            EstadoEmpleado::Baja => "baja",
        }
    }
}

/// Clase de ausencia (PI-101). La baja médica es un dato de salud: solo se guardan el tipo y
/// las fechas, nunca el motivo ni el diagnóstico (nota de la matriz de permisos, PI-112).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoAusencia {
    Vacaciones,
    Permiso,
    BajaMedica,
    Otro,
}

impl TipoAusencia {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoAusencia::Vacaciones => "vacaciones",
            TipoAusencia::Permiso => "permiso",
            TipoAusencia::BajaMedica => "baja_medica",
            TipoAusencia::Otro => "otro",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "vacaciones" => Some(TipoAusencia::Vacaciones),
            "permiso" => Some(TipoAusencia::Permiso),
            "baja_medica" => Some(TipoAusencia::BajaMedica),
            "otro" => Some(TipoAusencia::Otro),
            _ => None,
        }
    }

    /// Nombre para los avisos.
    pub fn nombre(self) -> &'static str {
        match self {
            TipoAusencia::Vacaciones => "vacaciones",
            TipoAusencia::Permiso => "permiso",
            TipoAusencia::BajaMedica => "baja médica",
            TipoAusencia::Otro => "ausencia",
        }
    }

    /// Lo que ve en el calendario quien solo tiene `rrhh.horarios_ver` (los jefes): las
    /// vacaciones se llaman así y todo lo demás es «ausencia», para no enseñar datos de salud ni
    /// motivos (P-05).
    pub fn en_calendario(self) -> &'static str {
        match self {
            TipoAusencia::Vacaciones => "vacaciones",
            _ => "ausencia",
        }
    }
}

/// Situación de una ausencia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoAusencia {
    Solicitada,
    Aprobada,
    Rechazada,
}

impl EstadoAusencia {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoAusencia::Solicitada => "solicitada",
            EstadoAusencia::Aprobada => "aprobada",
            EstadoAusencia::Rechazada => "rechazada",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "solicitada" => Some(EstadoAusencia::Solicitada),
            "aprobada" => Some(EstadoAusencia::Aprobada),
            "rechazada" => Some(EstadoAusencia::Rechazada),
            _ => None,
        }
    }
}

/// Clase de documento archivado (PI-101: contratos y nóminas solo se archivan).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoDocumento {
    Contrato,
    Nomina,
    Otro,
}

impl TipoDocumento {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoDocumento::Contrato => "contrato",
            TipoDocumento::Nomina => "nomina",
            TipoDocumento::Otro => "otro",
        }
    }
}

/// Un turno de trabajo de un día de la semana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Turno {
    /// 1 lunes … 7 domingo (ISO 8601).
    pub dia_semana: u8,
    pub hora_inicio: NaiveTime,
    pub hora_fin: NaiveTime,
}

/// Lee una hora en formato `HH:MM` (o `HH:MM:SS`).
pub fn hora(campo: &str, texto: &str) -> Resultado<NaiveTime> {
    let t = texto.trim();
    NaiveTime::parse_from_str(t, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(t, "%H:%M:%S"))
        .map_err(|_| ErrorNucleo::validacion(campo, "debe ser una hora con el formato HH:MM"))
}

/// Lee una fecha en formato `AAAA-MM-DD`.
pub fn fecha(campo: &str, texto: &str) -> Resultado<NaiveDate> {
    NaiveDate::parse_from_str(texto.trim(), "%Y-%m-%d")
        .map_err(|_| ErrorNucleo::validacion(campo, "debe ser una fecha con el formato AAAA-MM-DD"))
}

/// Comprueba un horario semanal completo y lo devuelve ordenado por día y hora.
///
/// Cada turno acaba después de empezar, los días van del 1 (lunes) al 7 (domingo), no hay
/// turnos que se solapen en un mismo día y cada día tiene como mucho [`TURNOS_POR_DIA`]. Un
/// horario vacío es válido: el empleado no tiene horario fijo desde esa fecha.
pub fn horario(turnos: &[(u8, &str, &str)]) -> Resultado<Vec<Turno>> {
    let mut horario = Vec::with_capacity(turnos.len());
    for (dia, inicio, fin) in turnos {
        if !(1..=7).contains(dia) {
            return Err(ErrorNucleo::validacion(
                "turnos",
                "el día de la semana va del 1 (lunes) al 7 (domingo)",
            ));
        }
        let hora_inicio = hora("turnos", inicio)?;
        let hora_fin = hora("turnos", fin)?;
        if hora_fin <= hora_inicio {
            return Err(ErrorNucleo::validacion(
                "turnos",
                "la hora de salida debe ser posterior a la de entrada",
            ));
        }
        horario.push(Turno {
            dia_semana: *dia,
            hora_inicio,
            hora_fin,
        });
    }
    horario.sort();
    for par in horario.windows(2) {
        if par[0].dia_semana == par[1].dia_semana && par[1].hora_inicio < par[0].hora_fin {
            return Err(ErrorNucleo::validacion(
                "turnos",
                "hay turnos que se solapan en el mismo día",
            ));
        }
    }
    for dia in 1..=7 {
        if horario.iter().filter(|t| t.dia_semana == dia).count() > TURNOS_POR_DIA {
            return Err(ErrorNucleo::validacion(
                "turnos",
                format!("un día admite como mucho {TURNOS_POR_DIA} turnos"),
            ));
        }
    }
    Ok(horario)
}

/// Horas de trabajo a la semana de un horario, en minutos.
pub fn minutos_semanales(turnos: &[Turno]) -> i64 {
    turnos
        .iter()
        .map(|t| (t.hora_fin - t.hora_inicio).num_minutes())
        .sum()
}

/// Comprueba el periodo de una ausencia: el fin no es anterior al inicio y no pasa de un año.
pub fn periodo_ausencia(desde: NaiveDate, hasta: NaiveDate) -> Resultado<()> {
    if hasta < desde {
        return Err(ErrorNucleo::validacion(
            "hasta",
            "no puede ser anterior a la fecha de inicio",
        ));
    }
    if (hasta - desde).num_days() >= DIAS_MAXIMOS_AUSENCIA {
        return Err(ErrorNucleo::validacion(
            "hasta",
            "una ausencia no puede pasar de un año; regístrala en varios tramos",
        ));
    }
    Ok(())
}

/// Días laborables (de lunes a viernes) de un periodo, ambos incluidos. Sirve de orientación en
/// el calendario; los festivos no se descuentan (sin calendario laboral, PI-101).
pub fn dias_laborables(desde: NaiveDate, hasta: NaiveDate) -> u32 {
    desde
        .iter_days()
        .take_while(|d| *d <= hasta)
        .filter(|d| d.weekday().number_from_monday() <= 5)
        .count() as u32
}

/// Comprueba el periodo `AAAA-MM` de una nómina.
pub fn periodo_nomina(texto: &str) -> Resultado<String> {
    let t = texto.trim();
    let valido = t.len() == 7
        && t.as_bytes()[4] == b'-'
        && t[..4].chars().all(|c| c.is_ascii_digit())
        && t[5..].parse::<u8>().is_ok_and(|m| (1..=12).contains(&m))
        && t[5..].chars().all(|c| c.is_ascii_digit());
    if valido {
        Ok(t.to_string())
    } else {
        Err(ErrorNucleo::validacion(
            "periodo",
            "debe ser un mes con el formato AAAA-MM",
        ))
    }
}

/// Comprueba un permiso de conducir: letras y números de la clase (`B`, `C1`, `B+E`…).
pub fn permiso_conducir(texto: &str) -> Resultado<String> {
    let t = texto.trim().to_ascii_uppercase();
    let valido = !t.is_empty()
        && t.len() <= 20
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == ',' || c == ' ');
    if valido {
        Ok(t)
    } else {
        Err(ErrorNucleo::validacion(
            "permiso_conducir",
            "debe ser la clase del permiso (B, C1, B+E…), hasta 20 caracteres",
        ))
    }
}

/// Deja a la vista solo los tres últimos caracteres de un documento de identidad para la
/// auditoría y los listados (provisional, PI-112).
pub fn enmascarar(documento: &str) -> String {
    let visibles = documento.len().saturating_sub(3);
    format!("{}{}", "*".repeat(visibles), &documento[visibles..])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn f(t: &str) -> NaiveDate {
        fecha("f", t).expect("fecha")
    }

    #[test]
    fn el_horario_se_ordena_y_rechaza_solapes() {
        let h = horario(&[
            (2, "15:00", "18:00"),
            (1, "08:00", "14:00"),
            (2, "08:00", "14:00"),
        ])
        .expect("horario válido");
        assert_eq!(h[0].dia_semana, 1);
        assert_eq!(minutos_semanales(&h), 6 * 60 + 6 * 60 + 3 * 60);
        assert!(horario(&[(1, "08:00", "14:00"), (1, "13:00", "15:00")]).is_err());
        assert!(horario(&[(8, "08:00", "14:00")]).is_err());
        assert!(horario(&[(1, "14:00", "08:00")]).is_err());
        assert!(horario(&[]).expect("vacío").is_empty());
    }

    #[test]
    fn el_periodo_de_una_ausencia_se_comprueba() {
        assert!(periodo_ausencia(f("2026-08-01"), f("2026-08-15")).is_ok());
        assert!(periodo_ausencia(f("2026-08-15"), f("2026-08-01")).is_err());
        assert!(periodo_ausencia(f("2026-01-01"), f("2027-01-02")).is_err());
    }

    #[test]
    fn los_dias_laborables_no_cuentan_el_fin_de_semana() {
        // Del lunes 14 al domingo 20 de diciembre de 2026: cinco laborables.
        assert_eq!(dias_laborables(f("2026-12-14"), f("2026-12-20")), 5);
        assert_eq!(dias_laborables(f("2026-12-19"), f("2026-12-19")), 0);
    }

    #[test]
    fn los_periodos_de_nomina_y_los_permisos_de_conducir() {
        assert_eq!(periodo_nomina(" 2026-11 ").expect("válido"), "2026-11");
        assert!(periodo_nomina("2026-13").is_err());
        assert!(periodo_nomina("26-11").is_err());
        assert_eq!(permiso_conducir("b").expect("válido"), "B");
        assert!(permiso_conducir("").is_err());
        assert!(permiso_conducir("B; DROP").is_err());
    }

    #[test]
    fn el_calendario_no_ensena_bajas_medicas() {
        assert_eq!(TipoAusencia::BajaMedica.en_calendario(), "ausencia");
        assert_eq!(TipoAusencia::Vacaciones.en_calendario(), "vacaciones");
        assert_eq!(enmascarar("12345678Z"), "******78Z");
    }
}
