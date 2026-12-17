//! Envío por correo real de los avisos a clientes y comercios dados de alta (PI-86, PI-65, RN-20,
//! RF-135, RNF-08).
//!
//! Decisión del Product Owner del 17 dic 2026: la confirmación de compra con su factura y los
//! cambios de estado del envío en los momentos clave llegan también por correo, como en cualquier
//! tienda en línea. El módulo que avisa lo pide con [`crate::interfaz::NuevoAviso::tambien_por_correo`]
//! y [`crate::interfaz`] deja el correo en la cola `notif_correo`, en la misma transacción que el
//! aviso, solo si el destinatario es un cliente o un comercio con cuenta activa (RN-20: a quien no
//! está dado de alta no se le escribe). Esta parte vacía la cola: arma el correo y lo entrega al
//! servidor SMTP del correo con el exterior (`AMASON_SMTP_*`, la cuenta de Gmail de ADR-0017). Si
//! falla, lo vuelve a intentar más tarde; nada se pierde aunque el servidor esté caído (RNF-08).
//!
//! Sin `AMASON_SMTP_SERVIDOR` no se envía nada: la cola se queda en «pendiente» y el aviso sigue
//! llegando a la campana de la aplicación.
//!
//! **[PROVISIONAL · RF-139]** El saludo y la despedida del correo están en el código hasta que
//! `nucleo` sirva los contenidos de la base de datos; el título y el texto los pone quien avisa.
//! Los reintentos (10, con espera creciente hasta una hora) son **[PROVISIONAL]**, como los de la
//! cola de `correo`.

use std::time::Duration;

use chrono::{TimeDelta, Utc};
use lettre::address::Address;
use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use nucleo::config::{ConfigServidorCorreo, SeguridadCorreo};
use nucleo::{ErrorNucleo, Resultado};

use crate::repositorio::{self as repo, FilaCorreo};
use crate::servicio::ServicioNotif;

/// Intentos antes de dar un correo por fallido. **[PROVISIONAL]**
pub const MAXIMO_INTENTOS: i16 = 10;
/// Correos que se envían como mucho en una pasada.
const POR_PASADA: u32 = 50;
/// Espera máxima entre dos intentos.
const ESPERA_MAXIMA: Duration = Duration::from_secs(3600);
/// Nombre con el que llegan los correos. **[PROVISIONAL · RF-139]**
const NOMBRE_REMITENTE: &str = "amaSón";

/// Conexión con el servidor SMTP y dirección desde la que salen los avisos.
#[derive(Clone)]
pub struct EnviadorAvisos {
    transporte: AsyncSmtpTransport<Tokio1Executor>,
    remitente: Mailbox,
}

impl std::fmt::Debug for EnviadorAvisos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EnviadorAvisos")
            .field("remitente", &self.remitente.email.to_string())
            .finish()
    }
}

impl EnviadorAvisos {
    /// Prepara el envío con la configuración `AMASON_SMTP_*`. `remitente` es la cuenta real por la
    /// que sale el correo con el exterior (`AMASON_CORREO_CUENTA`); si no hay, el usuario del SMTP.
    /// No abre conexión todavía.
    pub fn new(cfg: &ConfigServidorCorreo, remitente: Option<&str>) -> Resultado<Self> {
        let remitente = remitente.or(cfg.usuario.as_deref()).ok_or_else(|| {
            ErrorNucleo::validacion(
                "AMASON_CORREO_CUENTA",
                "hace falta la cuenta desde la que salen los avisos por correo",
            )
        })?;
        let remitente = Mailbox::new(Some(NOMBRE_REMITENTE.into()), direccion(remitente)?);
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
            remitente,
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

/// Resultado de una pasada por la cola de correo de los avisos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResumenCorreo {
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

impl ServicioNotif {
    /// Envía los avisos por correo que toca enviar. No comprueba permisos: lo llama el propio
    /// servidor, no una persona. Cada correo va en su transacción, así que dos servidores a la vez
    /// no envían el mismo.
    pub async fn enviar_correos(&self, enviador: &EnviadorAvisos) -> Resultado<ResumenCorreo> {
        let mut resumen = ResumenCorreo::default();
        for _ in 0..POR_PASADA {
            let mut tx = self.pool.begin().await?;
            let Some(fila) = repo::siguiente_correo(&mut tx, Utc::now()).await? else {
                break;
            };
            let resultado = match armar(&enviador.remitente, &fila) {
                Ok(correo) => enviador.enviar(correo).await,
                Err(e) => Err((e.to_string(), true)),
            };
            let momento = Utc::now();
            match resultado {
                Ok(()) => {
                    repo::correo_enviado(&mut tx, fila.id, momento).await?;
                    resumen.enviados += 1;
                }
                Err((error, permanente)) => {
                    let definitivo = permanente || fila.intentos + 1 >= MAXIMO_INTENTOS;
                    let proximo = momento
                        + TimeDelta::from_std(espera_tras(fila.intentos + 1))
                            .unwrap_or(TimeDelta::hours(1));
                    repo::correo_fallido(&mut tx, fila.id, &error, definitivo, proximo, momento)
                        .await?;
                    tracing::warn!(correo = fila.id, %error, definitivo, "no se pudo enviar un aviso por correo");
                    if definitivo {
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

/// Arma el correo de un aviso: asunto, texto plano y HTML sencillo, y el adjunto si lo lleva.
fn armar(remitente: &Mailbox, fila: &FilaCorreo) -> Resultado<Message> {
    let para = Mailbox::new(None, direccion(&fila.destino)?);
    let (texto, html) = cuerpos(&fila.titulo, fila.cuerpo.as_deref());
    let alternativas = MultiPart::alternative()
        .singlepart(SinglePart::plain(texto))
        .singlepart(SinglePart::html(html));
    let contenido = match (&fila.adjunto_nombre, &fila.adjunto_tipo, &fila.adjunto) {
        (Some(nombre), Some(tipo), Some(datos)) => {
            let tipo = ContentType::parse(tipo)
                .map_err(|e| ErrorNucleo::validacion("adjunto_tipo", e.to_string()))?;
            MultiPart::mixed()
                .multipart(alternativas)
                .singlepart(Attachment::new(nombre.clone()).body(datos.clone(), tipo))
        }
        _ => alternativas,
    };
    Message::builder()
        .from(remitente.clone())
        .to(para)
        .subject(fila.titulo.clone())
        .message_id(Some(format!(
            "<aviso-{}-{}@amason>",
            fila.notificacion_id,
            fila.creado_en.timestamp_millis()
        )))
        .multipart(contenido)
        .map_err(|e| ErrorNucleo::validacion("correo", e.to_string()))
}

/// Texto plano y HTML del correo. **[PROVISIONAL · RF-139]** saludo y pie en el código.
pub fn cuerpos(titulo: &str, cuerpo: Option<&str>) -> (String, String) {
    let detalle = cuerpo.unwrap_or(titulo);
    let pie = "Tienes también este aviso en la aplicación de amaSón, en la campana de avisos.\n\
               Este correo se envía automáticamente: no hace falta que respondas.";
    let texto = format!("Hola:\n\n{detalle}\n\n--\n{pie}\n");
    let parrafos: String = detalle
        .split("\n\n")
        .map(|p| format!("<p>{}</p>", escapar(p).replace('\n', "<br>")))
        .collect();
    let html = format!(
        "<!DOCTYPE html><html lang=\"es\"><head><meta charset=\"utf-8\"><title>{t}</title></head>\
         <body style=\"font-family:Arial,sans-serif;color:#222;max-width:600px;margin:0 auto;padding:16px\">\
         <p style=\"font-size:20px;font-weight:bold;color:#1f4e79\">amaSón</p>\
         <h1 style=\"font-size:18px\">{t}</h1><p>Hola:</p>{parrafos}\
         <hr style=\"border:none;border-top:1px solid #ddd\">\
         <p style=\"font-size:12px;color:#666\">{p}</p></body></html>",
        t = escapar(titulo),
        p = escapar(pie).replace('\n', "<br>"),
    );
    (texto, html)
}

fn escapar(texto: &str) -> String {
    let mut s = String::with_capacity(texto.len());
    for c in texto.chars() {
        match c {
            '&' => s.push_str("&amp;"),
            '<' => s.push_str("&lt;"),
            '>' => s.push_str("&gt;"),
            '"' => s.push_str("&quot;"),
            '\'' => s.push_str("&#39;"),
            _ => s.push(c),
        }
    }
    s
}

fn direccion(texto: &str) -> Resultado<Address> {
    texto
        .parse::<Address>()
        .map_err(|_| ErrorNucleo::validacion("direccion", format!("«{texto}» no es válida")))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fila(adjunto: bool) -> FilaCorreo {
        FilaCorreo {
            id: 1,
            notificacion_id: 7,
            destino: "cliente.prueba@example.com".into(),
            adjunto_nombre: adjunto.then(|| "Factura-A2026-000001.pdf".into()),
            adjunto_tipo: adjunto.then(|| "application/pdf".into()),
            adjunto: adjunto.then(|| b"%PDF-1.4 prueba".to_vec()),
            intentos: 0,
            titulo: "Pedido PED-2026-000001 confirmado".into(),
            cuerpo: Some("Gracias por tu compra.\n\nTotal: 12,10 EUR <con IVA>".into()),
            creado_en: Utc::now(),
        }
    }

    fn remitente() -> Mailbox {
        Mailbox::new(
            Some(NOMBRE_REMITENTE.into()),
            direccion("amasonerp@example.com").expect("dirección"),
        )
    }

    #[test]
    fn arma_el_correo_con_texto_html_y_factura() {
        let correo = armar(&remitente(), &fila(true)).expect("correo");
        let crudo = String::from_utf8(correo.formatted()).expect("utf8");
        assert!(crudo.contains("To: cliente.prueba@example.com"));
        assert!(crudo.contains("multipart/mixed"));
        assert!(crudo.contains("multipart/alternative"));
        assert!(crudo.contains("Factura-A2026-000001.pdf"));
        assert!(crudo.contains("application/pdf"));
        let envoltorio = correo.envelope();
        assert_eq!(envoltorio.to().len(), 1);
    }

    #[test]
    fn sin_adjunto_solo_va_el_texto() {
        let correo = armar(&remitente(), &fila(false)).expect("correo");
        let crudo = String::from_utf8(correo.formatted()).expect("utf8");
        assert!(!crudo.contains("multipart/mixed"));
        assert!(crudo.contains("multipart/alternative"));
    }

    #[test]
    fn el_html_escapa_lo_que_escribe_quien_avisa() {
        let (texto, html) = cuerpos("A & B", Some("uno <b>\n\ndos"));
        assert!(texto.contains("uno <b>"));
        assert!(html.contains("A &amp; B"));
        assert!(html.contains("<p>uno &lt;b&gt;</p><p>dos</p>"));
    }

    #[test]
    fn la_espera_crece_hasta_una_hora() {
        assert_eq!(espera_tras(1), Duration::from_secs(60));
        assert_eq!(espera_tras(2), Duration::from_secs(120));
        assert_eq!(espera_tras(30), ESPERA_MAXIMA);
    }
}
