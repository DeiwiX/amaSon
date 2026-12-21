//! Filtro del correo externo y control del spam (RF-99, PI-88). Reglas puras, sin BD.
//!
//! El correo que llega de fuera pasa por dos filtros, al estilo de Gmail (PI-88):
//!
//! 1. **Reglas** que configura administración (`correo.reglas_gestionar`): si el remitente, su
//!    dominio, el asunto o el texto cumplen la condición, la regla decide qué se hace. Se aplican
//!    por prioridad (menor primero); `marcar_leido` se suma a las demás y la primera de las
//!    otras acciones que se cumpla decide.
//! 2. **Puntuación**: si ninguna regla ha decidido, se puntúa el correo con señales típicas del
//!    spam. Si llega al umbral (parámetro `correo.umbral_spam`), es spam.
//!
//! Las señales, sus pesos y el umbral de 4 puntos los validó el Product Owner el 16 dic 2026
//! (RF-99, PI-88); se ajustan con el umbral y con reglas sin tocar el código.
//!
//! Además, el correo de un **remitente automático** (`no-reply@`, `mailer-daemon@`…) que no es
//! un colaborador validado se descarta sin abrir solicitud ([`remitente_automatico`]): nadie
//! responde desde esas direcciones (decisión del 16 dic 2026, tras entrar como solicitudes los
//! avisos de Google del 15 dic).
//!
//! Solo se filtra el correo externo: el correo entre trabajadores no pasa por aquí (RF-99).

use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Map, Value, json};

/// Umbral por defecto si el parámetro `correo.umbral_spam` no existe o no es un número.
pub const UMBRAL_POR_DEFECTO: f64 = 4.0;
/// Longitud máxima de cada texto de una condición.
pub const MAXIMO_CONDICION: usize = 254;
/// Longitud máxima del nombre de una regla (columna `nombre`).
pub const MAXIMO_NOMBRE: usize = 100;

/// Palabras y expresiones típicas del spam, en minúsculas (PI-88).
const PALABRAS_SPAM: &[&str] = &[
    "gratis",
    "ganador",
    "has ganado",
    "premio",
    "lotería",
    "loteria",
    "bitcoin",
    "criptomoneda",
    "haz clic",
    "pulsa aquí",
    "oferta exclusiva",
    "sin coste",
    "dinero fácil",
    "herencia",
    "casino",
    "viagra",
    "préstamo inmediato",
    "click here",
    "free money",
    "winner",
];

/// Qué hace una regla cuando se cumple su condición.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccionRegla {
    /// Lo deja en la carpeta de spam.
    ASpam,
    /// Lo entrega en la bandeja de entrada aunque parezca spam.
    Permitir,
    /// Lo entrega archivado (columna: `a_carpeta`).
    Archivar,
    /// Lo entrega como leído; se suma a las demás acciones.
    MarcarLeido,
    /// No lo entrega ni abre solicitud; queda apuntado en la auditoría.
    Bloquear,
}

impl AccionRegla {
    /// Valor de la columna `accion`.
    pub fn como_texto(self) -> &'static str {
        match self {
            AccionRegla::ASpam => "a_spam",
            AccionRegla::Permitir => "permitir",
            AccionRegla::Archivar => "a_carpeta",
            AccionRegla::MarcarLeido => "marcar_leido",
            AccionRegla::Bloquear => "bloquear",
        }
    }

    /// Acción a partir del valor de la columna.
    pub fn desde_texto(texto: &str) -> Option<Self> {
        [
            AccionRegla::ASpam,
            AccionRegla::Permitir,
            AccionRegla::Archivar,
            AccionRegla::MarcarLeido,
            AccionRegla::Bloquear,
        ]
        .into_iter()
        .find(|a| a.como_texto() == texto)
    }
}

/// Condición de una regla. Se cumple si se cumplen todos los criterios indicados.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Condicion {
    /// Dirección exacta del remitente.
    pub remitente: Option<String>,
    /// Dominio del remitente; incluye sus subdominios.
    pub dominio: Option<String>,
    /// Texto contenido en el asunto, sin distinguir mayúsculas.
    pub asunto: Option<String>,
    /// Texto contenido en el cuerpo, sin distinguir mayúsculas.
    pub texto: Option<String>,
}

fn criterio(campo: &'static str, valor: Option<&str>) -> Resultado<Option<String>> {
    let Some(v) = valor.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    if v.chars().count() > MAXIMO_CONDICION || v.chars().any(char::is_control) {
        return Err(ErrorNucleo::validacion(
            campo,
            format!("admite hasta {MAXIMO_CONDICION} caracteres en una sola línea"),
        ));
    }
    Ok(Some(v.to_lowercase()))
}

impl Condicion {
    /// Valida y normaliza una condición: al menos un criterio, en minúsculas.
    pub fn nueva(
        remitente: Option<&str>,
        dominio: Option<&str>,
        asunto: Option<&str>,
        texto: Option<&str>,
    ) -> Resultado<Self> {
        let remitente = match criterio("remitente", remitente)? {
            Some(r) => Some(crate::dominio::direccion("remitente", &r)?),
            None => None,
        };
        let dominio = criterio("dominio", dominio)?
            .map(|d| d.trim_start_matches('@').to_string())
            .filter(|d| !d.is_empty());
        if let Some(d) = &dominio
            && (d.contains('@') || d.chars().any(char::is_whitespace) || !d.contains('.'))
        {
            return Err(ErrorNucleo::validacion(
                "dominio",
                format!("«{d}» no es un dominio"),
            ));
        }
        let c = Self {
            remitente,
            dominio,
            asunto: criterio("asunto", asunto)?,
            texto: criterio("texto", texto)?,
        };
        if c == Self::default() {
            return Err(ErrorNucleo::validacion(
                "condicion",
                "indica al menos un criterio: remitente, dominio, asunto o texto",
            ));
        }
        Ok(c)
    }

    /// Lee la condición guardada en la columna `condicion` (JSON).
    ///
    /// Una condición guardada que no se entiende no se cumple nunca: así una fila mal escrita
    /// a mano no puede mandar todo el correo al spam.
    pub fn desde_json(texto: &str) -> Option<Self> {
        let v: Value = serde_json::from_str(texto).ok()?;
        let leer = |clave: &str| v.get(clave).and_then(Value::as_str);
        Self::nueva(
            leer("remitente"),
            leer("dominio"),
            leer("asunto"),
            leer("texto"),
        )
        .ok()
    }

    /// Valor que se guarda en la columna `condicion`.
    pub fn a_json(&self) -> Value {
        let mut m = Map::new();
        for (clave, valor) in [
            ("remitente", &self.remitente),
            ("dominio", &self.dominio),
            ("asunto", &self.asunto),
            ("texto", &self.texto),
        ] {
            if let Some(v) = valor {
                m.insert(clave.to_string(), json!(v));
            }
        }
        Value::Object(m)
    }

    /// Indica si el correo cumple la condición.
    pub fn cumple(&self, correo: &Entrante<'_>) -> bool {
        let remitente = correo.remitente.to_lowercase();
        let dominio_remitente = remitente.rsplit_once('@').map_or("", |(_, d)| d);
        self.remitente.as_ref().is_none_or(|r| *r == remitente)
            && self.dominio.as_ref().is_none_or(|d| {
                dominio_remitente == d || dominio_remitente.ends_with(&format!(".{d}"))
            })
            && self
                .asunto
                .as_ref()
                .is_none_or(|a| correo.asunto.to_lowercase().contains(a))
            && self
                .texto
                .as_ref()
                .is_none_or(|t| correo.texto.to_lowercase().contains(t))
    }
}

/// Regla vigente, tal como la usa el filtro.
#[derive(Debug, Clone)]
pub struct Regla {
    pub id: u64,
    pub condicion: Condicion,
    pub accion: AccionRegla,
    pub prioridad: i16,
}

/// Correo externo que se filtra.
#[derive(Debug, Clone, Copy)]
pub struct Entrante<'a> {
    pub remitente: &'a str,
    pub asunto: &'a str,
    pub texto: &'a str,
}

/// Dónde acaba un correo externo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    Entrada,
    Archivo,
    Spam,
    /// No se entrega (regla «bloquear»).
    Bloqueado,
}

/// Resultado del filtro.
#[derive(Debug, Clone, PartialEq)]
pub struct Veredicto {
    pub destino: Destino,
    /// Se entrega ya leído.
    pub leido: bool,
    /// Puntuación de spam calculada (se calcula siempre, para la columna `puntuacion_spam`).
    pub puntuacion: f64,
    /// Regla que ha decidido el destino, si alguna.
    pub regla_id: Option<u64>,
}

impl Veredicto {
    /// Indica si el correo se considera spam o está bloqueado.
    pub fn rechazado(&self) -> bool {
        matches!(self.destino, Destino::Spam | Destino::Bloqueado)
    }
}

/// Indica si la dirección es de un remitente automático, al que no se puede responder:
/// `no-reply`, `noreply`, `do-not-reply`, `mailer-daemon`, `postmaster` o `bounce` (con
/// cualquier separador y lo que siga, como `no-reply-avisos@` o `noreply+id@`).
pub fn remitente_automatico(direccion: &str) -> bool {
    let local = direccion
        .rsplit_once('@')
        .map_or(direccion, |(l, _)| l)
        .to_lowercase();
    let local = local.split('+').next().unwrap_or_default();
    let junto: String = local
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | '.'))
        .collect();
    junto.starts_with("noreply")
        || junto.starts_with("donotreply")
        || junto.starts_with("bounce")
        || junto == "mailerdaemon"
        || junto == "postmaster"
}

/// Puntúa un correo con señales típicas del spam (RF-99, PI-88).
///
/// - Cada palabra o expresión típica distinta: +1 (como mucho +4).
/// - Muchos enlaces: +1,5 desde 4 y +3 desde 10.
/// - Escrito casi todo en mayúsculas (más del 60 % de al menos 20 letras): +2.
/// - Tres signos de exclamación seguidos: +1.
/// - Sin asunto: +0,5.
pub fn puntuar(correo: &Entrante<'_>) -> f64 {
    let todo = format!("{}\n{}", correo.asunto, correo.texto);
    let minusculas = todo.to_lowercase();
    let mut puntos = 0.0;

    let palabras = PALABRAS_SPAM
        .iter()
        .filter(|p| minusculas.contains(*p))
        .count()
        .min(4);
    puntos += palabras as f64;

    let enlaces = ["http://", "https://", "www."]
        .iter()
        .map(|p| minusculas.matches(p).count())
        .sum::<usize>();
    if enlaces >= 10 {
        puntos += 3.0;
    } else if enlaces >= 4 {
        puntos += 1.5;
    }

    let letras = todo.chars().filter(|c| c.is_alphabetic()).count();
    let mayusculas = todo.chars().filter(|c| c.is_uppercase()).count();
    if letras >= 20 && mayusculas * 10 > letras * 6 {
        puntos += 2.0;
    }

    if todo.contains("!!!") {
        puntos += 1.0;
    }
    if correo.asunto.trim().is_empty() {
        puntos += 0.5;
    }
    puntos
}

/// Decide qué hacer con un correo externo. `reglas` son las activas, en cualquier orden.
pub fn decidir(reglas: &[Regla], correo: &Entrante<'_>, umbral: f64) -> Veredicto {
    let mut ordenadas: Vec<&Regla> = reglas.iter().collect();
    ordenadas.sort_by_key(|r| (r.prioridad, r.id));
    let puntuacion = puntuar(correo);
    let mut leido = false;
    let mut decision: Option<(Destino, u64)> = None;
    for regla in ordenadas.into_iter().filter(|r| r.condicion.cumple(correo)) {
        let destino = match regla.accion {
            AccionRegla::MarcarLeido => {
                leido = true;
                continue;
            }
            AccionRegla::Permitir => Destino::Entrada,
            AccionRegla::Archivar => Destino::Archivo,
            AccionRegla::ASpam => Destino::Spam,
            AccionRegla::Bloquear => Destino::Bloqueado,
        };
        if decision.is_none() {
            decision = Some((destino, regla.id));
        }
    }
    let (destino, regla_id) = match decision {
        Some((d, id)) => (d, Some(id)),
        None if puntuacion >= umbral => (Destino::Spam, None),
        None => (Destino::Entrada, None),
    };
    Veredicto {
        destino,
        leido,
        puntuacion,
        regla_id,
    }
}

/// Valida el nombre de una regla.
pub fn nombre_de_regla(texto: &str) -> Resultado<String> {
    let n = texto.trim();
    if n.is_empty() || n.chars().count() > MAXIMO_NOMBRE || n.chars().any(char::is_control) {
        return Err(ErrorNucleo::validacion(
            "nombre",
            format!("indica un nombre de hasta {MAXIMO_NOMBRE} caracteres"),
        ));
    }
    Ok(n.to_string())
}

#[cfg(test)]
mod pruebas {
    //! T-CORREO-A02 ya está cubierto por reconoce_los_remitentes_automaticos.

    use super::*;

    #[test]
    fn rf99_en_el_umbral_va_a_spam() {
        // T-CORREO-A01
        let umbral = UMBRAL_POR_DEFECTO;
        for (asunto, texto, puntos, destino) in [
            ("", "gratis premio bitcoin", 3.5, Destino::Entrada),
            ("Oferta", "gratis premio bitcoin casino", 4.0, Destino::Spam),
            ("", "gratis premio bitcoin casino", 4.5, Destino::Spam),
        ] {
            let v = decidir(
                &[],
                &correo("prueba-correo@externo.example", asunto, texto),
                umbral,
            );
            assert!((v.puntuacion - puntos).abs() < f64::EPSILON);
            assert_eq!(v.destino, destino);
        }

        let aviso = correo(
            "prueba-correo@externo.example",
            "Oferta",
            "gratis premio bitcoin casino",
        );
        assert_eq!(decidir(&[], &aviso, umbral + 0.5).destino, Destino::Entrada);
    }

    #[test]
    fn rf93_archiva_y_marca_segun_la_prioridad_y_la_condicion() {
        // T-CORREO-A05
        let dominio = Condicion::nueva(None, Some("socio.example"), None, None).expect("dominio");
        let asunto = Condicion::nueva(None, None, Some("albarán"), None).expect("asunto");
        let ajena = Condicion::nueva(None, Some("otro.example"), None, None).expect("dominio");
        let reglas = [
            regla(1, dominio.clone(), AccionRegla::ASpam, 20),
            regla(2, asunto, AccionRegla::MarcarLeido, 30),
            regla(3, dominio, AccionRegla::Archivar, 10),
            regla(4, ajena, AccionRegla::Bloquear, 0),
        ];
        let remitente = "prueba-correo@socio.example";
        let archivado = decidir(
            &reglas,
            &correo(remitente, "ALBARÁN", "Adjunto."),
            UMBRAL_POR_DEFECTO,
        );
        assert_eq!(archivado.destino, Destino::Archivo);
        assert_eq!(archivado.regla_id, Some(3));
        assert!(archivado.leido);

        let sin_marcar = decidir(
            &reglas,
            &correo(remitente, "Aviso", "Adjunto."),
            UMBRAL_POR_DEFECTO,
        );
        assert_eq!(sin_marcar.destino, Destino::Archivo);
        assert!(!sin_marcar.leido);
    }

    #[test]
    fn reconoce_los_remitentes_automaticos() {
        for d in [
            "no-reply@accounts.google.com",
            "noreply@x.example",
            "No_Reply@x.example",
            "do-not-reply@x.example",
            "donotreply@x.example",
            "noreply-avisos@x.example",
            "no.reply+123@x.example",
            "MAILER-DAEMON@x.example",
            "postmaster@x.example",
            "bounces+abc@x.example",
        ] {
            assert!(remitente_automatico(d), "{d}");
        }
        for d in [
            "ana@x.example",
            "reply@x.example",
            "norberto@x.example",
            "info@noreply.example",
            "postmaster.general@x.example",
        ] {
            assert!(!remitente_automatico(d), "{d}");
        }
    }

    fn correo<'a>(remitente: &'a str, asunto: &'a str, texto: &'a str) -> Entrante<'a> {
        Entrante {
            remitente,
            asunto,
            texto,
        }
    }

    fn regla(id: u64, c: Condicion, accion: AccionRegla, prioridad: i16) -> Regla {
        Regla {
            id,
            condicion: c,
            accion,
            prioridad,
        }
    }

    #[test]
    fn condiciones() {
        assert!(Condicion::nueva(None, None, Some("  "), None).is_err());
        assert!(Condicion::nueva(Some("no-es-correo"), None, None, None).is_err());
        assert!(Condicion::nueva(None, Some("sin-punto"), None, None).is_err());
        let c =
            Condicion::nueva(None, Some("@Spam.Example"), Some("Oferta"), None).expect("válida");
        assert_eq!(c.dominio.as_deref(), Some("spam.example"));
        assert!(c.cumple(&correo("a@spam.example", "Gran OFERTA", "")));
        assert!(c.cumple(&correo("a@correo.spam.example", "oferta", "")));
        assert!(!c.cumple(&correo("a@nospam.example", "oferta", "")));
        assert!(!c.cumple(&correo("a@spam.example", "hola", "")));
        let ida = Condicion::desde_json(&c.a_json().to_string()).expect("se lee");
        assert_eq!(ida, c);
        assert_eq!(Condicion::desde_json("{}"), None);
        assert_eq!(Condicion::desde_json("no es json"), None);
    }

    #[test]
    fn acciones_ida_y_vuelta() {
        for t in [
            "a_spam",
            "permitir",
            "a_carpeta",
            "marcar_leido",
            "bloquear",
        ] {
            assert_eq!(
                AccionRegla::desde_texto(t).map(AccionRegla::como_texto),
                Some(t)
            );
        }
    }

    #[test]
    fn rf99_cada_senal_suma_su_peso() {
        // T-CORREO-A01
        let remitente = "prueba-correo@externo.example";
        let cuatro_enlaces = "https://sitio.example ".repeat(4);
        let diez_enlaces = "https://sitio.example ".repeat(10);
        let casos = [
            ("Nota", "gratis gratis premio", 2.0),
            ("Nota", "gratis premio bitcoin casino herencia", 4.0),
            ("Nota", cuatro_enlaces.as_str(), 1.5),
            ("Nota", diez_enlaces.as_str(), 3.0),
            ("Nota", "ESTE ES EL TEXTO DE LA REUNION", 2.0),
            ("Nota", "Hola!!!", 1.0),
            ("", "Hola", 0.5),
            (
                "",
                "gratis premio!!! https://a.example https://b.example https://c.example https://d.example",
                5.0,
            ),
        ];
        for (asunto, texto, esperado) in casos {
            let obtenido = puntuar(&correo(remitente, asunto, texto));
            assert!(
                (obtenido - esperado).abs() < f64::EPSILON,
                "puntuación de {asunto:?} / {texto:?}: {obtenido}, se esperaba {esperado}"
            );
        }
    }

    #[test]
    fn puntuacion() {
        let normal = correo("a@b.example", "Pedido 123", "Hola, os confirmo el pedido.");
        assert!(puntuar(&normal) < UMBRAL_POR_DEFECTO);
        let spam = correo(
            "a@b.example",
            "HAS GANADO UN PREMIO!!!",
            "ENHORABUENA, ERES EL GANADOR DE LA LOTERÍA. HAZ CLIC AQUÍ: http://x.example",
        );
        assert!(puntuar(&spam) >= UMBRAL_POR_DEFECTO, "{}", puntuar(&spam));
    }

    #[test]
    fn las_reglas_deciden_antes_que_la_puntuacion() {
        let spam = correo(
            "ofertas@socio.example",
            "",
            "GRATIS!!! premio bitcoin casino herencia",
        );
        assert_eq!(decidir(&[], &spam, 4.0).destino, Destino::Spam);

        let permitir = regla(
            1,
            Condicion::nueva(None, Some("socio.example"), None, None).expect("válida"),
            AccionRegla::Permitir,
            100,
        );
        let leido = regla(
            2,
            Condicion::nueva(None, None, None, Some("premio")).expect("válida"),
            AccionRegla::MarcarLeido,
            50,
        );
        let v = decidir(&[permitir.clone(), leido], &spam, 4.0);
        assert_eq!(v.destino, Destino::Entrada);
        assert!(v.leido);
        assert_eq!(v.regla_id, Some(1));

        let bloquear = regla(
            3,
            Condicion::nueva(Some("ofertas@socio.example"), None, None, None).expect("válida"),
            AccionRegla::Bloquear,
            10,
        );
        let v = decidir(&[permitir, bloquear], &spam, 4.0);
        assert_eq!(v.destino, Destino::Bloqueado);
        assert!(v.rechazado());
    }

    #[test]
    fn nombres() {
        assert!(nombre_de_regla(" ").is_err());
        assert!(nombre_de_regla(&"x".repeat(MAXIMO_NOMBRE + 1)).is_err());
        assert_eq!(nombre_de_regla(" Spam ").ok().as_deref(), Some("Spam"));
    }
}
