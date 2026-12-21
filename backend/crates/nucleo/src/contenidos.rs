//! Textos e imágenes de la aplicación guardados en la base de datos (RF-139, RF-140, RN-27;
//! ADR-0012). Tablas `nucleo_contenido_texto`, `nucleo_contenido_imagen` y
//! `nucleo_contenido_version`.
//!
//! Cada contenido se identifica por una clave `pantalla.elemento` y un idioma. Aquí están la
//! lectura (pública: la pantalla de acceso también la necesita), la comprobación de lo que se
//! guarda y el guardado con historial: cada cambio sube la versión y copia la anterior en
//! `nucleo_contenido_version`, que solo admite inserciones (RNF-08). Quién puede cambiar los
//! contenidos lo decide el módulo de identidad (`ident.contenidos_gestionar`, PI-115) y es él
//! quien apunta los cambios en la auditoría; este módulo solo aplica lo que recibe.
//!
//! Desde la aplicación no se crean ni se borran claves: las siembra cada módulo en sus
//! migraciones, como los parámetros.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use sha2::{Digest, Sha256};
use sqlx::{MySqlConnection, QueryBuilder};

use crate::errores::{ErrorNucleo, Resultado};

/// Parámetro con el idioma por defecto (PI-113: `es` en la primera versión).
pub const PARAMETRO_IDIOMA: &str = "contenidos.idioma_defecto";
/// Parámetro con el tamaño máximo de una imagen, en bytes.
pub const PARAMETRO_IMAGEN_MAX: &str = "contenidos.imagen_max_bytes";
/// Idioma que se usa si el parámetro falta.
pub const IDIOMA_RESPALDO: &str = "es";
/// Tamaño máximo de imagen si el parámetro falta o no es válido (2 MB).
pub const IMAGEN_MAX_RESPALDO: usize = 2 * 1024 * 1024;
/// Tope absoluto de una imagen: lo que cabe en un `MEDIUMBLOB`.
pub const IMAGEN_MAX_ABSOLUTO: usize = 16 * 1024 * 1024 - 1;
/// Longitud máxima de una clave o de una pantalla (columnas `clave` y `pantalla`).
pub const LONGITUD_CLAVE: usize = 150;
/// Longitud máxima del motivo de un cambio y del texto alternativo.
pub const LONGITUD_MOTIVO: usize = 255;
/// Bytes que caben en la columna `valor` (`TEXT`).
const BYTES_TEXTO: usize = 65_535;

/// Clase de contenido. Coincide con el `ENUM` de `nucleo_contenido_version.tipo`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoContenido {
    Texto,
    Imagen,
}

impl TipoContenido {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoContenido::Texto => "texto",
            TipoContenido::Imagen => "imagen",
        }
    }

    /// Tabla de los contenidos vigentes de esta clase.
    pub fn tabla(self) -> &'static str {
        match self {
            TipoContenido::Texto => "nucleo_contenido_texto",
            TipoContenido::Imagen => "nucleo_contenido_imagen",
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Tipos
// ---------------------------------------------------------------------------------------------

/// Fila de `nucleo_contenido_texto`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Texto {
    pub id: u64,
    pub clave: String,
    pub idioma: String,
    pub pantalla: String,
    pub valor: String,
    /// `plano` o `markdown`.
    pub formato: String,
    /// Caracteres que caben en la pantalla; `None` = sin límite.
    pub longitud_max: Option<u16>,
    pub descripcion: Option<String>,
    pub version: u32,
    pub actualizado_en: Option<DateTime<Utc>>,
    pub actualizado_por: Option<u64>,
}

/// Ficha de `nucleo_contenido_imagen`, sin los datos binarios.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Imagen {
    pub id: u64,
    pub clave: String,
    pub idioma: String,
    pub pantalla: String,
    pub tipo_mime: String,
    pub tamano_bytes: u32,
    pub ancho: Option<u16>,
    pub alto: Option<u16>,
    /// SHA-256 de los datos, en hexadecimal.
    pub huella: String,
    pub texto_alternativo: String,
    pub descripcion: Option<String>,
    pub version: u32,
    pub actualizado_en: Option<DateTime<Utc>>,
    pub actualizado_por: Option<u64>,
}

/// Imagen lista para servir.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct DatosImagen {
    pub tipo_mime: String,
    pub huella: String,
    pub datos: Vec<u8>,
}

/// Versión anterior de un contenido (fila de `nucleo_contenido_version`, sin la imagen).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct VersionAnterior {
    pub version: u32,
    /// Texto de esa versión (solo textos).
    pub valor: Option<String>,
    /// Formato, huella, tamaño y texto alternativo (solo imágenes).
    pub tipo_mime: Option<String>,
    pub huella: Option<String>,
    pub tamano_bytes: Option<u64>,
    pub texto_alternativo: Option<String>,
    /// Cuándo dejó de estar vigente.
    pub sustituida_en: DateTime<Utc>,
    /// Quién la sustituyó.
    pub sustituida_por: Option<u64>,
    /// Motivo del cambio que la sustituyó.
    pub motivo: Option<String>,
}

/// Imagen de una versión anterior, para verla o restaurarla.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ImagenAnterior {
    pub datos: Vec<u8>,
    pub tipo_mime: String,
    pub huella: String,
    pub texto_alternativo: Option<String>,
}

/// Referencia a una imagen dentro de un [`Paquete`].
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct RefImagen {
    pub clave: String,
    pub huella: String,
    pub texto_alternativo: String,
    pub ancho: Option<u16>,
    pub alto: Option<u16>,
}

/// Contenidos vigentes de una o varias pantallas, en un idioma.
#[derive(Debug, Clone)]
pub struct Paquete {
    pub idioma: String,
    /// `(clave, valor)`, ordenados por clave.
    pub textos: Vec<(String, String)>,
    /// Ordenadas por clave.
    pub imagenes: Vec<RefImagen>,
    /// SHA-256 de todo lo anterior: cambia si cambia cualquier texto o imagen (para `ETag`).
    pub huella: String,
}

/// Cuántos contenidos tiene una pantalla.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct ResumenPantalla {
    pub pantalla: String,
    pub textos: i64,
    pub imagenes: i64,
}

/// Imagen subida, ya comprobada con [`analizar_imagen`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImagenAnalizada {
    pub tipo_mime: &'static str,
    pub ancho: Option<u16>,
    pub alto: Option<u16>,
    pub huella: String,
}

// ---------------------------------------------------------------------------------------------
// Reglas (sin base de datos)
// ---------------------------------------------------------------------------------------------

/// Comprueba que una clave o una pantalla tiene la forma `pantalla.elemento`: minúsculas ASCII,
/// dígitos, guion bajo y puntos, sin puntos al principio, al final ni seguidos.
///
/// Con `exigir_punto` a `false` vale también para nombres de pantalla sin punto (`acceso`).
pub fn validar_clave(campo: &str, clave: &str, exigir_punto: bool) -> Resultado<()> {
    let correcta = !clave.is_empty()
        && clave.len() <= LONGITUD_CLAVE
        && clave
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
        && !clave.starts_with('.')
        && !clave.ends_with('.')
        && !clave.contains("..")
        && (!exigir_punto || clave.contains('.'));
    if correcta {
        Ok(())
    } else {
        Err(ErrorNucleo::validacion(
            campo,
            "debe tener la forma pantalla.elemento, en minúsculas y sin tildes",
        ))
    }
}

/// Comprueba un código de idioma (BCP 47 sencillo: `es`, `es-ES`, `ca`).
pub fn validar_idioma(idioma: &str) -> Resultado<()> {
    let correcto = (2..=10).contains(&idioma.len())
        && idioma
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !idioma.starts_with('-');
    if correcto {
        Ok(())
    } else {
        Err(ErrorNucleo::validacion(
            "idioma",
            "debe ser un código de idioma como «es»",
        ))
    }
}

/// Limpia el motivo de un cambio: sin espacios alrededor, vacío = sin motivo, 255 caracteres.
pub fn normalizar_motivo(motivo: Option<&str>) -> Resultado<Option<String>> {
    let Some(m) = motivo.map(str::trim).filter(|m| !m.is_empty()) else {
        return Ok(None);
    };
    if m.chars().count() > LONGITUD_MOTIVO {
        return Err(ErrorNucleo::validacion(
            "motivo",
            "admite hasta 255 caracteres",
        ));
    }
    if m.chars().any(char::is_control) {
        return Err(ErrorNucleo::validacion(
            "motivo",
            "no admite saltos de línea ni caracteres de control",
        ));
    }
    Ok(Some(m.to_string()))
}

/// Comprueba el texto alternativo de una imagen: obligatorio, una línea, 255 caracteres.
pub fn normalizar_texto_alternativo(texto: &str) -> Resultado<String> {
    let t = texto.trim();
    let error = |m: &str| ErrorNucleo::validacion("texto_alternativo", m);
    if t.is_empty() {
        return Err(error(
            "es obligatorio: lo leen los lectores de pantalla y se ve si la imagen no carga",
        ));
    }
    if t.chars().count() > LONGITUD_MOTIVO {
        return Err(error("admite hasta 255 caracteres"));
    }
    if t.chars().any(char::is_control) {
        return Err(error("no admite saltos de línea ni caracteres de control"));
    }
    Ok(t.to_string())
}

/// Marcadores `{nombre}` de un texto, que el código sustituye por datos.
pub fn marcadores(texto: &str) -> BTreeSet<String> {
    let mut encontrados = BTreeSet::new();
    let mut resto = texto;
    while let Some(inicio) = resto.find('{') {
        let tras = &resto[inicio + 1..];
        match tras.find('}') {
            Some(fin) => {
                let nombre = &tras[..fin];
                if !nombre.is_empty()
                    && nombre
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    encontrados.insert(nombre.to_string());
                }
                resto = &tras[fin + 1..];
            }
            None => break,
        }
    }
    encontrados
}

/// Comprueba un texto nuevo frente al vigente y lo devuelve como se guardará.
///
/// Reglas: no puede quedar vacío (RN-27: nunca una pantalla vacía); cabe en la longitud máxima
/// de la pantalla; solo admite saltos de línea y tabuladores como caracteres de control (los
/// `\r` se quitan); y conserva exactamente los marcadores `{nombre}` del texto vigente, porque
/// el código los sustituye y sin ellos el dato no aparecería.
pub fn validar_texto(nuevo: &str, actual: &Texto) -> Resultado<String> {
    let error = |m: String| ErrorNucleo::validacion("valor", m);
    let limpio: String = nuevo.chars().filter(|&c| c != '\r').collect();
    if limpio.trim().is_empty() {
        return Err(error("no puede quedar vacío".into()));
    }
    if limpio
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
    {
        return Err(error("no admite caracteres de control".into()));
    }
    let caracteres = limpio.chars().count();
    if let Some(max) = actual.longitud_max
        && caracteres > usize::from(max)
    {
        return Err(error(format!(
            "es demasiado largo para esta pantalla: {caracteres} caracteres de {max} como máximo"
        )));
    }
    if limpio.len() > BYTES_TEXTO {
        return Err(error("es demasiado largo".into()));
    }
    let esperados = marcadores(&actual.valor);
    let recibidos = marcadores(&limpio);
    if esperados != recibidos {
        let lista = |s: &BTreeSet<String>| {
            if s.is_empty() {
                "ninguno".to_string()
            } else {
                s.iter()
                    .map(|m| format!("{{{m}}}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        return Err(error(format!(
            "debe conservar los marcadores del texto ({}); has puesto: {}",
            lista(&esperados),
            lista(&recibidos)
        )));
    }
    Ok(limpio)
}

/// SHA-256 en hexadecimal.
pub fn huella(datos: &[u8]) -> String {
    use std::fmt::Write;
    Sha256::digest(datos)
        .iter()
        .fold(String::with_capacity(64), |mut salida, b| {
            let _ = write!(salida, "{b:02x}");
            salida
        })
}

/// Reconoce una imagen por su contenido (no por lo que diga quien la sube), comprueba el
/// tamaño y saca sus medidas.
///
/// Admite PNG, JPEG, WebP y SVG (columna `tipo_mime`). Los SVG son texto que el navegador puede
/// ejecutar, así que se rechazan si llevan guiones, manejadores de eventos (`onload=`...),
/// enlaces `javascript:`, entidades o contenido incrustado; además la API los sirve con una
/// política de seguridad que impide ejecutar nada.
pub fn analizar_imagen(datos: &[u8], max_bytes: usize) -> Resultado<ImagenAnalizada> {
    let error = |m: String| ErrorNucleo::validacion("fichero", m);
    if datos.is_empty() {
        return Err(error("está vacío".into()));
    }
    if datos.len() > max_bytes {
        return Err(error(format!(
            "pesa {} y el máximo es {} (parámetro {PARAMETRO_IMAGEN_MAX})",
            tamano_legible(datos.len()),
            tamano_legible(max_bytes)
        )));
    }
    let (tipo_mime, medidas) = if let Some(m) = medidas_png(datos) {
        ("image/png", Some(m))
    } else if datos.starts_with(&[0xFF, 0xD8, 0xFF]) {
        ("image/jpeg", medidas_jpeg(datos))
    } else if datos.len() >= 12 && &datos[..4] == b"RIFF" && &datos[8..12] == b"WEBP" {
        ("image/webp", medidas_webp(datos))
    } else if es_svg(datos) {
        comprobar_svg(datos)?;
        ("image/svg+xml", None)
    } else {
        return Err(error("no es una imagen PNG, JPG, WebP o SVG válida".into()));
    };
    let (ancho, alto) = match (tipo_mime, medidas) {
        ("image/svg+xml", _) => (None, None),
        (_, Some((an, al))) if an > 0 && al > 0 => {
            let a =
                u16::try_from(an).map_err(|_| error("es demasiado grande en píxeles".into()))?;
            let b =
                u16::try_from(al).map_err(|_| error("es demasiado grande en píxeles".into()))?;
            (Some(a), Some(b))
        }
        _ => return Err(error("la imagen está dañada o incompleta".into())),
    };
    Ok(ImagenAnalizada {
        tipo_mime,
        ancho,
        alto,
        huella: huella(datos),
    })
}

fn tamano_legible(bytes: usize) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}

fn be32(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?))
}

fn medidas_png(d: &[u8]) -> Option<(u32, u32)> {
    const FIRMA: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if !d.starts_with(&FIRMA) || d.get(12..16)? != b"IHDR" {
        return None;
    }
    Some((be32(d, 16)?, be32(d, 20)?))
}

fn medidas_jpeg(d: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    while i + 9 < d.len() {
        if d[i] != 0xFF {
            return None;
        }
        let marca = d[i + 1];
        if marca == 0xFF {
            i += 1;
            continue;
        }
        let longitud = usize::from(u16::from_be_bytes([d[i + 2], d[i + 3]]));
        // SOF0..SOF15 salvo DHT (C4), JPG (C8) y DAC (CC).
        if (0xC0..=0xCF).contains(&marca) && ![0xC4, 0xC8, 0xCC].contains(&marca) {
            let alto = u32::from(u16::from_be_bytes([d[i + 5], d[i + 6]]));
            let ancho = u32::from(u16::from_be_bytes([d[i + 7], d[i + 8]]));
            return Some((ancho, alto));
        }
        if longitud < 2 {
            return None;
        }
        i += 2 + longitud;
    }
    None
}

fn medidas_webp(d: &[u8]) -> Option<(u32, u32)> {
    let u24 = |i: usize| -> Option<u32> {
        let b = d.get(i..i + 3)?;
        Some(u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16)
    };
    match d.get(12..16)? {
        b"VP8 " => {
            let b = d.get(26..30)?;
            let ancho = u32::from(u16::from_le_bytes([b[0], b[1]]) & 0x3FFF);
            let alto = u32::from(u16::from_le_bytes([b[2], b[3]]) & 0x3FFF);
            Some((ancho, alto))
        }
        b"VP8L" => {
            let b = d.get(21..25)?;
            let ancho = 1 + (u32::from(b[0]) | (u32::from(b[1]) & 0x3F) << 8);
            let alto =
                1 + (u32::from(b[1]) >> 6 | u32::from(b[2]) << 2 | (u32::from(b[3]) & 0x0F) << 10);
            Some((ancho, alto))
        }
        b"VP8X" => Some((1 + u24(24)?, 1 + u24(27)?)),
        _ => None,
    }
}

fn es_svg(d: &[u8]) -> bool {
    let Ok(texto) = std::str::from_utf8(d) else {
        return false;
    };
    let t = texto.trim_start_matches('\u{feff}').trim_start();
    (t.starts_with('<')) && t.to_ascii_lowercase().contains("<svg")
}

fn comprobar_svg(d: &[u8]) -> Resultado<()> {
    let texto = String::from_utf8_lossy(d).to_ascii_lowercase();
    let prohibido = [
        "<script",
        "javascript:",
        "<foreignobject",
        "<!entity",
        "<iframe",
        "<embed",
        "<object",
    ]
    .iter()
    .any(|p| texto.contains(p));
    // Manejadores de eventos: atributos que empiezan por «on» tras un espacio (onload=, onclick=).
    let bytes = texto.as_bytes();
    let manejador = bytes.windows(3).enumerate().any(|(i, w)| {
        w[0].is_ascii_whitespace() && w[1] == b'o' && w[2] == b'n' && {
            let nombre: Vec<u8> = bytes[i + 3..]
                .iter()
                .copied()
                .take_while(u8::is_ascii_alphabetic)
                .collect();
            !nombre.is_empty()
                && bytes[i + 3 + nombre.len()..]
                    .iter()
                    .find(|b| !b.is_ascii_whitespace())
                    == Some(&b'=')
        }
    });
    if prohibido || manejador {
        return Err(ErrorNucleo::validacion(
            "fichero",
            "el SVG lleva guiones, eventos o contenido incrustado; guárdalo sin ellos",
        ));
    }
    Ok(())
}

/// Huella de un conjunto de contenidos, para el `ETag` de [`paquete`].
fn huella_paquete(idioma: &str, textos: &[(String, String)], imagenes: &[RefImagen]) -> String {
    let mut h = Sha256::new();
    h.update(idioma.as_bytes());
    for (clave, valor) in textos {
        for parte in [
            b"\x00t\x00".as_slice(),
            clave.as_bytes(),
            b"\x00",
            valor.as_bytes(),
        ] {
            h.update(parte);
        }
    }
    for i in imagenes {
        for parte in [
            b"\x00i\x00".as_slice(),
            i.clave.as_bytes(),
            b"\x00",
            i.huella.as_bytes(),
            b"\x00",
            i.texto_alternativo.as_bytes(),
        ] {
            h.update(parte);
        }
    }
    huella(&h.finalize())
}

// ---------------------------------------------------------------------------------------------
// Lectura
// ---------------------------------------------------------------------------------------------

/// Idioma por defecto (parámetro [`PARAMETRO_IDIOMA`]; `es` si falta).
pub async fn idioma_por_defecto(conexion: &mut MySqlConnection) -> Resultado<String> {
    Ok(crate::parametros::por_clave(conexion, PARAMETRO_IDIOMA)
        .await?
        .map(|p| p.valor)
        .unwrap_or_else(|| IDIOMA_RESPALDO.to_string()))
}

/// Tamaño máximo de una imagen (parámetro [`PARAMETRO_IMAGEN_MAX`]; 2 MB si falta).
pub async fn imagen_max_bytes(conexion: &mut MySqlConnection) -> Resultado<usize> {
    Ok(crate::parametros::por_clave(conexion, PARAMETRO_IMAGEN_MAX)
        .await?
        .and_then(|p| p.valor.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(IMAGEN_MAX_RESPALDO)
        .min(IMAGEN_MAX_ABSOLUTO))
}

/// Contenidos vigentes de las pantallas pedidas (todas si la lista está vacía).
///
/// Lo que no existe en `idioma` se sirve en castellano ([`IDIOMA_RESPALDO`]), para que la
/// pantalla no enseñe claves técnicas (RNF-16, QA-59) **[PROVISIONAL · PI-113]**.
pub async fn paquete(
    conexion: &mut MySqlConnection,
    pantallas: &[String],
    idioma: &str,
) -> Resultado<Paquete> {
    let mut q = QueryBuilder::new("SELECT clave, valor, ");
    filtrar_idiomas(&mut q, idioma, "nucleo_contenido_texto");
    filtrar_pantallas(&mut q, pantallas);
    let filas: Vec<(String, String, bool)> = q.build_query_as().fetch_all(&mut *conexion).await?;
    let textos = preferir_propios(filas, |(clave, _, propio)| (clave.as_str(), *propio))
        .into_iter()
        .map(|(clave, valor, _)| (clave, valor))
        .collect::<Vec<_>>();

    let mut q = QueryBuilder::new("SELECT clave, huella, texto_alternativo, ancho, alto, ");
    filtrar_idiomas(&mut q, idioma, "nucleo_contenido_imagen");
    filtrar_pantallas(&mut q, pantallas);
    let filas: Vec<RefImagenIdioma> = q.build_query_as().fetch_all(&mut *conexion).await?;
    let imagenes = preferir_propios(filas, |i| (i.clave.as_str(), i.propio))
        .into_iter()
        .map(|i| RefImagen {
            clave: i.clave,
            huella: i.huella,
            texto_alternativo: i.texto_alternativo,
            ancho: i.ancho,
            alto: i.alto,
        })
        .collect::<Vec<_>>();

    let huella = huella_paquete(idioma, &textos, &imagenes);
    Ok(Paquete {
        idioma: idioma.to_string(),
        textos,
        imagenes,
        huella,
    })
}

/// Imagen leída con la marca de si está en el idioma pedido o es la de respaldo.
#[derive(Debug, sqlx::FromRow)]
struct RefImagenIdioma {
    clave: String,
    huella: String,
    texto_alternativo: String,
    ancho: Option<u16>,
    alto: Option<u16>,
    propio: bool,
}

/// Completa `SELECT …, ` con la columna `propio` (¿está en el idioma pedido?), la tabla y
/// `WHERE idioma IN (pedido, respaldo)`.
fn filtrar_idiomas(q: &mut QueryBuilder<sqlx::MySql>, idioma: &str, tabla: &str) {
    q.push("idioma = ")
        .push_bind(idioma.to_string())
        .push(" AS propio FROM ")
        .push(tabla)
        .push(" WHERE idioma IN (")
        .push_bind(idioma.to_string())
        .push(", ")
        .push_bind(IDIOMA_RESPALDO)
        .push(")");
}

/// Ordena por clave y, si una clave está en los dos idiomas, se queda con la del pedido.
fn preferir_propios<T>(mut filas: Vec<T>, clave: impl Fn(&T) -> (&str, bool)) -> Vec<T> {
    filas.sort_by(|a, b| {
        let (ca, pa) = clave(a);
        let (cb, pb) = clave(b);
        ca.cmp(cb).then(pb.cmp(&pa))
    });
    filas.dedup_by(|b, a| clave(a).0 == clave(b).0);
    filas
}

fn filtrar_pantallas(q: &mut QueryBuilder<sqlx::MySql>, pantallas: &[String]) {
    if pantallas.is_empty() {
        return;
    }
    q.push(" AND pantalla IN (");
    let mut separados = q.separated(", ");
    for p in pantallas {
        separados.push_bind(p.clone());
    }
    q.push(")");
}

/// Datos de una imagen vigente; si no está en `idioma`, la de castellano (RNF-16, QA-59)
/// **[PROVISIONAL · PI-113]**.
pub async fn datos_imagen(
    conexion: &mut MySqlConnection,
    clave: &str,
    idioma: &str,
) -> Resultado<Option<DatosImagen>> {
    Ok(sqlx::query_as::<_, DatosImagen>(
        "SELECT tipo_mime, huella, datos FROM nucleo_contenido_imagen \
         WHERE clave = ? AND idioma IN (?, ?) ORDER BY idioma = ? DESC LIMIT 1",
    )
    .bind(clave)
    .bind(idioma)
    .bind(IDIOMA_RESPALDO)
    .bind(idioma)
    .fetch_optional(conexion)
    .await?)
}

/// Pantallas con contenidos en un idioma y cuántos tiene cada una.
pub async fn pantallas(
    conexion: &mut MySqlConnection,
    idioma: &str,
) -> Resultado<Vec<ResumenPantalla>> {
    Ok(sqlx::query_as::<_, ResumenPantalla>(
        "SELECT pantalla, CAST(SUM(t) AS SIGNED) AS textos, CAST(SUM(i) AS SIGNED) AS imagenes \
         FROM (SELECT pantalla, 1 AS t, 0 AS i FROM nucleo_contenido_texto WHERE idioma = ? \
               UNION ALL \
               SELECT pantalla, 0, 1 FROM nucleo_contenido_imagen WHERE idioma = ?) x \
         GROUP BY pantalla ORDER BY pantalla",
    )
    .bind(idioma)
    .bind(idioma)
    .fetch_all(conexion)
    .await?)
}

/// Patrón `LIKE` que busca el texto tal cual (escapa `%`, `_` y `\`).
fn patron_like(buscar: &str) -> String {
    let mut p = String::from("%");
    for c in buscar.chars() {
        if matches!(c, '%' | '_' | '\\') {
            p.push('\\');
        }
        p.push(c);
    }
    p.push('%');
    p
}

/// Columnas de [`Texto`] y de [`Imagen`]; macros para poder unirlas a otras cadenas fijas.
macro_rules! columnas_texto {
    () => {
        "id, clave, idioma, pantalla, valor, formato, longitud_max, descripcion, version, \
         actualizado_en, actualizado_por"
    };
}
macro_rules! columnas_imagen {
    () => {
        "id, clave, idioma, pantalla, tipo_mime, tamano_bytes, ancho, alto, huella, \
         texto_alternativo, descripcion, version, actualizado_en, actualizado_por"
    };
}

/// Textos de un idioma, opcionalmente de una pantalla y que contengan un texto en la clave o
/// en el valor. Ordenados por pantalla y clave.
pub async fn buscar_textos(
    conexion: &mut MySqlConnection,
    idioma: &str,
    pantalla: Option<&str>,
    buscar: Option<&str>,
) -> Resultado<Vec<Texto>> {
    let mut q = QueryBuilder::new(concat!(
        "SELECT ",
        columnas_texto!(),
        " FROM nucleo_contenido_texto WHERE idioma = "
    ));
    q.push_bind(idioma.to_string());
    if let Some(p) = pantalla {
        q.push(" AND pantalla = ").push_bind(p.to_string());
    }
    if let Some(b) = buscar {
        let patron = patron_like(b);
        q.push(" AND (clave LIKE ")
            .push_bind(patron.clone())
            .push(" OR valor LIKE ")
            .push_bind(patron)
            .push(")");
    }
    q.push(" ORDER BY pantalla, clave");
    Ok(q.build_query_as().fetch_all(conexion).await?)
}

/// Imágenes de un idioma, con los mismos filtros que [`buscar_textos`] (busca en la clave, el
/// texto alternativo y la descripción).
pub async fn buscar_imagenes(
    conexion: &mut MySqlConnection,
    idioma: &str,
    pantalla: Option<&str>,
    buscar: Option<&str>,
) -> Resultado<Vec<Imagen>> {
    let mut q = QueryBuilder::new(concat!(
        "SELECT ",
        columnas_imagen!(),
        " FROM nucleo_contenido_imagen WHERE idioma = "
    ));
    q.push_bind(idioma.to_string());
    if let Some(p) = pantalla {
        q.push(" AND pantalla = ").push_bind(p.to_string());
    }
    if let Some(b) = buscar {
        let patron = patron_like(b);
        q.push(" AND (clave LIKE ")
            .push_bind(patron.clone())
            .push(" OR texto_alternativo LIKE ")
            .push_bind(patron.clone())
            .push(" OR descripcion LIKE ")
            .push_bind(patron)
            .push(")");
    }
    q.push(" ORDER BY pantalla, clave");
    Ok(q.build_query_as().fetch_all(conexion).await?)
}

/// Un texto vigente.
pub async fn texto(
    conexion: &mut MySqlConnection,
    clave: &str,
    idioma: &str,
) -> Resultado<Option<Texto>> {
    Ok(sqlx::query_as::<_, Texto>(concat!(
        "SELECT ",
        columnas_texto!(),
        " FROM nucleo_contenido_texto WHERE clave = ? AND idioma = ?"
    ))
    .bind(clave)
    .bind(idioma)
    .fetch_optional(conexion)
    .await?)
}

/// Como [`texto`], pero bloquea la fila hasta el final de la transacción.
pub async fn texto_bloqueando(
    conexion: &mut MySqlConnection,
    clave: &str,
    idioma: &str,
) -> Resultado<Option<Texto>> {
    Ok(sqlx::query_as::<_, Texto>(concat!(
        "SELECT ",
        columnas_texto!(),
        " FROM nucleo_contenido_texto WHERE clave = ? AND idioma = ? FOR UPDATE"
    ))
    .bind(clave)
    .bind(idioma)
    .fetch_optional(conexion)
    .await?)
}

/// Ficha de una imagen vigente.
pub async fn imagen(
    conexion: &mut MySqlConnection,
    clave: &str,
    idioma: &str,
) -> Resultado<Option<Imagen>> {
    Ok(sqlx::query_as::<_, Imagen>(concat!(
        "SELECT ",
        columnas_imagen!(),
        " FROM nucleo_contenido_imagen WHERE clave = ? AND idioma = ?"
    ))
    .bind(clave)
    .bind(idioma)
    .fetch_optional(conexion)
    .await?)
}

/// Como [`imagen`], pero bloquea la fila hasta el final de la transacción.
pub async fn imagen_bloqueando(
    conexion: &mut MySqlConnection,
    clave: &str,
    idioma: &str,
) -> Resultado<Option<Imagen>> {
    Ok(sqlx::query_as::<_, Imagen>(concat!(
        "SELECT ",
        columnas_imagen!(),
        " FROM nucleo_contenido_imagen WHERE clave = ? AND idioma = ? FOR UPDATE"
    ))
    .bind(clave)
    .bind(idioma)
    .fetch_optional(conexion)
    .await?)
}

/// Versiones anteriores de un contenido, de la más reciente a la más antigua.
pub async fn versiones_anteriores(
    conexion: &mut MySqlConnection,
    tipo: TipoContenido,
    clave: &str,
    idioma: &str,
) -> Resultado<Vec<VersionAnterior>> {
    Ok(sqlx::query_as::<_, VersionAnterior>(
        "SELECT version, valor, tipo_mime, huella, \
                CAST(LENGTH(datos) AS UNSIGNED) AS tamano_bytes, texto_alternativo, \
                momento AS sustituida_en, usuario_id AS sustituida_por, motivo \
         FROM nucleo_contenido_version WHERE tipo = ? AND clave = ? AND idioma = ? \
         ORDER BY version DESC",
    )
    .bind(tipo.como_texto())
    .bind(clave)
    .bind(idioma)
    .fetch_all(conexion)
    .await?)
}

/// Texto de una versión anterior.
pub async fn texto_anterior(
    conexion: &mut MySqlConnection,
    clave: &str,
    idioma: &str,
    version: u32,
) -> Resultado<Option<String>> {
    Ok(sqlx::query_scalar::<_, Option<String>>(
        "SELECT valor FROM nucleo_contenido_version \
         WHERE tipo = 'texto' AND clave = ? AND idioma = ? AND version = ?",
    )
    .bind(clave)
    .bind(idioma)
    .bind(version)
    .fetch_optional(conexion)
    .await?
    .flatten())
}

/// Imagen de una versión anterior.
pub async fn imagen_anterior(
    conexion: &mut MySqlConnection,
    clave: &str,
    idioma: &str,
    version: u32,
) -> Resultado<Option<ImagenAnterior>> {
    Ok(sqlx::query_as::<_, ImagenAnterior>(
        "SELECT datos, COALESCE(tipo_mime, '') AS tipo_mime, COALESCE(huella, '') AS huella, \
                texto_alternativo \
         FROM nucleo_contenido_version \
         WHERE tipo = 'imagen' AND clave = ? AND idioma = ? AND version = ? AND datos IS NOT NULL",
    )
    .bind(clave)
    .bind(idioma)
    .bind(version)
    .fetch_optional(conexion)
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Escritura (dentro de una transacción, tras bloquear la fila)
// ---------------------------------------------------------------------------------------------

/// Guarda un texto ya comprobado con [`validar_texto`]: copia el vigente en el historial y
/// sube la versión. Devuelve la nueva versión.
pub async fn guardar_texto(
    conexion: &mut MySqlConnection,
    actual: &Texto,
    valor: &str,
    usuario_id: u64,
    motivo: Option<&str>,
) -> Resultado<u32> {
    sqlx::query(
        "INSERT INTO nucleo_contenido_version \
             (tipo, clave, idioma, version, valor, momento, usuario_id, motivo) \
         VALUES ('texto', ?, ?, ?, ?, UTC_TIMESTAMP(3), ?, ?)",
    )
    .bind(&actual.clave)
    .bind(&actual.idioma)
    .bind(actual.version)
    .bind(&actual.valor)
    .bind(usuario_id)
    .bind(motivo)
    .execute(&mut *conexion)
    .await?;
    sqlx::query(
        "UPDATE nucleo_contenido_texto SET valor = ?, version = version + 1, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(valor)
    .bind(usuario_id)
    .bind(actual.id)
    .execute(&mut *conexion)
    .await?;
    Ok(actual.version + 1)
}

/// Imagen nueva para [`guardar_imagen`]. Sin `datos` se conserva la imagen y solo cambia el
/// texto alternativo.
pub struct CambioImagen<'a> {
    pub datos: Option<(&'a [u8], &'a ImagenAnalizada)>,
    pub texto_alternativo: &'a str,
}

/// Guarda una imagen: copia la vigente en el historial (sin pasar los datos por el servidor) y
/// sube la versión. Devuelve la nueva versión.
pub async fn guardar_imagen(
    conexion: &mut MySqlConnection,
    actual: &Imagen,
    cambio: &CambioImagen<'_>,
    usuario_id: u64,
    motivo: Option<&str>,
) -> Resultado<u32> {
    sqlx::query(
        "INSERT INTO nucleo_contenido_version \
             (tipo, clave, idioma, version, datos, tipo_mime, huella, texto_alternativo, \
              momento, usuario_id, motivo) \
         SELECT 'imagen', clave, idioma, version, datos, tipo_mime, huella, texto_alternativo, \
                UTC_TIMESTAMP(3), ?, ? \
         FROM nucleo_contenido_imagen WHERE id = ?",
    )
    .bind(usuario_id)
    .bind(motivo)
    .bind(actual.id)
    .execute(&mut *conexion)
    .await?;
    match cambio.datos {
        Some((datos, analisis)) => {
            let tamano = u32::try_from(datos.len())
                .map_err(|_| ErrorNucleo::validacion("fichero", "es demasiado grande"))?;
            sqlx::query(
                "UPDATE nucleo_contenido_imagen SET datos = ?, tipo_mime = ?, \
                 tamano_bytes = ?, ancho = ?, alto = ?, huella = ?, texto_alternativo = ?, \
                 version = version + 1, actualizado_en = UTC_TIMESTAMP(3), \
                 actualizado_por = ? WHERE id = ?",
            )
            .bind(datos)
            .bind(analisis.tipo_mime)
            .bind(tamano)
            .bind(analisis.ancho)
            .bind(analisis.alto)
            .bind(&analisis.huella)
            .bind(cambio.texto_alternativo)
            .bind(usuario_id)
            .bind(actual.id)
            .execute(&mut *conexion)
            .await?;
        }
        None => {
            sqlx::query(
                "UPDATE nucleo_contenido_imagen SET texto_alternativo = ?, \
                 version = version + 1, actualizado_en = UTC_TIMESTAMP(3), \
                 actualizado_por = ? WHERE id = ?",
            )
            .bind(cambio.texto_alternativo)
            .bind(usuario_id)
            .bind(actual.id)
            .execute(&mut *conexion)
            .await?;
        }
    }
    Ok(actual.version + 1)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn texto(valor: &str, max: Option<u16>) -> Texto {
        Texto {
            id: 1,
            clave: "correo.saludo".into(),
            idioma: "es".into(),
            pantalla: "correo".into(),
            valor: valor.into(),
            formato: "plano".into(),
            longitud_max: max,
            descripcion: None,
            version: 1,
            actualizado_en: None,
            actualizado_por: None,
        }
    }

    #[test]
    fn claves_e_idiomas() {
        assert!(validar_clave("clave", "acceso.boton_entrar", true).is_ok());
        assert!(validar_clave("clave", "correo.bandeja.titulo_2", true).is_ok());
        assert!(validar_clave("pantalla", "acceso", false).is_ok());
        for mala in [
            "",
            "acceso",
            "Acceso.titulo",
            "acceso..titulo",
            ".acceso",
            "acceso.",
            "acceso.título",
            "acceso/titulo",
        ] {
            assert!(validar_clave("clave", mala, true).is_err(), "{mala}");
        }
        assert!(validar_clave("clave", &format!("a.{}", "b".repeat(149)), true).is_err());
        assert!(validar_idioma("es").is_ok());
        assert!(validar_idioma("es-ES").is_ok());
        for malo in ["e", "", "-es", "es_ES", "español"] {
            assert!(validar_idioma(malo).is_err(), "{malo}");
        }
    }

    #[test]
    fn marcadores_de_un_texto() {
        let m = marcadores("Hola, {nombre}: tienes {n} mensajes {} { x } {sin_cerrar");
        assert_eq!(
            m.into_iter().collect::<Vec<_>>(),
            vec!["n".to_string(), "nombre".to_string()]
        );
    }

    #[test]
    fn reglas_del_texto() {
        let actual = texto("Hola, {nombre}", Some(20));
        assert_eq!(
            validar_texto("Buenas, {nombre}\r\n", &actual)
                .ok()
                .as_deref(),
            Some("Buenas, {nombre}\n")
        );
        // Vacío, demasiado largo, sin el marcador, con un marcador de más, con controles.
        assert!(validar_texto("   ", &actual).is_err());
        assert!(validar_texto("Muy buenas tardes, {nombre}", &actual).is_err());
        assert!(validar_texto("Hola", &actual).is_err());
        assert!(validar_texto("Hola {nombre} {otro}", &actual).is_err());
        assert!(validar_texto("Hola\u{7}{nombre}", &actual).is_err());
        // La longitud se cuenta en caracteres, no en bytes.
        assert!(validar_texto("ññññññññññññ {nombre}", &actual).is_err());
        assert!(validar_texto("ñññññññññ{nombre}", &actual).is_ok());
        assert!(validar_texto(&"x".repeat(70_000), &texto("a", None)).is_err());
    }

    #[test]
    fn motivo_y_texto_alternativo() {
        assert_eq!(normalizar_motivo(None).ok(), Some(None));
        assert_eq!(normalizar_motivo(Some("  ")).ok(), Some(None));
        assert_eq!(
            normalizar_motivo(Some(" errata ")).ok(),
            Some(Some("errata".to_string()))
        );
        assert!(normalizar_motivo(Some(&"x".repeat(256))).is_err());
        assert!(normalizar_motivo(Some("a\nb")).is_err());
        assert!(normalizar_texto_alternativo(" ").is_err());
        assert_eq!(
            normalizar_texto_alternativo(" Logotipo ").ok().as_deref(),
            Some("Logotipo")
        );
    }

    fn png(ancho: u32, alto: u32) -> Vec<u8> {
        let mut d = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
        d.extend_from_slice(b"IHDR");
        d.extend_from_slice(&ancho.to_be_bytes());
        d.extend_from_slice(&alto.to_be_bytes());
        d.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        d
    }

    #[test]
    fn reconoce_las_imagenes_por_su_contenido() {
        let a = analizar_imagen(&png(128, 64), 1000).expect("png");
        assert_eq!(
            (a.tipo_mime, a.ancho, a.alto),
            ("image/png", Some(128), Some(64))
        );
        assert_eq!(a.huella.len(), 64);

        // JPEG: SOI, APP0 de 16 bytes y SOF0 con 40 × 30.
        let mut jpg = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        jpg.extend_from_slice(&[0; 14]);
        jpg.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08, 0x00, 30, 0x00, 40, 3]);
        jpg.extend_from_slice(&[0; 12]);
        let a = analizar_imagen(&jpg, 1000).expect("jpg");
        assert_eq!(
            (a.tipo_mime, a.ancho, a.alto),
            ("image/jpeg", Some(40), Some(30))
        );

        // WebP extendido (VP8X) de 300 × 200.
        let mut webp = b"RIFF\0\0\0\0WEBPVP8X".to_vec();
        webp.extend_from_slice(&[10, 0, 0, 0, 0, 0, 0, 0]);
        webp.extend_from_slice(&[43, 1, 0, 199, 0, 0]);
        let a = analizar_imagen(&webp, 1000).expect("webp");
        assert_eq!(
            (a.tipo_mime, a.ancho, a.alto),
            ("image/webp", Some(300), Some(200))
        );

        let svg =
            br#"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="10"></svg>"#;
        let a = analizar_imagen(svg, 1000).expect("svg");
        assert_eq!(
            (a.tipo_mime, a.ancho, a.alto),
            ("image/svg+xml", None, None)
        );
    }

    #[test]
    fn rechaza_lo_que_no_es_una_imagen_segura() {
        assert!(analizar_imagen(&[], 10).is_err());
        assert!(analizar_imagen(&png(1, 1), 10).is_err(), "supera el máximo");
        assert!(analizar_imagen(b"GIF89a....", 1000).is_err());
        assert!(analizar_imagen(&png(0, 10), 1000).is_err());
        assert!(analizar_imagen(&png(70_000, 10), 1000).is_err());
        for svg in [
            r#"<svg><script>alert(1)</script></svg>"#,
            r#"<svg onload="alert(1)"></svg>"#,
            r#"<svg><rect ONCLICK = "x"/></svg>"#,
            r#"<svg><a href="javascript:alert(1)">x</a></svg>"#,
            r#"<svg><foreignObject><div/></foreignObject></svg>"#,
            r#"<!DOCTYPE svg [<!ENTITY a "b">]><svg></svg>"#,
        ] {
            assert!(analizar_imagen(svg.as_bytes(), 1000).is_err(), "{svg}");
        }
        // «once» o «icono» no son manejadores de eventos.
        assert!(analizar_imagen(br#"<svg><title>icono once</title></svg>"#, 1000).is_ok());
    }

    #[test]
    fn la_huella_del_paquete_cambia_con_cualquier_contenido() {
        let t = vec![("a.b".to_string(), "Hola".to_string())];
        let i = vec![RefImagen {
            clave: "comun.logotipo".into(),
            huella: "00".into(),
            texto_alternativo: "Logo".into(),
            ancho: None,
            alto: None,
        }];
        let base = huella_paquete("es", &t, &i);
        assert_eq!(base, huella_paquete("es", &t, &i));
        assert_ne!(base, huella_paquete("ca", &t, &i));
        let t2 = vec![("a.b".to_string(), "Hola!".to_string())];
        assert_ne!(base, huella_paquete("es", &t2, &i));
        let mut i2 = i.clone();
        i2[0].texto_alternativo = "Logotipo".into();
        assert_ne!(base, huella_paquete("es", &t, &i2));
    }

    #[test]
    fn el_patron_de_busqueda_escapa_comodines() {
        assert_eq!(patron_like("50%_a\\b"), "%50\\%\\_a\\\\b%");
    }
}
