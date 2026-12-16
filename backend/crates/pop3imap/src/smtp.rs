//! Servidor SMTP de envío (RFC 6409, sobre RFC 5321, con `AUTH` de RFC 4954 y `STARTTLS` de
//! RFC 3207) para enviar desde el programa de correo.
//!
//! Solo envía quien tiene `correo.programa_enviar` (administración, superadministración y jefes de departamento,
//! pedido del usuario el 14 dic 2026); los demás escriben desde la aplicación. Todo correo sale
//! del buzón personal del que entra y pasa por las mismas reglas que en la aplicación
//! ([`correo::remoto`]): a quién se puede escribir, copia en «enviados» y salida por SMTP si va
//! fuera. No es un servidor de paso: no reenvía correo de nadie más.
//!
//! No admite copia oculta (CCO): el buzón no la guarda, y se rechaza en lugar de enviarla como
//! copia visible (validado por el Product Owner el 16 dic 2026).
//!
//! **Entrega del correo de la aplicación** (decisión del Product Owner del 16 dic 2026, «el
//! correo viaja por SMTP»): la aplicación entra con la cuenta de servicio
//! [`correo::interna::USUARIO_ENTREGA`], solo desde el propio equipo y con la clave de este
//! arranque, y entrega aquí el correo entre trabajadores. Al recibirlo, este servidor deja la
//! copia en el buzón de cada destinatario ([`ServicioCorreo::recibir_entrega_interna`]).

use std::io;
use std::time::Duration;

use correo::interna::{RecepcionInterna, USUARIO_ENTREGA};
use correo::remoto::{self, CorreoDePrograma};
use correo::servicio::ServicioCorreo;
use nucleo::ErrorNucleo;

use crate::ServidorBuzones;
use crate::canal::{Canal, Lectura};
use crate::cuenta::{Cuenta, ESPERA_FALLO, Rechazo};
use crate::sintaxis;

/// Tiempo sin órdenes tras el que se cierra la conexión (RFC 5321 pide 5 minutos).
const INACTIVIDAD: Duration = Duration::from_secs(5 * 60);
/// Tamaño máximo de un correo, como el de la recogida (30 MB; adjuntos hasta 25 MB, PI-88).
const MAXIMO_CORREO: usize = 30 * 1024 * 1024;
/// Destinatarios por correo como mucho (el caso de uso aplica luego su propio límite).
const MAXIMO_RCPT: usize = 100;
/// Intentos de contraseña por conexión.
const INTENTOS: u32 = 3;

async fn responder(canal: &mut Canal, texto: &str) -> io::Result<()> {
    canal.escribir_texto(&format!("{texto}\r\n")).await
}

async fn leer(canal: &mut Canal) -> io::Result<Option<String>> {
    Ok(match canal.linea(INACTIVIDAD).await? {
        Lectura::Linea(l) => Some(String::from_utf8_lossy(&l).into_owned()),
        Lectura::Cerrada | Lectura::Espera => None,
    })
}

/// La dirección entre ángulos de `MAIL FROM:<...>` o `RCPT TO:<...>`, y lo que va detrás.
fn direccion_y_parametros<'a>(argumento: &'a str, prefijo: &str) -> Option<(&'a str, &'a str)> {
    let resto = argumento.get(..prefijo.len())?;
    if !resto.eq_ignore_ascii_case(prefijo) {
        return None;
    }
    let resto = argumento[prefijo.len()..].trim_start();
    let resto = resto.strip_prefix('<')?;
    let (direccion, parametros) = resto.split_once('>')?;
    Some((direccion.trim(), parametros.trim()))
}

/// Saca usuario y contraseña de `AUTH PLAIN` (`identidad\0usuario\0contraseña`, RFC 4616).
fn plain(base64: &str) -> Option<(String, String)> {
    let datos = sintaxis::de_base64(base64.trim())?;
    let mut partes = datos.split(|b| *b == 0);
    let _identidad = partes.next()?;
    let usuario = String::from_utf8(partes.next()?.to_vec()).ok()?;
    let clave = String::from_utf8(partes.next()?.to_vec()).ok()?;
    Some((usuario, clave))
}

fn texto_base64(base64: &str) -> Option<String> {
    String::from_utf8(sintaxis::de_base64(base64.trim())?).ok()
}

/// Estado de un correo a medio entregar (`MAIL`, `RCPT`).
#[derive(Default)]
struct Sobre {
    remitente: Option<String>,
    destinatarios: Vec<String>,
}

/// Atiende una conexión SMTP de principio a fin.
pub(crate) async fn atender(servidor: &ServidorBuzones, mut canal: Canal) -> io::Result<()> {
    responder(
        &mut canal,
        "220 amason ESMTP servidor de envío de amaSón preparado",
    )
    .await?;
    let mut cuenta: Option<Cuenta> = None;
    // Ha entrado la aplicación con la cuenta de servicio de entrega.
    let mut entrega = false;
    let mut sobre = Sobre::default();
    let mut fallos = 0;
    let resultado = loop {
        let Some(linea) = leer(&mut canal).await? else {
            break Ok(());
        };
        let (orden, argumento) = linea.split_once(' ').unwrap_or((&linea, ""));
        let argumento = argumento.trim();
        match orden.to_ascii_uppercase().as_str() {
            "EHLO" => {
                sobre = Sobre::default();
                let mut lineas = vec![
                    "amason te saluda".to_string(),
                    format!("SIZE {MAXIMO_CORREO}"),
                    "8BITMIME".into(),
                    "ENHANCEDSTATUSCODES".into(),
                ];
                if servidor.tls.is_some() && !canal.cifrado {
                    lineas.push("STARTTLS".into());
                }
                if canal.admite_clave() && cuenta.is_none() && !entrega {
                    lineas.push("AUTH PLAIN LOGIN".into());
                }
                let total = lineas.len();
                let texto: Vec<String> = lineas
                    .iter()
                    .enumerate()
                    .map(|(i, l)| format!("250{}{l}", if i + 1 == total { ' ' } else { '-' }))
                    .collect();
                responder(&mut canal, &texto.join("\r\n")).await?;
            }
            "HELO" => {
                sobre = Sobre::default();
                responder(&mut canal, "250 amason").await?;
            }
            "STARTTLS" => match &servidor.tls {
                Some(tls) if !canal.cifrado => {
                    responder(&mut canal, "220 2.0.0 empieza el cifrado").await?;
                    canal = canal.cifrar(tls).await?;
                    // Tras cifrar se empieza de cero (RFC 3207, §4.2).
                    sobre = Sobre::default();
                    if let Some(c) = cuenta.take() {
                        c.salir().await;
                    }
                }
                _ => responder(&mut canal, "502 5.5.1 STARTTLS no disponible").await?,
            },
            "AUTH" => {
                if cuenta.is_some() || entrega {
                    responder(&mut canal, "503 5.5.1 ya has entrado").await?;
                    continue;
                }
                if !canal.admite_clave() {
                    responder(
                        &mut canal,
                        "538 5.7.11 cifra antes la conexión con STARTTLS: la contraseña no puede ir en claro",
                    )
                    .await?;
                    continue;
                }
                let (mecanismo, inicial) = argumento.split_once(' ').unwrap_or((argumento, ""));
                let datos = match mecanismo.to_ascii_uppercase().as_str() {
                    "PLAIN" => {
                        let base64 = if inicial.is_empty() {
                            responder(&mut canal, "334 ").await?;
                            match leer(&mut canal).await? {
                                Some(l) => l,
                                None => break Ok(()),
                            }
                        } else {
                            inicial.to_string()
                        };
                        if base64.trim() == "*" {
                            responder(&mut canal, "501 5.0.0 cancelado").await?;
                            continue;
                        }
                        plain(&base64)
                    }
                    "LOGIN" => {
                        let usuario = if inicial.is_empty() {
                            responder(&mut canal, "334 VXNlcm5hbWU6").await?;
                            match leer(&mut canal).await? {
                                Some(l) => texto_base64(&l),
                                None => break Ok(()),
                            }
                        } else {
                            texto_base64(inicial)
                        };
                        responder(&mut canal, "334 UGFzc3dvcmQ6").await?;
                        let clave = match leer(&mut canal).await? {
                            Some(l) => texto_base64(&l),
                            None => break Ok(()),
                        };
                        usuario.zip(clave)
                    }
                    _ => {
                        responder(&mut canal, "504 5.5.4 usa AUTH PLAIN o AUTH LOGIN").await?;
                        continue;
                    }
                };
                let Some((usuario, clave)) = datos else {
                    responder(
                        &mut canal,
                        "501 5.5.2 no se entiende el usuario o la contraseña",
                    )
                    .await?;
                    continue;
                };
                if usuario == USUARIO_ENTREGA {
                    let valida = servidor
                        .entrega
                        .as_ref()
                        .is_some_and(|c| c.coincide(&clave));
                    if valida && canal.local {
                        entrega = true;
                        responder(&mut canal, "235 2.7.0 dentro").await?;
                    } else {
                        tokio::time::sleep(ESPERA_FALLO).await;
                        fallos += 1;
                        responder(&mut canal, "535 5.7.8 usuario o contraseña no válidos").await?;
                        if fallos >= INTENTOS {
                            responder(&mut canal, "421 4.7.0 demasiados intentos").await?;
                            break Ok(());
                        }
                    }
                    continue;
                }
                match entrar(servidor, &canal, &usuario, &clave).await {
                    Ok(c) => {
                        cuenta = Some(c);
                        responder(&mut canal, "235 2.7.0 dentro").await?;
                    }
                    Err(texto) => {
                        tokio::time::sleep(ESPERA_FALLO).await;
                        fallos += 1;
                        responder(&mut canal, texto).await?;
                        if fallos >= INTENTOS {
                            responder(&mut canal, "421 4.7.0 demasiados intentos").await?;
                            break Ok(());
                        }
                    }
                }
            }
            "MAIL" => {
                if cuenta.is_none() && !entrega {
                    responder(&mut canal, "530 5.7.0 primero tienes que entrar (AUTH)").await?;
                    continue;
                }
                if sobre.remitente.is_some() {
                    responder(&mut canal, "503 5.5.1 ya hay un remitente").await?;
                    continue;
                }
                let Some((direccion, parametros)) = direccion_y_parametros(argumento, "FROM:")
                else {
                    responder(&mut canal, "501 5.5.4 se espera MAIL FROM:<dirección>").await?;
                    continue;
                };
                let tamano = parametros.split_whitespace().find_map(|p| {
                    let (k, v) = p.split_once('=')?;
                    k.eq_ignore_ascii_case("SIZE")
                        .then(|| v.parse::<usize>().ok())
                        .flatten()
                });
                if tamano.is_some_and(|t| t > MAXIMO_CORREO) {
                    responder(&mut canal, "552 5.3.4 el correo pasa de 30 MB").await?;
                    continue;
                }
                if let Some(c) = &cuenta {
                    if !direccion.eq_ignore_ascii_case(&c.direccion) {
                        let texto = format!(
                            "553 5.7.1 solo puedes enviar desde tu dirección <{}>",
                            c.direccion
                        );
                        responder(&mut canal, &texto).await?;
                        continue;
                    }
                    sobre.remitente = Some(c.direccion.clone());
                } else {
                    // Entrega de la aplicación: el remitente se comprueba con la cola al recibir.
                    if !direccion.contains('@') {
                        responder(&mut canal, "501 5.1.7 dirección no válida").await?;
                        continue;
                    }
                    sobre.remitente = Some(direccion.to_lowercase());
                }
                responder(&mut canal, "250 2.1.0 remitente correcto").await?;
            }
            "RCPT" => {
                if sobre.remitente.is_none() {
                    responder(&mut canal, "503 5.5.1 primero MAIL FROM").await?;
                    continue;
                }
                let Some((direccion, _)) = direccion_y_parametros(argumento, "TO:") else {
                    responder(&mut canal, "501 5.5.4 se espera RCPT TO:<dirección>").await?;
                    continue;
                };
                if direccion.is_empty() || !direccion.contains('@') {
                    responder(&mut canal, "501 5.1.3 dirección no válida").await?;
                    continue;
                }
                if sobre.destinatarios.len() >= MAXIMO_RCPT {
                    responder(&mut canal, "452 4.5.3 demasiados destinatarios").await?;
                    continue;
                }
                let d = direccion.to_lowercase();
                if !sobre.destinatarios.contains(&d) {
                    sobre.destinatarios.push(d);
                }
                responder(&mut canal, "250 2.1.5 destinatario anotado").await?;
            }
            "DATA" => {
                if sobre.destinatarios.is_empty() {
                    responder(&mut canal, "503 5.5.1 primero MAIL FROM y RCPT TO").await?;
                    continue;
                }
                responder(
                    &mut canal,
                    "354 escribe el correo y termina con una línea con un solo punto",
                )
                .await?;
                let Some(datos) = recibir_datos(&mut canal).await? else {
                    break Ok(());
                };
                let Sobre {
                    remitente,
                    destinatarios,
                } = std::mem::take(&mut sobre);
                let texto = match (datos, &cuenta) {
                    (None, _) => "552 5.3.4 el correo pasa de 30 MB".to_string(),
                    (Some(bruto), Some(c)) => entregar(servidor, c, &bruto, &destinatarios).await,
                    (Some(bruto), None) if entrega => {
                        let remitente = remitente.unwrap_or_default();
                        entregar_de_la_aplicacion(servidor, &remitente, &bruto, &destinatarios)
                            .await
                    }
                    (Some(_), None) => "503 5.5.1 primero tienes que entrar (AUTH)".into(),
                };
                responder(&mut canal, &texto).await?;
            }
            "RSET" => {
                sobre = Sobre::default();
                responder(&mut canal, "250 2.0.0 empezamos de nuevo").await?;
            }
            "NOOP" => responder(&mut canal, "250 2.0.0 de acuerdo").await?,
            "VRFY" => {
                responder(
                    &mut canal,
                    "252 2.1.5 no se comprueban direcciones por aquí",
                )
                .await?
            }
            "QUIT" => {
                responder(&mut canal, "221 2.0.0 hasta luego").await?;
                break Ok(());
            }
            _ => responder(&mut canal, "502 5.5.2 orden desconocida").await?,
        }
    };
    if let Some(c) = cuenta {
        c.salir().await;
    }
    resultado
}

/// Entra con la cuenta corporativa y comprueba que puede enviar desde el programa. El error es la
/// respuesta que se da.
async fn entrar(
    servidor: &ServidorBuzones,
    canal: &Canal,
    usuario: &str,
    clave: &str,
) -> Result<Cuenta, &'static str> {
    let cuenta = match Cuenta::entrar(&servidor.pool, usuario, clave, &canal.ip, "smtp").await {
        Ok(c) => c,
        Err(Rechazo::Interno(e)) => {
            tracing::warn!(error = %e, "fallo al entrar por SMTP");
            return Err("454 4.7.0 inténtalo más tarde");
        }
        Err(Rechazo::SinPermiso) => {
            return Err("535 5.7.8 tu cuenta no tiene permiso para usar el correo");
        }
        Err(Rechazo::Credenciales) => return Err("535 5.7.8 usuario o contraseña no válidos"),
    };
    let puede = match cuenta.actor().await {
        Ok(actor) => cuenta.correo.puede_enviar_desde_programa(&actor).await,
        Err(e) => Err(e),
    };
    match puede {
        Ok(true) => Ok(cuenta),
        Ok(false) => {
            cuenta.salir().await;
            Err(
                "535 5.7.8 tu cuenta no puede enviar desde un programa de correo: escribe desde amaSón",
            )
        }
        Err(e) => {
            tracing::warn!(error = %e, "fallo al comprobar el permiso de envío");
            cuenta.salir().await;
            Err("454 4.7.0 inténtalo más tarde")
        }
    }
}

/// Lee el correo de `DATA` hasta la línea con un punto, quitando el punto de las líneas que
/// empiezan por punto (RFC 5321, §4.5.2). `Ok(None)` si se corta la conexión; `Ok(Some(None))`
/// si pasa del máximo (se lee entero igualmente para seguir en orden).
async fn recibir_datos(canal: &mut Canal) -> io::Result<Option<Option<Vec<u8>>>> {
    let mut datos: Vec<u8> = Vec::new();
    let mut demasiado = false;
    loop {
        let linea = match canal.linea(INACTIVIDAD).await? {
            Lectura::Linea(l) => l,
            Lectura::Cerrada | Lectura::Espera => return Ok(None),
        };
        if linea == b"." {
            break;
        }
        if demasiado {
            continue;
        }
        let linea = linea.strip_prefix(b".").unwrap_or(&linea);
        if datos.len() + linea.len() + 2 > MAXIMO_CORREO {
            demasiado = true;
            datos = Vec::new();
            continue;
        }
        datos.extend_from_slice(linea);
        datos.extend_from_slice(b"\r\n");
    }
    Ok(Some((!demasiado).then_some(datos)))
}

/// Envía el correo y devuelve la respuesta a `DATA`.
async fn entregar(
    servidor: &ServidorBuzones,
    cuenta: &Cuenta,
    bruto: &[u8],
    destinatarios: &[String],
) -> String {
    let actor = match cuenta.actor().await {
        Ok(a) => a,
        Err(_) => return "421 4.7.0 la sesión ha caducado: vuelve a entrar".into(),
    };
    let leido = match remoto::leer_correo_de_programa(bruto, destinatarios) {
        Ok(l) => l,
        Err(texto) => return format!("554 5.6.0 {texto}"),
    };
    let ficheros = leido.ficheros();
    let correo = CorreoDePrograma {
        para: &leido.para,
        cc: &leido.cc,
        asunto: &leido.asunto,
        cuerpo: &leido.cuerpo,
        en_respuesta_a: leido.en_respuesta_a.as_deref(),
        adjuntos: &ficheros,
    };
    let borrador = if ficheros.is_empty() {
        ""
    } else {
        " (si llegó a guardarse, queda en Borradores de amaSón)"
    };
    match cuenta
        .correo
        .enviar_desde_programa(&actor, &servidor.almacen, &correo)
        .await
    {
        Ok(_) => {
            if let Some(mid) = &leido.message_id {
                servidor.apuntar_enviado(actor.usuario_id, mid);
            }
            "250 2.0.0 enviado".into()
        }
        Err(ErrorNucleo::Validacion { campo, mensaje }) => {
            format!("550 5.6.0 {campo}: {mensaje}{borrador}")
        }
        Err(ErrorNucleo::Prohibido { .. }) => format!(
            "550 5.7.1 no puedes escribir a alguno de los destinatarios desde amaSón{borrador}"
        ),
        Err(ErrorNucleo::NoEncontrado(que)) => {
            format!("550 5.1.1 no se encuentra: {que}{borrador}")
        }
        Err(ErrorNucleo::Conflicto(texto)) => format!("550 5.7.1 {texto}{borrador}"),
        Err(e) => {
            tracing::warn!(error = %e, "fallo al enviar desde un programa de correo");
            format!("451 4.3.0 no se ha podido enviar; inténtalo más tarde{borrador}")
        }
    }
}

/// Deja en los buzones un correo que la aplicación entrega desde su cola ([`correo::interna`]) y
/// devuelve la respuesta a `DATA`.
async fn entregar_de_la_aplicacion(
    servidor: &ServidorBuzones,
    remitente: &str,
    bruto: &[u8],
    destinatarios: &[String],
) -> String {
    let servicio = ServicioCorreo::new(servidor.pool.clone());
    match servicio
        .recibir_entrega_interna(remitente, destinatarios, bruto)
        .await
    {
        Ok(RecepcionInterna::Entregado(n)) => {
            format!("250 2.0.0 entregado en {n} buzones")
        }
        Ok(RecepcionInterna::YaEntregado) => "250 2.0.0 ya estaba entregado".into(),
        Err(ErrorNucleo::Validacion { campo, mensaje }) => format!("554 5.6.0 {campo}: {mensaje}"),
        Err(ErrorNucleo::NoEncontrado(que)) => format!("550 5.1.1 no se encuentra: {que}"),
        Err(ErrorNucleo::Conflicto(texto)) => format!("550 5.7.1 {texto}"),
        Err(e) => {
            tracing::warn!(error = %e, "fallo al entregar el correo de la aplicación");
            "451 4.3.0 no se ha podido entregar; inténtalo más tarde".into()
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_direcciones_y_parametros() {
        assert_eq!(
            direccion_y_parametros("FROM:<ana@amason.example> SIZE=100", "FROM:"),
            Some(("ana@amason.example", "SIZE=100"))
        );
        assert_eq!(
            direccion_y_parametros("to: <b@x.example>", "TO:"),
            Some(("b@x.example", ""))
        );
        assert_eq!(direccion_y_parametros("TO:b@x.example", "TO:"), None);
    }

    #[test]
    fn lee_auth_plain() {
        // "\0ana\0clave"
        assert_eq!(
            plain("AGFuYQBjbGF2ZQ=="),
            Some(("ana".to_string(), "clave".to_string()))
        );
        assert_eq!(plain("no-es-base64!"), None);
    }
}
