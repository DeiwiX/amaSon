//! Lo que necesitan los programas de correo que leen el buzón por POP3 o IMAP (RNF-17, RF-95).
//!
//! Casos de uso para el servidor POP3 e IMAP del crate `pop3imap`, que solo traduce el
//! protocolo: aquí se comprueban los permisos (`correo.mi_buzon_usar`, como en la aplicación) y
//! se reutilizan las mismas operaciones que la API (marcar, mover, papelera). Solo se ofrece el
//! buzón personal, no los de departamento (RF-93, validado por el Product Owner el 16 dic 2026).
//!
//! Enviar desde el programa (SMTP de envío) solo lo puede quien tiene `correo.programa_enviar`
//! (administración, superadministración y jefes de departamento, pedido del usuario el 14 dic 2026), y con las mismas
//! reglas de destinatarios que en la aplicación ([`ServicioCorreo::enviar_desde_programa`]).

use docs::almacen::Almacen;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::{ErrorNucleo, Resultado};

use crate::borradores::{Borrador, FicheroAdjunto, MAXIMO_ADJUNTOS, MAXIMO_ADJUNTOS_BYTES};
use mail_parser::{MessageParser, MimeHeaders};

use crate::dominio::{self, Carpeta};
use crate::entrada::{AdjuntoRecogido, nombre_de_adjunto};
use crate::mensajes::{Mensaje, NuevoCorreo, completar_pub};
use crate::permiso;
use crate::repositorio::{self as repo, FilaIndice};
use crate::servicio::ServicioCorreo;

/// Una carpeta tal como la ve un programa de correo.
#[derive(Debug, Clone)]
pub struct CarpetaRemota {
    /// Valor de `UIDVALIDITY`: el identificador del buzón, que no cambia.
    pub validez: u32,
    /// Valor de `UIDNEXT`.
    pub siguiente_uid: u32,
    /// Correos por UID, de menor a mayor.
    pub correos: Vec<FilaIndice>,
}

/// Correo en formato estándar que llega del programa de correo, ya leído
/// ([`leer_correo_de_programa`]).
#[derive(Debug, Clone, Default)]
pub struct CorreoLeido {
    pub para: Vec<String>,
    pub cc: Vec<String>,
    pub asunto: String,
    pub cuerpo: String,
    pub en_respuesta_a: Option<String>,
    /// `Message-ID` que puso el programa, para reconocer luego su copia en «Enviados».
    pub message_id: Option<String>,
    pub adjuntos: Vec<AdjuntoRecogido>,
}

impl CorreoLeido {
    /// Ficheros adjuntos para [`CorreoDePrograma`].
    pub fn ficheros(&self) -> Vec<FicheroAdjunto<'_>> {
        self.adjuntos
            .iter()
            .map(AdjuntoRecogido::como_fichero)
            .collect()
    }
}

/// Lee un correo que el programa entrega por SMTP. `destinatarios` son los del sobre
/// (`RCPT TO`): los que figuran en `To` van en «para», los de `Cc` en «copia» y, si queda alguno
/// (copia oculta), se rechaza: el buzón no guarda copias ocultas (RF-93, validado el 16 dic 2026).
pub fn leer_correo_de_programa(
    bruto: &[u8],
    destinatarios: &[String],
) -> Result<CorreoLeido, String> {
    let correo = MessageParser::default()
        .parse(bruto)
        .ok_or_else(|| "el correo no tiene un formato válido".to_string())?;
    let direcciones = |lista: Option<&mail_parser::Address<'_>>| -> Vec<String> {
        lista
            .map(|l| {
                l.iter()
                    .filter_map(|a| a.address())
                    .filter_map(|d| dominio::direccion("para", d).ok())
                    .collect()
            })
            .unwrap_or_default()
    };
    let en_para = direcciones(correo.to());
    let en_cc = direcciones(correo.cc());
    let mut leido = CorreoLeido::default();
    for texto in destinatarios {
        let d = dominio::direccion("para", texto)
            .map_err(|_| format!("dirección no válida: {texto}"))?;
        if en_para.contains(&d) {
            leido.para.push(d);
        } else if en_cc.contains(&d) {
            leido.cc.push(d);
        } else {
            return Err(format!(
                "{d} va en copia oculta (CCO), y amaSón no la admite: ponlo en Para o en CC"
            ));
        }
    }
    leido.asunto = correo
        .subject()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    leido.cuerpo = correo
        .body_text(0)
        .map(|t| t.replace("\r\n", "\n"))
        .unwrap_or_default();
    if leido.cuerpo.trim().is_empty() {
        leido.cuerpo = "(sin texto)".into();
    }
    leido.message_id = correo.message_id().and_then(dominio::message_id);
    leido.en_respuesta_a = correo
        .in_reply_to()
        .as_text_list()
        .and_then(|l| l.first().and_then(|m| dominio::message_id(m)));
    leido.adjuntos = correo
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
    Ok(leido)
}

/// Correo que un trabajador envía desde su programa de correo (SMTP de envío).
#[derive(Debug, Clone, Default)]
pub struct CorreoDePrograma<'a> {
    pub para: &'a [String],
    pub cc: &'a [String],
    pub asunto: &'a str,
    pub cuerpo: &'a str,
    /// `In-Reply-To` del correo: si es de un correo del buzón, el nuevo entra en su conversación.
    pub en_respuesta_a: Option<&'a str>,
    pub adjuntos: &'a [FicheroAdjunto<'a>],
}

impl ServicioCorreo {
    /// Indica si el trabajador puede enviar desde su programa de correo
    /// (permiso `correo.programa_enviar`).
    pub async fn puede_enviar_desde_programa(&self, actor: &Sujeto) -> Resultado<bool> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        Ok(matriz.puede(actor, permiso::PROGRAMA_ENVIAR, None))
    }

    /// Envía desde el buzón personal un correo que llega del programa de correo del trabajador
    /// (permisos `correo.programa_enviar` y `correo.mi_buzon_usar`). Pasa por las mismas
    /// operaciones que la aplicación: mismas reglas de destinatarios (RF-95, RF-96, RN-19,
    /// RN-20), copia en «enviados» y salida por SMTP si va fuera. Con adjuntos se arma como un
    /// borrador; si el envío se rechaza después de guardarlo, el borrador se queda en
    /// «borradores» para no perder nada (RNF-08).
    pub async fn enviar_desde_programa(
        &self,
        actor: &Sujeto,
        almacen: &Almacen,
        correo: &CorreoDePrograma<'_>,
    ) -> Resultado<u64> {
        if !self.puede_enviar_desde_programa(actor).await? {
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::PROGRAMA_ENVIAR.into(),
            });
        }
        if correo.adjuntos.len() > MAXIMO_ADJUNTOS {
            return Err(ErrorNucleo::validacion(
                "adjunto",
                format!("un correo admite hasta {MAXIMO_ADJUNTOS} adjuntos"),
            ));
        }
        let total: u64 = correo
            .adjuntos
            .iter()
            .map(|a| a.contenido.len() as u64)
            .sum();
        if total > MAXIMO_ADJUNTOS_BYTES {
            return Err(ErrorNucleo::validacion(
                "adjunto",
                "los adjuntos de un correo no pueden pasar de 25 MB en total",
            ));
        }
        let responde_a = match correo.en_respuesta_a.and_then(dominio::message_id) {
            Some(mid) => {
                let mut conexion = self.pool.acquire().await?;
                // Crea el buzón si aún no existe, como al abrirlo.
                self.mi_buzon(actor).await?;
                let buzon = self.buzon_remoto(&mut conexion, actor).await?;
                repo::id_por_message_id(&mut conexion, buzon, &mid).await?
            }
            None => None,
        };
        if correo.adjuntos.is_empty() {
            return self
                .enviar(
                    actor,
                    &NuevoCorreo {
                        para: correo.para,
                        cc: correo.cc,
                        asunto: correo.asunto,
                        cuerpo: correo.cuerpo,
                        responde_a,
                        desde: None,
                    },
                )
                .await;
        }
        let borrador = self
            .crear_borrador(
                actor,
                &Borrador {
                    para: correo.para,
                    cc: correo.cc,
                    asunto: correo.asunto,
                    cuerpo: correo.cuerpo,
                    responde_a,
                    desde: None,
                },
            )
            .await?;
        for adjunto in correo.adjuntos {
            self.adjuntar(actor, None, borrador, almacen, adjunto)
                .await?;
        }
        self.enviar_borrador(actor, None, borrador).await
    }

    /// Comprueba que el trabajador puede usar su buzón y lo crea si aún no lo tiene (lo mismo
    /// que al abrirlo en la aplicación). Devuelve su dirección.
    pub async fn abrir_buzon_remoto(&self, actor: &Sujeto) -> Resultado<String> {
        Ok(self.mi_buzon(actor).await?.direccion)
    }

    async fn buzon_remoto(
        &self,
        conexion: &mut sqlx::MySqlConnection,
        actor: &Sujeto,
    ) -> Resultado<u64> {
        self.buzon_existente(conexion, actor, None)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("buzón".into()))
    }

    /// Correos de una carpeta del buzón personal (permiso `correo.mi_buzon_usar`).
    pub async fn carpeta_remota(
        &self,
        actor: &Sujeto,
        carpeta: Carpeta,
    ) -> Resultado<CarpetaRemota> {
        let mut conexion = self.pool.acquire().await?;
        let buzon = self.buzon_remoto(&mut conexion, actor).await?;
        let correos = repo::indice_carpeta(&mut conexion, buzon, carpeta.como_texto()).await?;
        let siguiente_uid = repo::siguiente_uid(&mut conexion, buzon)
            .await?
            .max(correos.last().map_or(1, |c| c.uid_imap.saturating_add(1)));
        Ok(CarpetaRemota {
            validez: u32::try_from(buzon).unwrap_or(u32::MAX),
            siguiente_uid,
            correos,
        })
    }

    /// Varios correos del buzón personal con su texto completo, en el orden de `ids`
    /// (permiso `correo.mi_buzon_usar`). Los que ya no están en el buzón no vienen.
    pub async fn correos_remotos(&self, actor: &Sujeto, ids: &[u64]) -> Resultado<Vec<Mensaje>> {
        let mut conexion = self.pool.acquire().await?;
        let buzon = self.buzon_remoto(&mut conexion, actor).await?;
        let mut todos = Vec::with_capacity(ids.len());
        // En tandas, para no armar consultas enormes.
        for tanda in ids.chunks(200) {
            let filas = repo::mensajes_de_buzon(&mut conexion, buzon, tanda).await?;
            todos.extend(completar_pub(&mut conexion, filas).await?);
        }
        todos.sort_by_key(|m| ids.iter().position(|i| *i == m.id));
        Ok(todos)
    }

    /// Contenido de los adjuntos de un correo del buzón personal, en el orden pedido.
    pub async fn adjuntos_remotos(
        &self,
        actor: &Sujeto,
        mensaje_id: u64,
        documentos: &[u64],
        almacen: &Almacen,
    ) -> Resultado<Vec<Vec<u8>>> {
        let mut contenidos = Vec::with_capacity(documentos.len());
        for d in documentos {
            let (_, bytes) = self
                .descargar_adjunto(actor, None, mensaje_id, *d, almacen)
                .await?;
            contenidos.push(bytes);
        }
        Ok(contenidos)
    }
}
