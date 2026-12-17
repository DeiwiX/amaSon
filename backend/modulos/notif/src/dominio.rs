//! Dominio de «Notificaciones»: tipos y reglas de negocio puras.
//!
//! Aquí no hay base de datos ni HTTP, para que las reglas se prueben con pruebas unitarias
//! rápidas. Los errores se devuelven como `nucleo::ErrorNucleo`.

use nucleo::{ErrorNucleo, Resultado};

/// Longitud máxima del título (columna `titulo`).
pub const MAXIMO_TITULO: usize = 200;
/// Longitud máxima del texto del aviso. La columna admite más; se limita para que un aviso
/// siga siendo un aviso (los documentos van por `docs` y el correo por `correo`).
pub const MAXIMO_CUERPO: usize = 4000;
/// Longitud máxima del código de evento y del nombre de la entidad.
pub const MAXIMO_CODIGO: usize = 64;
/// Longitud máxima de una dirección de correo (RFC 5321).
pub const MAXIMO_CORREO: usize = 254;
/// Destinatarios como mucho en un mismo aviso de grupo.
pub const MAXIMO_DESTINATARIOS: usize = 500;
/// Tamaño máximo del adjunto de un aviso por correo (la factura en PDF). Gmail admite 25 MB por
/// correo; se deja muy por debajo porque un aviso lleva, como mucho, un documento corto.
pub const MAXIMO_ADJUNTO: usize = 5 * 1024 * 1024;
/// Longitud máxima del nombre y del tipo del adjunto (columnas `adjunto_nombre` y `adjunto_tipo`).
pub const MAXIMO_NOMBRE_ADJUNTO: usize = 200;
const MAXIMO_TIPO_ADJUNTO: usize = 100;

/// Por dónde se entrega el aviso (PI-77).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Canal {
    /// Buzón de avisos de la aplicación.
    App,
    /// Correo electrónico. **[PROVISIONAL] PI-86:** simulado, no sale del sistema.
    Correo,
}

impl Canal {
    pub fn como_texto(self) -> &'static str {
        match self {
            Canal::App => "app",
            Canal::Correo => "correo",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "app" => Some(Canal::App),
            "correo" => Some(Canal::Correo),
            _ => None,
        }
    }
}

/// Urgencia del aviso. Las críticas se muestran en tiempo real y primero (RNF-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prioridad {
    Normal,
    Critica,
}

impl Prioridad {
    pub fn como_texto(self) -> &'static str {
        match self {
            Prioridad::Normal => "normal",
            Prioridad::Critica => "critica",
        }
    }

    pub fn desde_texto(t: &str) -> Option<Self> {
        match t {
            "normal" => Some(Prioridad::Normal),
            "critica" => Some(Prioridad::Critica),
            _ => None,
        }
    }
}

/// A quién va el aviso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destino {
    /// Un usuario con cuenta (trabajador, cliente registrado o comercio).
    Usuario(u64),
    /// Una dirección de correo de quien no tiene cuenta (cliente no registrado, solicitante).
    Externo(String),
}

/// Registro al que se refiere el aviso: `("envios_envio", 42)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Referencia<'a> {
    pub entidad: &'a str,
    pub id: u64,
}

/// Aviso que quiere crear otro módulo.
#[derive(Debug, Clone)]
pub struct NuevoAviso<'a> {
    /// Qué ha pasado, con la forma `modulo.suceso`: `envios.estado_cambiado`,
    /// `reparto.pedido_cancelado`, `almacen.stock_bajo`…
    pub evento: &'a str,
    pub prioridad: Prioridad,
    /// Título ya resuelto (ver la nota de RF-139 en el módulo).
    pub titulo: &'a str,
    /// Texto ya resuelto, opcional.
    pub cuerpo: Option<&'a str>,
    /// Registro relacionado, para poder abrirlo desde el aviso y buscar sus avisos.
    pub referencia: Option<Referencia<'a>>,
    /// El destinatario debe confirmar que lo ha visto: cancelaciones en reparto y cambios de
    /// ruta (RF-55, PI-107). Solo para usuarios con cuenta.
    pub requiere_confirmacion: bool,
    /// Usuario que provoca el aviso, si lo hay (se guarda en `creado_por`).
    pub creado_por: Option<u64>,
    /// Además de en la aplicación, se envía por correo real si el destinatario es un cliente o
    /// un comercio dado de alta (PI-86, RN-20, decisión del 17 dic 2026).
    pub por_correo: bool,
    /// Fichero que acompaña al correo (la factura en PDF). Solo con [`Self::tambien_por_correo`].
    pub adjunto: Option<Adjunto<'a>>,
}

/// Fichero adjunto a un aviso por correo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adjunto<'a> {
    /// Nombre con el que lo ve el destinatario: `Factura-A2026-000123.pdf`.
    pub nombre: &'a str,
    /// Tipo MIME: `application/pdf`.
    pub tipo: &'a str,
    pub datos: &'a [u8],
}

impl<'a> NuevoAviso<'a> {
    /// Aviso normal, sin texto, referencia ni confirmación.
    pub fn new(evento: &'a str, titulo: &'a str) -> Self {
        Self {
            evento,
            prioridad: Prioridad::Normal,
            titulo,
            cuerpo: None,
            referencia: None,
            requiere_confirmacion: false,
            creado_por: None,
            por_correo: false,
            adjunto: None,
        }
    }

    pub fn critico(mut self) -> Self {
        self.prioridad = Prioridad::Critica;
        self
    }

    pub fn con_cuerpo(mut self, cuerpo: &'a str) -> Self {
        self.cuerpo = Some(cuerpo);
        self
    }

    pub fn sobre(mut self, entidad: &'a str, id: u64) -> Self {
        self.referencia = Some(Referencia { entidad, id });
        self
    }

    pub fn con_confirmacion(mut self) -> Self {
        self.requiere_confirmacion = true;
        self
    }

    pub fn por(mut self, usuario_id: u64) -> Self {
        self.creado_por = Some(usuario_id);
        self
    }

    /// Envía además el aviso por correo real a los clientes y comercios dados de alta; a los
    /// trabajadores solo les llega en la aplicación (RN-20, decisión del 17 dic 2026).
    pub fn tambien_por_correo(mut self) -> Self {
        self.por_correo = true;
        self
    }

    /// Adjunta un fichero al correo (la factura en PDF). Implica [`Self::tambien_por_correo`].
    pub fn con_adjunto(mut self, nombre: &'a str, tipo: &'a str, datos: &'a [u8]) -> Self {
        self.por_correo = true;
        self.adjunto = Some(Adjunto {
            nombre,
            tipo,
            datos,
        });
        self
    }
}

/// Adjunto ya validado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdjuntoValido {
    pub nombre: String,
    pub tipo: String,
    pub datos: Vec<u8>,
}

/// Aviso ya validado y normalizado, listo para guardar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvisoValido {
    pub evento: String,
    pub prioridad: Prioridad,
    pub titulo: String,
    pub cuerpo: Option<String>,
    pub entidad: Option<(String, u64)>,
    pub requiere_confirmacion: bool,
    pub creado_por: Option<u64>,
    pub por_correo: bool,
    pub adjunto: Option<AdjuntoValido>,
}

/// Comprueba un aviso antes de guardarlo y lo normaliza (quita espacios sobrantes).
pub fn validar(aviso: &NuevoAviso<'_>) -> Resultado<AvisoValido> {
    let evento = codigo("evento", aviso.evento, true)?;
    let titulo = aviso.titulo.trim();
    if titulo.is_empty() {
        return Err(ErrorNucleo::validacion("titulo", "no puede ir vacío"));
    }
    if titulo.chars().count() > MAXIMO_TITULO {
        return Err(ErrorNucleo::validacion(
            "titulo",
            format!("admite como mucho {MAXIMO_TITULO} caracteres"),
        ));
    }
    let cuerpo = match aviso.cuerpo.map(str::trim) {
        None | Some("") => None,
        Some(c) if c.chars().count() > MAXIMO_CUERPO => {
            return Err(ErrorNucleo::validacion(
                "cuerpo",
                format!("admite como mucho {MAXIMO_CUERPO} caracteres"),
            ));
        }
        Some(c) => Some(c.to_string()),
    };
    let entidad = match aviso.referencia {
        None => None,
        Some(r) => Some((codigo("entidad", r.entidad, false)?, r.id)),
    };
    let adjunto = match aviso.adjunto {
        None => None,
        Some(a) => Some(validar_adjunto(a)?),
    };
    Ok(AvisoValido {
        evento,
        prioridad: aviso.prioridad,
        titulo: titulo.to_string(),
        cuerpo,
        entidad,
        requiere_confirmacion: aviso.requiere_confirmacion,
        creado_por: aviso.creado_por,
        por_correo: aviso.por_correo || adjunto.is_some(),
        adjunto,
    })
}

fn validar_adjunto(a: Adjunto<'_>) -> Resultado<AdjuntoValido> {
    let nombre = a.nombre.trim();
    let nombre_valido = !nombre.is_empty()
        && nombre.chars().count() <= MAXIMO_NOMBRE_ADJUNTO
        && !nombre.contains(['/', '\\', '"'])
        && !nombre.chars().any(char::is_control);
    if !nombre_valido {
        return Err(ErrorNucleo::validacion(
            "adjunto_nombre",
            format!(
                "debe tener entre 1 y {MAXIMO_NOMBRE_ADJUNTO} caracteres, sin barras ni comillas"
            ),
        ));
    }
    let tipo = a.tipo.trim();
    let tipo_valido = tipo.len() <= MAXIMO_TIPO_ADJUNTO
        && tipo.split_once('/').is_some_and(|(t, s)| {
            let parte = |x: &str| {
                !x.is_empty()
                    && x.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-'))
            };
            parte(t) && parte(s)
        });
    if !tipo_valido {
        return Err(ErrorNucleo::validacion(
            "adjunto_tipo",
            "debe ser un tipo MIME como «application/pdf»",
        ));
    }
    if a.datos.is_empty() || a.datos.len() > MAXIMO_ADJUNTO {
        return Err(ErrorNucleo::validacion(
            "adjunto",
            format!(
                "debe ocupar entre 1 byte y {} MB",
                MAXIMO_ADJUNTO / (1024 * 1024)
            ),
        ));
    }
    Ok(AdjuntoValido {
        nombre: nombre.to_string(),
        tipo: tipo.to_string(),
        datos: a.datos.to_vec(),
    })
}

/// Código en minúsculas ASCII, cifras, `_` y `.` (ADR-0006). Con `con_modulo`, tiene que llevar
/// al menos un punto: `modulo.suceso`.
fn codigo(campo: &str, texto: &str, con_modulo: bool) -> Resultado<String> {
    let t = texto.trim();
    let valido = !t.is_empty()
        && t.len() <= MAXIMO_CODIGO
        && t.starts_with(|c: char| c.is_ascii_lowercase())
        && !t.ends_with('.')
        && !t.contains("..")
        && t.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '.');
    if !valido || (con_modulo && !t.contains('.')) {
        let forma = if con_modulo {
            "modulo.suceso"
        } else {
            "tabla_en_minusculas"
        };
        return Err(ErrorNucleo::validacion(
            campo,
            format!("debe tener la forma «{forma}» (minúsculas sin tildes, hasta {MAXIMO_CODIGO})"),
        ));
    }
    Ok(t.to_string())
}

/// Comprueba y normaliza (minúsculas) la dirección de un destinatario sin cuenta.
pub fn correo_externo(texto: &str) -> Resultado<String> {
    let t = texto.trim().to_lowercase();
    let valido = t.len() <= MAXIMO_CORREO
        && !t.chars().any(char::is_whitespace)
        && match t.split_once('@') {
            Some((local, dominio)) => {
                !local.is_empty()
                    && !dominio.contains('@')
                    && dominio.contains('.')
                    && !dominio.starts_with('.')
                    && !dominio.ends_with('.')
            }
            None => false,
        };
    if valido {
        Ok(t)
    } else {
        Err(ErrorNucleo::validacion(
            "destino_externo",
            "no es una dirección de correo válida",
        ))
    }
}

/// Canal por el que se entrega un aviso según su destino: a quien tiene cuenta, por la
/// aplicación; a quien no, por correo (PI-77).
pub fn canal_de(destino: &Destino) -> Canal {
    match destino {
        Destino::Usuario(_) => Canal::App,
        Destino::Externo(_) => Canal::Correo,
    }
}

/// Sustituye cada `{nombre}` de una plantilla por su valor. Lo que no está en `datos` se deja
/// como está, para que la falta se vea y se corrija en la plantilla (RN-27).
///
/// Las plantillas serán contenidos de la base de datos (RF-139, PI-116).
pub fn rellenar(plantilla: &str, datos: &[(&str, &str)]) -> String {
    let mut salida = String::with_capacity(plantilla.len());
    let mut resto = plantilla;
    while let Some(inicio) = resto.find('{') {
        salida.push_str(&resto[..inicio]);
        let tras = &resto[inicio + 1..];
        match tras.find('}') {
            Some(fin) => {
                let nombre = &tras[..fin];
                match datos.iter().find(|(k, _)| *k == nombre) {
                    Some((_, valor)) => salida.push_str(valor),
                    None => {
                        salida.push('{');
                        salida.push_str(nombre);
                        salida.push('}');
                    }
                }
                resto = &tras[fin + 1..];
            }
            None => {
                salida.push_str(&resto[inicio..]);
                resto = "";
            }
        }
    }
    salida.push_str(resto);
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_aviso_correcto_se_normaliza() {
        let aviso = NuevoAviso::new(" envios.estado_cambiado ", "  Tu pedido está en reparto ")
            .con_cuerpo("   ")
            .sobre("envios_envio", 7)
            .critico()
            .con_confirmacion()
            .por(3);
        let v = validar(&aviso).expect("válido");
        assert_eq!(v.evento, "envios.estado_cambiado");
        assert_eq!(v.titulo, "Tu pedido está en reparto");
        assert_eq!(v.cuerpo, None);
        assert_eq!(v.entidad, Some(("envios_envio".to_string(), 7)));
        assert_eq!(v.prioridad, Prioridad::Critica);
        assert!(v.requiere_confirmacion);
        assert_eq!(v.creado_por, Some(3));
    }

    #[test]
    fn el_evento_lleva_modulo_y_suceso() {
        for malo in [
            "",
            "envios",
            "Envios.cambio",
            "envios.",
            "envios..x",
            "1envios.x",
            "envíos.x",
            "envios.cambio de estado",
        ] {
            assert!(
                validar(&NuevoAviso::new(malo, "Título")).is_err(),
                "«{malo}» no debería valer"
            );
        }
        assert!(validar(&NuevoAviso::new("reparto.ruta_cambiada", "Título")).is_ok());
        let largo = format!("a.{}", "b".repeat(MAXIMO_CODIGO));
        assert!(validar(&NuevoAviso::new(&largo, "Título")).is_err());
    }

    #[test]
    fn titulo_obligatorio_y_con_limite() {
        assert!(validar(&NuevoAviso::new("a.b", "  ")).is_err());
        let justo = "ñ".repeat(MAXIMO_TITULO);
        assert!(validar(&NuevoAviso::new("a.b", &justo)).is_ok());
        let largo = "ñ".repeat(MAXIMO_TITULO + 1);
        assert!(validar(&NuevoAviso::new("a.b", &largo)).is_err());
        let cuerpo = "x".repeat(MAXIMO_CUERPO + 1);
        assert!(validar(&NuevoAviso::new("a.b", "T").con_cuerpo(&cuerpo)).is_err());
    }

    #[test]
    fn la_entidad_es_un_nombre_de_tabla() {
        assert!(validar(&NuevoAviso::new("a.b", "T").sobre("Envio", 1)).is_err());
        assert!(validar(&NuevoAviso::new("a.b", "T").sobre("envios_envio", 1)).is_ok());
    }

    #[test]
    fn correos_externos() {
        assert_eq!(
            correo_externo(" Cliente.Prueba@Ejemplo.example ").expect("válido"),
            "cliente.prueba@ejemplo.example"
        );
        for malo in [
            "",
            "sin-arroba",
            "@ejemplo.example",
            "a@b",
            "a@.b",
            "a@b.",
            "a b@c.d",
            "a@b@c.d",
        ] {
            assert!(correo_externo(malo).is_err(), "«{malo}» no debería valer");
        }
    }

    #[test]
    fn canal_segun_destino() {
        assert_eq!(canal_de(&Destino::Usuario(1)), Canal::App);
        assert_eq!(
            canal_de(&Destino::Externo("a@b.example".into())),
            Canal::Correo
        );
        for c in [Canal::App, Canal::Correo] {
            assert_eq!(Canal::desde_texto(c.como_texto()), Some(c));
        }
        for p in [Prioridad::Normal, Prioridad::Critica] {
            assert_eq!(Prioridad::desde_texto(p.como_texto()), Some(p));
        }
    }

    #[test]
    fn rellenar_plantillas() {
        assert_eq!(
            rellenar(
                "Tu pedido {pedido} está {estado}.",
                &[("pedido", "P-12"), ("estado", "en reparto")]
            ),
            "Tu pedido P-12 está en reparto."
        );
        assert_eq!(rellenar("Falta {dato}", &[]), "Falta {dato}");
        assert_eq!(
            rellenar("Sin cerrar {dato", &[("dato", "x")]),
            "Sin cerrar {dato"
        );
        assert_eq!(rellenar("{a}{a}", &[("a", "ñ")]), "ññ");
    }
}
