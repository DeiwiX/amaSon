//! Reglas puras del reparto, sin BD ni HTTP: distancias y tiempos (ADR-0023), coordenadas de una
//! dirección sin geocodificación externa (RNF-18), el planificador de rutas del día (PI-28,
//! PI-29, RN-01) y las horas estimadas de cada parada (PI-31).

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc, Weekday};
use nucleo::{ErrorNucleo, Resultado};

/// Radio medio de la Tierra en metros.
const RADIO_TIERRA_M: f64 = 6_371_000.0;

/// Un punto en el mapa (grados decimales, WGS 84).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Punto {
    pub latitud: f64,
    pub longitud: f64,
}

impl Punto {
    pub fn new(latitud: f64, longitud: f64) -> Self {
        Self { latitud, longitud }
    }
}

/// Lugar que se muestra mientras el paquete espera [PROPUESTA · RF-135, RN-26].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LugarEspera {
    Almacen,
    Origen,
}

/// Decide qué punto mostrar en el seguimiento público [PROPUESTA · RF-135, RN-26].
pub fn donde_espera(
    estado: &str,
    viene_de_origen: bool,
    ruta_en_curso: Option<bool>,
    ultimo_intento: Option<&str>,
) -> Option<LugarEspera> {
    if ruta_en_curso == Some(true) {
        return None;
    }

    match (estado, viene_de_origen) {
        ("incidencia", _) => match ultimo_intento {
            Some("direccion_erronea" | "ausente" | "rechazado" | "sin_firma") => {
                Some(LugarEspera::Almacen)
            }
            _ => None,
        },
        ("recibida" | "recogida_pendiente", true) => Some(LugarEspera::Origen),
        ("recibida" | "en_preparacion", false) => Some(LugarEspera::Almacen),
        ("en_transito" | "en_reparto", false) if ruta_en_curso == Some(false) => {
            Some(LugarEspera::Almacen)
        }
        _ => None,
    }
}

/// Distancia en línea recta entre dos puntos (fórmula del semiverseno), en metros.
pub fn distancia_recta_m(a: Punto, b: Punto) -> f64 {
    let (la1, la2) = (a.latitud.to_radians(), b.latitud.to_radians());
    let dla = la2 - la1;
    let dlo = (b.longitud - a.longitud).to_radians();
    let h = (dla / 2.0).sin().powi(2) + la1.cos() * la2.cos() * (dlo / 2.0).sin().powi(2);
    2.0 * RADIO_TIERRA_M * h.sqrt().min(1.0).asin()
}

/// Cálculo de distancias y tiempos entre puntos. Hoy solo hay [`LineaRecta`]; una implementación
/// con un servicio de rutas entraría solo si cambia RNF-18 (ADR-0023).
pub trait Enrutador {
    /// Distancia por calle estimada, en metros.
    fn distancia_m(&self, a: Punto, b: Punto) -> f64;
    /// Tiempo de viaje estimado, en segundos.
    fn tiempo_s(&self, a: Punto, b: Punto) -> f64;

    /// Matriz de distancias entre todos los puntos (fila = origen).
    fn matriz_m(&self, puntos: &[Punto]) -> Vec<Vec<f64>> {
        puntos
            .iter()
            .map(|a| puntos.iter().map(|b| self.distancia_m(*a, *b)).collect())
            .collect()
    }
}

/// Distancia = línea recta × factor de rodeo; tiempo = distancia ÷ velocidad media (PI-31,
/// parámetros `reparto.factor_rodeo` y `reparto.velocidad_media_kmh`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineaRecta {
    pub factor_rodeo: f64,
    pub velocidad_media_kmh: f64,
}

impl LineaRecta {
    /// Con valores fuera de rango (cero, negativos) usa los de siempre: 1,3 y 25 km/h.
    pub fn new(factor_rodeo: f64, velocidad_media_kmh: f64) -> Self {
        Self {
            factor_rodeo: if factor_rodeo >= 1.0 {
                factor_rodeo
            } else {
                1.3
            },
            velocidad_media_kmh: if velocidad_media_kmh > 0.0 {
                velocidad_media_kmh
            } else {
                25.0
            },
        }
    }
}

impl Enrutador for LineaRecta {
    fn distancia_m(&self, a: Punto, b: Punto) -> f64 {
        distancia_recta_m(a, b) * self.factor_rodeo
    }

    fn tiempo_s(&self, a: Punto, b: Punto) -> f64 {
        self.distancia_m(a, b) / (self.velocidad_media_kmh * 1000.0 / 3600.0)
    }
}

/// Coordenadas de una dirección sin latitud ni longitud: el centro de su código postal con un
/// desplazamiento fijo según `semilla` (el id de la orden), de hasta unos 500 m, para que las de
/// un mismo código postal no caigan todas en el mismo sitio (D-13, ADR-0023).
pub fn coordenadas_aproximadas(centro: Punto, semilla: u64) -> Punto {
    // Mezcla de bits sencilla y estable (no depende de la versión de Rust).
    let mut x = semilla.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    let angulo = (x % 3600) as f64 / 10.0;
    let radio_m = 100.0 + ((x >> 16) % 400) as f64;
    let dlat = radio_m * angulo.to_radians().cos() / 111_320.0;
    let dlon =
        radio_m * angulo.to_radians().sin() / (111_320.0 * centro.latitud.to_radians().cos());
    Punto::new(centro.latitud + dlat, centro.longitud + dlon)
}

/// Lo que se reparte o se recoge en una parada, para el planificador.
#[derive(Debug, Clone, PartialEq)]
pub struct ParadaPorPlanificar {
    pub punto: Punto,
    pub peso_kg: f64,
    /// Zona de reparto del código postal, si la tiene.
    pub zona_id: Option<u64>,
}

/// Una furgoneta disponible ese día.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FurgonetaDisponible {
    pub carga_max_kg: f64,
}

/// Una ruta planificada: índices de las paradas en orden y totales estimados.
#[derive(Debug, Clone, PartialEq)]
pub struct RutaPlanificada {
    /// Índice de la furgoneta en la lista recibida.
    pub furgoneta: usize,
    /// Índices de las paradas en el orden de visita.
    pub paradas: Vec<usize>,
    /// Distancia total, saliendo del almacén y volviendo a él.
    pub distancia_m: f64,
    pub carga_kg: f64,
}

/// Resultado de planificar un día.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlanDelDia {
    pub rutas: Vec<RutaPlanificada>,
    /// Paradas que no caben en ninguna furgoneta: se quedan para otro día.
    pub sin_hueco: Vec<usize>,
}

/// Metros que se suman al coste de meter en una ruta una parada de otra zona: así cada furgoneta
/// tiende a quedarse en una zona (PI-28) sin impedir mezclarlas si no hay más remedio.
const PENALIZACION_OTRA_ZONA_M: f64 = 5_000.0;
/// Pasadas máximas de 2-opt por ruta (RNF-03: acotado aunque haya muchas paradas).
const MAX_PASADAS_2OPT: usize = 50;

/// Planifica las rutas del día (PI-28, PI-29, RN-01):
///
/// 1. Recorre las paradas de la más lejana a la más cercana al almacén.
/// 2. Mete cada una en la furgoneta y el hueco que menos alargan la ruta (inserción más barata),
///    sin pasar de su carga máxima y penalizando mezclar zonas. Lo que no cabe queda sin hueco.
/// 3. Mejora el orden de cada ruta con 2-opt.
///
/// Solo devuelve las furgonetas que salen con alguna parada.
pub fn planificar(
    almacen: Punto,
    furgonetas: &[FurgonetaDisponible],
    paradas: &[ParadaPorPlanificar],
    enrutador: &dyn Enrutador,
) -> PlanDelDia {
    // Punto 0 = almacén; parada i = punto i + 1.
    let mut puntos = Vec::with_capacity(paradas.len() + 1);
    puntos.push(almacen);
    puntos.extend(paradas.iter().map(|p| p.punto));
    let m = enrutador.matriz_m(&puntos);
    let d = |a: usize, b: usize| m[a][b];

    let mut orden: Vec<usize> = (0..paradas.len()).collect();
    orden.sort_by(|a, b| d(0, b + 1).total_cmp(&d(0, a + 1)).then(a.cmp(b)));

    // Secuencias de puntos (sin el almacén) por furgoneta.
    let mut rutas: Vec<Vec<usize>> = vec![Vec::new(); furgonetas.len()];
    let mut carga = vec![0.0_f64; furgonetas.len()];
    let mut sin_hueco = Vec::new();
    for i in orden {
        let p = i + 1;
        let parada = &paradas[i];
        let mut mejor: Option<(f64, usize, usize)> = None;
        for (f, furgoneta) in furgonetas.iter().enumerate() {
            if carga[f] + parada.peso_kg > furgoneta.carga_max_kg + 1e-9 {
                continue;
            }
            let ruta = &rutas[f];
            let otra_zona = !ruta.is_empty()
                && parada.zona_id.is_some()
                && !ruta
                    .iter()
                    .any(|q| paradas[q - 1].zona_id == parada.zona_id);
            let penalizacion = if otra_zona {
                PENALIZACION_OTRA_ZONA_M
            } else {
                0.0
            };
            for hueco in 0..=ruta.len() {
                let antes = if hueco == 0 { 0 } else { ruta[hueco - 1] };
                let despues = if hueco == ruta.len() { 0 } else { ruta[hueco] };
                let coste = d(antes, p) + d(p, despues) - d(antes, despues) + penalizacion;
                if mejor.is_none_or(|(c, _, _)| coste < c - 1e-9) {
                    mejor = Some((coste, f, hueco));
                }
            }
        }
        match mejor {
            Some((_, f, hueco)) => {
                rutas[f].insert(hueco, p);
                carga[f] += parada.peso_kg;
            }
            None => sin_hueco.push(i),
        }
    }
    sin_hueco.sort_unstable();

    let mut plan = PlanDelDia {
        rutas: Vec::new(),
        sin_hueco,
    };
    for (f, mut ruta) in rutas.into_iter().enumerate() {
        if ruta.is_empty() {
            continue;
        }
        dos_opt(&mut ruta, &d);
        plan.rutas.push(RutaPlanificada {
            furgoneta: f,
            distancia_m: longitud_ruta(&ruta, &d),
            paradas: ruta.into_iter().map(|p| p - 1).collect(),
            carga_kg: carga[f],
        });
    }
    plan
}

/// Distancia de almacén → paradas → almacén.
fn longitud_ruta(ruta: &[usize], d: &dyn Fn(usize, usize) -> f64) -> f64 {
    let mut total = 0.0;
    let mut anterior = 0;
    for &p in ruta {
        total += d(anterior, p);
        anterior = p;
    }
    total + d(anterior, 0)
}

/// Mejora el orden invirtiendo tramos mientras acorte la ruta (2-opt), con el almacén fijo al
/// principio y al final.
fn dos_opt(ruta: &mut [usize], d: &dyn Fn(usize, usize) -> f64) {
    let n = ruta.len();
    if n < 3 {
        return;
    }
    let punto = |ruta: &[usize], i: isize| -> usize {
        if i < 0 || i as usize >= ruta.len() {
            0
        } else {
            ruta[i as usize]
        }
    };
    for _ in 0..MAX_PASADAS_2OPT {
        let mut mejora = false;
        for i in 0..n - 1 {
            for j in i + 1..n {
                let a = punto(ruta, i as isize - 1);
                let b = ruta[i];
                let c = ruta[j];
                let e = punto(ruta, j as isize + 1);
                if d(a, c) + d(b, e) + 1e-9 < d(a, b) + d(c, e) {
                    ruta[i..=j].reverse();
                    mejora = true;
                }
            }
        }
        if !mejora {
            break;
        }
    }
}

/// Hora estimada de llegada a cada parada saliendo de `desde` a la hora `salida`, con
/// `servicio` de espera en cada una (PI-31). Devuelve una hora por punto de `paradas`.
pub fn horas_estimadas(
    desde: Punto,
    salida: DateTime<Utc>,
    paradas: &[Punto],
    servicio: Duration,
    enrutador: &dyn Enrutador,
) -> Vec<DateTime<Utc>> {
    let mut hora = salida;
    let mut anterior = desde;
    let mut horas = Vec::with_capacity(paradas.len());
    for (i, p) in paradas.iter().enumerate() {
        if i > 0 {
            hora += servicio;
        }
        hora += Duration::milliseconds((enrutador.tiempo_s(anterior, *p) * 1000.0).round() as i64);
        horas.push(hora);
        anterior = *p;
    }
    horas
}

/// Distancia en metros de un punto al tramo recto entre `a` y `b` (proyección local
/// equirrectangular, suficiente para unos pocos kilómetros). Sirve para el desvío respecto a la
/// ruta (RF-41, PI-36).
pub fn distancia_a_tramo_m(p: Punto, a: Punto, b: Punto) -> f64 {
    let coseno = a.latitud.to_radians().cos();
    let xy = |q: Punto| {
        (
            (q.longitud - a.longitud).to_radians() * coseno * RADIO_TIERRA_M,
            (q.latitud - a.latitud).to_radians() * RADIO_TIERRA_M,
        )
    };
    let (px, py) = xy(p);
    let (bx, by) = xy(b);
    let largo2 = bx * bx + by * by;
    let t = if largo2 == 0.0 {
        0.0
    } else {
        ((px * bx + py * by) / largo2).clamp(0.0, 1.0)
    };
    let (dx, dy) = (px - t * bx, py - t * by);
    (dx * dx + dy * dy).sqrt()
}

/// Mejor hueco para meter una parada nueva entre las pendientes de una ruta (inserción más
/// barata, §2.4 del plan). La ruta va de `desde` (la última parada hecha o el almacén) por las
/// `pendientes` y vuelve al `almacen`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Insercion {
    /// Posición entre las pendientes (0 = antes de la primera).
    pub posicion: usize,
    /// Metros que añade.
    pub coste_m: f64,
    /// Porcentaje que añade sobre lo que le queda a la ruta.
    pub coste_pct: f64,
}

pub fn mejor_insercion(
    desde: Punto,
    pendientes: &[Punto],
    almacen: Punto,
    nueva: Punto,
    enrutador: &dyn Enrutador,
) -> Insercion {
    let d = |a: Punto, b: Punto| enrutador.distancia_m(a, b);
    let mut puntos = Vec::with_capacity(pendientes.len() + 2);
    puntos.push(desde);
    puntos.extend_from_slice(pendientes);
    puntos.push(almacen);
    let base: f64 = puntos.windows(2).map(|w| d(w[0], w[1])).sum();
    let mut mejor = Insercion {
        posicion: 0,
        coste_m: f64::INFINITY,
        coste_pct: f64::INFINITY,
    };
    for i in 0..puntos.len() - 1 {
        let coste = d(puntos[i], nueva) + d(nueva, puntos[i + 1]) - d(puntos[i], puntos[i + 1]);
        if coste < mejor.coste_m - 1e-9 {
            mejor.posicion = i;
            mejor.coste_m = coste.max(0.0);
        }
    }
    mejor.coste_pct = if base > 0.0 {
        mejor.coste_m / base * 100.0
    } else {
        0.0
    };
    mejor
}

/// Una parada queda fuera de ruta si cae fuera de la zona de la ruta o si alarga el recorrido más
/// de `max_pct` por ciento o de `max_km` kilómetros (PI-108; parámetros `reparto.fuera_ruta_pct`
/// y `reparto.fuera_ruta_km`). Sin zona en la ruta o en la parada, solo cuenta lo que alarga.
pub fn fuera_de_ruta(
    insercion: &Insercion,
    zona_ruta: Option<u64>,
    zona_parada: Option<u64>,
    max_pct: f64,
    max_km: f64,
) -> bool {
    let otra_zona = matches!((zona_ruta, zona_parada), (Some(r), Some(p)) if r != p);
    otra_zona || insercion.coste_pct > max_pct || insercion.coste_m > max_km * 1000.0
}

/// Hora de un parámetro `HH:MM` (`reparto.hora_salida`…), o `None` si no tiene esa forma.
pub fn hora_de_parametro(texto: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(texto.trim(), "%H:%M").ok()
}

/// Último domingo de un mes.
fn ultimo_domingo(anio: i32, mes: u32) -> NaiveDate {
    let mut d = NaiveDate::from_ymd_opt(anio, mes + 1, 1)
        .unwrap_or(NaiveDate::MIN)
        .pred_opt()
        .unwrap_or(NaiveDate::MIN);
    while d.weekday() != Weekday::Sun {
        d = d.pred_opt().unwrap_or(NaiveDate::MIN);
    }
    d
}

/// Pasa una hora de la España peninsular (la de los parámetros) a UTC: UTC+1 en invierno y UTC+2
/// en verano, del último domingo de marzo al último de octubre (regla de la UE). Sin depender de
/// una base de zonas horarias (RNF-03).
pub fn hora_peninsular_a_utc(fecha: NaiveDate, hora: NaiveTime) -> DateTime<Utc> {
    let anio = fecha.year();
    let verano = fecha >= ultimo_domingo(anio, 3) && fecha < ultimo_domingo(anio, 10);
    let desfase = Duration::hours(if verano { 2 } else { 1 });
    Utc.from_utc_datetime(&fecha.and_time(hora)) - desfase
}

/// Resultado de un intento de entrega o recogida (`reparto_intento.resultado`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultadoIntento {
    Entregado,
    Ausente,
    Rechazado,
    /// El receptor se niega a firmar: sin firma no se entrega (PI-53).
    SinFirma,
    DireccionErronea,
    Otro,
}

impl ResultadoIntento {
    pub fn desde_texto(texto: &str) -> Option<Self> {
        Some(match texto {
            "entregado" => Self::Entregado,
            "ausente" => Self::Ausente,
            "rechazado" => Self::Rechazado,
            "sin_firma" => Self::SinFirma,
            "direccion_erronea" => Self::DireccionErronea,
            "otro" => Self::Otro,
            _ => return None,
        })
    }

    pub fn como_texto(self) -> &'static str {
        match self {
            Self::Entregado => "entregado",
            Self::Ausente => "ausente",
            Self::Rechazado => "rechazado",
            Self::SinFirma => "sin_firma",
            Self::DireccionErronea => "direccion_erronea",
            Self::Otro => "otro",
        }
    }

    pub fn bien(self) -> bool {
        self == Self::Entregado
    }
}

/// Qué hacer tras un intento de entrega fallido (D-15, PI-49, PI-50): con intentos por gastar y
/// un destinatario ausente, otra vez al final de la ruta; si no, la mercancía vuelve al almacén y
/// la orden pasa a incidencia al cerrar la ruta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrasFallo {
    OtroIntento,
    VuelveAlAlmacen,
}

pub fn tras_fallo(resultado: ResultadoIntento, intento: u8, intentos_max: u8) -> TrasFallo {
    if resultado == ResultadoIntento::Ausente && intento < intentos_max.max(1) {
        TrasFallo::OtroIntento
    } else {
        TrasFallo::VuelveAlAlmacen
    }
}

/// Tipo de documento del receptor (RN-02, PI-48).
pub fn tipo_documento(texto: &str) -> Resultado<&'static str> {
    match texto.trim() {
        "dni" => Ok("dni"),
        "nie" => Ok("nie"),
        "pasaporte" => Ok("pasaporte"),
        _ => Err(ErrorNucleo::validacion(
            "documento_tipo",
            "dni, nie o pasaporte",
        )),
    }
}

/// Número de documento sin espacios ni guiones, en mayúsculas, de 5 a 20 letras o cifras.
pub fn numero_documento(texto: &str) -> Resultado<String> {
    let n: String = texto
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_uppercase();
    if n.len() < 5 || n.len() > 20 || !n.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(ErrorNucleo::validacion(
            "documento_numero",
            "de 5 a 20 letras o cifras",
        ));
    }
    Ok(n)
}

/// Documento enmascarado: solo los cuatro últimos caracteres (`****678Z`).
///
/// **[PROVISIONAL · PI-112]** Mientras no se acuerde cómo cifrar los datos personales, el servidor
/// guarda solo esto en `reparto_prueba_entrega.documento_cifrado`: el número completo no se
/// guarda en ningún sitio.
pub fn enmascarar_documento(numero: &str) -> String {
    let inicio = numero.len().saturating_sub(4);
    format!("****{}", &numero[inicio..])
}

/// Firma del receptor: imagen PNG como `data:image/png;base64,...` (o solo el base64). Devuelve los
/// bytes; 422 si no es un PNG o pesa más de 512 KiB.
pub fn firma_png(texto: &str) -> Resultado<Vec<u8>> {
    let error = || ErrorNucleo::validacion("firma", "debe ser una imagen PNG");
    let datos = texto
        .trim()
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(texto.trim());
    if datos.len() > 700_000 {
        return Err(ErrorNucleo::validacion(
            "firma",
            "la imagen de la firma es demasiado grande",
        ));
    }
    let bytes = base64(datos).ok_or_else(error)?;
    if !png_completo(&bytes) {
        return Err(error());
    }
    Ok(bytes)
}

/// Tamaño máximo de la foto del justificante de una entrega fallida, ya decodificada.
pub const MAXIMO_FOTO_BYTES: usize = 5 * 1024 * 1024;

/// Foto del justificante de una entrega fallida (hoja del cliente, 21 dic 2026; RF-136): JPEG,
/// PNG o WebP como `data:image/...;base64,...`. Devuelve el tipo MIME, la extensión y los
/// bytes; 422 si no es una de esas imágenes o pesa más de 5 MiB.
pub fn foto_justificante(texto: &str) -> Resultado<(&'static str, &'static str, Vec<u8>)> {
    let error = || {
        ErrorNucleo::validacion(
            "justificante",
            "debe ser una foto JPEG, PNG o WebP en data URL",
        )
    };
    let texto = texto.trim();
    let (mime, ext, datos) = if let Some(d) = texto.strip_prefix("data:image/jpeg;base64,") {
        ("image/jpeg", "jpg", d)
    } else if let Some(d) = texto.strip_prefix("data:image/png;base64,") {
        ("image/png", "png", d)
    } else if let Some(d) = texto.strip_prefix("data:image/webp;base64,") {
        ("image/webp", "webp", d)
    } else {
        return Err(error());
    };
    if datos.len() > MAXIMO_FOTO_BYTES / 3 * 4 + 4 {
        return Err(ErrorNucleo::validacion(
            "justificante",
            "la foto pesa más de 5 MB",
        ));
    }
    let bytes = base64(datos).ok_or_else(error)?;
    let cabecera_valida = match mime {
        "image/jpeg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "image/png" => bytes.starts_with(&[0x89, b'P', b'N', b'G']),
        _ => bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
    };
    if !cabecera_valida {
        return Err(error());
    }
    Ok((mime, ext, bytes))
}

/// Un PNG entero (QA-38): la firma del formato, `IHDR` el primero con sus 13 bytes, al menos un
/// `IDAT` con la imagen, `IEND` el último y nada detrás. Cada trozo cabe en lo que queda y su
/// CRC cuadra. No decodifica la imagen, para no añadir dependencias (RNF-03).
fn png_completo(bytes: &[u8]) -> bool {
    const FIRMA: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let Some(mut resto) = bytes.strip_prefix(&FIRMA) else {
        return false;
    };
    let mut primero = true;
    let mut con_imagen = false;
    while resto.len() >= 12 {
        let largo = u32::from_be_bytes([resto[0], resto[1], resto[2], resto[3]]) as usize;
        let Some(total) = largo.checked_add(12).filter(|t| *t <= resto.len()) else {
            return false;
        };
        let tipo = &resto[4..8];
        let crc = u32::from_be_bytes([
            resto[8 + largo],
            resto[9 + largo],
            resto[10 + largo],
            resto[11 + largo],
        ]);
        if crc32(&resto[4..8 + largo]) != crc {
            return false;
        }
        if primero && (tipo != b"IHDR" || largo != 13) {
            return false;
        }
        primero = false;
        con_imagen |= tipo == b"IDAT";
        resto = &resto[total..];
        if tipo == b"IEND" {
            return con_imagen && resto.is_empty();
        }
    }
    false
}

/// CRC-32 de los trozos PNG (el de ISO 3309 / ITU-T V.42).
fn crc32(datos: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in datos {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Base64 estándar con relleno opcional; `None` si hay caracteres que no lo son.
fn base64(texto: &str) -> Option<Vec<u8>> {
    let valor = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let limpio: Vec<u8> = texto.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    let limpio = limpio
        .strip_suffix(b"==")
        .or_else(|| limpio.strip_suffix(b"="))
        .unwrap_or(&limpio);
    if limpio.len() % 4 == 1 {
        return None;
    }
    let mut salida = Vec::with_capacity(limpio.len() * 3 / 4);
    for trozo in limpio.chunks(4) {
        let mut n = 0u32;
        for (i, c) in trozo.iter().enumerate() {
            n |= valor(*c)? << (18 - 6 * i);
        }
        let bytes = n.to_be_bytes();
        salida.extend_from_slice(&bytes[1..trozo.len()]);
    }
    Some(salida)
}

/// Lista de códigos postales de una zona (JSON en `reparto_zona.codigos_postales`): cinco dígitos
/// cada uno (PI-97), sin repetir y al menos uno.
pub fn validar_codigos_postales(codigos: &[String]) -> Resultado<Vec<String>> {
    let mut limpios: Vec<String> = Vec::new();
    for c in codigos {
        let c = c.trim();
        if c.len() != 5 || !c.chars().all(|x| x.is_ascii_digit()) {
            return Err(ErrorNucleo::validacion(
                "codigos_postales",
                format!("«{c}» no es un código postal de cinco cifras"),
            ));
        }
        if !limpios.iter().any(|l| l == c) {
            limpios.push(c.to_string());
        }
    }
    if limpios.is_empty() {
        return Err(ErrorNucleo::validacion(
            "codigos_postales",
            "la zona necesita al menos un código postal",
        ));
    }
    Ok(limpios)
}

/// Código de una zona: mayúsculas, cifras y guiones, de 2 a 20.
pub fn validar_codigo_zona(codigo: &str) -> Resultado<String> {
    let c = codigo.trim().to_uppercase();
    if !(2..=20).contains(&c.len())
        || !c
            .chars()
            .all(|x| x.is_ascii_uppercase() || x.is_ascii_digit() || x == '-')
    {
        return Err(ErrorNucleo::validacion(
            "codigo",
            "de 2 a 20 letras sin tildes, cifras o guiones",
        ));
    }
    Ok(c)
}

/// Nombre de una zona: de 1 a 80 caracteres.
pub fn validar_nombre_zona(nombre: &str) -> Resultado<String> {
    let n = nombre.trim();
    if n.is_empty() || n.chars().count() > 80 {
        return Err(ErrorNucleo::validacion("nombre", "de 1 a 80 caracteres"));
    }
    Ok(n.to_string())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn espera_en_el_almacen_hasta_que_sale_la_ruta() {
        for estado in ["recibida", "en_preparacion"] {
            assert_eq!(
                donde_espera(estado, false, None, None),
                Some(LugarEspera::Almacen)
            );
        }
        assert_eq!(
            donde_espera("en_transito", false, Some(false), None),
            Some(LugarEspera::Almacen)
        );
        assert_eq!(donde_espera("en_transito", false, None, None), None);
        assert_eq!(donde_espera("recibida", false, Some(true), None), None);
    }

    #[test]
    fn solo_los_fallos_de_entrega_indicados_muestran_el_almacen_en_incidencia() {
        for viene_de_origen in [false, true] {
            for resultado in ["direccion_erronea", "ausente", "rechazado", "sin_firma"] {
                assert_eq!(
                    donde_espera("incidencia", viene_de_origen, None, Some(resultado)),
                    Some(LugarEspera::Almacen),
                    "{resultado}"
                );
            }
            for intento in [Some("otro"), Some("entregado"), None] {
                assert_eq!(
                    donde_espera("incidencia", viene_de_origen, None, intento),
                    None
                );
            }
        }
    }

    #[test]
    fn muestra_el_origen_hasta_la_recogida() {
        for estado in ["recibida", "recogida_pendiente"] {
            for ruta in [None, Some(false)] {
                assert_eq!(
                    donde_espera(estado, true, ruta, None),
                    Some(LugarEspera::Origen)
                );
            }
        }
        for estado in ["recogida", "en_transito"] {
            assert_eq!(donde_espera(estado, true, Some(false), None), None);
        }
        assert_eq!(
            donde_espera("recogida_pendiente", true, Some(true), None),
            None
        );
    }

    #[test]
    fn no_muestra_almacen_en_centro_ni_al_terminar() {
        for estado in [
            "en_centro",
            "en_punto",
            "entregada",
            "devuelta",
            "cancelada",
        ] {
            assert_eq!(donde_espera(estado, false, Some(false), None), None);
        }
    }

    fn malaga() -> Punto {
        Punto::new(36.7213, -4.4214)
    }

    #[test]
    fn distancias_y_tiempos_en_linea_recta() {
        // Málaga centro – aeropuerto: unos 8,6 km en línea recta.
        let aeropuerto = Punto::new(36.6749, -4.4991);
        let recta = distancia_recta_m(malaga(), aeropuerto);
        assert!((8_000.0..9_500.0).contains(&recta), "{recta}");
        let e = LineaRecta::new(1.3, 25.0);
        assert!((e.distancia_m(malaga(), aeropuerto) - recta * 1.3).abs() < 1e-6);
        // 25 km/h: 1 km en 144 s.
        let a1km = Punto::new(36.7213 + 1000.0 / 111_195.0 / 1.3, -4.4214);
        assert!((e.tiempo_s(malaga(), a1km) - 144.0).abs() < 1.0);
        assert_eq!(e.distancia_m(malaga(), malaga()), 0.0);
        assert_eq!(LineaRecta::new(0.0, -1.0), LineaRecta::new(1.3, 25.0));
    }

    #[test]
    fn las_direcciones_sin_coordenadas_no_caen_todas_juntas() {
        let a = coordenadas_aproximadas(malaga(), 1);
        let b = coordenadas_aproximadas(malaga(), 2);
        assert_ne!(a, b);
        assert_eq!(a, coordenadas_aproximadas(malaga(), 1));
        for semilla in 0..200 {
            let d = distancia_recta_m(malaga(), coordenadas_aproximadas(malaga(), semilla));
            assert!((90.0..=510.0).contains(&d), "{semilla}: {d}");
        }
    }

    fn parada(lat: f64, lon: f64, peso: f64, zona: u64) -> ParadaPorPlanificar {
        ParadaPorPlanificar {
            punto: Punto::new(lat, lon),
            peso_kg: peso,
            zona_id: Some(zona),
        }
    }

    #[test]
    fn el_planificador_respeta_la_carga_y_separa_zonas() {
        let e = LineaRecta::new(1.3, 25.0);
        // Dos grupos: al este y al oeste del almacén.
        let paradas = vec![
            parada(36.72, -4.38, 10.0, 1),
            parada(36.73, -4.37, 10.0, 1),
            parada(36.72, -4.47, 10.0, 2),
            parada(36.71, -4.48, 10.0, 2),
        ];
        let furgonetas = [
            FurgonetaDisponible { carga_max_kg: 25.0 },
            FurgonetaDisponible { carga_max_kg: 25.0 },
        ];
        let plan = planificar(malaga(), &furgonetas, &paradas, &e);
        assert!(plan.sin_hueco.is_empty());
        assert_eq!(plan.rutas.len(), 2);
        for r in &plan.rutas {
            assert!(r.carga_kg <= 25.0);
            let zonas: Vec<_> = r.paradas.iter().map(|i| paradas[*i].zona_id).collect();
            assert!(zonas.windows(2).all(|w| w[0] == w[1]), "{zonas:?}");
        }
        // Lo que no cabe se queda sin hueco.
        let pesada = vec![parada(36.72, -4.40, 40.0, 1)];
        let plan = planificar(malaga(), &furgonetas, &pesada, &e);
        assert_eq!(plan.sin_hueco, vec![0]);
        assert!(plan.rutas.is_empty());
        // Sin paradas, nadie sale.
        assert_eq!(
            planificar(malaga(), &furgonetas, &[], &e),
            PlanDelDia::default()
        );
    }

    #[test]
    fn dos_opt_deshace_los_cruces() {
        let e = LineaRecta::new(1.0, 25.0);
        // Cuatro esquinas de un cuadrado alrededor del almacén: la ruta buena no se cruza.
        let paradas = vec![
            parada(36.73, -4.41, 1.0, 1),
            parada(36.71, -4.43, 1.0, 1),
            parada(36.73, -4.43, 1.0, 1),
            parada(36.71, -4.41, 1.0, 1),
        ];
        let plan = planificar(
            malaga(),
            &[FurgonetaDisponible {
                carga_max_kg: 100.0,
            }],
            &paradas,
            &e,
        );
        let r = &plan.rutas[0];
        assert_eq!(r.paradas.len(), 4);
        // Perímetro ≈ 4 lados de ~2 km (con el almacén en medio, algo más): sin cruces < 9,5 km.
        assert!(r.distancia_m < 9_500.0, "{}", r.distancia_m);
    }

    #[test]
    fn horas_estimadas_con_servicio() {
        let e = LineaRecta::new(1.0, 36.0); // 10 m/s
        let salida = DateTime::parse_from_rfc3339("2026-12-17T09:00:00Z")
            .expect("fecha")
            .with_timezone(&Utc);
        let p1 = Punto::new(36.7213 + 3_000.0 / 111_195.0, -4.4214); // 3 km al norte
        let horas = horas_estimadas(malaga(), salida, &[p1, p1], Duration::minutes(3), &e);
        let min = |h: DateTime<Utc>| (h - salida).num_seconds();
        assert!((min(horas[0]) - 300).abs() <= 2, "{}", min(horas[0]));
        assert!((min(horas[1]) - 480).abs() <= 2, "{}", min(horas[1]));
    }

    #[test]
    fn horas_de_los_parametros_en_hora_peninsular() {
        let nueve = hora_de_parametro("09:00").expect("hora");
        assert!(hora_de_parametro("9h").is_none());
        let invierno = NaiveDate::from_ymd_opt(2026, 12, 17).expect("fecha");
        let verano = NaiveDate::from_ymd_opt(2026, 7, 1).expect("fecha");
        assert_eq!(
            hora_peninsular_a_utc(invierno, nueve).to_rfc3339(),
            "2026-12-17T08:00:00+00:00"
        );
        assert_eq!(
            hora_peninsular_a_utc(verano, nueve).to_rfc3339(),
            "2026-07-01T07:00:00+00:00"
        );
        // 2026: cambio de hora el 29 de marzo y el 25 de octubre.
        assert_eq!(
            ultimo_domingo(2026, 3),
            NaiveDate::from_ymd_opt(2026, 3, 29).expect("f")
        );
        assert_eq!(
            ultimo_domingo(2026, 10),
            NaiveDate::from_ymd_opt(2026, 10, 25).expect("f")
        );
    }

    #[test]
    fn desvio_respecto_al_tramo() {
        let a = malaga();
        let b = Punto::new(36.7213, -4.3214); // ~9 km al este
        let encima = Punto::new(36.7213, -4.3700);
        assert!(distancia_a_tramo_m(encima, a, b) < 1.0);
        let al_norte = Punto::new(36.7213 + 1_000.0 / 111_195.0, -4.3700);
        assert!((distancia_a_tramo_m(al_norte, a, b) - 1_000.0).abs() < 5.0);
        // Más allá de un extremo cuenta la distancia a ese extremo.
        let detras = Punto::new(36.7213, -4.4314);
        let d = distancia_a_tramo_m(detras, a, b);
        assert!((d - distancia_recta_m(detras, a)).abs() < 5.0, "{d}");
        assert_eq!(distancia_a_tramo_m(a, a, a), 0.0);
    }

    #[test]
    fn insercion_mas_barata_y_fuera_de_ruta() {
        let e = LineaRecta::new(1.0, 25.0);
        let almacen = malaga();
        let p1 = Punto::new(36.7213, -4.40);
        let p2 = Punto::new(36.7213, -4.38);
        // Entre las dos paradas, de camino (a la ida o a la vuelta): casi no alarga.
        let de_camino = Punto::new(36.7215, -4.39);
        let i = mejor_insercion(almacen, &[p1, p2], almacen, de_camino, &e);
        assert!(i.posicion >= 1, "{i:?}");
        assert!(i.coste_m < 100.0, "{}", i.coste_m);
        assert!(!fuera_de_ruta(&i, Some(1), Some(1), 15.0, 5.0));
        // Lejos, al norte: alarga mucho.
        let lejos = Punto::new(36.80, -4.39);
        let i = mejor_insercion(almacen, &[p1, p2], almacen, lejos, &e);
        assert!(i.coste_pct > 15.0);
        assert!(fuera_de_ruta(&i, None, None, 15.0, 5.0));
        // De camino pero de otra zona: fuera de ruta.
        let i = mejor_insercion(almacen, &[p1, p2], almacen, de_camino, &e);
        assert!(fuera_de_ruta(&i, Some(1), Some(2), 15.0, 5.0));
        // Ruta vacía: el primer hueco.
        let i = mejor_insercion(almacen, &[], almacen, p1, &e);
        assert_eq!(i.posicion, 0);
    }

    #[test]
    fn segundo_intento_solo_si_estaba_ausente() {
        use ResultadoIntento::*;
        assert_eq!(tras_fallo(Ausente, 1, 2), TrasFallo::OtroIntento);
        assert_eq!(tras_fallo(Ausente, 2, 2), TrasFallo::VuelveAlAlmacen);
        assert_eq!(tras_fallo(Rechazado, 1, 2), TrasFallo::VuelveAlAlmacen);
        assert_eq!(ResultadoIntento::desde_texto("ausente"), Some(Ausente));
        // Sin firma no se entrega (PI-53) y no se reintenta en la misma ruta.
        assert_eq!(ResultadoIntento::desde_texto("sin_firma"), Some(SinFirma));
        assert_eq!(tras_fallo(SinFirma, 1, 2), TrasFallo::VuelveAlAlmacen);
        assert!(ResultadoIntento::desde_texto("dejado_en_lugar_acordado").is_none());
        assert!(Entregado.bien());
    }

    #[test]
    fn zonas_validas() {
        assert_eq!(
            validar_codigos_postales(&["29001".into(), " 29001 ".into(), "29002".into()])
                .expect("ok"),
            vec!["29001", "29002"]
        );
        assert!(validar_codigos_postales(&["2900".into()]).is_err());
        assert!(validar_codigos_postales(&[]).is_err());
        assert_eq!(
            validar_codigo_zona(" mlg-centro ").expect("ok"),
            "MLG-CENTRO"
        );
        assert!(validar_codigo_zona("Málaga").is_err());
        assert!(validar_nombre_zona("  ").is_err());
    }

    #[test]
    fn la_foto_del_justificante_se_comprueba() {
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
        let (mime, ext, bytes) = foto_justificante(png).expect("png válido");
        assert_eq!((mime, ext), ("image/png", "png"));
        assert!(!bytes.is_empty());
        // JPEG mínimo: la cabecera FF D8 FF.
        assert!(foto_justificante("data:image/jpeg;base64,/9j/4AAQ").is_ok());
        // Un PNG disfrazado de JPEG no vale.
        assert!(foto_justificante(&png.replace("image/png", "image/jpeg")).is_err());
        assert!(foto_justificante("data:image/gif;base64,R0lGODlh").is_err());
        assert!(foto_justificante("hola").is_err());
    }

    #[test]
    fn firma_y_documento_de_la_prueba_de_entrega() {
        // PNG de 1×1 en base64.
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";
        let bytes = firma_png(png).expect("firma");
        assert_eq!(&bytes[1..4], b"PNG");
        assert_eq!(bytes.len(), 70);
        assert!(firma_png("data:image/png;base64,aG9sYQ==").is_err());
        assert!(firma_png("no es base64!").is_err());
        assert_eq!(
            numero_documento(" 12345678-z ").expect("documento"),
            "12345678Z"
        );
        assert!(numero_documento("12").is_err());
        assert_eq!(enmascarar_documento("12345678Z"), "****678Z");
        assert!(tipo_documento("carnet").is_err());
        assert_eq!(
            ResultadoIntento::desde_texto("sin_firma"),
            Some(ResultadoIntento::SinFirma)
        );
    }
}

/// Casos del plan de pruebas, bloque de Kenneth (T-REP-A).
#[cfg(test)]
mod casos_qa {
    use super::*;

    fn malaga() -> Punto {
        Punto::new(36.7213, -4.4214)
    }

    // T-REP-A01 · RF-37, RF-38, RN-01
    #[test]
    fn rn01_la_carga_acumulada_respeta_el_limite_del_vehiculo() {
        let en = |dlat: f64| Punto::new(36.7213 + dlat, -4.4214);
        let parada = |dlat: f64, kg: f64| ParadaPorPlanificar {
            punto: en(dlat),
            peso_kg: kg,
            zona_id: None,
        };
        let r = LineaRecta::new(1.3, 25.0);
        let una = [FurgonetaDisponible {
            carga_max_kg: 100.0,
        }];
        // Justo en el límite: las dos caben en una furgoneta de 100 kg.
        let plan = planificar(
            malaga(),
            &una,
            &[parada(0.02, 60.0), parada(0.021, 40.0)],
            &r,
        );
        assert!(plan.sin_hueco.is_empty());
        assert_eq!(plan.rutas.len(), 1);
        let mut en_ruta = plan.rutas[0].paradas.clone();
        en_ruta.sort_unstable();
        assert_eq!(en_ruta, vec![0, 1]);
        // Con 1 kg más, cerca del almacén (los destinos lejanos se colocan antes): se queda fuera
        // justo ese.
        let paradas = [parada(0.02, 60.0), parada(0.021, 40.0), parada(0.001, 1.0)];
        let plan = planificar(malaga(), &una, &paradas, &r);
        assert_eq!(plan.sin_hueco, vec![2]);
        let kg: f64 = plan.rutas[0]
            .paradas
            .iter()
            .map(|i| paradas[*i].peso_kg)
            .sum();
        assert!((kg - 100.0).abs() < 1e-9, "{kg} kg");
        // Con dos furgonetas caben todas, en dos rutas, y ninguna pasa de su carga.
        let paradas = [parada(0.01, 60.0), parada(0.011, 40.0), parada(0.012, 50.0)];
        let dos = [
            FurgonetaDisponible {
                carga_max_kg: 100.0,
            },
            FurgonetaDisponible {
                carga_max_kg: 100.0,
            },
        ];
        let plan = planificar(malaga(), &dos, &paradas, &r);
        assert!(plan.sin_hueco.is_empty());
        assert_eq!(plan.rutas.len(), 2);
        let mut vistas: Vec<usize> = plan
            .rutas
            .iter()
            .flat_map(|ruta| ruta.paradas.iter().copied())
            .collect();
        vistas.sort_unstable();
        assert_eq!(vistas, vec![0, 1, 2]);
        for ruta in &plan.rutas {
            let kg: f64 = ruta.paradas.iter().map(|i| paradas[*i].peso_kg).sum();
            assert!(kg <= dos[ruta.furgoneta].carga_max_kg + 1e-9, "{kg} kg");
        }
    }

    // T-REP-A06 · PI-49, PI-50, PI-53
    #[test]
    fn pi50_la_primera_ausencia_permite_un_segundo_intento() {
        use ResultadoIntento::*;
        assert_eq!(tras_fallo(Ausente, 1, 2), TrasFallo::OtroIntento);
        assert_eq!(tras_fallo(Ausente, 2, 2), TrasFallo::VuelveAlAlmacen);
        // Negarse a firmar es un fallo que no se reintenta (PI-53).
        assert_eq!(tras_fallo(SinFirma, 1, 2), TrasFallo::VuelveAlAlmacen);
        assert!(!SinFirma.bien());
        for r in [Rechazado, DireccionErronea, Otro] {
            assert_eq!(tras_fallo(r, 1, 2), TrasFallo::VuelveAlAlmacen, "{r:?}");
        }
        // Con el parámetro a cero, al menos un intento.
        assert_eq!(tras_fallo(Ausente, 1, 0), TrasFallo::VuelveAlAlmacen);
        for t in [
            "entregado",
            "ausente",
            "rechazado",
            "sin_firma",
            "direccion_erronea",
            "otro",
        ] {
            assert_eq!(
                ResultadoIntento::desde_texto(t).map(ResultadoIntento::como_texto),
                Some(t)
            );
        }
        assert!(ResultadoIntento::desde_texto("perdido").is_none());
    }

    // T-REP-A07 · PI-28 (zonas simuladas); PI-97 solo como antecedente de los cinco dígitos
    #[test]
    fn pi28_los_codigos_postales_de_una_zona_se_validan() {
        let cps = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            validar_codigos_postales(&cps(&[" 29001", "29001", "29002"])).expect("válidos"),
            vec!["29001", "29002"]
        );
        assert!(validar_codigos_postales(&cps(&[])).is_err());
        assert!(validar_codigos_postales(&cps(&["2900A"])).is_err());
        assert!(validar_codigos_postales(&cps(&["290011"])).is_err());
        assert_eq!(
            validar_codigo_zona(" mlg-este ").expect("código"),
            "MLG-ESTE"
        );
        assert!(validar_codigo_zona("M").is_err());
        assert!(validar_codigo_zona("MÁLAGA").is_err());
        // La misma semilla da siempre el mismo punto, a menos de unos 500 m del centro.
        let a = coordenadas_aproximadas(malaga(), 42);
        assert_eq!(a, coordenadas_aproximadas(malaga(), 42));
        assert!(distancia_recta_m(a, malaga()) <= 510.0);
    }

    // T-REP-A08 · RF-132, RN-25 · [PROVISIONAL · PI-108] valores operativos
    #[test]
    fn pi108_la_insercion_calcula_el_coste_y_detecta_otra_zona() {
        let r = LineaRecta::new(1.0, 25.0);
        let p = |dlat: f64| Punto::new(36.7213 + dlat, -4.4214);
        // Una parada en el camino casi no alarga; va entre las dos pendientes.
        let i = mejor_insercion(malaga(), &[p(0.01), p(0.02)], malaga(), p(0.015), &r);
        assert_eq!(i.posicion, 1);
        assert!(i.coste_m < 1.0, "{}", i.coste_m);
        // Sin pendientes, entre el punto de partida y el almacén.
        let i = mejor_insercion(malaga(), &[], malaga(), p(0.01), &r);
        assert_eq!(i.posicion, 0);
        assert_eq!(i.coste_pct, 0.0, "sin recorrido previo no hay porcentaje");
        // Fuera de ruta por zona, por porcentaje o por kilómetros; dentro si no pasa de ninguno.
        let ins = Insercion {
            posicion: 0,
            coste_m: 1_000.0,
            coste_pct: 10.0,
        };
        assert!(!fuera_de_ruta(&ins, Some(1), Some(1), 15.0, 5.0));
        assert!(fuera_de_ruta(&ins, Some(1), Some(2), 15.0, 5.0));
        assert!(!fuera_de_ruta(&ins, None, Some(2), 15.0, 5.0));
        assert!(fuera_de_ruta(&ins, None, None, 9.9, 5.0));
        assert!(fuera_de_ruta(&ins, None, None, 15.0, 0.9));
        // Tramo degenerado: la distancia es al punto.
        let d = distancia_a_tramo_m(p(0.01), malaga(), malaga());
        assert!(
            (d - distancia_recta_m(p(0.01), malaga())).abs() < 5.0,
            "{d}"
        );
    }

    // T-REP-A10 · RF-52, RN-02 · [PROVISIONAL · PI-112]
    #[test]
    fn rn02_la_prueba_exige_identificacion_y_firma_valida() {
        assert_eq!(tipo_documento(" nie ").expect("tipo"), "nie");
        assert!(tipo_documento("carnet").is_err());
        assert_eq!(
            numero_documento("12 345-678z").expect("número"),
            "12345678Z"
        );
        assert!(numero_documento("1234").is_err());
        assert!(numero_documento("1234$5678").is_err());
        assert_eq!(enmascarar_documento("12345678Z"), "****678Z");
        // PNG de 1×1 completo.
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
        assert!(firma_png(&format!("data:image/png;base64,{png}")).is_ok());
        assert!(
            firma_png("data:image/png;base64,R0lGODlhAQABAAAAACw=").is_err(),
            "un GIF"
        );
        assert!(firma_png("no es base64 ¿?").is_err());
    }

    // T-REP-A10 · QA-38 · RF-52, RN-02 · [PROVISIONAL · PI-112]: la firma tiene que ser un PNG
    // que se pueda leer, no solo empezar como uno.
    #[test]
    fn rn02_una_firma_png_truncada_no_vale() {
        // Solo los 8 bytes de la cabecera.
        assert!(firma_png("data:image/png;base64,iVBORw0KGgo=").is_err());
        // Cortado justo después de IHDR: sin datos de imagen ni IEND.
        // (los 33 primeros bytes del PNG de 1×1 de la prueba anterior).
        assert!(
            firma_png("data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJ")
                .is_err()
        );
    }
}
