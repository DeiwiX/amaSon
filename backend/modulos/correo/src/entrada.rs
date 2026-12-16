//! Recogida por POP3 o IMAP del correo que llega de fuera (RF-95, RF-98, RF-99, RN-20, RNF-17).
//!
//! El servidor de correo de amaSón recibe el correo dirigido a sus direcciones y lo guarda en una
//! cuenta POP3 o IMAP. Esta parte la lee cada poco: cada correo pasa por la misma entrada que el
//! formulario público «Escribir a amaSón» ([`ServicioCorreo::recibir_externo_con`]), es decir,
//! por el filtro de spam y las reglas, y llega al buzón del trabajador si quien escribe es un
//! colaborador validado o a la cola de solicitudes si no está registrado. Lo recogido se borra
//! del servidor; lo que no es para amaSón o no se puede leer se deja allí (RNF-08).
//!
//! - Si responde a un correo enviado desde amaSón (`In-Reply-To`, `References`), entra en la
//!   misma conversación.
//! - Los correos que amaSón ha enviado (su `Message-ID` termina en `@amason>`) no se recogen,
//!   aunque el servidor de pruebas los guarde en la misma cuenta.
//! - Los adjuntos se guardan en la gestión documental, como los de los borradores, con los
//!   mismos límites (PI-88, validados el 16 dic 2026): 20 ficheros y 25 MB. Lo que no cabe se
//!   avisa en el texto. Los de un remitente no registrado no se guardan: la solicitud solo dice
//!   cuántos traía, hasta que se acepte (RF-98).
//!
//! Con una sola cuenta real ([`crate::publica`]) el destinatario sale de la etiqueta tras el
//! «+» de la dirección (`cuenta+ana@…` va al buzón de `ana@…`).
//!
//! Lo pidió el usuario el 14 dic 2026 y el Product Owner decidió el 16 dic 2026 que el correo debe
//! poder hablar con el exterior (PI-86): sin `AMASON_POP3_SERVIDOR` ni `AMASON_IMAP_SERVIDOR` el
//! correo de fuera solo entra por el formulario público.

use std::collections::HashSet;

use docs::almacen::Almacen;
use ident::interfaz;
use mail_parser::{HeaderValue, MessageParser, MimeHeaders};
use nucleo::config::ConfigServidorCorreo;
use nucleo::{ErrorNucleo, Resultado};

use crate::borradores::FicheroAdjunto;
use crate::dominio;
use crate::imap::Imap;
use crate::mensajes::{Cabeceras, CorreoExterno};
use crate::pop3::Pop3;
use crate::publica::{self, DestinoPublico};
use crate::repositorio as repo;
use crate::servicio::ServicioCorreo;

/// Correos que se recogen como mucho en una pasada.
const POR_PASADA: usize = 50;
/// Tamaño máximo de un correo que se recoge. **[PROVISIONAL]**, como el de los adjuntos.
pub const TAMANO_MAXIMO: u64 = 30 * 1024 * 1024;

/// Resultado de una pasada de recogida.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResumenEntrada {
    /// Han entrado en amaSón (buzón, solicitud, spam o descartados por el filtro) y se han
    /// borrado del servidor.
    pub recogidos: u32,
    /// Se dejan en el servidor: no son para amaSón, son suyos o no se pueden leer.
    pub omitidos: u32,
}

/// Correo leído del servidor, ya interpretado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorreoRecogido {
    pub nombre: String,
    pub email: String,
    /// Direcciones a las que va: `To`, `Cc` y las de las cabeceras de entrega y de reenvío
    /// (`Delivered-To`, `X-Original-To`, `Envelope-To`, `X-Forwarded-To`, `X-Forwarded-For`).
    pub destinatarios: Vec<String>,
    pub asunto: String,
    pub cuerpo: String,
    pub cabeceras: Cabeceras,
    /// Lo envió el propio amaSón.
    pub propio: bool,
    /// Ficheros adjuntos, en el orden del correo.
    pub adjuntos: Vec<AdjuntoRecogido>,
}

/// Fichero adjunto a un correo de fuera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdjuntoRecogido {
    pub nombre: String,
    pub tipo_mime: Option<String>,
    pub contenido: Vec<u8>,
}

impl AdjuntoRecogido {
    pub fn como_fichero(&self) -> FicheroAdjunto<'_> {
        FicheroAdjunto {
            nombre: &self.nombre,
            tipo_mime: self.tipo_mime.as_deref(),
            contenido: &self.contenido,
        }
    }
}

/// Nombre que se puede guardar en la gestión documental: sin rutas, barras ni caracteres de
/// control. Sin nombre, `adjunto-<n>` con la extensión del tipo si se conoce.
pub(crate) fn nombre_de_adjunto(
    nombre: Option<&str>,
    tipo: Option<&str>,
    posicion: usize,
) -> String {
    let base = nombre
        .map(|n| n.rsplit(['/', '\\']).next().unwrap_or(n))
        .map(|n| {
            n.chars()
                .filter(|c| !c.is_control())
                .collect::<String>()
                .trim()
                .to_string()
        })
        .filter(|n| !n.is_empty() && n != "." && n != "..");
    let nombre = base.unwrap_or_else(|| {
        let extension = match tipo.unwrap_or("") {
            "application/pdf" => ".pdf",
            "image/png" => ".png",
            "image/jpeg" => ".jpg",
            "image/gif" => ".gif",
            "text/plain" => ".txt",
            "text/html" => ".html",
            "text/csv" => ".csv",
            "message/rfc822" => ".eml",
            _ => "",
        };
        format!("adjunto-{posicion}{extension}")
    });
    nombre.chars().take(255).collect()
}

/// Interpreta un correo en formato estándar. `None` si no tiene remitente válido.
pub fn interpretar(bruto: &[u8]) -> Option<CorreoRecogido> {
    let correo = MessageParser::default().parse(bruto)?;
    let de = correo.from()?.first()?;
    let email = dominio::direccion("email", de.address()?).ok()?;
    let nombre = de
        .name()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .unwrap_or(&email)
        .chars()
        .take(150)
        .collect::<String>();

    let mut destinatarios: Vec<String> = Vec::new();
    let mut anadir = |texto: &str| {
        let limpio = texto
            .rsplit_once('<')
            .map_or(texto, |(_, d)| d.trim_end_matches('>'));
        if let Ok(d) = dominio::direccion("para", limpio)
            && !destinatarios.contains(&d)
        {
            destinatarios.push(d);
        }
    };
    for lista in [correo.to(), correo.cc()].into_iter().flatten() {
        for a in lista.iter() {
            if let Some(d) = a.address() {
                anadir(d);
            }
        }
    }
    // Las que dejan los servidores y los reenvíos (por ejemplo, el de un dominio propio a una
    // cuenta de Gmail): sirven cuando la dirección no figura en To ni en Cc.
    for cabecera in [
        "Delivered-To",
        "X-Original-To",
        "Envelope-To",
        "X-Forwarded-To",
        "X-Forwarded-For",
    ] {
        for valor in correo.header_values(cabecera) {
            if let Some(t) = valor.as_text() {
                for parte in t.split([',', ' ', '\t']).filter(|p| p.contains('@')) {
                    anadir(parte);
                }
            }
        }
    }

    let message_id = correo.message_id().and_then(dominio::message_id);
    let propio = message_id
        .as_deref()
        .is_some_and(|m| m.ends_with("@amason>"));
    let mut referencias: Vec<String> = Vec::new();
    for valor in [correo.in_reply_to(), correo.references()] {
        if let HeaderValue::Text(_) | HeaderValue::TextList(_) = valor {
            for r in valor.as_text_list().unwrap_or_default() {
                if let Some(m) = dominio::message_id(r)
                    && !referencias.contains(&m)
                {
                    referencias.push(m);
                }
            }
        }
    }

    let asunto: String = correo
        .subject()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(dominio::MAXIMO_ASUNTO)
        .collect();
    let mut cuerpo = correo
        .body_text(0)
        .map(|t| t.replace("\r\n", "\n"))
        .unwrap_or_default();
    if cuerpo.trim().is_empty() {
        cuerpo = "(sin texto)".into();
    }
    let cuerpo: String = cuerpo.chars().take(dominio::MAXIMO_CUERPO).collect();
    let adjuntos = correo
        .attachments()
        .enumerate()
        .filter(|(_, parte)| !parte.contents().is_empty())
        .map(|(i, parte)| {
            let tipo = parte.content_type().map(|t| match t.subtype() {
                Some(sub) => format!("{}/{sub}", t.ctype()).to_ascii_lowercase(),
                None => t.ctype().to_ascii_lowercase(),
            });
            AdjuntoRecogido {
                nombre: nombre_de_adjunto(parte.attachment_name(), tipo.as_deref(), i + 1),
                tipo_mime: tipo,
                contenido: parte.contents().to_vec(),
            }
        })
        .collect();

    Some(CorreoRecogido {
        nombre,
        email,
        destinatarios,
        asunto: asunto.trim().to_string(),
        cuerpo,
        cabeceras: Cabeceras {
            message_id,
            referencias,
        },
        propio,
        adjuntos,
    })
}

/// Correo que espera en el servidor de fuera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pendiente {
    /// Número (POP3) o UID (IMAP) con el que se pide y se borra en esta sesión.
    pub numero: u32,
    /// Identificador que no cambia entre sesiones, para no volver a descargarlo.
    pub clave: String,
    pub tamano: u64,
}

/// Cuenta de correo de fuera de la que se recoge (POP3 o IMAP).
pub(crate) trait FuenteCorreo {
    async fn pendientes(&mut self) -> Resultado<Vec<Pendiente>>;
    async fn descargar(&mut self, numero: u32, maximo: usize) -> Resultado<Vec<u8>>;
    /// Marca el correo para borrarlo; se borra al cerrar.
    async fn borrar(&mut self, numero: u32) -> Resultado<()>;
    async fn cerrar(self) -> Resultado<()>;
}

impl ServicioCorreo {
    /// Recoge el correo de la cuenta POP3 configurada (`AMASON_POP3_*`). No comprueba permisos:
    /// lo llama el propio servidor. `vistos` guarda, entre pasadas, los identificadores de lo
    /// que se ha dejado en el servidor, para no volver a descargarlo. Los adjuntos se guardan en
    /// `almacen`.
    pub async fn recoger_pop3(
        &self,
        cfg: &ConfigServidorCorreo,
        almacen: &Almacen,
        vistos: &mut HashSet<String>,
    ) -> Resultado<ResumenEntrada> {
        let pop3 = Pop3::conectar(cfg).await?;
        self.recoger_de(pop3, almacen, vistos, "POP3").await
    }

    /// Como [`Self::recoger_pop3`], de la carpeta `carpeta` de una cuenta IMAP
    /// (`AMASON_IMAP_*`).
    pub async fn recoger_imap(
        &self,
        cfg: &ConfigServidorCorreo,
        carpeta: &str,
        almacen: &Almacen,
        vistos: &mut HashSet<String>,
    ) -> Resultado<ResumenEntrada> {
        let imap = Imap::conectar(cfg, carpeta).await?;
        self.recoger_de(imap, almacen, vistos, "IMAP").await
    }

    async fn recoger_de(
        &self,
        mut fuente: impl FuenteCorreo,
        almacen: &Almacen,
        vistos: &mut HashSet<String>,
        protocolo: &'static str,
    ) -> Resultado<ResumenEntrada> {
        let resultado = self.recoger(&mut fuente, almacen, vistos, protocolo).await;
        // Al cerrar, el servidor borra lo ya recogido; también si la pasada ha fallado a medias.
        let cierre = fuente.cerrar().await;
        let resumen = resultado?;
        cierre?;
        Ok(resumen)
    }

    async fn recoger(
        &self,
        fuente: &mut impl FuenteCorreo,
        almacen: &Almacen,
        vistos: &mut HashSet<String>,
        protocolo: &'static str,
    ) -> Resultado<ResumenEntrada> {
        let mut resumen = ResumenEntrada::default();
        let mut procesados = 0;
        for Pendiente {
            numero,
            clave: uid,
            tamano,
        } in fuente.pendientes().await?
        {
            if vistos.contains(&uid) {
                continue;
            }
            if procesados == POR_PASADA {
                break;
            }
            procesados += 1;
            if tamano > TAMANO_MAXIMO {
                tracing::warn!(%uid, tamano, protocolo, "correo demasiado grande: se deja en el servidor");
                vistos.insert(uid);
                resumen.omitidos += 1;
                continue;
            }
            let bruto = fuente
                .descargar(
                    numero,
                    usize::try_from(TAMANO_MAXIMO * 2).unwrap_or(usize::MAX),
                )
                .await?;
            let Some(correo) = interpretar(&bruto) else {
                tracing::warn!(%uid, protocolo, "correo ilegible: se deja en el servidor");
                vistos.insert(uid);
                resumen.omitidos += 1;
                continue;
            };
            if correo.propio {
                vistos.insert(uid);
                resumen.omitidos += 1;
                continue;
            }
            let Some(para) = self
                .primera_direccion_interna(&correo.destinatarios)
                .await?
            else {
                vistos.insert(uid);
                resumen.omitidos += 1;
                continue;
            };
            let adjuntos: Vec<FicheroAdjunto<'_>> = correo
                .adjuntos
                .iter()
                .map(AdjuntoRecogido::como_fichero)
                .collect();
            let recepcion = self
                .recibir_externo_con_adjuntos(
                    &CorreoExterno {
                        nombre: &correo.nombre,
                        email: &correo.email,
                        telefono: None,
                        para: &para,
                        asunto: &correo.asunto,
                        cuerpo: &correo.cuerpo,
                    },
                    &correo.cabeceras,
                    &adjuntos,
                    almacen,
                )
                .await;
            match recepcion {
                Ok(r) => {
                    tracing::info!(%uid, recepcion = ?r, protocolo, "correo recogido");
                    fuente.borrar(numero).await?;
                    resumen.recogidos += 1;
                }
                Err(ErrorNucleo::Validacion { .. }) => {
                    tracing::warn!(%uid, protocolo, "correo no válido: se deja en el servidor");
                    vistos.insert(uid);
                    resumen.omitidos += 1;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(resumen)
    }

    /// La primera dirección que es de un trabajador o de un buzón de departamento activo. Con
    /// una cuenta pública ([`crate::publica`]), también la que lleva la etiqueta de uno de ellos
    /// o, sin etiqueta, el buzón general. Si va a la cuenta pública pero no a ningún buzón
    /// (etiqueta que no es de nadie, o sin etiqueta ni buzón general), se devuelve esa dirección
    /// tal cual: el correo entra igualmente y lo reciben los rangos superiores (pedido del
    /// usuario del 15 dic 2026), en lugar de quedarse en el servidor sin que nadie lo vea.
    async fn primera_direccion_interna(&self, direcciones: &[String]) -> Resultado<Option<String>> {
        let mut conexion = self.pool.acquire().await?;
        let mut de_la_cuenta: Option<String> = None;
        for d in direcciones {
            if let Some(publica) = &self.publica
                && let Some(destino) = publica.destino(d)
            {
                let interna = match destino {
                    DestinoPublico::General(general) => general,
                    DestinoPublico::Etiqueta(e) => {
                        direccion_por_etiqueta(&mut conexion, &e).await?
                    }
                };
                match interna {
                    Some(i) => return Ok(Some(i)),
                    None => {
                        de_la_cuenta.get_or_insert_with(|| d.clone());
                        continue;
                    }
                }
            }
            if interfaz::trabajador_por_correo(&mut conexion, d)
                .await?
                .is_some()
                || repo::buzon_de_departamento_por_direccion(&mut conexion, d)
                    .await?
                    .is_some()
            {
                return Ok(Some(d.clone()));
            }
        }
        Ok(de_la_cuenta)
    }
}

/// La dirección interna del trabajador o del buzón de departamento activo con esa etiqueta
/// ([`publica::etiqueta`]). `None` si no hay ninguno o si hay más de uno: así no se entrega a
/// quien no es.
async fn direccion_por_etiqueta(
    conexion: &mut sqlx::MySqlConnection,
    buscada: &str,
) -> Resultado<Option<String>> {
    let texto = format!("{buscada}@");
    let mut halladas: Vec<String> = interfaz::buscar_trabajadores(conexion, Some(&texto), 200)
        .await?
        .into_iter()
        .map(|t| t.correo.to_lowercase())
        .chain(
            repo::buscar_buzones_de_departamento(conexion, Some(&texto), 200)
                .await?
                .into_iter()
                .map(|b| b.direccion),
        )
        .filter(|d| publica::etiqueta(d) == buscada)
        .collect();
    halladas.sort();
    halladas.dedup();
    if halladas.len() > 1 {
        tracing::warn!(
            etiqueta = buscada,
            "la etiqueta es de varios buzones: el correo se deja en el servidor"
        );
        return Ok(None);
    }
    Ok(halladas.pop())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CORREO: &str = "From: \"Logística Norte, S.L.\" <Ventas@Norte.example>\r\n\
To: Ana <ana@amason.example>, otro@fuera.example\r\n\
Cc: compras@amason.example\r\n\
Subject: =?UTF-8?Q?Presupuesto_de_env=C3=ADos?=\r\n\
Message-ID: <abc123@norte.example>\r\n\
In-Reply-To: <f00@amason>\r\n\
References: <f00@amason> <bar@amason>\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Hola, ¿nos mandáis el presupuesto?\r\n";

    #[test]
    fn interpreta_remitente_destinatarios_y_conversacion() {
        let c = interpretar(CORREO.as_bytes()).expect("correo válido");
        assert_eq!(c.email, "ventas@norte.example");
        assert_eq!(c.nombre, "Logística Norte, S.L.");
        assert_eq!(
            c.destinatarios,
            vec![
                "ana@amason.example",
                "otro@fuera.example",
                "compras@amason.example"
            ]
        );
        assert_eq!(c.asunto, "Presupuesto de envíos");
        assert!(c.cuerpo.starts_with("Hola, ¿nos mandáis"));
        assert_eq!(
            c.cabeceras.message_id.as_deref(),
            Some("<abc123@norte.example>")
        );
        assert_eq!(
            c.cabeceras.referencias,
            vec!["<f00@amason>", "<bar@amason>"]
        );
        assert!(!c.propio);
    }

    #[test]
    fn saca_los_adjuntos_con_nombre_y_tipo() {
        let correo = "From: socio@norte.example\r\n\
To: ana@amason.example\r\n\
Subject: Con adjuntos\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=\"XX\"\r\n\
\r\n\
--XX\r\n\
Content-Type: text/plain; charset=utf-8\r\n\
\r\n\
Os mando la factura.\r\n\
--XX\r\n\
Content-Type: application/pdf; name=\"=?UTF-8?Q?factura_n=C2=BA_7.pdf?=\"\r\n\
Content-Disposition: attachment; filename=\"=?UTF-8?Q?factura_n=C2=BA_7.pdf?=\"\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
JVBERi0xLjQ=\r\n\
--XX\r\n\
Content-Type: image/png\r\n\
Content-Disposition: attachment; filename=\"../../etc/logo.png\"\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
iVBORw==\r\n\
--XX\r\n\
Content-Type: application/octet-stream\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
AAEC\r\n\
--XX--\r\n";
        let c = interpretar(correo.as_bytes()).expect("correo válido");
        assert!(c.cuerpo.starts_with("Os mando la factura."));
        assert_eq!(c.adjuntos.len(), 3);
        assert_eq!(c.adjuntos[0].nombre, "factura nº 7.pdf");
        assert_eq!(c.adjuntos[0].tipo_mime.as_deref(), Some("application/pdf"));
        assert_eq!(c.adjuntos[0].contenido, b"%PDF-1.4");
        // Sin rutas: solo el nombre del fichero.
        assert_eq!(c.adjuntos[1].nombre, "logo.png");
        // Sin nombre: uno con su posición.
        assert_eq!(c.adjuntos[2].nombre, "adjunto-3");
        assert_eq!(c.adjuntos[2].contenido, vec![0, 1, 2]);
    }

    #[test]
    fn saca_la_direccion_original_de_un_reenvio() {
        let correo = "From: socio@norte.example\r\n\
To: equipo@norte.example\r\n\
Delivered-To: amason.erp@gmail.com\r\n\
X-Forwarded-For: ana.lopez@amason.es amason.erp@gmail.com\r\n\
Subject: Copia oculta\r\n\
\r\n\
Hola.\r\n";
        let c = interpretar(correo.as_bytes()).expect("correo válido");
        assert_eq!(
            c.destinatarios,
            vec![
                "equipo@norte.example",
                "amason.erp@gmail.com",
                "ana.lopez@amason.es"
            ]
        );
    }

    #[test]
    fn reconoce_lo_enviado_por_amason_y_lo_ilegible() {
        let propio = CORREO.replace("<abc123@norte.example>", "<9f9f@amason>");
        assert!(interpretar(propio.as_bytes()).expect("válido").propio);
        assert_eq!(interpretar(b"esto no es un correo"), None);
    }
}
