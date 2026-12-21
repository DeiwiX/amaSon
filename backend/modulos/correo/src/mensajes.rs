//! El buzón de cada trabajador: enviar, leer y ordenar su correo (RF-95, RF-96, RF-100).
//!
//! - Todos los trabajadores escriben a otros trabajadores y a colaboradores validados: empresas
//!   cliente, proveedores y puntos de recogida de alta, y sus contactos (RN-19, PI-114).
//! - A un contacto del círculo de confianza que no es colaborador solo escribe quien tiene el
//!   permiso `correo.externo_usar` (RN-20).
//! - A cualquier otra dirección no se puede escribir.
//!
//! Entre trabajadores, el envío deja una copia en «enviados» del remitente y otra en «entrada»
//! de cada destinatario; lo dirigido a un externo queda en «enviados» y en la cola de salida por
//! SMTP ([`crate::salida`]). Nada se borra: la papelera conserva el correo (RNF-08).

use chrono::{DateTime, Utc};
use docs::almacen::Almacen;
use docs::interfaz::FicheroAjeno;
use ident::interfaz::{self, Trabajador};
use ident::permisos::{MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;
use terceros::servicio::ServicioTerceros;
use terceros::solicitudes::CorreoDeNoRegistrado;

use crate::borradores::{FicheroAdjunto, MAXIMO_ADJUNTOS, MAXIMO_ADJUNTOS_BYTES};
use crate::dominio::{self, Carpeta, MAXIMO_DESTINATARIOS};
use crate::filtro::{self, Destino, Entrante, Regla};
use crate::repositorio::{
    self as repo, DatosMensaje, FilaBuzon, FilaMensaje, FilaParticipante, FiltroMensajes,
};
use crate::servicio::{
    Pagina, ServicioCorreo, activo, asegurar_buzon, buzon_para_escribir, denegar_envio,
    departamento_de, elegir_buzon, puede_usar_su_buzon, sin_buzon, trabajador_actual,
    validar_paginacion,
};
use crate::{CODIGO, permiso};

pub(crate) const SALIENTE: &str = "saliente";
const ENTRANTE: &str = "entrante";
/// Comienzo del identificador de un borrador: al enviarlo recibe uno nuevo.
pub(crate) const PREFIJO_BORRADOR: &str = "<borrador-";
const CLASE_CONFIANZA: &str = "confianza";
/// Parámetro con el umbral del filtro de spam (RF-99).
pub const PARAMETRO_UMBRAL: &str = "correo.umbral_spam";
/// Resultados que devuelve como mucho la búsqueda de destinatarios.
const MAXIMO_SUGERENCIAS: u32 = 20;

/// El buzón del trabajador.
#[derive(Debug, Clone)]
pub struct Buzon {
    /// Su dirección de correo corporativo.
    pub direccion: String,
    /// Dirección a la que le escriben desde fuera, si el correo sale por una cuenta real
    /// ([`crate::publica`]). Sin ella, desde fuera se usa [`Self::direccion`].
    pub direccion_externa: Option<String>,
    pub nombre: String,
    /// Correos sin leer en la bandeja de entrada.
    pub no_leidos: u64,
}

/// Remitente o destinatario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Persona {
    pub correo: String,
    pub nombre: Option<String>,
}

/// Correo que se quiere enviar.
#[derive(Debug, Clone)]
pub struct NuevoCorreo<'a> {
    pub para: &'a [String],
    pub cc: &'a [String],
    pub asunto: &'a str,
    pub cuerpo: &'a str,
    /// Correo del propio buzón al que se responde: el nuevo entra en su conversación.
    pub responde_a: Option<u64>,
    /// Buzón de departamento desde el que se escribe; `None` = el propio (RF-93).
    pub desde: Option<u64>,
}

/// Correo que llega de fuera de amaSón (formulario público «Escribir a amaSón», PI-86).
#[derive(Debug, Clone)]
pub struct CorreoExterno<'a> {
    /// Nombre o razón social de quien escribe.
    pub nombre: &'a str,
    pub email: &'a str,
    pub telefono: Option<&'a str>,
    /// Dirección del trabajador al que escribe.
    pub para: &'a str,
    pub asunto: &'a str,
    pub cuerpo: &'a str,
}

/// Cabeceras de un correo recogido por POP3 ([`crate::entrada`]); el formulario público no las
/// tiene.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cabeceras {
    /// `Message-ID` original: evita guardar dos veces el mismo correo.
    pub message_id: Option<String>,
    /// `In-Reply-To` y `References`: si responde a un correo del buzón, entra en su conversación.
    pub referencias: Vec<String>,
}

/// Qué se ha hecho con un correo que llega de fuera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recepcion {
    /// El remitente es un colaborador validado: el correo está en el buzón del trabajador.
    Entregado,
    /// El remitente no está registrado: el correo ha entrado en la cola de solicitudes.
    Solicitud,
    /// El remitente es un colaborador, pero la dirección de destino no es de ningún trabajador.
    SinDestinatario,
    /// Es spam: si el remitente es colaborador, está en su carpeta de spam; si no, no se ha
    /// entregado ni ha abierto solicitud (RF-99).
    Spam,
    /// No se entrega: lo bloquea una regla o el remitente se hace pasar por un trabajador.
    Descartado,
    /// Ya estaba en el buzón: llegó dos veces con el mismo `Message-ID`.
    Duplicado,
}

/// Correo de fuera que se copia a los rangos superiores ([`ServicioCorreo::copiar_a_responsables`]).
struct CopiaResponsables<'a> {
    remitente: &'a str,
    nombre: &'a str,
    para: &'a str,
    asunto: &'a str,
    cuerpo: &'a str,
    /// Solicitud de colaboración que ha abierto, si el remitente no está registrado.
    solicitud: Option<u64>,
}

/// Correos de una carpeta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotalCarpeta {
    pub carpeta: Carpeta,
    pub total: u64,
    pub no_leidos: u64,
}

/// Filtros y página de una carpeta.
#[derive(Debug, Clone)]
pub struct FiltroCarpeta<'a> {
    pub orden: Option<&'a str>,
    /// Buzón de departamento; `None` = el propio (RF-93).
    pub buzon: Option<u64>,
    pub carpeta: Carpeta,
    pub solo_no_leidos: bool,
    /// Texto contenido en el asunto, el texto o los participantes.
    pub buscar: Option<&'a str>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::servicio::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroCarpeta<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            buzon: None,
            carpeta: Carpeta::Entrada,
            solo_no_leidos: false,
            buscar: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Un correo del buzón.
#[derive(Debug, Clone)]
pub struct Mensaje {
    pub id: u64,
    /// Identificador estándar del correo (`Message-ID`).
    pub message_id: String,
    /// UID para IMAP dentro de su carpeta ([`repo::nuevo_uid`]).
    pub uid_imap: Option<u32>,
    /// Identificador de la conversación.
    pub hilo: String,
    /// Lo envió el titular del buzón.
    pub saliente: bool,
    pub de: Option<Persona>,
    pub para: Vec<Persona>,
    pub cc: Vec<Persona>,
    pub asunto: String,
    /// Comienzo del texto, en una línea.
    pub extracto: String,
    /// Texto completo; en los listados no viene.
    pub cuerpo: Option<String>,
    pub momento: DateTime<Utc>,
    /// `entrada`, `enviados`, `borradores`, `archivo`, `spam` o `papelera`.
    pub carpeta: String,
    /// Es un borrador (está en «borradores» o se descartó a la papelera).
    pub borrador: bool,
    pub leido: bool,
    pub destacado: bool,
    /// Ficheros adjuntos, guardados en la gestión documental.
    pub adjuntos: Vec<Adjunto>,
    /// Si va a direcciones de fuera: situación de su envío por SMTP (`pendiente`, `enviado` o
    /// `error`). Solo en la copia de «enviados» del remitente.
    pub envio_externo: Option<String>,
}

/// Fichero adjunto a un correo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Adjunto {
    /// Identificador del documento: es el que se usa para descargarlo.
    pub documento_id: u64,
    pub nombre: String,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
}

/// Adjuntos de varias copias: (mensaje, adjunto).
pub(crate) async fn cargar_adjuntos(
    conexion: &mut MySqlConnection,
    mensajes: &[u64],
) -> Resultado<Vec<(u64, Adjunto)>> {
    let mut lista = Vec::new();
    for (mensaje, documento) in repo::adjuntos_de(conexion, mensajes).await? {
        if let Some(f) = docs::interfaz::ficha_documento(conexion, documento).await? {
            lista.push((
                mensaje,
                Adjunto {
                    documento_id: f.id,
                    nombre: f.nombre,
                    tipo_mime: f.tipo_mime,
                    tamano_bytes: f.tamano_bytes,
                },
            ));
        }
    }
    Ok(lista)
}

/// Lee las copias enteras, con sus participantes y adjuntos.
pub(crate) async fn completar_pub(
    conexion: &mut MySqlConnection,
    filas: Vec<FilaMensaje>,
) -> Resultado<Vec<Mensaje>> {
    completar(conexion, filas, true).await
}

/// Lee las copias con sus participantes y adjuntos.
async fn completar(
    conexion: &mut MySqlConnection,
    filas: Vec<FilaMensaje>,
    entero: bool,
) -> Resultado<Vec<Mensaje>> {
    let ids: Vec<u64> = filas.iter().map(|f| f.id).collect();
    let participantes = repo::participantes(conexion, &ids).await?;
    let adjuntos = cargar_adjuntos(conexion, &ids).await?;
    let salidas = repo::estados_salida(conexion, &ids).await?;
    Ok(montar(filas, participantes, &adjuntos, &salidas, entero))
}

fn montar(
    filas: Vec<FilaMensaje>,
    participantes: Vec<FilaParticipante>,
    adjuntos: &[(u64, Adjunto)],
    salidas: &[(u64, String)],
    entero: bool,
) -> Vec<Mensaje> {
    filas
        .into_iter()
        .map(|f| {
            let de_tipo = |tipo: &str| -> Vec<Persona> {
                participantes
                    .iter()
                    .filter(|p| p.mensaje_id == f.id && p.tipo == tipo)
                    .map(|p| Persona {
                        correo: p.email.clone(),
                        nombre: p.nombre.clone(),
                    })
                    .collect()
            };
            let borrador = f.message_id.starts_with(PREFIJO_BORRADOR);
            let suyos = adjuntos
                .iter()
                .filter(|(m, _)| *m == f.id)
                .map(|(_, a)| a.clone())
                .collect();
            let envio_externo = salidas
                .iter()
                .find(|(m, _)| *m == f.id)
                .map(|(_, e)| e.clone());
            Mensaje {
                adjuntos: suyos,
                envio_externo,
                id: f.id,
                borrador,
                hilo: f.hilo_id.unwrap_or_else(|| f.message_id.clone()),
                message_id: f.message_id,
                uid_imap: f.uid_imap,
                saliente: f.sentido == SALIENTE,
                de: de_tipo("de").into_iter().next(),
                para: de_tipo("para"),
                cc: de_tipo("cc"),
                asunto: f.asunto,
                extracto: dominio::extracto(&f.cuerpo),
                cuerpo: entero.then_some(f.cuerpo),
                momento: f.momento,
                carpeta: f.carpeta,
                leido: f.leido,
                destacado: f.destacado,
            }
        })
        .collect()
}

/// Identificador único del correo, con la forma estándar `<aleatorio@amason>`.
pub(crate) fn nuevo_message_id() -> Resultado<String> {
    Ok(format!("<{}@amason>", aleatorio()?))
}

/// Identificador de un borrador, distinto del de cualquier correo enviado.
pub(crate) fn nuevo_id_de_borrador() -> Resultado<String> {
    Ok(format!("{PREFIJO_BORRADOR}{}@amason>", aleatorio()?))
}

fn aleatorio() -> Resultado<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes)
        .map_err(|e| ErrorNucleo::Interno(format!("sin generador de números aleatorios: {e}")))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// Indica si la copia es un borrador (esté en «borradores» o en la papelera).
pub(crate) fn es_borrador(fila: &FilaMensaje) -> bool {
    fila.message_id.starts_with(PREFIJO_BORRADOR)
}

/// Une «para» y «cc», normaliza las direcciones y quita las repetidas («para» gana).
pub(crate) fn destinatarios(
    para: &[String],
    cc: &[String],
) -> Resultado<Vec<(&'static str, String)>> {
    let mut lista: Vec<(&'static str, String)> = Vec::new();
    for (papel, direcciones) in [("para", para), ("cc", cc)] {
        for texto in direcciones {
            let d = dominio::direccion(papel, texto)?;
            if !lista.iter().any(|(_, otra)| *otra == d) {
                lista.push((papel, d));
            }
        }
    }
    if !lista.iter().any(|(papel, _)| *papel == "para") {
        return Err(ErrorNucleo::validacion(
            "para",
            "indica al menos un destinatario",
        ));
    }
    if lista.len() > MAXIMO_DESTINATARIOS {
        return Err(ErrorNucleo::validacion(
            "para",
            format!("un correo admite hasta {MAXIMO_DESTINATARIOS} destinatarios"),
        ));
    }
    Ok(lista)
}

/// Destinatario de un correo.
enum Para {
    Trabajador(Trabajador),
    /// Buzón de departamento, con el nombre del departamento.
    Departamento(FilaBuzon, Option<String>),
    /// Colaborador validado o contacto de confianza: el correo sale por SMTP desde la cola de
    /// salida; sin servidor SMTP configurado se queda en ella (PI-86).
    Externo,
}

impl Para {
    fn nombre(&self) -> Option<&str> {
        match self {
            Para::Trabajador(t) => Some(&t.nombre),
            Para::Departamento(_, n) => n.as_deref(),
            Para::Externo => None,
        }
    }
}

/// Por qué no se ha podido enviar un correo.
pub(crate) enum Fallo {
    Error(ErrorNucleo),
    /// Falta este permiso: hay que apuntar el intento (RF-106).
    Denegado(&'static str),
}

impl From<ErrorNucleo> for Fallo {
    fn from(e: ErrorNucleo) -> Self {
        Fallo::Error(e)
    }
}

/// Lo que se envía, ya validado.
pub(crate) struct Envio<'a> {
    /// Nombre con el que firma el remitente.
    pub nombre: &'a str,
    pub buzon: &'a FilaBuzon,
    pub asunto: &'a str,
    pub cuerpo: &'a str,
    /// Conversación a la que pertenece; `None` si empieza una nueva.
    pub hilo: Option<String>,
    /// Documentos adjuntos: cada copia los enlaza, sin duplicar el fichero.
    pub adjuntos: &'a [u64],
    /// Dirección de fuera a la que se admite escribir aunque no sea un colaborador validado:
    /// el remitente de una solicitud de colaboración al que se responde ([`ServicioCorreo::escribir_a_solicitante`]).
    pub admitido: Option<&'a str>,
}

/// Conversación del correo al que se responde, que tiene que estar en el buzón.
pub(crate) async fn hilo_de_respuesta(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    responde_a: Option<u64>,
) -> Resultado<Option<String>> {
    let Some(id) = responde_a else {
        return Ok(None);
    };
    let original = repo::mensaje_de_buzon(conexion, buzon_id, id, false)
        .await?
        .filter(|f| !es_borrador(f))
        .ok_or_else(|| ErrorNucleo::validacion("responde_a", "ese correo no está en tu buzón"))?;
    Ok(Some(original.hilo_id.unwrap_or(original.message_id)))
}

/// Comprueba los destinatarios y guarda el correo: una copia en «enviados» del remitente y otra
/// en «entrada» de cada trabajador destinatario. Devuelve el identificador de la primera.
///
/// Con `por_smtp` (envío desde la aplicación con el SMTP propio en marcha, [`crate::interna`]),
/// las copias de los destinatarios de dentro no se guardan aquí: quedan en la cola de entrega y
/// las deja en cada buzón el servidor SMTP propio al recibir el correo (decisión del Product
/// Owner del 16 dic 2026, «el correo viaja por SMTP»).
pub(crate) async fn entregar(
    tx: &mut MySqlConnection,
    matriz: &MatrizPermisos,
    actor: &Sujeto,
    envio: &Envio<'_>,
    lista: Vec<(&'static str, String)>,
    por_smtp: bool,
) -> Result<u64, Fallo> {
    // A quién va: trabajadores y buzones de departamento (se les entrega) o externos admitidos
    // (queda en «enviados»).
    let mut entregas: Vec<(&'static str, String, Para)> = Vec::new();
    for (papel, direccion) in lista {
        if direccion == envio.buzon.direccion {
            return Err(
                ErrorNucleo::validacion(papel, "no puedes enviarte un correo a ti mismo").into(),
            );
        }
        if let Some(t) = interfaz::trabajador_por_correo(tx, &direccion).await? {
            entregas.push((papel, direccion, Para::Trabajador(t)));
            continue;
        }
        if let Some(b) = repo::buzon_de_departamento_por_direccion(tx, &direccion).await? {
            let nombre = match b.departamento_id {
                Some(d) => departamento_de(tx, d).await?.map(|(_, n)| n),
                None => None,
            };
            entregas.push((papel, direccion, Para::Departamento(b, nombre)));
            continue;
        }
        if envio.admitido == Some(direccion.as_str()) {
            entregas.push((papel, direccion, Para::Externo));
            continue;
        }
        let clases = repo::clases_de_externo(tx, &direccion).await?;
        if clases.is_empty() {
            return Err(ErrorNucleo::validacion(
                papel,
                format!("{direccion} no es un trabajador de amaSón ni un colaborador validado"),
            )
            .into());
        }
        let solo_confianza = clases.iter().all(|c| c == CLASE_CONFIANZA);
        if solo_confianza && !matriz.puede(actor, permiso::EXTERNO_USAR, None) {
            return Err(Fallo::Denegado(permiso::EXTERNO_USAR));
        }
        entregas.push((papel, direccion, Para::Externo));
    }

    let message_id = nuevo_message_id()?;
    let hilo = envio.hilo.clone().unwrap_or_else(|| message_id.clone());
    let momento = Utc::now();
    let mut participantes: Vec<(&str, &str, Option<&str>)> =
        vec![("de", &envio.buzon.direccion, Some(envio.nombre))];
    for (papel, direccion, para) in &entregas {
        participantes.push((papel, direccion, para.nombre()));
    }

    let enviado = repo::crear_mensaje(
        tx,
        &DatosMensaje {
            buzon_id: envio.buzon.id,
            sentido: SALIENTE,
            message_id: &message_id,
            hilo_id: &hilo,
            asunto: envio.asunto,
            cuerpo: envio.cuerpo,
            momento,
            carpeta: Carpeta::Enviados.como_texto(),
            leido: true,
            puntuacion_spam: None,
            creado_por: Some(actor.usuario_id),
        },
    )
    .await?;
    repo::crear_participantes(tx, enviado, &participantes).await?;
    for documento in envio.adjuntos {
        repo::crear_adjunto(tx, enviado, *documento).await?;
    }
    // Lo que va a direcciones de fuera sale por SMTP desde la cola ([`crate::salida`]).
    let externos: Vec<String> = entregas
        .iter()
        .filter(|(_, _, para)| matches!(para, Para::Externo))
        .map(|(_, direccion, _)| direccion.clone())
        .collect();
    if !externos.is_empty() {
        repo::encolar_salida(tx, enviado, &externos, momento, actor.usuario_id).await?;
    }

    let mut internos: Vec<String> = Vec::new();
    for (_, direccion, para) in &entregas {
        let buzon = match para {
            Para::Trabajador(t) => asegurar_buzon(tx, t, actor.usuario_id).await?,
            Para::Departamento(b, _) => b.clone(),
            Para::Externo => continue,
        };
        if !activo(&buzon) {
            return Err(
                ErrorNucleo::Conflicto(format!("el buzón de {direccion} no está activo")).into(),
            );
        }
        if por_smtp {
            internos.push(direccion.clone());
            continue;
        }
        copiar_en_buzon(
            tx,
            &CopiaRecibida {
                buzon_id: buzon.id,
                message_id: &message_id,
                hilo_id: &hilo,
                asunto: envio.asunto,
                cuerpo: envio.cuerpo,
                momento,
                participantes: &participantes,
                adjuntos: envio.adjuntos,
                creado_por: Some(actor.usuario_id),
            },
        )
        .await?;
    }
    // Lo que va a trabajadores y buzones de departamento lo entrega el SMTP propio.
    if !internos.is_empty() {
        repo::encolar_entrega(tx, enviado, &internos, momento, actor.usuario_id).await?;
    }
    // Correo enviado con éxito (hoja del cliente, bloque 4): quién, desde qué buzón y a quién,
    // sin asunto ni texto (PI-112). Lo de fuera vuelve a apuntarse al salir por SMTP.
    let para: Vec<&str> = entregas.iter().map(|(_, d, _)| d.as_str()).collect();
    auditoria::registrar(
        tx,
        &Apunte::new(CODIGO, Accion::Envio, "correo_mensaje")
            .con_usuario(actor.usuario_id)
            .con_entidad_id(enviado)
            .con_despues(json!({
                "canal": "aplicacion",
                "de": envio.buzon.direccion,
                "para": para,
                "externos": externos.len(),
                "adjuntos": envio.adjuntos.len(),
            })),
    )
    .await?;
    Ok(enviado)
}

/// Copia de un correo que se deja en la bandeja de entrada de un buzón de dentro.
pub(crate) struct CopiaRecibida<'a> {
    pub buzon_id: u64,
    pub message_id: &'a str,
    pub hilo_id: &'a str,
    pub asunto: &'a str,
    pub cuerpo: &'a str,
    pub momento: DateTime<Utc>,
    /// (papel, dirección, nombre), como en la copia de «enviados».
    pub participantes: &'a [(&'a str, &'a str, Option<&'a str>)],
    /// Documentos adjuntos: la copia los enlaza, sin duplicar el fichero.
    pub adjuntos: &'a [u64],
    pub creado_por: Option<u64>,
}

/// Deja la copia en «entrada» del buzón, con sus participantes y adjuntos.
pub(crate) async fn copiar_en_buzon(
    tx: &mut MySqlConnection,
    copia: &CopiaRecibida<'_>,
) -> Resultado<u64> {
    let id = repo::crear_mensaje(
        tx,
        &DatosMensaje {
            buzon_id: copia.buzon_id,
            sentido: ENTRANTE,
            message_id: copia.message_id,
            hilo_id: copia.hilo_id,
            asunto: copia.asunto,
            cuerpo: copia.cuerpo,
            momento: copia.momento,
            carpeta: Carpeta::Entrada.como_texto(),
            leido: false,
            puntuacion_spam: None,
            creado_por: copia.creado_por,
        },
    )
    .await?;
    repo::crear_participantes(tx, id, copia.participantes).await?;
    for documento in copia.adjuntos {
        repo::crear_adjunto(tx, id, *documento).await?;
    }
    Ok(id)
}

/// Reglas activas del filtro. Las que no se entienden se ignoran (ver [`filtro::Condicion`]).
async fn reglas_vigentes(conexion: &mut MySqlConnection) -> Resultado<Vec<Regla>> {
    Ok(repo::reglas_globales(conexion, true)
        .await?
        .into_iter()
        .filter_map(|f| {
            Some(Regla {
                id: f.id,
                condicion: filtro::Condicion::desde_json(&f.condicion)?,
                accion: filtro::AccionRegla::desde_texto(&f.accion)?,
                prioridad: f.prioridad,
            })
        })
        .collect())
}

/// Umbral del filtro de spam (parámetro `correo.umbral_spam`).
async fn umbral_spam(conexion: &mut MySqlConnection) -> Resultado<f64> {
    Ok(nucleo::parametros::por_clave(conexion, PARAMETRO_UMBRAL)
        .await?
        .and_then(|p| p.valor.trim().parse::<f64>().ok())
        .filter(|u| u.is_finite() && *u > 0.0)
        .unwrap_or(filtro::UMBRAL_POR_DEFECTO))
}

/// Añade un aviso al final del texto de un correo, sin pasar del máximo.
fn con_aviso(cuerpo: &str, aviso: &str) -> String {
    let sitio = dominio::MAXIMO_CUERPO.saturating_sub(aviso.chars().count() + 2);
    let mut texto: String = cuerpo.chars().take(sitio).collect();
    texto.push_str("\n\n");
    texto.push_str(aviso);
    texto
}

/// Apunta un correo externo que no se entrega, sin su texto (PI-112), y confirma.
async fn descartar_externo(
    mut tx: sqlx::Transaction<'_, sqlx::MySql>,
    datos: serde_json::Value,
) -> Resultado<()> {
    auditoria::registrar(
        &mut tx,
        &Apunte::new(CODIGO, Accion::Recepcion, "correo_mensaje")
            .con_despues(json!({ "origen": "entrada", "datos": datos }))
            .con_resultado(ResultadoAccion::Denegado),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

impl ServicioCorreo {
    /// Devuelve el buzón del trabajador, y lo crea si es la primera vez que lo abre
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn mi_buzon(&self, actor: &Sujeto) -> Resultado<Buzon> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !puede_usar_su_buzon(&matriz, actor) {
            return Err(sin_buzon());
        }
        let yo = trabajador_actual(&mut tx, actor).await?;
        let buzon = asegurar_buzon(&mut tx, &yo, actor.usuario_id).await?;
        let no_leidos = repo::contar_no_leidos(&mut tx, buzon.id).await?;
        tx.commit().await?;
        Ok(Buzon {
            direccion_externa: self
                .publica
                .as_ref()
                .map(|p| p.direccion_de(&buzon.direccion)),
            direccion: buzon.direccion,
            nombre: yo.nombre,
            no_leidos,
        })
    }

    /// Trabajadores a los que se puede escribir, por nombre o correo
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn buscar_destinatarios(
        &self,
        actor: &Sujeto,
        buscar: Option<&str>,
    ) -> Resultado<Vec<Persona>> {
        let buscar = buscar.map(str::trim).filter(|t| !t.is_empty());
        if buscar.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "buscar",
                "admite hasta 100 caracteres",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !puede_usar_su_buzon(&matriz, actor) {
            return Err(sin_buzon());
        }
        let mut personas: Vec<Persona> =
            interfaz::buscar_trabajadores(&mut conexion, buscar, MAXIMO_SUGERENCIAS)
                .await?
                .into_iter()
                .filter(|t| t.id != actor.usuario_id)
                .map(|t| Persona {
                    correo: t.correo.to_lowercase(),
                    nombre: Some(t.nombre),
                })
                .collect();
        // Buzones de departamento (RF-93): se les escribe como a un trabajador.
        for b in
            repo::buscar_buzones_de_departamento(&mut conexion, buscar, MAXIMO_SUGERENCIAS).await?
        {
            let nombre = match b.departamento_id {
                Some(d) => departamento_de(&mut conexion, d).await?.map(|(_, n)| n),
                None => None,
            };
            personas.push(Persona {
                correo: b.direccion,
                nombre,
            });
        }
        Ok(personas)
    }

    /// Envía un correo desde el buzón del trabajador (permiso `correo.mi_buzon_usar`).
    ///
    /// Devuelve el identificador de la copia que queda en «enviados». Si algún destinatario no
    /// se admite, no se envía a nadie.
    pub async fn enviar(&self, actor: &Sujeto, correo: &NuevoCorreo<'_>) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if correo.desde.is_none() && !puede_usar_su_buzon(&matriz, actor) {
            return Err(denegar_envio(tx, actor, permiso::MI_BUZON_USAR).await);
        }
        let yo = trabajador_actual(&mut tx, actor).await?;
        let asunto = dominio::asunto(correo.asunto)?;
        let cuerpo = dominio::cuerpo(correo.cuerpo)?;
        let lista = destinatarios(correo.para, correo.cc)?;
        let (buzon, nombre) =
            match buzon_para_escribir(&mut tx, &matriz, actor, &yo, correo.desde).await {
                Ok(b) => b,
                Err(ErrorNucleo::Prohibido { permiso }) => {
                    return Err(denegar_envio(tx, actor, &permiso).await);
                }
                Err(e) => return Err(e),
            };
        let hilo = hilo_de_respuesta(&mut tx, buzon.id, correo.responde_a).await?;
        let envio = Envio {
            nombre: &nombre,
            buzon: &buzon,
            asunto: &asunto,
            cuerpo: &cuerpo,
            hilo,
            adjuntos: &[],
            admitido: None,
        };
        match entregar(&mut tx, &matriz, actor, &envio, lista, self.por_smtp()).await {
            Ok(id) => {
                tx.commit().await?;
                self.despachar_entregas();
                Ok(id)
            }
            Err(Fallo::Denegado(p)) => Err(denegar_envio(tx, actor, p).await),
            Err(Fallo::Error(e)) => Err(e),
        }
    }

    /// Escribe por correo al remitente de una solicitud de colaboración: la respuesta que le da
    /// quien la revisa y el resultado al aceptarla o rechazarla (RF-98: «puede responder al
    /// solicitante dentro de la propia solicitud, y el solicitante recibe un aviso con el
    /// resultado»). Exige `terceros.solicitudes_resolver`.
    ///
    /// Sale del buzón de quien responde, con su copia en «enviados», y por SMTP como cualquier
    /// correo de fuera ([`crate::salida`]): es la única excepción a «solo se escribe a
    /// colaboradores validados» (RF-96). Si el solicitante contesta, su correo vuelve a la misma
    /// solicitud mientras siga pendiente. Devuelve el identificador de la copia en «enviados».
    ///
    /// **[PROPUESTA]** El asunto (`Re:` del suyo, o «Tu solicitud de colaboración con amaSón»)
    /// y que salga del buzón personal de quien responde no los fija ningún requisito.
    pub async fn escribir_a_solicitante(
        &self,
        actor: &Sujeto,
        solicitud_id: u64,
        texto: &str,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, terceros::permiso::SOLICITUDES_RESOLVER, None) {
            return Err(denegar_envio(tx, actor, terceros::permiso::SOLICITUDES_RESOLVER).await);
        }
        let solicitud = terceros::interfaz::solicitud_bloqueando(&mut tx, solicitud_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("solicitud".into()))?;
        let yo = trabajador_actual(&mut tx, actor).await?;
        let (buzon, nombre) = match buzon_para_escribir(&mut tx, &matriz, actor, &yo, None).await {
            Ok(b) => b,
            Err(ErrorNucleo::Prohibido { permiso }) => {
                return Err(denegar_envio(tx, actor, &permiso).await);
            }
            Err(e) => return Err(e),
        };
        let asunto = match solicitud.asunto.as_deref().map(str::trim) {
            Some(a) if !a.is_empty() && a.to_lowercase().starts_with("re:") => a.to_string(),
            Some(a) if !a.is_empty() => format!("Re: {a}"),
            _ => "Tu solicitud de colaboración con amaSón".to_string(),
        };
        let asunto: String = asunto
            .chars()
            .filter(|c| !c.is_control())
            .take(250)
            .collect();
        let asunto = dominio::asunto(&asunto)?;
        let cuerpo = dominio::cuerpo(&format!(
            "Hola, {}:\n\n{}\n\n{nombre}\namaSón",
            solicitud.nombre,
            texto.trim()
        ))?;
        let email = solicitud.email.to_lowercase();
        let envio = Envio {
            nombre: &nombre,
            buzon: &buzon,
            asunto: &asunto,
            cuerpo: &cuerpo,
            hilo: None,
            adjuntos: &[],
            admitido: Some(&email),
        };
        match entregar(
            &mut tx,
            &matriz,
            actor,
            &envio,
            vec![("para", email.clone())],
            self.por_smtp(),
        )
        .await
        {
            Ok(id) => {
                tx.commit().await?;
                Ok(id)
            }
            Err(Fallo::Denegado(p)) => Err(denegar_envio(tx, actor, p).await),
            Err(Fallo::Error(e)) => Err(e),
        }
    }

    /// Recibe un correo de fuera de amaSón (RF-96, RF-98, RF-99). No exige sesión.
    ///
    /// Primero pasa el filtro de spam ([`crate::filtro`]). Si quien escribe es un colaborador
    /// validado o un contacto de confianza, el correo se entrega al trabajador al que va
    /// dirigido, en la carpeta que decida el filtro. Si no está registrado y no es spam, no se
    /// entrega: entra en la cola de solicitudes de colaboración, que revisan los rangos
    /// superiores (RN-20). Lo que no se entrega queda apuntado en la auditoría, sin el texto
    /// (PI-112).
    ///
    /// El resultado no se debe mostrar a quien escribe: la ruta pública responde siempre lo
    /// mismo, para no revelar quién está registrado ni qué direcciones existen (ADR-0009).
    pub async fn recibir_externo(&self, correo: &CorreoExterno<'_>) -> Resultado<Recepcion> {
        self.recibir_externo_con(correo, &Cabeceras::default())
            .await
    }

    /// Como [`Self::recibir_externo`], con las cabeceras de un correo recogido por POP3: guarda
    /// su `Message-ID` (si ya estaba, no lo repite) y lo une a la conversación a la que
    /// responde.
    pub async fn recibir_externo_con(
        &self,
        correo: &CorreoExterno<'_>,
        cabeceras: &Cabeceras,
    ) -> Resultado<Recepcion> {
        self.recibir(correo, cabeceras, None).await
    }

    /// Como [`Self::recibir_externo_con`], con los adjuntos del correo, que se guardan en la
    /// gestión documental (`almacen`) si el correo se entrega en un buzón. Se guardan como
    /// mucho [`MAXIMO_ADJUNTOS`] ficheros y [`MAXIMO_ADJUNTOS_BYTES`] en total
    /// (PI-88); lo que no cabe se avisa al final del texto.
    ///
    /// Los de un remitente no registrado no se guardan (PI-88, validado el 16 dic 2026): la solicitud solo dice
    /// cuántos traía. Así nada de un desconocido entra en la gestión documental sin que alguien
    /// haya aceptado antes la solicitud (RF-98).
    pub async fn recibir_externo_con_adjuntos(
        &self,
        correo: &CorreoExterno<'_>,
        cabeceras: &Cabeceras,
        adjuntos: &[FicheroAdjunto<'_>],
        almacen: &Almacen,
    ) -> Resultado<Recepcion> {
        self.recibir(correo, cabeceras, Some((adjuntos, almacen)))
            .await
    }

    async fn recibir(
        &self,
        correo: &CorreoExterno<'_>,
        cabeceras: &Cabeceras,
        adjuntos: Option<(&[FicheroAdjunto<'_>], &Almacen)>,
    ) -> Resultado<Recepcion> {
        let nombre = correo.nombre.trim();
        if nombre.is_empty() || nombre.chars().count() > 150 {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica tu nombre, con 150 caracteres como mucho",
            ));
        }
        let remitente = dominio::direccion("email", correo.email)?;
        let para = dominio::direccion("para", correo.para)?;
        let asunto = dominio::asunto(correo.asunto)?;
        let cuerpo = dominio::cuerpo(correo.cuerpo)?;

        let mut tx = self.pool.begin().await?;
        // Nadie de fuera puede hacerse pasar por un trabajador (QA-03): se descarta sin decirlo.
        if interfaz::trabajador_por_correo(&mut tx, &remitente)
            .await?
            .is_some()
        {
            descartar_externo(tx, json!({ "motivo": "remitente_trabajador" })).await?;
            return Ok(Recepcion::Descartado);
        }
        let reglas = reglas_vigentes(&mut tx).await?;
        let umbral = umbral_spam(&mut tx).await?;
        let veredicto = filtro::decidir(
            &reglas,
            &Entrante {
                remitente: &remitente,
                asunto: &asunto,
                texto: &cuerpo,
            },
            umbral,
        );
        let destinatario = interfaz::trabajador_por_correo(&mut tx, &para).await?;
        let departamento = match destinatario {
            Some(_) => None,
            None => repo::buzon_de_departamento_por_direccion(&mut tx, &para).await?,
        };
        let registrado = !repo::clases_de_externo(&mut tx, &remitente)
            .await?
            .is_empty();

        if veredicto.destino == Destino::Bloqueado
            || (!registrado && veredicto.destino == Destino::Spam)
        {
            descartar_externo(
                tx,
                json!({
                    "motivo": if veredicto.destino == Destino::Bloqueado { "bloqueado" } else { "spam" },
                    "email": remitente,
                    "puntuacion": veredicto.puntuacion,
                    "regla_id": veredicto.regla_id,
                }),
            )
            .await?;
            return Ok(if veredicto.destino == Destino::Bloqueado {
                Recepcion::Descartado
            } else {
                Recepcion::Spam
            });
        }
        // Los clientes del portal no intervienen en el correo (RN-21): lo que escriben no abre
        // una solicitud de colaboración; se descarta y queda en la auditoría (QA-52).
        if !registrado && interfaz::es_cliente_del_portal(&mut tx, &remitente).await? {
            descartar_externo(
                tx,
                json!({ "motivo": "cliente_del_portal", "email": remitente }),
            )
            .await?;
            return Ok(Recepcion::Descartado);
        }
        // Un remitente automático (no-reply@…) no puede contestar: no abre solicitud.
        if !registrado && filtro::remitente_automatico(&remitente) {
            descartar_externo(
                tx,
                json!({ "motivo": "remitente_automatico", "email": remitente }),
            )
            .await?;
            return Ok(Recepcion::Descartado);
        }
        let traidos = adjuntos.map_or(0, |(a, _)| a.len());
        if !registrado {
            // Recibido con éxito: va a la cola de solicitudes (RF-98; hoja del cliente, bloque 4).
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Recepcion, "correo_mensaje").con_despues(json!({
                    "canal": "exterior",
                    "de": remitente,
                    "para": para,
                    "destino": "solicitud",
                })),
            )
            .await?;
            tx.commit().await?;
            let cuerpo = if traidos > 0 {
                con_aviso(
                    &cuerpo,
                    &format!(
                        "[Traía {traidos} adjunto(s). No se guardan mientras el remitente no sea un colaborador validado.]"
                    ),
                )
            } else {
                cuerpo
            };
            let solicitud = ServicioTerceros::new(self.pool.clone())
                .recibir_correo_de_no_registrado(&CorreoDeNoRegistrado {
                    nombre,
                    email: &remitente,
                    telefono: correo.telefono,
                    destinatario_usuario_id: destinatario.as_ref().map(|t| t.id),
                    destinatario_email: &para,
                    asunto: &asunto,
                    texto: &cuerpo,
                })
                .await?;
            self.copiar_a_responsables(
                &CopiaResponsables {
                    remitente: &remitente,
                    nombre,
                    para: &para,
                    asunto: &asunto,
                    cuerpo: &cuerpo,
                    solicitud: Some(solicitud),
                },
                cabeceras,
            )
            .await?;
            return Ok(Recepcion::Solicitud);
        }
        let (buzon, nombre_destino) = match (destinatario, departamento) {
            (Some(t), _) => (asegurar_buzon(&mut tx, &t, t.id).await?, Some(t.nombre)),
            (None, Some(b)) => {
                let nombre = match b.departamento_id {
                    Some(d) => departamento_de(&mut tx, d).await?.map(|(_, n)| n),
                    None => None,
                };
                (b, nombre)
            }
            (None, None) => {
                drop(tx);
                self.copiar_a_responsables(
                    &CopiaResponsables {
                        remitente: &remitente,
                        nombre,
                        para: &para,
                        asunto: &asunto,
                        cuerpo: &cuerpo,
                        solicitud: None,
                    },
                    cabeceras,
                )
                .await?;
                return Ok(Recepcion::SinDestinatario);
            }
        };
        if !activo(&buzon) {
            return Ok(Recepcion::SinDestinatario);
        }
        let carpeta = match veredicto.destino {
            Destino::Spam => Carpeta::Spam,
            Destino::Archivo => Carpeta::Archivo,
            _ => Carpeta::Entrada,
        };
        let message_id = match cabeceras
            .message_id
            .as_deref()
            .and_then(dominio::message_id)
        {
            Some(m) => m,
            None => nuevo_message_id()?,
        };
        if repo::existe_message_id(&mut tx, buzon.id, &message_id).await? {
            // Ya se recogió (por ejemplo, si el servidor POP3 no llegó a borrarlo).
            return Ok(Recepcion::Duplicado);
        }
        let hilo = repo::hilo_de_referencias(&mut tx, buzon.id, &cabeceras.referencias)
            .await?
            .unwrap_or_else(|| message_id.clone());
        // Qué adjuntos caben; los demás se avisan en el texto.
        let mut caben: Vec<&FicheroAdjunto<'_>> = Vec::new();
        let mut ocupado = 0u64;
        for a in adjuntos.map_or(&[][..], |(a, _)| a) {
            let tamano = a.contenido.len() as u64;
            if caben.len() < MAXIMO_ADJUNTOS && ocupado + tamano <= MAXIMO_ADJUNTOS_BYTES {
                ocupado += tamano;
                caben.push(a);
            }
        }
        let fuera = traidos - caben.len();
        let cuerpo = if fuera > 0 {
            con_aviso(
                &cuerpo,
                &format!(
                    "[Traía {fuera} adjunto(s) más que no se han guardado: un correo admite hasta {MAXIMO_ADJUNTOS} adjuntos y 25 MB en total.]"
                ),
            )
        } else {
            cuerpo
        };
        let copia = repo::crear_mensaje(
            &mut tx,
            &DatosMensaje {
                buzon_id: buzon.id,
                sentido: ENTRANTE,
                message_id: &message_id,
                hilo_id: &hilo,
                asunto: &asunto,
                cuerpo: &cuerpo,
                momento: Utc::now(),
                carpeta: carpeta.como_texto(),
                leido: veredicto.leido,
                puntuacion_spam: Some(veredicto.puntuacion),
                creado_por: None,
            },
        )
        .await?;
        repo::crear_participantes(
            &mut tx,
            copia,
            &[
                ("de", &remitente, Some(nombre)),
                ("para", &buzon.direccion, nombre_destino.as_deref()),
            ],
        )
        .await?;
        if let Some((_, almacen)) = adjuntos {
            for a in caben {
                let documento = docs::interfaz::guardar_documento(
                    &mut tx,
                    almacen,
                    &FicheroAjeno {
                        modulo: crate::CODIGO,
                        nombre: a.nombre,
                        // Un tipo que no se entiende se guarda como desconocido.
                        tipo_mime: a
                            .tipo_mime
                            .filter(|t| docs::dominio::tipo_mime(Some(t)).is_ok()),
                        contenido: a.contenido,
                        // Lo «sube» el titular del buzón; en uno de departamento, nadie.
                        subido_por: buzon.usuario_id,
                        departamento_id: buzon.departamento_id,
                    },
                )
                .await?;
                repo::crear_adjunto(&mut tx, copia, documento).await?;
            }
        }
        // Correo de fuera recibido con éxito (hoja del cliente, bloque 4), sin asunto ni texto.
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Recepcion, "correo_mensaje")
                .con_entidad_id(copia)
                .con_despues(json!({
                    "canal": "exterior",
                    "de": remitente,
                    "para": buzon.direccion,
                    "carpeta": carpeta.como_texto(),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(if carpeta == Carpeta::Spam {
            Recepcion::Spam
        } else {
            Recepcion::Entregado
        })
    }

    /// Deja una copia del correo de fuera en la bandeja de entrada de los rangos superiores:
    /// quien tiene `terceros.solicitudes_ver` (administración y jefes de departamento, PI-89) y
    /// los superadministradores. Pedido del usuario (13 dic 2026: «se redirige automáticamente a
    /// admins, superadmin o jefes»; 15 dic 2026: «los roles altos los reciban»).
    ///
    /// Se usa con el correo de un remitente no registrado (además de abrir la solicitud, RF-98)
    /// y con el de un colaborador que no va a ningún buzón. La copia lleva un aviso de por qué le
    /// llega; los adjuntos de un desconocido no se copian. **[PROPUESTA]** Incluye al
    /// superadministrador, que no recibe los avisos de grupo de `notif`. Devuelve cuántas copias
    /// ha dejado.
    async fn copiar_a_responsables(
        &self,
        copia: &CopiaResponsables<'_>,
        cabeceras: &Cabeceras,
    ) -> Resultado<u32> {
        let mut tx = self.pool.begin().await?;
        let mut ids =
            interfaz::usuarios_con_permiso(&mut tx, terceros::permiso::SOLICITUDES_VER, None)
                .await?;
        ids.extend(interfaz::superadministradores(&mut tx).await?);
        ids.sort_unstable();
        ids.dedup();

        let message_id = match cabeceras
            .message_id
            .as_deref()
            .and_then(dominio::message_id)
        {
            Some(m) => m,
            None => nuevo_message_id()?,
        };
        let (prefijo, aviso) = match copia.solicitud {
            Some(n) => (
                format!("[Solicitud nº {n}] "),
                format!(
                    "[Correo de fuera para {}. Quien escribe todavía no es colaborador: ha abierto la solicitud de colaboración nº {n}, que puedes aceptar o rechazar en Solicitudes (RF-98). Te llega porque te toca revisarla.]",
                    copia.para
                ),
            ),
            None => (
                "[Sin destinatario] ".to_string(),
                format!(
                    "[Correo de fuera para {}, que no es de ningún trabajador ni buzón de departamento. Te llega porque te toca revisarlo.]",
                    copia.para
                ),
            ),
        };
        let asunto: String = format!("{prefijo}{}", copia.asunto)
            .chars()
            .take(dominio::MAXIMO_ASUNTO)
            .collect();
        let cuerpo = con_aviso(copia.cuerpo, &aviso);

        let mut copias = 0;
        for id in ids {
            let Some(t) = interfaz::trabajador_por_id(&mut tx, id).await? else {
                continue;
            };
            let buzon = asegurar_buzon(&mut tx, &t, t.id).await?;
            if !activo(&buzon) || repo::existe_message_id(&mut tx, buzon.id, &message_id).await? {
                continue;
            }
            let hilo = repo::hilo_de_referencias(&mut tx, buzon.id, &cabeceras.referencias)
                .await?
                .unwrap_or_else(|| message_id.clone());
            let mensaje = repo::crear_mensaje(
                &mut tx,
                &DatosMensaje {
                    buzon_id: buzon.id,
                    sentido: ENTRANTE,
                    message_id: &message_id,
                    hilo_id: &hilo,
                    asunto: &asunto,
                    cuerpo: &cuerpo,
                    momento: Utc::now(),
                    carpeta: Carpeta::Entrada.como_texto(),
                    leido: false,
                    puntuacion_spam: None,
                    creado_por: None,
                },
            )
            .await?;
            repo::crear_participantes(
                &mut tx,
                mensaje,
                &[
                    ("de", copia.remitente, Some(copia.nombre)),
                    ("para", copia.para, None),
                ],
            )
            .await?;
            copias += 1;
        }
        tx.commit().await?;
        Ok(copias)
    }

    /// Cuántos correos hay en cada carpeta del buzón, y cuántos sin leer
    /// (permiso `correo.mi_buzon_usar`). Vienen todas las carpetas, también las vacías.
    pub async fn totales(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
    ) -> Resultado<Vec<TotalCarpeta>> {
        let mut conexion = self.pool.acquire().await?;
        let filas = match self.buzon_existente(&mut conexion, actor, buzon).await? {
            Some(buzon_id) => repo::totales_por_carpeta(&mut conexion, buzon_id).await?,
            None => Vec::new(),
        };
        Ok(Carpeta::TODAS
            .into_iter()
            .map(|c| {
                let (total, no_leidos) = filas
                    .iter()
                    .find(|f| f.0 == c.como_texto())
                    .map_or((0, 0), |f| (f.1, f.2));
                TotalCarpeta {
                    carpeta: c,
                    total,
                    no_leidos,
                }
            })
            .collect())
    }

    /// Lista una carpeta del buzón, del correo más reciente al más antiguo
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn listar_carpeta(
        &self,
        actor: &Sujeto,
        filtro: &FiltroCarpeta<'_>,
    ) -> Resultado<Pagina<Mensaje>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_MENSAJES)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = filtro.buscar.map(str::trim).filter(|t| !t.is_empty());
        if buscar.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "buscar",
                "admite hasta 100 caracteres",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let Some(buzon_id) = self
            .buzon_existente(&mut conexion, actor, filtro.buzon)
            .await?
        else {
            return Ok(Pagina {
                datos: Vec::new(),
                pagina: filtro.pagina,
                tam: filtro.tam,
                total: 0,
            });
        };
        let (filas, total) = repo::listar_mensajes(
            &mut conexion,
            &FiltroMensajes {
                orden,
                buzon_id,
                carpeta: filtro.carpeta.como_texto(),
                solo_no_leidos: filtro.solo_no_leidos,
                buscar,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: completar(&mut conexion, filas, false).await?,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Devuelve un correo del buzón, con su texto completo (permiso `correo.mi_buzon_usar`).
    ///
    /// Leerlo no lo marca como leído: eso se hace con [`Self::marcar`].
    pub async fn leer(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
    ) -> Resultado<Mensaje> {
        let mut conexion = self.pool.acquire().await?;
        let fila = match self.buzon_existente(&mut conexion, actor, buzon).await? {
            Some(buzon_id) => {
                repo::mensaje_de_buzon(&mut conexion, buzon_id, mensaje_id, false).await?
            }
            None => None,
        }
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        completar(&mut conexion, vec![fila], true)
            .await?
            .pop()
            .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))
    }

    /// Devuelve la conversación de un correo: todos los del buzón que comparten hilo, del más
    /// antiguo al más reciente y sin los de la papelera (permiso `correo.mi_buzon_usar`).
    pub async fn hilo(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
    ) -> Resultado<Vec<Mensaje>> {
        let mut conexion = self.pool.acquire().await?;
        let buzon_id = self
            .buzon_existente(&mut conexion, actor, buzon)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        let fila = repo::mensaje_de_buzon(&mut conexion, buzon_id, mensaje_id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        let clave = fila.hilo_id.unwrap_or(fila.message_id);
        let filas = repo::mensajes_de_hilo(&mut conexion, buzon_id, &clave).await?;
        completar(&mut conexion, filas, true).await
    }

    /// Marca un correo como leído o no leído, o como destacado o no
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn marcar(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
        leido: Option<bool>,
        destacado: Option<bool>,
    ) -> Resultado<()> {
        if leido.is_none() && destacado.is_none() {
            return Err(ErrorNucleo::validacion(
                "leido",
                "indica al menos un dato que cambiar",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let fila = match self.buzon_existente(&mut tx, actor, buzon).await? {
            Some(buzon_id) => repo::mensaje_de_buzon(&mut tx, buzon_id, mensaje_id, true).await?,
            None => None,
        }
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        repo::marcar_mensaje(&mut tx, fila.id, leido, destacado, actor.usuario_id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Envía un correo a la papelera (permiso `correo.mi_buzon_usar`). No lo borra (RNF-08).
    pub async fn enviar_a_papelera(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
    ) -> Resultado<()> {
        self.mover(actor, buzon, mensaje_id, true).await
    }

    /// Saca un correo de la papelera y lo devuelve a su carpeta
    /// (permiso `correo.mi_buzon_usar`).
    pub async fn restaurar(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
    ) -> Resultado<()> {
        self.mover(actor, buzon, mensaje_id, false).await
    }

    /// Mueve un correo entre la bandeja de entrada (o «enviados»), el archivo y el spam
    /// (permiso `correo.mi_buzon_usar`).
    ///
    /// - Lo recibido puede ir a `entrada`, `archivo` o `spam`; sacarlo del spam es «no es spam».
    /// - Lo enviado puede ir a `enviados` o `archivo`.
    /// - Los borradores y lo que está en la papelera no se mueven así: se envían, se descartan
    ///   a la papelera o se restauran.
    pub async fn mover_a_carpeta(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
        carpeta: Carpeta,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let fila = match self.buzon_existente(&mut tx, actor, buzon).await? {
            Some(buzon_id) => repo::mensaje_de_buzon(&mut tx, buzon_id, mensaje_id, true).await?,
            None => None,
        }
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        let actual = Carpeta::desde_texto(&fila.carpeta);
        if matches!(actual, Some(Carpeta::Borradores | Carpeta::Papelera)) {
            return Err(ErrorNucleo::Conflicto(
                "los borradores y la papelera no se mueven así".into(),
            ));
        }
        let admitidas: &[Carpeta] = if fila.sentido == SALIENTE {
            &[Carpeta::Enviados, Carpeta::Archivo]
        } else {
            &[Carpeta::Entrada, Carpeta::Archivo, Carpeta::Spam]
        };
        if !admitidas.contains(&carpeta) {
            return Err(ErrorNucleo::validacion(
                "carpeta",
                format!(
                    "este correo solo puede ir a {}",
                    admitidas
                        .iter()
                        .map(|c| c.como_texto())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
        if actual == Some(carpeta) {
            return Err(ErrorNucleo::Conflicto(format!(
                "el correo ya está en {}",
                carpeta.como_texto()
            )));
        }
        repo::mover_mensaje(&mut tx, fila.id, carpeta.como_texto(), actor.usuario_id).await?;
        tx.commit().await?;
        Ok(())
    }

    async fn mover(
        &self,
        actor: &Sujeto,
        buzon: Option<u64>,
        mensaje_id: u64,
        a_papelera: bool,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let fila = match self.buzon_existente(&mut tx, actor, buzon).await? {
            Some(buzon_id) => repo::mensaje_de_buzon(&mut tx, buzon_id, mensaje_id, true).await?,
            None => None,
        }
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        let en_papelera = fila.carpeta == Carpeta::Papelera.como_texto();
        if a_papelera == en_papelera {
            return Err(ErrorNucleo::Conflicto(if a_papelera {
                "el correo ya está en la papelera".into()
            } else {
                "el correo no está en la papelera".into()
            }));
        }
        // Al restaurar, vuelve a la carpeta de la que salió si se sabe y le corresponde por su
        // sentido (QA-51); si no, a entrada o enviados como antes.
        let anterior = if a_papelera {
            None
        } else {
            repo::carpeta_anterior(&mut tx, fila.id)
                .await?
                .as_deref()
                .and_then(Carpeta::desde_texto)
                .filter(|c| match c {
                    Carpeta::Archivo => true,
                    Carpeta::Enviados => fila.sentido == SALIENTE,
                    Carpeta::Entrada | Carpeta::Spam => fila.sentido != SALIENTE,
                    Carpeta::Borradores => es_borrador(&fila),
                    Carpeta::Papelera => false,
                })
        };
        let destino = if a_papelera {
            Carpeta::Papelera
        } else if let Some(c) = anterior {
            c
        } else if es_borrador(&fila) {
            Carpeta::Borradores
        } else if fila.sentido == SALIENTE {
            Carpeta::Enviados
        } else {
            Carpeta::Entrada
        };
        repo::mover_mensaje(&mut tx, fila.id, destino.como_texto(), actor.usuario_id).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Comprueba el permiso y devuelve el buzón con el que trabaja el actor (el suyo, si ya lo
    /// tiene, o el de departamento indicado), ver [`elegir_buzon`].
    pub(crate) async fn buzon_existente(
        &self,
        conexion: &mut sqlx::MySqlConnection,
        actor: &Sujeto,
        buzon: Option<u64>,
    ) -> Resultado<Option<u64>> {
        let matriz = interfaz::matriz_vigente(conexion).await?;
        Ok(elegir_buzon(conexion, &matriz, actor, buzon)
            .await?
            .map(|b| b.id))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn destinatarios_sin_repetir() {
        let para = vec![
            " Ana@Amason.example ".to_string(),
            "luis@amason.example".into(),
        ];
        let cc = vec![
            "ana@amason.example".to_string(),
            "eva@amason.example".into(),
        ];
        let lista = destinatarios(&para, &cc).expect("válidos");
        assert_eq!(
            lista,
            vec![
                ("para", "ana@amason.example".to_string()),
                ("para", "luis@amason.example".to_string()),
                ("cc", "eva@amason.example".to_string()),
            ]
        );
        assert!(destinatarios(&[], &cc).is_err());
        assert!(destinatarios(&["sin-arroba".to_string()], &[]).is_err());
    }

    #[test]
    fn identificadores_de_correo_distintos() {
        let a = nuevo_message_id().expect("generador");
        let b = nuevo_message_id().expect("generador");
        assert_ne!(a, b);
        assert!(a.starts_with('<') && a.ends_with("@amason>"));
    }
}
