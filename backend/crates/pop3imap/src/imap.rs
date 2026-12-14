//! Servidor IMAP (IMAP4rev1, RFC 3501), con IDLE, MOVE, SPECIAL-USE, ID, NAMESPACE, UNSELECT,
//! SASL-IR y STARTTLS.
//!
//! Carpetas fijas, las del buzón: `INBOX` (entrada), `Enviados`, `Borradores`, `Archivo`, `Spam`
//! y `Papelera`, con sus atributos de uso especial para que el programa de correo las reconozca.
//!
//! - `\Seen` y `\Flagged` son el «leído» y el «destacado» de la aplicación.
//! - Borrar (`\Deleted` y `EXPUNGE`, o `MOVE` a la papelera) manda a la papelera. En la papelera
//!   no se borra nada: se responde que no se puede (RNF-08).
//! - `MOVE` sigue las reglas de la aplicación: lo recibido va a entrada, archivo o spam; lo
//!   enviado, a enviados o archivo; de la papelera se sale a la carpeta de origen.
//! - No se crean, borran ni renombran carpetas, y `APPEND` y `COPY` no se admiten: un correo
//!   solo entra en el buzón por la aplicación o desde fuera, nunca duplicado. La única excepción
//!   es la copia en «Enviados» de lo que se acaba de enviar por el SMTP de amaSón: se contesta
//!   que ya está, sin guardarla otra vez.

use std::io;
use std::time::Duration;

use chrono::NaiveDate;
use correo::dominio::Carpeta;
use correo::formato::{self, Contenido, Parte, Rfc822};
use correo::mensajes::Mensaje;
use ident::permisos::Sujeto;

use crate::ServidorBuzones;
use crate::canal::{Canal, Lectura};
use crate::cuenta::{Cuenta, ESPERA_FALLO, Rechazo};
use crate::sintaxis::{self, Conjunto, MARCA_LITERAL, Valor, texto, texto_o_nil};

/// Tiempo sin órdenes tras el que se cierra la conexión (RFC 3501 pide al menos 30 minutos).
const INACTIVIDAD: Duration = Duration::from_secs(30 * 60);
/// Cada cuánto se miran los cambios del buzón durante IDLE.
const REVISION_IDLE: Duration = Duration::from_secs(20);
/// Tamaño máximo de un literal en una orden (las órdenes admitidas no necesitan más).
const LITERAL_MAXIMO: usize = 64 * 1024;
/// Tamaño máximo del correo de un `APPEND` a «Enviados» (como un correo, 30 MB).
const APPEND_MAXIMO: usize = 30 * 1024 * 1024;
/// Literales por orden.
const LITERALES_MAXIMOS: usize = 8;
/// Intentos de contraseña por conexión.
const INTENTOS: u32 = 3;

/// Carpetas del buzón con su nombre en IMAP y su atributo de uso especial (RFC 6154).
const CARPETAS: [(Carpeta, &str, &str); 6] = [
    (Carpeta::Entrada, "INBOX", ""),
    (Carpeta::Enviados, "Enviados", "\\Sent"),
    (Carpeta::Borradores, "Borradores", "\\Drafts"),
    (Carpeta::Archivo, "Archivo", "\\Archive"),
    (Carpeta::Spam, "Spam", "\\Junk"),
    (Carpeta::Papelera, "Papelera", "\\Trash"),
];

fn carpeta_por_nombre(nombre: &str) -> Option<Carpeta> {
    CARPETAS
        .iter()
        .find(|(_, n, _)| n.eq_ignore_ascii_case(nombre.trim_end_matches('/')))
        .map(|(c, _, _)| *c)
}

/// Carpeta de destino de un `APPEND`, a partir de lo que sigue a la orden (`"Enviados" ...`).
fn carpeta_de_append(resto: &[u8]) -> Option<Carpeta> {
    let texto = std::str::from_utf8(resto).ok()?.trim_start();
    let nombre = match texto.strip_prefix('"') {
        Some(t) => t.split('"').next()?,
        None => texto.split(' ').next()?,
    };
    carpeta_por_nombre(nombre)
}

fn nombre_de(carpeta: Carpeta) -> &'static str {
    CARPETAS
        .iter()
        .find(|(c, _, _)| *c == carpeta)
        .map_or("INBOX", |(_, n, _)| n)
}

/// Un correo de la carpeta abierta.
struct Correo {
    id: u64,
    uid: u32,
    leido: bool,
    destacado: bool,
    /// Marcado con `\Deleted` en esta sesión: irá a la papelera con `EXPUNGE`.
    borrar: bool,
    momento: chrono::DateTime<chrono::Utc>,
    /// Se lee de la BD la primera vez que hace falta.
    datos: Option<Box<(Mensaje, Rfc822)>>,
}

struct Seleccion {
    carpeta: Carpeta,
    solo_lectura: bool,
    validez: u32,
    siguiente_uid: u32,
    correos: Vec<Correo>,
}

impl Seleccion {
    fn banderas(&self, c: &Correo) -> String {
        let mut b = Vec::new();
        if c.leido {
            b.push("\\Seen");
        }
        if c.destacado {
            b.push("\\Flagged");
        }
        if c.borrar {
            b.push("\\Deleted");
        }
        if self.carpeta == Carpeta::Borradores {
            b.push("\\Draft");
        }
        format!("({})", b.join(" "))
    }

    /// Posiciones (desde 0) de los correos del conjunto, por número de secuencia o por UID.
    fn objetivos(&self, conjunto: &str, por_uid: bool) -> Option<Vec<usize>> {
        if por_uid {
            let mayor = self.correos.last().map_or(0, |c| c.uid);
            let c = Conjunto::leer(conjunto, mayor)?;
            Some(
                (0..self.correos.len())
                    .filter(|i| c.contiene(self.correos[*i].uid))
                    .collect(),
            )
        } else {
            let total = u32::try_from(self.correos.len()).ok()?;
            if total == 0 {
                return None;
            }
            let c = Conjunto::leer(conjunto, total)?;
            // Un número de secuencia que no existe es un error (RFC 3501, §9).
            if c.maximo() > total {
                return None;
            }
            Some(
                (0..self.correos.len())
                    .filter(|i| c.contiene(*i as u32 + 1))
                    .collect(),
            )
        }
    }
}

/// Estado de una conexión.
struct Sesion<'a> {
    servidor: &'a ServidorBuzones,
    cuenta: Option<Cuenta>,
    seleccion: Option<Seleccion>,
    fallos: u32,
    /// Último correo entero preparado (id y bytes), para no leer sus adjuntos dos veces.
    completo: Option<(u64, Vec<u8>)>,
}

/// Lo que se responde a una orden: líneas sin etiqueta y el final etiquetado.
#[derive(Default)]
struct Salida {
    datos: Vec<u8>,
}

impl Salida {
    fn linea(&mut self, texto: &str) {
        self.datos
            .extend_from_slice(sintaxis::ascii(texto).as_bytes());
        self.datos.extend_from_slice(b"\r\n");
    }
}

/// Orden leída: la línea, con [`MARCA_LITERAL`] en el sitio de cada literal, y los literales.
enum Orden {
    Lista(Vec<u8>, Vec<Vec<u8>>),
    /// `APPEND` con literal: se rechaza antes de recibir el correo.
    Rechazada(String),
    Cerrada,
}

fn capacidades(servidor: &ServidorBuzones, canal: &Canal, dentro: bool) -> String {
    let mut c = vec!["IMAP4rev1"];
    if !dentro {
        if servidor.tls.is_some() && !canal.cifrado {
            c.push("STARTTLS");
        }
        if canal.admite_clave() {
            c.extend(["AUTH=PLAIN", "SASL-IR"]);
        } else {
            c.push("LOGINDISABLED");
        }
    }
    c.extend([
        "ID",
        "IDLE",
        "MOVE",
        "NAMESPACE",
        "SPECIAL-USE",
        "UNSELECT",
        "ENABLE",
        "CHILDREN",
    ]);
    c.join(" ")
}

/// Con `dentro` (ya ha entrado) se admite el literal de un `APPEND` a «Enviados».
async fn leer_orden(canal: &mut Canal, dentro: bool) -> io::Result<Orden> {
    let mut linea = match canal.linea(INACTIVIDAD).await? {
        Lectura::Linea(l) => l,
        Lectura::Cerrada | Lectura::Espera => return Ok(Orden::Cerrada),
    };
    let mut literales = Vec::new();
    while let Some((n, sin_esperar, abre)) = sintaxis::literal_al_final(&linea) {
        let palabras: Vec<&[u8]> = linea.splitn(3, |b| *b == b' ').collect();
        let etiqueta =
            String::from_utf8_lossy(palabras.first().copied().unwrap_or(b"*")).into_owned();
        let es_append = palabras
            .get(1)
            .is_some_and(|o| o.eq_ignore_ascii_case(b"APPEND"));
        // Solo se recibe un correo con APPEND si es la copia en «Enviados» de lo que se acaba de
        // enviar por SMTP; lo demás se rechaza antes de recibirlo.
        let append_a_enviados = es_append
            && dentro
            && palabras
                .get(2)
                .and_then(|resto| carpeta_de_append(resto))
                .is_some_and(|c| c == Carpeta::Enviados);
        if es_append && !append_a_enviados && !sin_esperar {
            return Ok(Orden::Rechazada(etiqueta));
        }
        let maximo = if append_a_enviados {
            APPEND_MAXIMO
        } else {
            LITERAL_MAXIMO
        };
        if n > maximo || literales.len() >= LITERALES_MAXIMOS {
            canal.escribir(b"* BYE orden demasiado grande\r\n").await?;
            return Ok(Orden::Cerrada);
        }
        if !sin_esperar {
            canal.escribir(b"+ adelante\r\n").await?;
        }
        literales.push(canal.bytes(n, Duration::from_secs(60)).await?);
        linea.truncate(abre);
        linea.push(MARCA_LITERAL);
        match canal.linea(Duration::from_secs(60)).await? {
            Lectura::Linea(resto) => linea.extend_from_slice(&resto),
            Lectura::Cerrada | Lectura::Espera => return Ok(Orden::Cerrada),
        }
    }
    if linea.contains(&MARCA_LITERAL) && literales.is_empty() {
        // Un byte 0 de verdad en la orden.
        return Ok(Orden::Lista(Vec::from(&b"* BAD"[..]), Vec::new()));
    }
    Ok(Orden::Lista(linea, literales))
}

/// Atiende una conexión IMAP de principio a fin.
pub(crate) async fn atender(servidor: &ServidorBuzones, mut canal: Canal) -> io::Result<()> {
    let saludo = format!(
        "* OK [CAPABILITY {}] servidor IMAP de amaSón preparado\r\n",
        capacidades(servidor, &canal, false)
    );
    canal.escribir_texto(&saludo).await?;
    let mut sesion = Sesion {
        servidor,
        cuenta: None,
        seleccion: None,
        fallos: 0,
        completo: None,
    };
    let resultado = bucle(&mut sesion, &mut canal).await;
    if let Some(cuenta) = sesion.cuenta.take() {
        cuenta.salir().await;
    }
    resultado
}

async fn bucle(sesion: &mut Sesion<'_>, canal: &mut Canal) -> io::Result<()> {
    loop {
        let (linea, literales) = match leer_orden(canal, sesion.cuenta.is_some()).await? {
            Orden::Cerrada => return Ok(()),
            Orden::Rechazada(etiqueta) => {
                canal.escribir_texto(&format!(
                            "{etiqueta} NO [CANNOT] no se pueden añadir correos al buzón desde un programa de correo\r\n"
                        ),
                    )
                    .await?;
                continue;
            }
            Orden::Lista(l, lit) => (l, lit),
        };
        let Some(valores) = sintaxis::valores(&linea, &mut literales.into_iter()) else {
            canal.escribir(b"* BAD orden mal formada\r\n").await?;
            continue;
        };
        let (Some(Valor::Atomo(etiqueta)), Some(orden)) =
            (valores.first(), valores.get(1).and_then(Valor::atomo_mayus))
        else {
            canal
                .escribir(b"* BAD falta la etiqueta o la orden\r\n")
                .await?;
            continue;
        };
        let etiqueta = etiqueta.clone();
        if etiqueta == "*" || etiqueta == "+" {
            canal.escribir(b"* BAD etiqueta no valida\r\n").await?;
            continue;
        }
        let argumentos = &valores[2..];

        // Órdenes que cambian la conexión.
        match orden.as_str() {
            "LOGOUT" => {
                canal
                    .escribir_texto(&format!(
                        "* BYE hasta luego\r\n{etiqueta} OK LOGOUT completado\r\n"
                    ))
                    .await?;
                return Ok(());
            }
            "STARTTLS" => {
                match (&sesion.servidor.tls, canal.cifrado, sesion.cuenta.is_some()) {
                    (Some(tls), false, false) => {
                        canal
                            .escribir_texto(&format!("{etiqueta} OK empieza el cifrado\r\n"))
                            .await?;
                        let viejo = std::mem::replace(canal, canal_vacio());
                        *canal = viejo.cifrar(tls).await?;
                    }
                    _ => {
                        canal
                            .escribir_texto(&format!("{etiqueta} BAD STARTTLS no disponible\r\n"))
                            .await?;
                    }
                }
                continue;
            }
            "IDLE" if sesion.cuenta.is_some() => {
                if !idle(sesion, canal, &etiqueta).await? {
                    return Ok(());
                }
                continue;
            }
            "AUTHENTICATE" if sesion.cuenta.is_none() => {
                let salida = autenticar(sesion, canal, &etiqueta, argumentos).await?;
                canal.escribir(&salida.datos).await?;
                if sesion.fallos >= INTENTOS {
                    return Ok(());
                }
                continue;
            }
            _ => {}
        }

        let mut salida = Salida::default();
        let seguir = ejecutar(sesion, canal, &etiqueta, &orden, argumentos, &mut salida).await;
        canal.escribir(&salida.datos).await?;
        if !seguir || sesion.fallos >= INTENTOS {
            return Ok(());
        }
    }
}

/// Canal que solo ocupa el sitio mientras se cifra el de verdad.
fn canal_vacio() -> Canal {
    Canal::sin_conexion()
}

/// Comprueba la sesión y devuelve el trabajador. `None` si ha caducado (se responde BYE).
async fn actor_vigente(sesion: &Sesion<'_>, salida: &mut Salida) -> Option<Sujeto> {
    let cuenta = sesion.cuenta.as_ref()?;
    match cuenta.actor().await {
        Ok(a) => Some(a),
        Err(_) => {
            salida.linea("* BYE la sesión ha caducado: vuelve a entrar");
            None
        }
    }
}

async fn entrar(
    sesion: &mut Sesion<'_>,
    canal: &Canal,
    usuario: &str,
    clave: &str,
) -> Result<(), String> {
    match Cuenta::entrar(&sesion.servidor.pool, usuario, clave, &canal.ip, "imap").await {
        Ok(c) => {
            sesion.cuenta = Some(c);
            Ok(())
        }
        Err(Rechazo::Interno(e)) => {
            tracing::warn!(error = %e, "fallo al entrar por IMAP");
            Err("NO [UNAVAILABLE] inténtalo más tarde".into())
        }
        Err(r) => {
            tokio::time::sleep(ESPERA_FALLO).await;
            sesion.fallos += 1;
            Err(match r {
                Rechazo::SinPermiso => {
                    "NO [AUTHORIZATIONFAILED] tu cuenta no tiene permiso para usar el correo".into()
                }
                _ => "NO [AUTHENTICATIONFAILED] usuario o contraseña no válidos".into(),
            })
        }
    }
}

/// `AUTHENTICATE PLAIN` (RFC 4616), con la respuesta en la orden (SASL-IR) o pedida con `+`.
async fn autenticar(
    sesion: &mut Sesion<'_>,
    canal: &mut Canal,
    etiqueta: &str,
    argumentos: &[Valor],
) -> io::Result<Salida> {
    let mut salida = Salida::default();
    if !argumentos
        .first()
        .and_then(Valor::atomo_mayus)
        .is_some_and(|m| m == "PLAIN")
    {
        salida.linea(&format!("{etiqueta} NO [CANNOT] solo se admite PLAIN"));
        return Ok(salida);
    }
    if !canal.admite_clave() {
        salida.linea(&format!(
            "{etiqueta} NO [PRIVACYREQUIRED] cifra antes la conexión con STARTTLS"
        ));
        return Ok(salida);
    }
    let respuesta = match argumentos.get(1).and_then(Valor::texto) {
        Some(r) => r,
        None => {
            canal.escribir(b"+ \r\n").await?;
            match canal.linea(Duration::from_secs(60)).await? {
                Lectura::Linea(l) => String::from_utf8_lossy(&l).into_owned(),
                _ => return Ok(salida),
            }
        }
    };
    if respuesta.trim() == "*" {
        salida.linea(&format!("{etiqueta} BAD cancelado"));
        return Ok(salida);
    }
    let datos = if respuesta.trim() == "=" {
        Some(Vec::new())
    } else {
        sintaxis::de_base64(respuesta.trim())
    };
    let partes: Option<Vec<String>> = datos.map(|d| {
        d.split(|b| *b == 0)
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect()
    });
    let Some([_, usuario, clave]) = partes.as_deref() else {
        salida.linea(&format!("{etiqueta} BAD respuesta PLAIN no válida"));
        return Ok(salida);
    };
    match entrar(sesion, canal, usuario, clave).await {
        Ok(()) => salida.linea(&format!(
            "{etiqueta} OK [CAPABILITY {}] dentro",
            capacidades(sesion.servidor, canal, true)
        )),
        Err(e) => salida.linea(&format!("{etiqueta} {e}")),
    }
    Ok(salida)
}

/// Ejecuta una orden. Devuelve `false` si hay que cerrar la conexión.
async fn ejecutar(
    sesion: &mut Sesion<'_>,
    canal: &Canal,
    etiqueta: &str,
    orden: &str,
    argumentos: &[Valor],
    salida: &mut Salida,
) -> bool {
    let ok = |salida: &mut Salida, texto: &str| salida.linea(&format!("{etiqueta} OK {texto}"));
    let no = |salida: &mut Salida, texto: &str| salida.linea(&format!("{etiqueta} NO {texto}"));
    let mal = |salida: &mut Salida, texto: &str| salida.linea(&format!("{etiqueta} BAD {texto}"));

    // En cualquier estado.
    match orden {
        "CAPABILITY" => {
            salida.linea(&format!(
                "* CAPABILITY {}",
                capacidades(sesion.servidor, canal, sesion.cuenta.is_some())
            ));
            ok(salida, "CAPABILITY completado");
            return true;
        }
        "NOOP" | "CHECK" => {
            if sesion.cuenta.is_some() {
                let Some(actor) = actor_vigente(sesion, salida).await else {
                    return false;
                };
                sincronizar(sesion, &actor, salida).await;
            }
            ok(salida, &format!("{orden} completado"));
            return true;
        }
        "ID" => {
            salida.linea("* ID (\"name\" \"amaSon\" \"vendor\" \"amaSon\")");
            ok(salida, "ID completado");
            return true;
        }
        _ => {}
    }

    if sesion.cuenta.is_none() {
        match orden {
            "LOGIN" => {
                let (Some(usuario), Some(clave)) = (
                    argumentos.first().and_then(Valor::texto),
                    argumentos.get(1).and_then(Valor::texto),
                ) else {
                    mal(salida, "uso: LOGIN usuario contraseña");
                    return true;
                };
                if !canal.admite_clave() {
                    no(
                        salida,
                        "[PRIVACYREQUIRED] cifra antes la conexión con STARTTLS: la contraseña no puede ir en claro",
                    );
                    return true;
                }
                match entrar(sesion, canal, &usuario, &clave).await {
                    Ok(()) => ok(
                        salida,
                        &format!(
                            "[CAPABILITY {}] dentro",
                            capacidades(sesion.servidor, canal, true)
                        ),
                    ),
                    Err(e) => salida.linea(&format!("{etiqueta} {e}")),
                }
            }
            _ => mal(salida, "primero hay que entrar con LOGIN"),
        }
        return true;
    }

    let Some(actor) = actor_vigente(sesion, salida).await else {
        return false;
    };

    match orden {
        "SELECT" | "EXAMINE" => {
            let Some(nombre) = argumentos.first().and_then(Valor::texto) else {
                mal(salida, "falta la carpeta");
                return true;
            };
            sesion.seleccion = None;
            sesion.completo = None;
            let Some(carpeta) = carpeta_por_nombre(&nombre) else {
                no(salida, "[NONEXISTENT] no existe esa carpeta");
                return true;
            };
            let Some(cuenta) = &sesion.cuenta else {
                return false;
            };
            let remota = match cuenta.correo.carpeta_remota(&actor, carpeta).await {
                Ok(r) => r,
                Err(e) => {
                    tracing::warn!(error = %e, "no se pudo abrir la carpeta por IMAP");
                    no(salida, "[UNAVAILABLE] no se puede abrir la carpeta");
                    return true;
                }
            };
            let seleccion = Seleccion {
                carpeta,
                solo_lectura: orden == "EXAMINE",
                validez: remota.validez,
                siguiente_uid: remota.siguiente_uid,
                correos: remota
                    .correos
                    .into_iter()
                    .map(|f| Correo {
                        id: f.id,
                        uid: f.uid_imap,
                        leido: f.leido,
                        destacado: f.destacado,
                        borrar: false,
                        momento: f.momento,
                        datos: None,
                    })
                    .collect(),
            };
            salida.linea("* FLAGS (\\Answered \\Flagged \\Deleted \\Seen \\Draft)");
            salida.linea("* OK [PERMANENTFLAGS (\\Seen \\Flagged \\Deleted)] se guardan");
            salida.linea(&format!("* {} EXISTS", seleccion.correos.len()));
            salida.linea("* 0 RECENT");
            if let Some(i) = seleccion.correos.iter().position(|c| !c.leido) {
                salida.linea(&format!("* OK [UNSEEN {}] primero sin leer", i + 1));
            }
            salida.linea(&format!(
                "* OK [UIDVALIDITY {}] UID válidos",
                seleccion.validez
            ));
            salida.linea(&format!(
                "* OK [UIDNEXT {}] siguiente UID",
                seleccion.siguiente_uid
            ));
            let modo = if seleccion.solo_lectura {
                "READ-ONLY"
            } else {
                "READ-WRITE"
            };
            sesion.seleccion = Some(seleccion);
            ok(salida, &format!("[{modo}] {orden} completado"));
        }
        "CREATE" | "DELETE" | "RENAME" => {
            no(salida, "[CANNOT] las carpetas del buzón son fijas");
        }
        "SUBSCRIBE" | "UNSUBSCRIBE" => ok(salida, &format!("{orden} completado")),
        "LIST" | "LSUB" => {
            // LIST extendido (RFC 5258): se ignoran las opciones de selección y de respuesta.
            let mut resto: Vec<&Valor> = argumentos.iter().collect();
            if matches!(resto.first(), Some(Valor::Lista(_))) {
                resto.remove(0);
            }
            let (Some(_referencia), Some(patron)) = (
                resto.first().and_then(|v| v.texto()),
                resto.get(1).and_then(|v| v.texto()),
            ) else {
                mal(salida, "uso: LIST referencia patrón");
                return true;
            };
            if patron.is_empty() {
                salida.linea(&format!("* {orden} (\\Noselect) \"/\" \"\""));
            } else {
                for (_, nombre, atributo) in CARPETAS {
                    if sintaxis::encaja(&patron, nombre) {
                        let atributos = if atributo.is_empty() {
                            "\\HasNoChildren".to_string()
                        } else {
                            format!("\\HasNoChildren {atributo}")
                        };
                        salida.linea(&format!("* {orden} ({atributos}) \"/\" {}", texto(nombre)));
                    }
                }
            }
            ok(salida, &format!("{orden} completado"));
        }
        "STATUS" => {
            let (Some(nombre), Some(Valor::Lista(datos))) =
                (argumentos.first().and_then(Valor::texto), argumentos.get(1))
            else {
                mal(salida, "uso: STATUS carpeta (datos)");
                return true;
            };
            let Some(carpeta) = carpeta_por_nombre(&nombre) else {
                no(salida, "[NONEXISTENT] no existe esa carpeta");
                return true;
            };
            let Some(cuenta) = &sesion.cuenta else {
                return false;
            };
            let Ok(remota) = cuenta.correo.carpeta_remota(&actor, carpeta).await else {
                no(salida, "[UNAVAILABLE] no se puede leer la carpeta");
                return true;
            };
            let mut partes = Vec::new();
            for d in datos.iter().filter_map(Valor::atomo_mayus) {
                let valor = match d.as_str() {
                    "MESSAGES" => remota.correos.len() as u64,
                    "UNSEEN" => remota.correos.iter().filter(|c| !c.leido).count() as u64,
                    "RECENT" => 0,
                    "UIDNEXT" => u64::from(remota.siguiente_uid),
                    "UIDVALIDITY" => u64::from(remota.validez),
                    _ => continue,
                };
                partes.push(format!("{d} {valor}"));
            }
            salida.linea(&format!(
                "* STATUS {} ({})",
                texto(nombre_de(carpeta)),
                partes.join(" ")
            ));
            ok(salida, "STATUS completado");
        }
        "NAMESPACE" => {
            salida.linea("* NAMESPACE ((\"\" \"/\")) NIL NIL");
            ok(salida, "NAMESPACE completado");
        }
        "ENABLE" => {
            salida.linea("* ENABLED");
            ok(salida, "ENABLE completado");
        }
        "APPEND" => {
            let carpeta = argumentos
                .first()
                .and_then(Valor::texto)
                .and_then(|n| carpeta_por_nombre(&n));
            let correo = match argumentos.last() {
                Some(Valor::Texto(t)) if argumentos.len() >= 2 => Some(t),
                _ => None,
            };
            let mid = correo
                .and_then(|c| sintaxis::cabecera(c, "Message-ID"))
                .and_then(|m| correo::dominio::message_id(&m));
            let Some(actor) = actor_vigente(sesion, salida).await else {
                return false;
            };
            match (carpeta, mid) {
                (Some(Carpeta::Enviados), Some(m))
                    if sesion.servidor.fue_enviado(actor.usuario_id, &m) =>
                {
                    // amaSón ya guardó la copia al enviarlo: no se duplica.
                    ok(
                        salida,
                        "APPEND completado: amaSón ya tiene la copia en Enviados",
                    );
                }
                _ => no(
                    salida,
                    "[CANNOT] no se pueden añadir correos al buzón desde un programa de correo",
                ),
            }
        }
        _ if sesion.seleccion.is_none() => {
            if matches!(
                orden,
                "CLOSE"
                    | "UNSELECT"
                    | "EXPUNGE"
                    | "SEARCH"
                    | "FETCH"
                    | "STORE"
                    | "COPY"
                    | "MOVE"
                    | "UID"
            ) {
                mal(salida, "primero hay que abrir una carpeta con SELECT");
            } else {
                mal(salida, "orden desconocida");
            }
        }
        "UNSELECT" => {
            sesion.seleccion = None;
            sesion.completo = None;
            ok(salida, "UNSELECT completado");
        }
        "CLOSE" => {
            let mut descartada = Salida::default();
            if let Err(e) = expunge(sesion, &actor, &mut descartada).await {
                tracing::debug!(%e, "CLOSE sin vaciar del todo");
            }
            sesion.seleccion = None;
            sesion.completo = None;
            ok(salida, "CLOSE completado");
        }
        "EXPUNGE" => match expunge(sesion, &actor, salida).await {
            Ok(()) => ok(salida, "EXPUNGE completado"),
            Err(e) => no(salida, &e),
        },
        "COPY" => no(salida, "[CANNOT] un correo no se duplica: usa mover (MOVE)"),
        "UID" => {
            let Some(sub) = argumentos.first().and_then(Valor::atomo_mayus) else {
                mal(salida, "falta la orden tras UID");
                return true;
            };
            por_mensajes(
                sesion,
                &actor,
                etiqueta,
                &sub,
                &argumentos[1..],
                true,
                salida,
            )
            .await;
        }
        "SEARCH" | "FETCH" | "STORE" | "MOVE" => {
            por_mensajes(sesion, &actor, etiqueta, orden, argumentos, false, salida).await;
        }
        _ => mal(salida, "orden desconocida"),
    }
    true
}

/// `FETCH`, `STORE`, `SEARCH` y `MOVE`, por número de secuencia o con `UID` delante.
async fn por_mensajes(
    sesion: &mut Sesion<'_>,
    actor: &Sujeto,
    etiqueta: &str,
    orden: &str,
    argumentos: &[Valor],
    por_uid: bool,
    salida: &mut Salida,
) {
    let prefijo = if por_uid { "UID " } else { "" };
    let resultado = match orden {
        "FETCH" => fetch(sesion, actor, argumentos, por_uid, salida).await,
        "STORE" => store(sesion, actor, argumentos, por_uid, salida).await,
        "SEARCH" => search(sesion, actor, argumentos, por_uid, salida).await,
        "MOVE" => mover(sesion, actor, argumentos, por_uid, salida).await,
        "COPY" => Err(Fallo::No(
            "[CANNOT] un correo no se duplica: usa mover (MOVE)".into(),
        )),
        "EXPUNGE" => Err(Fallo::Mal("UID EXPUNGE no se admite: usa EXPUNGE".into())),
        _ => Err(Fallo::Mal("orden desconocida".into())),
    };
    match resultado {
        Ok(()) => salida.linea(&format!("{etiqueta} OK {prefijo}{orden} completado")),
        Err(Fallo::No(t)) => salida.linea(&format!("{etiqueta} NO {t}")),
        Err(Fallo::Mal(t)) => salida.linea(&format!("{etiqueta} BAD {t}")),
    }
}

enum Fallo {
    No(String),
    Mal(String),
}

/// Lee de la BD los correos de esas posiciones que aún no se habían leído.
async fn cargar(
    sesion: &mut Sesion<'_>,
    actor: &Sujeto,
    posiciones: &[usize],
) -> Result<(), Fallo> {
    let (Some(cuenta), Some(sel)) = (&sesion.cuenta, &mut sesion.seleccion) else {
        return Ok(());
    };
    let faltan: Vec<u64> = posiciones
        .iter()
        .filter(|i| sel.correos[**i].datos.is_none())
        .map(|i| sel.correos[*i].id)
        .collect();
    if faltan.is_empty() {
        return Ok(());
    }
    let mensajes = cuenta
        .correo
        .correos_remotos(actor, &faltan)
        .await
        .map_err(|_| Fallo::No("[UNAVAILABLE] no se pueden leer los correos".into()))?;
    for m in mensajes {
        if let Some(c) = sel.correos.iter_mut().find(|c| c.id == m.id) {
            let rfc = formato::rfc822(&m);
            c.datos = Some(Box::new((m, rfc)));
        }
    }
    Ok(())
}

/// Qué se pide de un correo en `FETCH`.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Dato {
    Uid,
    Banderas,
    Fecha,
    Tamano,
    Sobre,
    Estructura {
        extendida: bool,
    },
    Seccion {
        /// Nombre con el que se responde (`BODY[HEADER]`, `RFC822`…), sin el `<inicio>`.
        nombre: String,
        seccion: Seccion,
        parcial: Option<(usize, usize)>,
        /// Leerlo lo marca como leído (`BODY[]` sin `.PEEK`, `RFC822`, `RFC822.TEXT`).
        marca_leido: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Seccion {
    Todo,
    Cabecera,
    Campos { campos: Vec<String>, excluir: bool },
    Texto,
    Parte { numeros: Vec<usize>, mime: bool },
}

fn leer_seccion(texto: &str) -> Option<Seccion> {
    let mayus = texto.to_ascii_uppercase();
    if mayus.is_empty() {
        return Some(Seccion::Todo);
    }
    if mayus == "HEADER" {
        return Some(Seccion::Cabecera);
    }
    if mayus == "TEXT" {
        return Some(Seccion::Texto);
    }
    for (prefijo, excluir) in [("HEADER.FIELDS.NOT", true), ("HEADER.FIELDS", false)] {
        if let Some(resto) = mayus.strip_prefix(prefijo) {
            let lista = resto.trim().strip_prefix('(')?.strip_suffix(')')?;
            return Some(Seccion::Campos {
                campos: lista
                    .split_whitespace()
                    .map(|c| c.trim_matches('"').to_string())
                    .collect(),
                excluir,
            });
        }
    }
    let (numeros, mime) = match mayus.strip_suffix(".MIME") {
        Some(n) => (n, true),
        None => (mayus.as_str(), false),
    };
    let numeros: Option<Vec<usize>> = numeros
        .split('.')
        .map(|n| n.parse().ok().filter(|n| *n > 0))
        .collect();
    Some(Seccion::Parte {
        numeros: numeros?,
        mime,
    })
}

fn leer_dato(atomo: &str, datos: &mut Vec<Dato>) -> Option<()> {
    let mayus = atomo.to_ascii_uppercase();
    match mayus.as_str() {
        "UID" => datos.push(Dato::Uid),
        "FLAGS" => datos.push(Dato::Banderas),
        "INTERNALDATE" => datos.push(Dato::Fecha),
        "RFC822.SIZE" => datos.push(Dato::Tamano),
        "ENVELOPE" => datos.push(Dato::Sobre),
        "BODYSTRUCTURE" => datos.push(Dato::Estructura { extendida: true }),
        "BODY" => datos.push(Dato::Estructura { extendida: false }),
        "ALL" | "FAST" | "FULL" => {
            datos.extend([Dato::Banderas, Dato::Fecha, Dato::Tamano]);
            if mayus != "FAST" {
                datos.push(Dato::Sobre);
            }
            if mayus == "FULL" {
                datos.push(Dato::Estructura { extendida: false });
            }
        }
        "RFC822" | "RFC822.HEADER" | "RFC822.TEXT" => datos.push(Dato::Seccion {
            nombre: mayus.clone(),
            seccion: match mayus.as_str() {
                "RFC822" => Seccion::Todo,
                "RFC822.HEADER" => Seccion::Cabecera,
                _ => Seccion::Texto,
            },
            parcial: None,
            marca_leido: mayus != "RFC822.HEADER",
        }),
        _ => {
            let (peek, resto) = if let Some(r) = mayus.strip_prefix("BODY.PEEK[") {
                (true, r)
            } else {
                (false, mayus.strip_prefix("BODY[")?)
            };
            let cierre = resto.rfind(']')?;
            let seccion_texto = &resto[..cierre];
            let tras = &resto[cierre + 1..];
            let parcial = if tras.is_empty() {
                None
            } else {
                let dentro = tras.strip_prefix('<')?.strip_suffix('>')?;
                let (a, b) = dentro.split_once('.')?;
                Some((a.parse().ok()?, b.parse().ok()?))
            };
            datos.push(Dato::Seccion {
                nombre: format!("BODY[{seccion_texto}]"),
                seccion: leer_seccion(seccion_texto)?,
                parcial,
                marca_leido: !peek,
            });
        }
    }
    Some(())
}

/// Campos de la cabecera, con sus líneas de continuación.
fn campos_de_cabecera(cabecera: &[u8], campos: &[String], excluir: bool) -> Vec<u8> {
    let texto = String::from_utf8_lossy(cabecera);
    let mut salida = String::new();
    let mut incluir = false;
    for linea in texto.split_inclusive("\r\n") {
        if linea == "\r\n" {
            break;
        }
        if !linea.starts_with([' ', '\t']) {
            let nombre = linea.split(':').next().unwrap_or("").trim();
            let esta = campos.iter().any(|c| c.eq_ignore_ascii_case(nombre));
            incluir = esta != excluir;
        }
        if incluir {
            salida.push_str(linea);
        }
    }
    salida.push_str("\r\n");
    salida.into_bytes()
}

fn direcciones(lista: &[(Option<String>, String)]) -> String {
    if lista.is_empty() {
        return "NIL".into();
    }
    let partes: Vec<String> = lista
        .iter()
        .map(|(nombre, correo)| {
            let (buzon, dominio) = correo.split_once('@').unwrap_or((correo, ""));
            format!(
                "({} NIL {} {})",
                texto_o_nil(
                    nombre
                        .as_deref()
                        .map(formato::palabra_codificada)
                        .as_deref()
                ),
                texto(buzon),
                texto(dominio)
            )
        })
        .collect();
    format!("({})", partes.join(""))
}

fn sobre(r: &Rfc822) -> String {
    let de = direcciones(&r.de);
    format!(
        "({} {} {de} {de} {de} {} {} NIL {} {})",
        texto(&r.fecha),
        texto(&r.asunto),
        direcciones(&r.para),
        direcciones(&r.cc),
        texto_o_nil(r.responde_a.as_deref()),
        texto(&r.message_id)
    )
}

fn parametros(p: &[(String, String)]) -> String {
    if p.is_empty() {
        return "NIL".into();
    }
    let partes: Vec<String> = p
        .iter()
        .map(|(k, v)| format!("{} {}", texto(k), texto(v)))
        .collect();
    format!("({})", partes.join(" "))
}

fn estructura_parte(p: &Parte, extendida: bool) -> String {
    let mut s = format!(
        "({} {} {} NIL NIL {} {}",
        texto(&p.tipo),
        texto(&p.subtipo),
        parametros(&p.parametros),
        texto(p.codificacion),
        p.contenido.tamano()
    );
    if p.tipo == "TEXT" {
        s.push_str(&format!(" {}", p.lineas));
    }
    if extendida {
        match &p.fichero {
            Some(f) => s.push_str(&format!(
                " NIL (\"ATTACHMENT\" (\"FILENAME\" {})) NIL",
                texto(f)
            )),
            None => s.push_str(" NIL NIL NIL"),
        }
    }
    s.push(')');
    s
}

fn estructura(r: &Rfc822, extendida: bool) -> String {
    match &r.separador {
        None => r
            .partes
            .first()
            .map_or_else(String::new, |p| estructura_parte(p, extendida)),
        Some(sep) => {
            let mut s = String::from("(");
            for p in &r.partes {
                s.push_str(&estructura_parte(p, extendida));
            }
            s.push_str(" \"MIXED\"");
            if extendida {
                s.push_str(&format!(" (\"BOUNDARY\" {}) NIL NIL", texto(sep)));
            }
            s.push(')');
            s
        }
    }
}

/// El correo entero de la posición `i`, con sus adjuntos (se guarda el último).
async fn completo(sesion: &mut Sesion<'_>, actor: &Sujeto, i: usize) -> Result<Vec<u8>, Fallo> {
    let (Some(cuenta), Some(sel)) = (&sesion.cuenta, &sesion.seleccion) else {
        return Err(Fallo::No("sin carpeta".into()));
    };
    let c = &sel.correos[i];
    if let Some((id, bytes)) = &sesion.completo
        && *id == c.id
    {
        return Ok(bytes.clone());
    }
    let Some(datos) = &c.datos else {
        return Err(Fallo::No("[UNAVAILABLE] correo sin leer".into()));
    };
    let rfc = &datos.1;
    let adjuntos = if rfc.necesita_adjuntos() {
        cuenta
            .correo
            .adjuntos_remotos(actor, c.id, &rfc.documentos(), &sesion.servidor.almacen)
            .await
            .map_err(|_| Fallo::No("[UNAVAILABLE] no se pueden leer los adjuntos".into()))?
    } else {
        Vec::new()
    };
    let bytes = rfc.bytes(&adjuntos);
    sesion.completo = Some((c.id, bytes.clone()));
    Ok(bytes)
}

/// Contenido de una sección de un correo.
async fn seccion(
    sesion: &mut Sesion<'_>,
    actor: &Sujeto,
    i: usize,
    s: &Seccion,
) -> Result<Vec<u8>, Fallo> {
    let rfc = match sesion
        .seleccion
        .as_ref()
        .and_then(|sel| sel.correos[i].datos.as_ref())
    {
        Some(d) => d.1.clone(),
        None => return Err(Fallo::No("[UNAVAILABLE] correo sin leer".into())),
    };
    match s {
        Seccion::Todo => completo(sesion, actor, i).await,
        Seccion::Cabecera => Ok(rfc.cabecera.clone()),
        Seccion::Campos { campos, excluir } => {
            Ok(campos_de_cabecera(&rfc.cabecera, campos, *excluir))
        }
        Seccion::Texto => {
            if rfc.necesita_adjuntos() {
                let todo = completo(sesion, actor, i).await?;
                Ok(todo[rfc.cabecera.len().min(todo.len())..].to_vec())
            } else {
                Ok(rfc.cuerpo(&[]))
            }
        }
        Seccion::Parte { numeros, mime } => {
            let [n] = numeros.as_slice() else {
                return Ok(Vec::new());
            };
            if rfc.separador.is_none() {
                return Ok(match (*n, *mime) {
                    (1, false) => rfc.cuerpo(&[]),
                    _ => Vec::new(),
                });
            }
            let Some(parte) = rfc.partes.get(n - 1) else {
                return Ok(Vec::new());
            };
            if *mime {
                return Ok(parte.cabecera.clone());
            }
            match &parte.contenido {
                Contenido::Bytes(b) => Ok(b.clone()),
                Contenido::Adjunto { documento_id, .. } => {
                    let (Some(cuenta), Some(sel)) = (&sesion.cuenta, &sesion.seleccion) else {
                        return Ok(Vec::new());
                    };
                    let contenido = cuenta
                        .correo
                        .adjuntos_remotos(
                            actor,
                            sel.correos[i].id,
                            &[*documento_id],
                            &sesion.servidor.almacen,
                        )
                        .await
                        .map_err(|_| {
                            Fallo::No("[UNAVAILABLE] no se puede leer el adjunto".into())
                        })?;
                    Ok(contenido
                        .first()
                        .map(|d| formato::base64_en_lineas(d))
                        .unwrap_or_default())
                }
            }
        }
    }
}

async fn fetch(
    sesion: &mut Sesion<'_>,
    actor: &Sujeto,
    argumentos: &[Valor],
    por_uid: bool,
    salida: &mut Salida,
) -> Result<(), Fallo> {
    let (Some(conjunto), Some(pedido)) =
        (argumentos.first().and_then(Valor::texto), argumentos.get(1))
    else {
        return Err(Fallo::Mal("uso: FETCH conjunto datos".into()));
    };
    let mut datos = Vec::new();
    let atomos: Vec<String> = match pedido {
        Valor::Lista(l) => l.iter().filter_map(Valor::texto).collect(),
        otro => otro.texto().into_iter().collect(),
    };
    for a in &atomos {
        leer_dato(a, &mut datos).ok_or_else(|| Fallo::Mal(format!("dato desconocido: {a}")))?;
    }
    if por_uid && !datos.contains(&Dato::Uid) {
        datos.insert(0, Dato::Uid);
    }
    let posiciones = sesion
        .seleccion
        .as_ref()
        .and_then(|s| s.objetivos(&conjunto, por_uid))
        .ok_or_else(|| Fallo::Mal("conjunto de correos no válido".into()))?;
    let necesita_datos = datos
        .iter()
        .any(|d| !matches!(d, Dato::Uid | Dato::Banderas | Dato::Fecha));
    if necesita_datos {
        cargar(sesion, actor, &posiciones).await?;
    }
    let solo_lectura = sesion.seleccion.as_ref().is_some_and(|s| s.solo_lectura);
    for i in posiciones {
        let mut partes: Vec<Vec<u8>> = Vec::new();
        let mut marcar = false;
        for d in &datos {
            let Some(sel) = &sesion.seleccion else { break };
            let c = &sel.correos[i];
            let rfc = c.datos.as_ref().map(|d| &d.1);
            match d {
                Dato::Uid => partes.push(format!("UID {}", c.uid).into_bytes()),
                Dato::Banderas => {}
                Dato::Fecha => partes.push(
                    format!("INTERNALDATE {}", texto(&formato::fecha_imap(c.momento))).into_bytes(),
                ),
                Dato::Tamano => partes
                    .push(format!("RFC822.SIZE {}", rfc.map_or(0, Rfc822::tamano)).into_bytes()),
                Dato::Sobre => partes.push(
                    format!("ENVELOPE {}", rfc.map_or_else(|| "NIL".into(), sobre)).into_bytes(),
                ),
                Dato::Estructura { extendida } => partes.push(
                    format!(
                        "{} {}",
                        if *extendida { "BODYSTRUCTURE" } else { "BODY" },
                        rfc.map_or_else(String::new, |r| estructura(r, *extendida))
                    )
                    .into_bytes(),
                ),
                Dato::Seccion {
                    nombre,
                    seccion: s,
                    parcial,
                    marca_leido,
                } => {
                    let marca = *marca_leido && !c.leido && !solo_lectura;
                    let mut contenido = seccion(sesion, actor, i, s).await?;
                    let mut nombre = nombre.clone();
                    if let Some((inicio, largo)) = parcial {
                        let desde = (*inicio).min(contenido.len());
                        let hasta = desde.saturating_add(*largo).min(contenido.len());
                        contenido = contenido[desde..hasta].to_vec();
                        nombre.push_str(&format!("<{inicio}>"));
                    }
                    let mut parte = format!("{nombre} {{{}}}\r\n", contenido.len()).into_bytes();
                    parte.extend_from_slice(&contenido);
                    partes.push(parte);
                    marcar |= marca;
                }
            }
        }
        if marcar {
            let Some(cuenta) = &sesion.cuenta else { break };
            let id = sesion.seleccion.as_ref().map_or(0, |s| s.correos[i].id);
            if cuenta
                .correo
                .marcar(actor, None, id, Some(true), None)
                .await
                .is_ok()
                && let Some(sel) = &mut sesion.seleccion
            {
                sel.correos[i].leido = true;
            }
        }
        let Some(sel) = &sesion.seleccion else { break };
        if datos.contains(&Dato::Banderas) || marcar {
            partes.push(format!("FLAGS {}", sel.banderas(&sel.correos[i])).into_bytes());
        }
        salida
            .datos
            .extend_from_slice(format!("* {} FETCH (", i + 1).as_bytes());
        for (n, p) in partes.iter().enumerate() {
            if n > 0 {
                salida.datos.push(b' ');
            }
            salida.datos.extend_from_slice(p);
        }
        salida.datos.extend_from_slice(b")\r\n");
    }
    Ok(())
}

async fn store(
    sesion: &mut Sesion<'_>,
    actor: &Sujeto,
    argumentos: &[Valor],
    por_uid: bool,
    salida: &mut Salida,
) -> Result<(), Fallo> {
    let (Some(conjunto), Some(que), Some(banderas)) = (
        argumentos.first().and_then(Valor::texto),
        argumentos.get(1).and_then(Valor::atomo_mayus),
        argumentos.get(2),
    ) else {
        return Err(Fallo::Mal("uso: STORE conjunto FLAGS (banderas)".into()));
    };
    if sesion.seleccion.as_ref().is_some_and(|s| s.solo_lectura) {
        return Err(Fallo::No(
            "[READ-ONLY] la carpeta está abierta solo para leer".into(),
        ));
    }
    let (modo, silencio) = match que.strip_suffix(".SILENT") {
        Some(m) => (m.to_string(), true),
        None => (que.clone(), false),
    };
    if !matches!(modo.as_str(), "FLAGS" | "+FLAGS" | "-FLAGS") {
        return Err(Fallo::Mal("se espera FLAGS, +FLAGS o -FLAGS".into()));
    }
    let lista: Vec<String> = match banderas {
        Valor::Lista(l) => l.iter().filter_map(Valor::atomo_mayus).collect(),
        otro => otro.atomo_mayus().into_iter().collect(),
    };
    let tiene = |b: &str| lista.iter().any(|x| x == b);
    let posiciones = sesion
        .seleccion
        .as_ref()
        .and_then(|s| s.objetivos(&conjunto, por_uid))
        .ok_or_else(|| Fallo::Mal("conjunto de correos no válido".into()))?;
    let Some(cuenta) = &sesion.cuenta else {
        return Ok(());
    };
    let Some(sel) = &mut sesion.seleccion else {
        return Ok(());
    };
    let mut fallidos = 0;
    for i in posiciones {
        let c = &sel.correos[i];
        let nuevo = |actual: bool, bandera: &str| match modo.as_str() {
            "FLAGS" => tiene(bandera),
            "+FLAGS" => actual || tiene(bandera),
            _ => actual && !tiene(bandera),
        };
        let leido = nuevo(c.leido, "\\SEEN");
        let destacado = nuevo(c.destacado, "\\FLAGGED");
        let borrar = nuevo(c.borrar, "\\DELETED");
        let cambia_leido = (leido != c.leido).then_some(leido);
        let cambia_destacado = (destacado != c.destacado).then_some(destacado);
        let id = c.id;
        if (cambia_leido.is_some() || cambia_destacado.is_some())
            && cuenta
                .correo
                .marcar(actor, None, id, cambia_leido, cambia_destacado)
                .await
                .is_err()
        {
            fallidos += 1;
            continue;
        }
        let c = &mut sel.correos[i];
        c.leido = leido;
        c.destacado = destacado;
        c.borrar = borrar;
        if !silencio {
            let uid = if por_uid {
                format!(" UID {}", c.uid)
            } else {
                String::new()
            };
            let banderas = sel.banderas(&sel.correos[i]);
            salida.linea(&format!("* {} FETCH (FLAGS {banderas}{uid})", i + 1));
        }
    }
    if fallidos > 0 {
        return Err(Fallo::No(format!(
            "{fallidos} correos no se han podido marcar"
        )));
    }
    Ok(())
}

/// Manda a la papelera lo marcado con `\Deleted` y avisa con `EXPUNGE`.
async fn expunge(
    sesion: &mut Sesion<'_>,
    actor: &Sujeto,
    salida: &mut Salida,
) -> Result<(), String> {
    let (Some(cuenta), Some(sel)) = (&sesion.cuenta, &mut sesion.seleccion) else {
        return Ok(());
    };
    if sel.solo_lectura || !sel.correos.iter().any(|c| c.borrar) {
        return Ok(());
    }
    if sel.carpeta == Carpeta::Papelera {
        return Err("[CANNOT] la papelera no se vacía desde un programa de correo: no se borra nada (RNF-08)".into());
    }
    let mut fallidos = 0;
    for i in (0..sel.correos.len()).rev() {
        if !sel.correos[i].borrar {
            continue;
        }
        match cuenta
            .correo
            .enviar_a_papelera(actor, None, sel.correos[i].id)
            .await
        {
            Ok(()) => {
                sel.correos.remove(i);
                salida.linea(&format!("* {} EXPUNGE", i + 1));
            }
            Err(_) => fallidos += 1,
        }
    }
    sesion.completo = None;
    if fallidos > 0 {
        return Err(format!(
            "{fallidos} correos no se han podido mandar a la papelera"
        ));
    }
    Ok(())
}

async fn mover(
    sesion: &mut Sesion<'_>,
    actor: &Sujeto,
    argumentos: &[Valor],
    por_uid: bool,
    salida: &mut Salida,
) -> Result<(), Fallo> {
    let (Some(conjunto), Some(nombre)) = (
        argumentos.first().and_then(Valor::texto),
        argumentos.get(1).and_then(Valor::texto),
    ) else {
        return Err(Fallo::Mal("uso: MOVE conjunto carpeta".into()));
    };
    let destino = carpeta_por_nombre(&nombre)
        .ok_or_else(|| Fallo::No("[TRYCREATE] no existe esa carpeta".into()))?;
    let (Some(cuenta), Some(sel)) = (&sesion.cuenta, &mut sesion.seleccion) else {
        return Ok(());
    };
    if sel.solo_lectura {
        return Err(Fallo::No(
            "[READ-ONLY] la carpeta está abierta solo para leer".into(),
        ));
    }
    if destino == sel.carpeta {
        return Err(Fallo::No(
            "[CANNOT] el correo ya está en esa carpeta".into(),
        ));
    }
    let posiciones = sel
        .objetivos(&conjunto, por_uid)
        .ok_or_else(|| Fallo::Mal("conjunto de correos no válido".into()))?;
    let mut errores: Vec<String> = Vec::new();
    let mut movidos = Vec::new();
    for i in posiciones {
        let id = sel.correos[i].id;
        let r = if destino == Carpeta::Papelera {
            cuenta.correo.enviar_a_papelera(actor, None, id).await
        } else if sel.carpeta == Carpeta::Papelera {
            // De la papelera se vuelve a la carpeta de origen; si se pide otra, se mueve después.
            match cuenta.correo.restaurar(actor, None, id).await {
                Ok(()) => match cuenta.correo.leer(actor, None, id).await {
                    Ok(m) if m.carpeta == destino.como_texto() => Ok(()),
                    Ok(_) => {
                        cuenta
                            .correo
                            .mover_a_carpeta(actor, None, id, destino)
                            .await
                    }
                    Err(e) => Err(e),
                },
                Err(e) => Err(e),
            }
        } else {
            cuenta
                .correo
                .mover_a_carpeta(actor, None, id, destino)
                .await
        };
        match r {
            Ok(()) => movidos.push(i),
            Err(e) => errores.push(e.to_string()),
        }
    }
    for i in movidos.into_iter().rev() {
        sel.correos.remove(i);
        salida.linea(&format!("* {} EXPUNGE", i + 1));
    }
    sesion.completo = None;
    match errores.first() {
        None => Ok(()),
        Some(e) => Err(Fallo::No(format!(
            "[CANNOT] {} correos no se han movido: {e}",
            errores.len()
        ))),
    }
}

/// Criterio de `SEARCH`.
enum Criterio {
    Siempre,
    Nunca,
    Leido(bool),
    Destacado(bool),
    Borrar(bool),
    Borrador(bool),
    Antes(NaiveDate),
    El(NaiveDate),
    Desde(NaiveDate),
    Contiene(Campo, String),
    Mayor(u64),
    Menor(u64),
    Uid(Conjunto),
    Secuencia(Conjunto),
    No(Box<Criterio>),
    O(Box<Criterio>, Box<Criterio>),
    Y(Vec<Criterio>),
}

#[derive(Clone, Copy)]
enum Campo {
    De,
    Para,
    Cc,
    Asunto,
    Cuerpo,
    Todo,
}

fn fecha(v: Option<&Valor>) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&v?.texto()?, "%d-%b-%Y").ok()
}

fn leer_criterios(v: &[Valor], pos: &mut usize, total: u32, mayor_uid: u32) -> Option<Criterio> {
    let actual = v.get(*pos)?;
    *pos += 1;
    if let Valor::Lista(l) = actual {
        let mut p = 0;
        let mut todos = Vec::new();
        while p < l.len() {
            todos.push(leer_criterios(l, &mut p, total, mayor_uid)?);
        }
        return Some(Criterio::Y(todos));
    }
    let clave = actual.texto()?.to_ascii_uppercase();
    let mut siguiente = || {
        let x = v.get(*pos).and_then(Valor::texto);
        *pos += 1;
        x
    };
    Some(match clave.as_str() {
        "ALL" | "OLD" | "UNANSWERED" | "UNKEYWORD" => {
            if clave == "UNKEYWORD" {
                siguiente()?;
            }
            Criterio::Siempre
        }
        "NEW" | "RECENT" | "ANSWERED" | "KEYWORD" | "BCC" => {
            if matches!(clave.as_str(), "KEYWORD" | "BCC") {
                siguiente()?;
            }
            Criterio::Nunca
        }
        "SEEN" => Criterio::Leido(true),
        "UNSEEN" => Criterio::Leido(false),
        "FLAGGED" => Criterio::Destacado(true),
        "UNFLAGGED" => Criterio::Destacado(false),
        "DELETED" => Criterio::Borrar(true),
        "UNDELETED" => Criterio::Borrar(false),
        "DRAFT" => Criterio::Borrador(true),
        "UNDRAFT" => Criterio::Borrador(false),
        "BEFORE" | "SENTBEFORE" => {
            let f = fecha(v.get(*pos))?;
            *pos += 1;
            Criterio::Antes(f)
        }
        "ON" | "SENTON" => {
            let f = fecha(v.get(*pos))?;
            *pos += 1;
            Criterio::El(f)
        }
        "SINCE" | "SENTSINCE" => {
            let f = fecha(v.get(*pos))?;
            *pos += 1;
            Criterio::Desde(f)
        }
        "FROM" => Criterio::Contiene(Campo::De, siguiente()?.to_lowercase()),
        "TO" => Criterio::Contiene(Campo::Para, siguiente()?.to_lowercase()),
        "CC" => Criterio::Contiene(Campo::Cc, siguiente()?.to_lowercase()),
        "SUBJECT" => Criterio::Contiene(Campo::Asunto, siguiente()?.to_lowercase()),
        "BODY" => Criterio::Contiene(Campo::Cuerpo, siguiente()?.to_lowercase()),
        "TEXT" => Criterio::Contiene(Campo::Todo, siguiente()?.to_lowercase()),
        "HEADER" => {
            let campo = siguiente()?.to_ascii_lowercase();
            let valor = siguiente()?.to_lowercase();
            match campo.as_str() {
                "from" => Criterio::Contiene(Campo::De, valor),
                "to" => Criterio::Contiene(Campo::Para, valor),
                "cc" => Criterio::Contiene(Campo::Cc, valor),
                "subject" => Criterio::Contiene(Campo::Asunto, valor),
                // Cualquier otra cabecera: está si se busca vacío (RFC 3501).
                _ if valor.is_empty() => Criterio::Siempre,
                _ => Criterio::Nunca,
            }
        }
        "LARGER" => Criterio::Mayor(siguiente()?.parse().ok()?),
        "SMALLER" => Criterio::Menor(siguiente()?.parse().ok()?),
        "UID" => Criterio::Uid(Conjunto::leer(&siguiente()?, mayor_uid)?),
        "NOT" => Criterio::No(Box::new(leer_criterios(v, pos, total, mayor_uid)?)),
        "OR" => {
            let a = leer_criterios(v, pos, total, mayor_uid)?;
            let b = leer_criterios(v, pos, total, mayor_uid)?;
            Criterio::O(Box::new(a), Box::new(b))
        }
        _ => Criterio::Secuencia(Conjunto::leer(&clave, total.max(1))?),
    })
}

fn necesita_texto(c: &Criterio) -> bool {
    match c {
        Criterio::Contiene(..) | Criterio::Mayor(_) | Criterio::Menor(_) => true,
        Criterio::No(a) => necesita_texto(a),
        Criterio::O(a, b) => necesita_texto(a) || necesita_texto(b),
        Criterio::Y(l) => l.iter().any(necesita_texto),
        _ => false,
    }
}

fn cumple(c: &Criterio, sel: &Seleccion, i: usize) -> bool {
    let m = &sel.correos[i];
    let datos = m.datos.as_ref();
    let dia = m.momento.date_naive();
    match c {
        Criterio::Siempre => true,
        Criterio::Nunca => false,
        Criterio::Leido(b) => m.leido == *b,
        Criterio::Destacado(b) => m.destacado == *b,
        Criterio::Borrar(b) => m.borrar == *b,
        Criterio::Borrador(b) => (sel.carpeta == Carpeta::Borradores) == *b,
        Criterio::Antes(f) => dia < *f,
        Criterio::El(f) => dia == *f,
        Criterio::Desde(f) => dia >= *f,
        Criterio::Mayor(n) => datos.is_some_and(|d| d.1.tamano() > *n),
        Criterio::Menor(n) => datos.is_some_and(|d| d.1.tamano() < *n),
        Criterio::Uid(conjunto) => conjunto.contiene(m.uid),
        Criterio::Secuencia(conjunto) => conjunto.contiene(i as u32 + 1),
        Criterio::No(a) => !cumple(a, sel, i),
        Criterio::O(a, b) => cumple(a, sel, i) || cumple(b, sel, i),
        Criterio::Y(l) => l.iter().all(|x| cumple(x, sel, i)),
        Criterio::Contiene(campo, valor) => {
            let Some(d) = datos else { return false };
            let m = &d.0;
            let personas = |l: &[correo::mensajes::Persona]| {
                l.iter()
                    .map(|p| format!("{} {}", p.nombre.as_deref().unwrap_or(""), p.correo))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            let texto = match campo {
                Campo::De => personas(m.de.as_slice()),
                Campo::Para => personas(&m.para),
                Campo::Cc => personas(&m.cc),
                Campo::Asunto => m.asunto.clone(),
                Campo::Cuerpo => m.cuerpo.clone().unwrap_or_default(),
                Campo::Todo => format!(
                    "{} {} {} {} {}",
                    personas(m.de.as_slice()),
                    personas(&m.para),
                    personas(&m.cc),
                    m.asunto,
                    m.cuerpo.as_deref().unwrap_or("")
                ),
            };
            texto.to_lowercase().contains(valor.as_str())
        }
    }
}

async fn search(
    sesion: &mut Sesion<'_>,
    actor: &Sujeto,
    argumentos: &[Valor],
    por_uid: bool,
    salida: &mut Salida,
) -> Result<(), Fallo> {
    let mut argumentos = argumentos;
    if argumentos
        .first()
        .and_then(Valor::atomo_mayus)
        .is_some_and(|a| a == "CHARSET")
    {
        let juego = argumentos
            .get(1)
            .and_then(Valor::texto)
            .unwrap_or_default()
            .to_ascii_uppercase();
        if juego != "UTF-8" && juego != "US-ASCII" {
            return Err(Fallo::No(
                "[BADCHARSET (UTF-8 US-ASCII)] juego de caracteres no admitido".into(),
            ));
        }
        argumentos = &argumentos[2..];
    }
    if argumentos.is_empty() {
        return Err(Fallo::Mal("faltan los criterios".into()));
    }
    let Some(sel) = &sesion.seleccion else {
        return Ok(());
    };
    let total = sel.correos.len() as u32;
    let mayor_uid = sel.correos.last().map_or(0, |c| c.uid);
    let mut pos = 0;
    let mut criterios = Vec::new();
    while pos < argumentos.len() {
        criterios.push(
            leer_criterios(argumentos, &mut pos, total, mayor_uid)
                .ok_or_else(|| Fallo::Mal("criterio de búsqueda no válido".into()))?,
        );
    }
    let criterio = Criterio::Y(criterios);
    if necesita_texto(&criterio) {
        let todas: Vec<usize> = (0..sel.correos.len()).collect();
        cargar(sesion, actor, &todas).await?;
    }
    let Some(sel) = &sesion.seleccion else {
        return Ok(());
    };
    let encontrados: Vec<String> = (0..sel.correos.len())
        .filter(|i| cumple(&criterio, sel, *i))
        .map(|i| {
            if por_uid {
                sel.correos[i].uid.to_string()
            } else {
                (i + 1).to_string()
            }
        })
        .collect();
    if encontrados.is_empty() {
        salida.linea("* SEARCH");
    } else {
        salida.linea(&format!("* SEARCH {}", encontrados.join(" ")));
    }
    Ok(())
}

/// Pone al día la carpeta abierta con lo que ha cambiado en el buzón (desde la aplicación u otro
/// programa): correos que ya no están (`EXPUNGE`), banderas (`FETCH`) y correos nuevos
/// (`EXISTS`).
async fn sincronizar(sesion: &mut Sesion<'_>, actor: &Sujeto, salida: &mut Salida) {
    let (Some(cuenta), Some(sel)) = (&sesion.cuenta, &mut sesion.seleccion) else {
        return;
    };
    let Ok(remota) = cuenta.correo.carpeta_remota(actor, sel.carpeta).await else {
        return;
    };
    for i in (0..sel.correos.len()).rev() {
        if !remota
            .correos
            .iter()
            .any(|f| f.uid_imap == sel.correos[i].uid)
        {
            sel.correos.remove(i);
            salida.linea(&format!("* {} EXPUNGE", i + 1));
        }
    }
    for i in 0..sel.correos.len() {
        let Some(f) = remota
            .correos
            .iter()
            .find(|f| f.uid_imap == sel.correos[i].uid)
        else {
            continue;
        };
        let c = &mut sel.correos[i];
        if c.leido != f.leido || c.destacado != f.destacado {
            c.leido = f.leido;
            c.destacado = f.destacado;
            let banderas = sel.banderas(&sel.correos[i]);
            salida.linea(&format!("* {} FETCH (FLAGS {banderas})", i + 1));
        }
    }
    let mayor = sel.correos.last().map_or(0, |c| c.uid);
    let antes = sel.correos.len();
    for f in remota.correos.into_iter().filter(|f| f.uid_imap > mayor) {
        sel.correos.push(Correo {
            id: f.id,
            uid: f.uid_imap,
            leido: f.leido,
            destacado: f.destacado,
            borrar: false,
            momento: f.momento,
            datos: None,
        });
    }
    sel.siguiente_uid = remota.siguiente_uid;
    if sel.correos.len() != antes {
        salida.linea(&format!("* {} EXISTS", sel.correos.len()));
    }
}

/// `IDLE` (RFC 2177): avisa de los cambios hasta que el programa manda `DONE`. Devuelve `false`
/// si hay que cerrar la conexión.
async fn idle(sesion: &mut Sesion<'_>, canal: &mut Canal, etiqueta: &str) -> io::Result<bool> {
    canal.escribir(b"+ esperando cambios\r\n").await?;
    let mut esperado = Duration::ZERO;
    loop {
        match canal.linea(REVISION_IDLE).await? {
            Lectura::Linea(l) => {
                let respuesta = if l.eq_ignore_ascii_case(b"DONE") {
                    format!("{etiqueta} OK IDLE terminado\r\n")
                } else {
                    format!("{etiqueta} BAD se esperaba DONE\r\n")
                };
                canal.escribir(respuesta.as_bytes()).await?;
                return Ok(true);
            }
            Lectura::Cerrada => return Ok(false),
            Lectura::Espera => {
                esperado += REVISION_IDLE;
                let mut salida = Salida::default();
                let Some(actor) = actor_vigente(sesion, &mut salida).await else {
                    canal.escribir(&salida.datos).await?;
                    return Ok(false);
                };
                if esperado >= INACTIVIDAD {
                    canal
                        .escribir(b"* BYE demasiado tiempo esperando\r\n")
                        .await?;
                    return Ok(false);
                }
                sincronizar(sesion, &actor, &mut salida).await;
                if !salida.datos.is_empty() {
                    canal.escribir(&salida.datos).await?;
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_los_datos_de_fetch() {
        let mut d = Vec::new();
        leer_dato("BODY.PEEK[HEADER.FIELDS (From Subject)]<0.512>", &mut d).expect("válido");
        assert_eq!(
            d,
            vec![Dato::Seccion {
                nombre: "BODY[HEADER.FIELDS (FROM SUBJECT)]".into(),
                seccion: Seccion::Campos {
                    campos: vec!["FROM".into(), "SUBJECT".into()],
                    excluir: false
                },
                parcial: Some((0, 512)),
                marca_leido: false,
            }]
        );
        let mut d = Vec::new();
        leer_dato("BODY[2.MIME]", &mut d).expect("válido");
        assert!(matches!(
            &d[0],
            Dato::Seccion { seccion: Seccion::Parte { numeros, mime: true }, marca_leido: true, .. } if numeros == &[2]
        ));
        assert!(leer_dato("BODY[0]", &mut Vec::new()).is_none());
        assert!(leer_dato("NADA", &mut Vec::new()).is_none());
    }

    #[test]
    fn filtra_campos_de_la_cabecera() {
        let cabecera = b"From: Ana <a@x>\r\nTo: b@x,\r\n c@x\r\nSubject: Hola\r\n\r\n";
        let solo = campos_de_cabecera(cabecera, &["TO".into()], false);
        assert_eq!(solo, b"To: b@x,\r\n c@x\r\n\r\n");
        let sin = campos_de_cabecera(cabecera, &["TO".into()], true);
        assert_eq!(sin, b"From: Ana <a@x>\r\nSubject: Hola\r\n\r\n");
    }

    #[test]
    fn nombres_de_carpetas() {
        assert_eq!(carpeta_por_nombre("inbox"), Some(Carpeta::Entrada));
        assert_eq!(carpeta_por_nombre("Papelera"), Some(Carpeta::Papelera));
        assert_eq!(carpeta_por_nombre("Otra"), None);
        assert_eq!(nombre_de(Carpeta::Spam), "Spam");
    }
}
