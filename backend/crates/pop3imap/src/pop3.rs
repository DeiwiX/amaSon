//! Servidor POP3 (RFC 1939, con `CAPA` de RFC 2449 y `STLS` de RFC 2595).
//!
//! El buzón POP3 es la bandeja de entrada del buzón personal, tal como estaba al entrar. `UIDL`
//! da el identificador de cada copia, que no cambia. `DELE` manda el correo a la papelera al
//! terminar con `QUIT` (RNF-08); descargarlo no lo marca como leído, igual que abrirlo en la
//! aplicación.

use std::io;
use std::time::Duration;

use correo::dominio::Carpeta;
use correo::formato::{self, Rfc822};

use crate::ServidorBuzones;
use crate::canal::{Canal, Lectura};
use crate::cuenta::{Cuenta, ESPERA_FALLO, Rechazo};

/// Tiempo sin órdenes tras el que se cierra la conexión (RFC 1939 pide al menos 10 minutos).
const INACTIVIDAD: Duration = Duration::from_secs(10 * 60);
/// Intentos de contraseña por conexión.
const INTENTOS: u32 = 3;

struct Correo {
    id: u64,
    rfc: Rfc822,
    borrar: bool,
}

async fn responder(canal: &mut Canal, texto: &str) -> io::Result<()> {
    canal.escribir_texto(&format!("{texto}\r\n")).await
}

/// Envía una respuesta de varias líneas: con punto delante de las líneas que empiezan por punto
/// y una línea con un solo punto al final (RFC 1939, §3).
async fn varias_lineas(canal: &mut Canal, primera: &str, datos: &[u8]) -> io::Result<()> {
    let mut salida = Vec::with_capacity(datos.len() + 64);
    salida.extend_from_slice(crate::sintaxis::ascii(primera).as_bytes());
    salida.extend_from_slice(b"\r\n");
    for linea in datos.split_inclusive(|b| *b == b'\n') {
        if linea.first() == Some(&b'.') {
            salida.push(b'.');
        }
        salida.extend_from_slice(linea);
    }
    if !salida.ends_with(b"\r\n") {
        salida.extend_from_slice(b"\r\n");
    }
    salida.extend_from_slice(b".\r\n");
    canal.escribir(&salida).await
}

fn capacidades(servidor: &ServidorBuzones, canal: &Canal) -> String {
    let mut lineas = vec![
        "+OK capacidades:",
        "TOP",
        "UIDL",
        "RESP-CODES",
        "AUTH-RESP-CODE",
    ];
    if canal.admite_clave() {
        lineas.push("USER");
    }
    if servidor.tls.is_some() && !canal.cifrado {
        lineas.push("STLS");
    }
    lineas.push("IMPLEMENTATION amaSon");
    lineas.push(".");
    lineas.join("\r\n")
}

/// Atiende una conexión POP3 de principio a fin.
pub(crate) async fn atender(servidor: &ServidorBuzones, mut canal: Canal) -> io::Result<()> {
    responder(&mut canal, "+OK servidor POP3 de amaSón preparado").await?;
    let mut usuario: Option<String> = None;
    let mut fallos = 0;
    // Autorización.
    let cuenta = loop {
        let linea = match canal.linea(INACTIVIDAD).await? {
            Lectura::Linea(l) => String::from_utf8_lossy(&l).into_owned(),
            Lectura::Cerrada | Lectura::Espera => return Ok(()),
        };
        let (orden, resto) = linea.split_once(' ').unwrap_or((&linea, ""));
        match orden.to_ascii_uppercase().as_str() {
            "CAPA" => {
                let texto = capacidades(servidor, &canal);
                responder(&mut canal, &texto).await?;
            }
            "QUIT" => return responder(&mut canal, "+OK hasta luego").await,
            "NOOP" => responder(&mut canal, "+OK").await?,
            "STLS" => match &servidor.tls {
                Some(tls) if !canal.cifrado => {
                    responder(&mut canal, "+OK empieza el cifrado").await?;
                    canal = canal.cifrar(tls).await?;
                    usuario = None;
                }
                _ => responder(&mut canal, "-ERR no disponible").await?,
            },
            "USER" if !canal.admite_clave() => {
                responder(
                    &mut canal,
                    "-ERR [AUTH] cifra antes la conexión con STLS: la contraseña no puede ir en claro",
                )
                .await?;
            }
            "USER" if !resto.trim().is_empty() => {
                usuario = Some(resto.trim().to_string());
                responder(&mut canal, "+OK ahora la contraseña").await?;
            }
            "PASS" => {
                let Some(login) = usuario.take() else {
                    responder(&mut canal, "-ERR primero USER").await?;
                    continue;
                };
                match Cuenta::entrar(&servidor.pool, &login, resto, &canal.ip, "pop3").await {
                    Ok(c) => break c,
                    Err(Rechazo::Interno(e)) => {
                        tracing::warn!(error = %e, "fallo al entrar por POP3");
                        responder(&mut canal, "-ERR [SYS/TEMP] inténtalo más tarde").await?;
                        return Ok(());
                    }
                    Err(r) => {
                        tokio::time::sleep(ESPERA_FALLO).await;
                        fallos += 1;
                        let texto = match r {
                            Rechazo::SinPermiso => {
                                "-ERR [AUTH] tu cuenta no tiene permiso para usar el correo"
                            }
                            _ => "-ERR [AUTH] usuario o contraseña no válidos",
                        };
                        responder(&mut canal, texto).await?;
                        if fallos >= INTENTOS {
                            return Ok(());
                        }
                    }
                }
            }
            _ => responder(&mut canal, "-ERR orden no válida ahora").await?,
        }
    };
    let resultado = transaccion(servidor, &mut canal, &cuenta).await;
    cuenta.salir().await;
    resultado
}

/// Estado de transacción y, con `QUIT`, el de actualización.
async fn transaccion(
    servidor: &ServidorBuzones,
    canal: &mut Canal,
    cuenta: &Cuenta,
) -> io::Result<()> {
    let actor = match cuenta.actor().await {
        Ok(a) => a,
        Err(_) => return responder(canal, "-ERR [SYS/TEMP] inténtalo más tarde").await,
    };
    let carpeta = cuenta.correo.carpeta_remota(&actor, Carpeta::Entrada).await;
    let ids: Vec<u64> = carpeta
        .as_ref()
        .map(|c| c.correos.iter().map(|f| f.id).collect())
        .unwrap_or_default();
    let mensajes = match (&carpeta, cuenta.correo.correos_remotos(&actor, &ids).await) {
        (Ok(_), Ok(m)) => m,
        _ => return responder(canal, "-ERR [SYS/TEMP] no se puede abrir el buzón").await,
    };
    let mut correos: Vec<Correo> = mensajes
        .iter()
        .map(|m| Correo {
            id: m.id,
            rfc: formato::rfc822(m),
            borrar: false,
        })
        .collect();
    let total: u64 = correos.iter().map(|c| c.rfc.tamano()).sum();
    responder(
        canal,
        &format!(
            "+OK buzón de {}: {} correos ({total} bytes)",
            cuenta.direccion,
            correos.len()
        ),
    )
    .await?;

    loop {
        let linea = match canal.linea(INACTIVIDAD).await? {
            Lectura::Linea(l) => String::from_utf8_lossy(&l).into_owned(),
            // Sin QUIT no se aplica nada (RFC 1939, §6).
            Lectura::Cerrada | Lectura::Espera => return Ok(()),
        };
        let mut partes = linea.split_whitespace();
        let orden = partes.next().unwrap_or("").to_ascii_uppercase();
        let argumentos: Vec<&str> = partes.collect();
        // Número de correo (desde 1) que no esté marcado para borrar.
        let numero = |i: usize| -> Option<usize> {
            let n: usize = argumentos.get(i)?.parse().ok()?;
            (n >= 1 && n <= correos.len() && !correos[n - 1].borrar).then_some(n - 1)
        };
        match orden.as_str() {
            "STAT" => {
                let vivos = correos.iter().filter(|c| !c.borrar);
                let (n, bytes) = vivos.fold((0, 0), |(n, b), c| (n + 1, b + c.rfc.tamano()));
                responder(canal, &format!("+OK {n} {bytes}")).await?;
            }
            "LIST" | "UIDL" => {
                let valor = |i: usize, c: &Correo| {
                    if orden == "LIST" {
                        format!("{} {}", i + 1, c.rfc.tamano())
                    } else {
                        format!("{} {}", i + 1, c.id)
                    }
                };
                if argumentos.is_empty() {
                    let lista: String = correos
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| !c.borrar)
                        .map(|(i, c)| format!("{}\r\n", valor(i, c)))
                        .collect();
                    varias_lineas(canal, "+OK", lista.as_bytes()).await?;
                } else if let Some(i) = numero(0) {
                    responder(canal, &format!("+OK {}", valor(i, &correos[i]))).await?;
                } else {
                    responder(canal, "-ERR no existe ese correo").await?;
                }
            }
            "RETR" | "TOP" => {
                let Some(i) = numero(0) else {
                    responder(canal, "-ERR no existe ese correo").await?;
                    continue;
                };
                let lineas: Option<usize> = if orden == "TOP" {
                    match argumentos.get(1).and_then(|n| n.parse().ok()) {
                        Some(n) => Some(n),
                        None => {
                            responder(canal, "-ERR uso: TOP correo líneas").await?;
                            continue;
                        }
                    }
                } else {
                    None
                };
                let c = &correos[i];
                // Para TOP basta con la cabecera y el principio, que nunca es un adjunto.
                let adjuntos = if lineas.is_none() && c.rfc.necesita_adjuntos() {
                    match cuenta.actor().await {
                        Ok(actor) => cuenta
                            .correo
                            .adjuntos_remotos(&actor, c.id, &c.rfc.documentos(), &servidor.almacen)
                            .await
                            .ok(),
                        Err(_) => None,
                    }
                } else {
                    Some(Vec::new())
                };
                let Some(adjuntos) = adjuntos else {
                    responder(canal, "-ERR [SYS/TEMP] no se pueden leer los adjuntos").await?;
                    continue;
                };
                let datos = match lineas {
                    None => c.rfc.bytes(&adjuntos),
                    Some(n) => {
                        let mut d = c.rfc.cabecera.clone();
                        let cuerpo = c.rfc.cuerpo(&[]);
                        for l in cuerpo.split_inclusive(|b| *b == b'\n').take(n) {
                            d.extend_from_slice(l);
                        }
                        d
                    }
                };
                varias_lineas(canal, &format!("+OK {} bytes", c.rfc.tamano()), &datos).await?;
            }
            "DELE" => match numero(0) {
                Some(i) => {
                    correos[i].borrar = true;
                    responder(canal, "+OK irá a la papelera al salir").await?;
                }
                None => responder(canal, "-ERR no existe ese correo").await?,
            },
            "RSET" => {
                for c in &mut correos {
                    c.borrar = false;
                }
                responder(canal, "+OK").await?;
            }
            "NOOP" => responder(canal, "+OK").await?,
            "CAPA" => {
                let texto = capacidades(servidor, canal);
                responder(canal, &texto).await?;
            }
            "QUIT" => {
                let mut fallidos = 0;
                if correos.iter().any(|c| c.borrar) {
                    match cuenta.actor().await {
                        Ok(actor) => {
                            for c in correos.iter().filter(|c| c.borrar) {
                                if cuenta
                                    .correo
                                    .enviar_a_papelera(&actor, None, c.id)
                                    .await
                                    .is_err()
                                {
                                    fallidos += 1;
                                }
                            }
                        }
                        Err(_) => fallidos = correos.iter().filter(|c| c.borrar).count(),
                    }
                }
                return if fallidos == 0 {
                    responder(canal, "+OK hasta luego").await
                } else {
                    responder(
                        canal,
                        &format!("-ERR {fallidos} correos no se han podido mandar a la papelera"),
                    )
                    .await
                };
            }
            _ => responder(canal, "-ERR orden no válida").await?,
        }
    }
}
