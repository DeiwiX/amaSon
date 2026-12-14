//! Recogida por POP3 del correo que llega de fuera (RF-95, RF-98, RF-99, RN-20).
//!
//! El servidor de correo de amaSón recibe el correo dirigido a sus direcciones y lo guarda en una
//! cuenta POP3. Esta parte la lee cada poco: cada correo pasa por la misma entrada que el
//! formulario público «Escribir a amaSón» ([`ServicioCorreo::recibir_externo_con`]), es decir,
//! por el filtro de spam y las reglas, y llega al buzón del trabajador si quien escribe es un
//! colaborador validado o a la cola de solicitudes si no está registrado. Lo recogido se borra
//! del servidor POP3; lo que no es para amaSón o no se puede leer se deja allí (RNF-08).
//!
//! - Si responde a un correo enviado desde amaSón (`In-Reply-To`, `References`), entra en la
//!   misma conversación.
//! - Los correos que amaSón ha enviado (su `Message-ID` termina en `@amason>`) no se recogen,
//!   aunque el servidor de pruebas los guarde en la misma cuenta.
//! - **[PROVISIONAL]** Los adjuntos de fuera no se guardan todavía: el texto del correo avisa
//!   de cuántos traía.
//!
//! **[PROPUESTA]** Lo pidió el usuario el 14 dic 2026 y choca con PI-86 («el correo se simula»):
//! sin `AMASON_POP3_SERVIDOR` el correo de fuera solo entra por el formulario público.

use std::collections::HashSet;

use ident::interfaz;
use mail_parser::{HeaderValue, MessageParser};
use nucleo::config::ConfigServidorCorreo;
use nucleo::{ErrorNucleo, Resultado};

use crate::dominio;
use crate::mensajes::{Cabeceras, CorreoExterno};
use crate::pop3::Pop3;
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
    /// borrado del servidor POP3.
    pub recogidos: u32,
    /// Se dejan en el servidor: no son para amaSón, son suyos o no se pueden leer.
    pub omitidos: u32,
}

/// Correo leído del servidor, ya interpretado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorreoRecogido {
    pub nombre: String,
    pub email: String,
    /// Direcciones a las que va: `To`, `Cc`, `Delivered-To` y `X-Original-To`.
    pub destinatarios: Vec<String>,
    pub asunto: String,
    pub cuerpo: String,
    pub cabeceras: Cabeceras,
    /// Lo envió el propio amaSón.
    pub propio: bool,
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
    for cabecera in ["Delivered-To", "X-Original-To"] {
        for valor in correo.header_values(cabecera) {
            if let Some(t) = valor.as_text() {
                anadir(t);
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
    let adjuntos = correo.attachment_count();
    if adjuntos > 0 {
        cuerpo.push_str(&format!(
            "\n\n[Traía {adjuntos} adjunto(s) que no se han guardado: todavía no se admiten adjuntos del correo de fuera.]"
        ));
    }
    let cuerpo: String = cuerpo.chars().take(dominio::MAXIMO_CUERPO).collect();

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
    })
}

impl ServicioCorreo {
    /// Recoge el correo de la cuenta POP3 configurada (`AMASON_POP3_*`). No comprueba permisos:
    /// lo llama el propio servidor. `vistos` guarda, entre pasadas, los identificadores de lo
    /// que se ha dejado en el servidor, para no volver a descargarlo.
    pub async fn recoger_pop3(
        &self,
        cfg: &ConfigServidorCorreo,
        vistos: &mut HashSet<String>,
    ) -> Resultado<ResumenEntrada> {
        let mut pop3 = Pop3::conectar(cfg).await?;
        let resultado = self.recoger(&mut pop3, vistos).await;
        // Al cerrar, el servidor borra lo ya recogido; también si la pasada ha fallado a medias.
        let cierre = pop3.cerrar().await;
        let resumen = resultado?;
        cierre?;
        Ok(resumen)
    }

    async fn recoger(
        &self,
        pop3: &mut Pop3,
        vistos: &mut HashSet<String>,
    ) -> Resultado<ResumenEntrada> {
        let mut resumen = ResumenEntrada::default();
        let tamanos = pop3.tamanos().await?;
        let mut procesados = 0;
        for (numero, uid) in pop3.identificadores().await? {
            if vistos.contains(&uid) {
                continue;
            }
            if procesados == POR_PASADA {
                break;
            }
            procesados += 1;
            let tamano = tamanos
                .iter()
                .find(|(n, _)| *n == numero)
                .map_or(0, |(_, t)| *t);
            if tamano > TAMANO_MAXIMO {
                tracing::warn!(%uid, tamano, "correo POP3 demasiado grande: se deja en el servidor");
                vistos.insert(uid);
                resumen.omitidos += 1;
                continue;
            }
            let bruto = pop3
                .descargar(
                    numero,
                    usize::try_from(TAMANO_MAXIMO * 2).unwrap_or(usize::MAX),
                )
                .await?;
            let Some(correo) = interpretar(&bruto) else {
                tracing::warn!(%uid, "correo POP3 ilegible: se deja en el servidor");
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
            let recepcion = self
                .recibir_externo_con(
                    &CorreoExterno {
                        nombre: &correo.nombre,
                        email: &correo.email,
                        telefono: None,
                        para: &para,
                        asunto: &correo.asunto,
                        cuerpo: &correo.cuerpo,
                    },
                    &correo.cabeceras,
                )
                .await;
            match recepcion {
                Ok(r) => {
                    tracing::info!(%uid, recepcion = ?r, "correo recogido por POP3");
                    pop3.borrar(numero).await?;
                    resumen.recogidos += 1;
                }
                Err(ErrorNucleo::Validacion { .. }) => {
                    tracing::warn!(%uid, "correo POP3 no válido: se deja en el servidor");
                    vistos.insert(uid);
                    resumen.omitidos += 1;
                }
                Err(e) => return Err(e),
            }
        }
        Ok(resumen)
    }

    /// La primera dirección que es de un trabajador o de un buzón de departamento activo.
    async fn primera_direccion_interna(&self, direcciones: &[String]) -> Resultado<Option<String>> {
        let mut conexion = self.pool.acquire().await?;
        for d in direcciones {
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
        Ok(None)
    }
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
    fn reconoce_lo_enviado_por_amason_y_lo_ilegible() {
        let propio = CORREO.replace("<abc123@norte.example>", "<9f9f@amason>");
        assert!(interpretar(propio.as_bytes()).expect("válido").propio);
        assert_eq!(interpretar(b"esto no es un correo"), None);
    }
}
