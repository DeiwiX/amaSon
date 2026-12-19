//! Dominio de «Puntos de recogida»: tipos y reglas de negocio puras.
//!
//! Aquí no hay base de datos ni HTTP, para que las reglas se prueben con pruebas unitarias
//! rápidas. Los errores se devuelven como `nucleo::ErrorNucleo` y los importes como
//! `nucleo::importe::Importe`. Los datos de contacto y la dirección se comprueban con las reglas
//! de `terceros::dominio`, que son las mismas para todas las fichas.

use chrono::NaiveTime;
use nucleo::importe::{Importe, Moneda};
use nucleo::{ErrorNucleo, Resultado};

/// Días de custodia si el parámetro `puntos.dias_custodia` no está (PI-45).
pub const DIAS_CUSTODIA_POR_DEFECTO: u8 = 3;

/// Días de custodia admitidos en un punto.
pub const DIAS_CUSTODIA_MAXIMOS: u8 = 30;

/// Paquetes que, como mucho, puede guardar un punto a la vez (PI-43).
pub const CAPACIDAD_MAXIMA: u32 = 10_000;

/// Turnos de apertura que admite un mismo día (mañana, tarde...).
pub const TURNOS_POR_DIA: usize = 4;

/// Situación de la ficha de un punto (baja lógica, PI-98).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoPunto {
    Alta,
    Baja,
}

impl EstadoPunto {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoPunto::Alta => "alta",
            EstadoPunto::Baja => "baja",
        }
    }
}

/// Un turno de apertura de un punto (PI-44). Un día puede tener varios (turno partido).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Turno {
    /// 1 lunes … 7 domingo (ISO 8601).
    pub dia_semana: u8,
    pub apertura: NaiveTime,
    pub cierre: NaiveTime,
}

/// Lee una hora en formato `HH:MM` (o `HH:MM:SS`).
pub fn hora(campo: &str, texto: &str) -> Resultado<NaiveTime> {
    let t = texto.trim();
    NaiveTime::parse_from_str(t, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(t, "%H:%M:%S"))
        .map_err(|_| ErrorNucleo::validacion(campo, "debe ser una hora con el formato HH:MM"))
}

/// Comprueba un horario semanal completo y lo devuelve ordenado por día y hora.
///
/// Cada turno cierra después de abrir, los días van del 1 (lunes) al 7 (domingo), no hay turnos
/// que se solapen en un mismo día y cada día tiene como mucho [`TURNOS_POR_DIA`]. Un horario
/// vacío es válido: el punto todavía no ha dicho cuándo abre.
pub fn horario(turnos: &[(u8, &str, &str)]) -> Resultado<Vec<Turno>> {
    let mut horario = Vec::with_capacity(turnos.len());
    for (dia, apertura, cierre) in turnos {
        if !(1..=7).contains(dia) {
            return Err(ErrorNucleo::validacion(
                "horarios",
                "el día de la semana va del 1 (lunes) al 7 (domingo)",
            ));
        }
        let apertura = hora("horarios", apertura)?;
        let cierre = hora("horarios", cierre)?;
        if cierre <= apertura {
            return Err(ErrorNucleo::validacion(
                "horarios",
                "la hora de cierre debe ser posterior a la de apertura",
            ));
        }
        horario.push(Turno {
            dia_semana: *dia,
            apertura,
            cierre,
        });
    }
    horario.sort();
    for par in horario.windows(2) {
        if par[0].dia_semana == par[1].dia_semana && par[1].apertura < par[0].cierre {
            return Err(ErrorNucleo::validacion(
                "horarios",
                "hay turnos que se solapan en el mismo día",
            ));
        }
    }
    for dia in 1..=7 {
        if horario.iter().filter(|t| t.dia_semana == dia).count() > TURNOS_POR_DIA {
            return Err(ErrorNucleo::validacion(
                "horarios",
                format!("un día admite como mucho {TURNOS_POR_DIA} turnos"),
            ));
        }
    }
    Ok(horario)
}

/// Paquetes que el punto puede guardar a la vez (PI-43).
pub fn capacidad(valor: u32) -> Resultado<u32> {
    if (1..=CAPACIDAD_MAXIMA).contains(&valor) {
        Ok(valor)
    } else {
        Err(ErrorNucleo::validacion(
            "capacidad_maxima",
            format!("debe estar entre 1 y {CAPACIDAD_MAXIMA} paquetes"),
        ))
    }
}

/// Días que el punto guarda un paquete antes de que vuelva al almacén (PI-45, PI-46).
pub fn dias_custodia(valor: u8) -> Resultado<u8> {
    if (1..=DIAS_CUSTODIA_MAXIMOS).contains(&valor) {
        Ok(valor)
    } else {
        Err(ErrorNucleo::validacion(
            "dias_custodia",
            format!("debe estar entre 1 y {DIAS_CUSTODIA_MAXIMOS} días"),
        ))
    }
}

/// Comisión que cobra el punto por paquete (PI-47): no negativa y en una moneda válida.
pub fn comision(centimos: i64, moneda: Option<&str>) -> Resultado<Importe> {
    let moneda = match moneda {
        Some(m) => Moneda::nueva(m.trim()).map_err(|_| {
            ErrorNucleo::validacion(
                "comision",
                "la moneda debe ser un código ISO 4217, como EUR",
            )
        })?,
        None => Moneda::EUR,
    };
    if centimos < 0 {
        return Err(ErrorNucleo::validacion(
            "comision",
            "la comisión no puede ser negativa",
        ));
    }
    Ok(Importe::new(centimos, moneda))
}

/// Días de custodia a partir del valor del parámetro `puntos.dias_custodia`; si no es válido,
/// [`DIAS_CUSTODIA_POR_DEFECTO`].
pub fn dias_custodia_de_parametro(valor: Option<&str>) -> u8 {
    valor
        .and_then(|v| v.trim().parse::<u8>().ok())
        .and_then(|d| dias_custodia(d).ok())
        .unwrap_or(DIAS_CUSTODIA_POR_DEFECTO)
}

/// Texto opcional: vacío significa «sin valor».
pub fn opcional(campo: &str, valor: Option<&str>, maximo: usize) -> Resultado<Option<String>> {
    match valor.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Ok(Some(terceros::dominio::texto(campo, t, maximo)?)),
        None => Ok(None),
    }
}

/// Pasa a minúsculas y quita las tildes y diéresis de las vocales, conservando la eñe (RF-63).
pub fn plegar(texto: &str) -> String {
    texto
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            otra => otra,
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rf63_pliega_localidades_sin_perder_la_enie() {
        assert_eq!(plegar("Málaga"), "malaga");
        assert_eq!(plegar("MALAGA"), "malaga");
        assert_eq!(plegar("Cádiz"), "cadiz");
        assert_eq!(plegar("Peñíscola"), "peñiscola");
        assert_eq!(plegar("PEÑÍSCOLA"), "peñiscola");
    }

    #[test]
    fn rf63_pliega_las_vocales_con_acento_o_dieresis() {
        assert_eq!(
            plegar("ÁàâÄ ÉèêË ÍìîÏ ÓòôÖ ÚùûÜ"),
            "aaaa eeee iiii oooo uuuu"
        );
    }

    #[test]
    fn horario_valido_y_ordenado() {
        let h = horario(&[
            (2, "16:00", "20:00"),
            (1, "09:00", "14:00"),
            (2, "09:00", "14:00"),
        ])
        .expect("válido");
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].dia_semana, 1);
        assert_eq!(
            h[1].apertura,
            NaiveTime::from_hms_opt(9, 0, 0).expect("hora")
        );
        assert!(horario(&[]).expect("vacío").is_empty());
    }

    #[test]
    fn horario_no_valido() {
        assert!(horario(&[(0, "09:00", "14:00")]).is_err());
        assert!(horario(&[(8, "09:00", "14:00")]).is_err());
        assert!(horario(&[(1, "14:00", "09:00")]).is_err());
        assert!(horario(&[(1, "09:00", "09:00")]).is_err());
        assert!(horario(&[(1, "9h", "14:00")]).is_err());
        assert!(horario(&[(1, "09:00", "14:00"), (1, "13:00", "18:00")]).is_err());
        let cinco: Vec<(u8, &str, &str)> = vec![
            (3, "08:00", "09:00"),
            (3, "10:00", "11:00"),
            (3, "12:00", "13:00"),
            (3, "14:00", "15:00"),
            (3, "16:00", "17:00"),
        ];
        assert!(horario(&cinco).is_err());
    }

    #[test]
    fn turnos_contiguos_no_se_solapan() {
        assert!(horario(&[(1, "09:00", "14:00"), (1, "14:00", "18:00")]).is_ok());
    }

    #[test]
    fn limites_de_capacidad_custodia_y_comision() {
        assert!(capacidad(0).is_err());
        assert!(capacidad(50).is_ok());
        assert!(capacidad(CAPACIDAD_MAXIMA + 1).is_err());
        assert!(dias_custodia(0).is_err());
        assert_eq!(dias_custodia(3).expect("válido"), 3);
        assert!(dias_custodia(31).is_err());
        assert!(comision(-1, None).is_err());
        assert!(comision(50, Some("eur")).is_err());
        assert_eq!(comision(50, None).expect("válida").moneda, Moneda::EUR);
    }

    #[test]
    fn dias_de_custodia_del_parametro() {
        assert_eq!(dias_custodia_de_parametro(Some("5")), 5);
        assert_eq!(dias_custodia_de_parametro(Some("0")), 3);
        assert_eq!(dias_custodia_de_parametro(Some("x")), 3);
        assert_eq!(dias_custodia_de_parametro(None), 3);
    }
}
