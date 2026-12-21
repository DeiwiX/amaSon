//! Envío por SMTP de los correos a direcciones de fuera (RF-96, RNF-08).
//!
//! Al enviar un correo a un colaborador validado o a un contacto de confianza, el envío deja la
//! copia en «enviados» y una fila en la cola `correo_salida` dentro de la misma transacción
//! ([`crate::mensajes`]). Esta parte vacía la cola: arma el correo en formato estándar (MIME, con
//! sus adjuntos) y lo entrega al servidor SMTP configurado. Si falla, lo vuelve a intentar más
//! tarde; nada se pierde aunque el servidor SMTP esté caído (RNF-08).
//!
//! Lo que va a trabajadores no sale de la red local: lo entrega el servidor SMTP propio
//! ([`crate::interna`]).
//!
//! El envío real lo pidió el usuario el 14 dic 2026 y el Product Owner decidió el 16 dic 2026 que
//! el correo debe poder hablar con el exterior (PI-86, RNF-18): sin `AMASON_SMTP_SERVIDOR` no se
//! envía nada y la cola se queda en «pendiente». Los reintentos (10, con espera creciente hasta una hora) son
//! **[PROVISIONAL]**: ningún requisito los fija.

use std::time::{Duration, SystemTime};

use chrono::{TimeDelta, Utc};
use docs::almacen::Almacen;
use lettre::address::{Address, Envelope};
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::config::{ConfigServidorCorreo, SeguridadCorreo};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::publica::CuentaPublica;
use crate::repositorio::{self as repo, FilaSalida};
use crate::servicio::ServicioCorreo;

/// Intentos antes de dar un envío por fallido. **[PROVISIONAL]**
pub const MAXIMO_INTENTOS: i16 = 10;
/// Correos que se envían como mucho en una pasada.
const POR_PASADA: u32 = 50;
/// Espera máxima entre dos intentos.
const ESPERA_MAXIMA: Duration = Duration::from_secs(3600);

/// Conexión con el servidor SMTP.
#[derive(Clone)]
pub struct EnviadorSmtp {
    transporte: AsyncSmtpTransport<Tokio1Executor>,
}

impl std::fmt::Debug for EnviadorSmtp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EnviadorSmtp")
    }
}

impl EnviadorSmtp {
    /// Prepara el envío con la configuración `AMASON_SMTP_*`. No abre conexión todavía.
    pub fn new(cfg: &ConfigServidorCorreo) -> Resultado<Self> {
        let servidor = cfg.servidor.as_str();
        let mal = |e: lettre::transport::smtp::Error| {
            ErrorNucleo::validacion("AMASON_SMTP_SERVIDOR", e.to_string())
        };
        let constructor = match cfg.seguridad {
            SeguridadCorreo::Ninguna => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(servidor)
            }
            SeguridadCorreo::StartTls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(servidor).map_err(mal)?
            }
            SeguridadCorreo::Tls => {
                AsyncSmtpTransport::<Tokio1Executor>::relay(servidor).map_err(mal)?
            }
        };
        let mut constructor = constructor
            .port(cfg.puerto)
            .timeout(Some(Duration::from_secs(30)));
        if let (Some(usuario), Some(clave)) = (&cfg.usuario, &cfg.clave) {
            constructor = constructor.credentials(Credentials::new(usuario.clone(), clave.clone()));
        }
        Ok(Self {
            transporte: constructor.build(),
        })
    }

    /// Entrega un correo al servidor. El error dice si es definitivo (respuesta 5xx).
    async fn enviar(&self, correo: Message) -> Result<(), (String, bool)> {
        self.transporte
            .send(correo)
            .await
            .map(|_| ())
            .map_err(|e| (e.to_string(), e.is_permanent()))
    }
}

/// Resultado de una pasada por la cola de salida.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResumenSalida {
    pub enviados: u32,
    /// Han fallado y se volverán a intentar.
    pub reintentos: u32,
    /// Han fallado del todo: quedan en `error`.
    pub fallidos: u32,
}

/// Cuánto esperar antes del intento siguiente: 1, 2, 4… minutos, hasta una hora.
pub fn espera_tras(intentos: i16) -> Duration {
    let exponente = u32::try_from(intentos.clamp(1, 7) - 1).unwrap_or(0);
    Duration::from_secs(60 * 2u64.pow(exponente)).min(ESPERA_MAXIMA)
}

impl ServicioCorreo {
    /// Envía por SMTP los correos de la cola que toca enviar. No comprueba permisos: lo llama el
    /// propio servidor, no una persona. Cada correo va en su transacción, así que dos servidores
    /// a la vez no envían el mismo.
    pub async fn enviar_cola(
        &self,
        smtp: &EnviadorSmtp,
        almacen: &Almacen,
    ) -> Resultado<ResumenSalida> {
        let mut resumen = ResumenSalida::default();
        for _ in 0..POR_PASADA {
            let mut tx = self.pool.begin().await?;
            let ahora = Utc::now();
            let Some(fila) = repo::siguiente_salida(&mut tx, ahora).await? else {
                break;
            };
            let resultado =
                match armar_de_cola(&mut tx, almacen, &fila, self.publica.as_deref()).await {
                    Ok(correo) => smtp.enviar(correo).await,
                    Err(e @ ErrorNucleo::Validacion { .. }) => Err((e.to_string(), true)),
                    Err(e) => Err((e.to_string(), false)),
                };
            let momento = Utc::now();
            let para: serde_json::Value =
                serde_json::from_str(&fila.destinatarios).unwrap_or_default();
            // Correo enviado al exterior, con éxito o sin él (hoja del cliente, bloque 4). Sin
            // asunto ni texto (PI-112).
            let apunte = Apunte::new(crate::CODIGO, Accion::Envio, "correo_mensaje")
                .con_entidad_id(fila.mensaje_id);
            match resultado {
                Ok(()) => {
                    repo::salida_enviada(&mut tx, fila.id, momento).await?;
                    auditoria::registrar(
                        &mut tx,
                        &apunte.con_despues(json!({ "canal": "smtp_exterior", "para": para })),
                    )
                    .await?;
                    resumen.enviados += 1;
                }
                Err((error, permanente)) => {
                    let definitivo = permanente || fila.intentos + 1 >= MAXIMO_INTENTOS;
                    let proximo = momento
                        + TimeDelta::from_std(espera_tras(fila.intentos + 1))
                            .unwrap_or(TimeDelta::hours(1));
                    repo::salida_fallida(&mut tx, fila.id, &error, definitivo, proximo, momento)
                        .await?;
                    tracing::warn!(salida = fila.id, %error, definitivo, "no se pudo enviar un correo por SMTP");
                    if definitivo {
                        auditoria::registrar(
                            &mut tx,
                            &apunte
                                .con_despues(json!({
                                    "canal": "smtp_exterior",
                                    "para": para,
                                    "error": error,
                                }))
                                .con_resultado(ResultadoAccion::Error),
                        )
                        .await?;
                        resumen.fallidos += 1;
                    } else {
                        resumen.reintentos += 1;
                    }
                }
            }
            tx.commit().await?;
        }
        Ok(resumen)
    }
}

/// Arma el correo estándar a partir de la copia en «enviados»: remitente, destinatarios (también
/// los de dentro, para que quien lo recibe vea a quién más va), asunto, texto y adjuntos. El
/// sobre SMTP solo lleva las direcciones de fuera.
///
/// Con una cuenta pública ([`crate::publica`]) el correo va «De:» la cuenta real con el nombre de
/// quien lo envía, «Responder a:» su dirección pública, y las direcciones internas que figuran en
/// Para y CC se cambian por las públicas, para que «Responder a todos» funcione desde fuera.
async fn armar_de_cola(
    conexion: &mut MySqlConnection,
    almacen: &Almacen,
    fila: &FilaSalida,
    publica: Option<&CuentaPublica>,
) -> Resultado<Message> {
    let externos: Vec<String> = serde_json::from_str(&fila.destinatarios)
        .map_err(|e| ErrorNucleo::validacion("destinatarios", e.to_string()))?;
    armar(conexion, almacen, fila.mensaje_id, &externos, publica).await
}

/// Arma el correo estándar de la copia `mensaje_id` para entregarlo por SMTP a `externos` (las
/// direcciones del sobre). Lo usan la cola de salida y la de entrega interna
/// ([`crate::interna`], sin cuenta pública).
pub(crate) async fn armar(
    conexion: &mut MySqlConnection,
    almacen: &Almacen,
    mensaje_id: u64,
    externos: &[String],
    publica: Option<&CuentaPublica>,
) -> Resultado<Message> {
    let mensaje = repo::mensaje_por_id(conexion, mensaje_id)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
    let participantes = repo::participantes(conexion, &[mensaje_id]).await?;
    let de = participantes
        .iter()
        .find(|p| p.tipo == "de")
        .ok_or_else(|| ErrorNucleo::validacion("de", "el correo no tiene remitente"))?;

    // Las direcciones internas, vistas desde fuera.
    let visible = |email: &str| -> String {
        match publica {
            Some(p) if !externos.iter().any(|e| e.eq_ignore_ascii_case(email)) => {
                p.direccion_de(email)
            }
            _ => email.to_string(),
        }
    };
    let remitente = match publica {
        Some(p) => direccion(p.cuenta())?,
        None => direccion(&de.email)?,
    };
    let sobre = Envelope::new(
        Some(remitente.clone()),
        externos
            .iter()
            .map(|d| direccion(d))
            .collect::<Resultado<Vec<_>>>()?,
    )
    .map_err(|e| ErrorNucleo::validacion("destinatarios", e.to_string()))?;

    let mut constructor = Message::builder()
        .from(Mailbox::new(de.nombre.clone(), remitente))
        .subject(mensaje.asunto.clone())
        .message_id(Some(mensaje.message_id.clone()))
        .date(SystemTime::from(mensaje.momento))
        .envelope(sobre);
    if publica.is_some() {
        constructor = constructor.reply_to(Mailbox::new(
            de.nombre.clone(),
            direccion(&visible(&de.email))?,
        ));
    }
    for p in &participantes {
        let buzon = Mailbox::new(p.nombre.clone(), direccion(&visible(&p.email))?);
        constructor = match p.tipo.as_str() {
            "para" => constructor.to(buzon),
            "cc" => constructor.cc(buzon),
            _ => constructor,
        };
    }
    if let Some(hilo) = mensaje
        .hilo_id
        .as_ref()
        .filter(|h| **h != mensaje.message_id)
    {
        constructor = constructor
            .in_reply_to(hilo.clone())
            .references(hilo.clone());
    }

    let documentos = repo::adjuntos_de(conexion, &[mensaje_id]).await?;
    let armado = if documentos.is_empty() {
        constructor
            .header(ContentType::TEXT_PLAIN)
            .body(mensaje.cuerpo.clone())
    } else {
        let mut partes = MultiPart::mixed().singlepart(SinglePart::plain(mensaje.cuerpo.clone()));
        for (_, documento) in documentos {
            let (ficha, contenido) =
                docs::interfaz::contenido_documento(conexion, almacen, documento).await?;
            let tipo = ContentType::parse(&ficha.tipo_mime)
                .unwrap_or_else(|_| ContentType::parse("application/octet-stream").expect("tipo"));
            partes = partes.singlepart(Attachment::new(ficha.nombre).body(contenido, tipo));
        }
        constructor.multipart(partes)
    };
    armado.map_err(|e| ErrorNucleo::validacion("correo", e.to_string()))
}

pub(crate) fn direccion(texto: &str) -> Resultado<Address> {
    texto
        .parse::<Address>()
        .map_err(|_| ErrorNucleo::validacion("direccion", format!("«{texto}» no es válida")))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn espera_creciente_hasta_una_hora() {
        assert_eq!(espera_tras(1), Duration::from_secs(60));
        assert_eq!(espera_tras(2), Duration::from_secs(120));
        assert_eq!(espera_tras(4), Duration::from_secs(480));
        assert_eq!(espera_tras(9), ESPERA_MAXIMA);
    }
}
