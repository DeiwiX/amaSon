//! Entrega por SMTP del correo entre trabajadores enviado desde la aplicación (RNF-17, RF-95,
//! RF-100, RNF-08).
//!
//! Decisión del Product Owner del 16 dic 2026: «el correo viaja por SMTP». Al enviar desde la
//! aplicación (o al enviar un borrador), la copia de «enviados» se guarda al momento y los
//! destinatarios de dentro (trabajadores y buzones de departamento) quedan en la cola
//! `correo_entrega`. Esta parte vacía la cola:
//!
//! 1. Arma el correo en formato estándar (MIME, con sus adjuntos), igual que para el exterior
//!    ([`crate::salida`]).
//! 2. Lo entrega por un socket SMTP al servidor de correo propio (crate `pop3imap`, puerto
//!    `AMASON_BUZON_SMTP`), entrando con una cuenta de servicio cuya clave se genera al arrancar
//!    y solo conoce el propio proceso ([`ClaveEntrega`]). Esa cuenta solo se admite desde el
//!    propio equipo (127.0.0.1 o ::1).
//! 3. El servidor SMTP, al recibir el correo (`DATA`), llama a
//!    [`ServicioCorreo::recibir_entrega_interna`], que deja la copia en la bandeja de entrada de
//!    cada destinatario y marca la entrega como hecha.
//!
//! Todo sigue dentro del equipo y de la red local, sin servicios externos (RNF-18). Si el SMTP no
//! responde, el correo espera en la cola y se reintenta: nada se pierde (RNF-08). Una entrega
//! repetida (por ejemplo, si se corta la conexión después de entregar) no duplica las copias.
//!
//! Los adjuntos viajan dentro del correo, pero el servidor no guarda el fichero otra vez: cada
//! copia enlaza el mismo documento de la gestión documental que la copia de «enviados».
//!
//! Sin el SMTP propio en marcha (`AMASON_BUZON_SMTP=no`, o en las pruebas que no lo arrancan),
//! la aplicación deja las copias directamente en los buzones, como antes.
//!
//! El correo que llega desde un programa de correo por el SMTP de envío ya ha viajado por SMTP:
//! ese se entrega al recibirlo, sin pasar por esta cola.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use chrono::{TimeDelta, Utc};
use docs::almacen::Almacen;
use ident::interfaz;
use lettre::transport::smtp::authentication::{Credentials, Mechanism};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};

use crate::mensajes::{CopiaRecibida, copiar_en_buzon};
use crate::remoto::leer_correo_de_programa;
use crate::repositorio as repo;
use crate::salida::{MAXIMO_INTENTOS, armar, espera_tras};
use crate::servicio::{ServicioCorreo, activo, asegurar_buzon};

/// Usuario de la cuenta de servicio con la que la aplicación entrega por SMTP. No es una cuenta
/// de `ident`: solo existe mientras el servidor está en marcha.
pub const USUARIO_ENTREGA: &str = "amason-entrega-interna";

/// Correos que se entregan como mucho en una pasada.
const POR_PASADA: u32 = 50;
/// Tiempo que un correo queda apartado mientras se entrega, para que otra pasada no lo coja.
const RESERVA: TimeDelta = TimeDelta::minutes(2);
/// Espera máxima de una entrega.
const ESPERA_SMTP: Duration = Duration::from_secs(30);

/// Clave de la cuenta de servicio de entrega: aleatoria, nueva en cada arranque y solo en
/// memoria. La comparten el cliente ([`EntregaInterna`]) y el servidor SMTP propio.
#[derive(Clone)]
pub struct ClaveEntrega(Arc<str>);

impl std::fmt::Debug for ClaveEntrega {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClaveEntrega(…)")
    }
}

impl ClaveEntrega {
    /// Genera una clave nueva de 256 bits.
    pub fn nueva() -> Resultado<Self> {
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| {
            ErrorNucleo::Interno(format!("sin generador de números aleatorios: {e}"))
        })?;
        let texto: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        Ok(Self(texto.into()))
    }

    /// Compara en tiempo constante con la clave recibida.
    pub fn coincide(&self, recibida: &str) -> bool {
        let a = self.0.as_bytes();
        let b = recibida.as_bytes();
        a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
    }
}

/// Cliente SMTP con el que la aplicación entrega el correo de dentro al servidor propio.
#[derive(Clone)]
pub struct EntregaInterna {
    transporte: AsyncSmtpTransport<Tokio1Executor>,
    almacen: Almacen,
    direccion: SocketAddr,
}

impl std::fmt::Debug for EntregaInterna {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EntregaInterna({})", self.direccion)
    }
}

impl EntregaInterna {
    /// Prepara la entrega al servidor SMTP propio que escucha en `direccion` (si escucha en todas
    /// las interfaces, se entra por 127.0.0.1). No abre conexión todavía.
    pub fn new(direccion: SocketAddr, clave: &ClaveEntrega, almacen: Almacen) -> Self {
        let mut direccion = direccion;
        if direccion.ip().is_unspecified() {
            direccion.set_ip(if direccion.is_ipv6() {
                std::net::Ipv6Addr::LOCALHOST.into()
            } else {
                std::net::Ipv4Addr::LOCALHOST.into()
            });
        }
        // Sin cifrar: la conexión no sale del propio equipo, y el servidor solo acepta esta cuenta
        // desde 127.0.0.1 o ::1.
        let transporte =
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(direccion.ip().to_string())
                .port(direccion.port())
                .timeout(Some(ESPERA_SMTP))
                .credentials(Credentials::new(
                    USUARIO_ENTREGA.to_string(),
                    clave.0.to_string(),
                ))
                .authentication(vec![Mechanism::Plain])
                .build();
        Self {
            transporte,
            almacen,
            direccion,
        }
    }

    /// Dirección del servidor SMTP propio al que se entrega.
    pub fn direccion(&self) -> SocketAddr {
        self.direccion
    }
}

/// Resultado de una pasada por la cola de entrega.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ResumenEntrega {
    pub entregados: u32,
    /// Han fallado y se volverán a intentar.
    pub reintentos: u32,
    /// Han fallado del todo: quedan en `error`.
    pub fallidos: u32,
}

/// Lo que ha hecho el servidor SMTP propio con un correo recibido de la cola.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecepcionInterna {
    /// Copias dejadas en los buzones.
    Entregado(u32),
    /// Ya se había entregado: no se ha copiado otra vez.
    YaEntregado,
}

impl ServicioCorreo {
    /// Entrega por el SMTP propio el correo de dentro ([`crate::interna`]).
    pub fn con_entrega_interna(mut self, entrega: Option<Arc<EntregaInterna>>) -> Self {
        self.entrega = entrega;
        self
    }

    /// Indica si el correo de dentro se entrega por el SMTP propio.
    pub(crate) fn por_smtp(&self) -> bool {
        self.entrega.is_some()
    }

    /// Tras un envío, entrega en segundo plano lo que haya en la cola, sin esperar a la pasada
    /// periódica. Si falla, la pasada periódica lo reintenta.
    pub(crate) fn despachar_entregas(&self) {
        if self.entrega.is_none() {
            return;
        }
        let servicio = self.clone();
        if let Ok(tiempo) = tokio::runtime::Handle::try_current() {
            tiempo.spawn(async move {
                if let Err(e) = servicio.entregar_cola_interna().await {
                    tracing::warn!(error = %e, "fallo al entregar el correo interno por SMTP");
                }
            });
        }
    }

    /// Entrega por el SMTP propio los correos de la cola que toca entregar. No comprueba
    /// permisos: lo llama el propio servidor, no una persona. Sin entrega configurada no hace
    /// nada.
    pub async fn entregar_cola_interna(&self) -> Resultado<ResumenEntrega> {
        let mut resumen = ResumenEntrega::default();
        let Some(entrega) = &self.entrega else {
            return Ok(resumen);
        };
        for _ in 0..POR_PASADA {
            let ahora = Utc::now();
            let mut tx = self.pool.begin().await?;
            let Some(fila) = repo::reservar_entrega(&mut tx, ahora, ahora + RESERVA).await? else {
                break;
            };
            tx.commit().await?;

            let resultado = self.entregar_una(entrega, &fila).await;
            let momento = Utc::now();
            match resultado {
                Ok(()) => resumen.entregados += 1,
                Err((error, permanente)) => {
                    let definitivo = permanente || fila.intentos + 1 >= MAXIMO_INTENTOS;
                    let proximo = momento
                        + TimeDelta::from_std(espera_tras(fila.intentos + 1))
                            .unwrap_or(TimeDelta::hours(1));
                    let mut conexion = self.pool.acquire().await?;
                    repo::entrega_fallida(
                        &mut conexion,
                        fila.id,
                        &error,
                        definitivo,
                        proximo,
                        momento,
                    )
                    .await?;
                    tracing::warn!(entrega = fila.id, %error, definitivo, "no se pudo entregar un correo interno por SMTP");
                    if definitivo {
                        resumen.fallidos += 1;
                    } else {
                        resumen.reintentos += 1;
                    }
                }
            }
        }
        Ok(resumen)
    }

    /// Arma y entrega un correo. El error dice si es definitivo (respuesta 5xx o correo roto).
    async fn entregar_una(
        &self,
        entrega: &EntregaInterna,
        fila: &repo::FilaEntrega,
    ) -> Result<(), (String, bool)> {
        let destinatarios: Vec<String> = serde_json::from_str(&fila.destinatarios)
            .map_err(|e| (format!("destinatarios: {e}"), true))?;
        let correo = {
            let mut conexion = self
                .pool
                .acquire()
                .await
                .map_err(|e| (e.to_string(), false))?;
            match armar(
                &mut conexion,
                &entrega.almacen,
                fila.mensaje_id,
                &destinatarios,
                None,
            )
            .await
            {
                Ok(c) => c,
                Err(e @ ErrorNucleo::Validacion { .. }) => return Err((e.to_string(), true)),
                Err(e) => return Err((e.to_string(), false)),
            }
        };
        entrega
            .transporte
            .send(correo)
            .await
            .map(|_| ())
            .map_err(|e| (e.to_string(), e.is_permanent()))
    }

    /// Lo que hace el servidor SMTP propio al recibir (`DATA`) un correo de la cola de entrega:
    /// deja una copia en la bandeja de entrada de cada destinatario de `destinatarios` (los
    /// `RCPT TO`) y marca la entrega como hecha, todo en una transacción.
    ///
    /// El asunto y el texto son los del correo recibido; los participantes y los adjuntos, los de
    /// la copia de «enviados» (los adjuntos no se guardan dos veces). Solo se admite un correo
    /// que esté en la cola, desde el remitente que lo envió y a destinatarios que figuren en
    /// ella. Si ya se había entregado, no copia nada.
    pub async fn recibir_entrega_interna(
        &self,
        remitente: &str,
        destinatarios: &[String],
        bruto: &[u8],
    ) -> Resultado<RecepcionInterna> {
        let leido = leer_correo_de_programa(bruto, destinatarios)
            .map_err(|texto| ErrorNucleo::validacion("correo", texto))?;
        let message_id = leido
            .message_id
            .clone()
            .ok_or_else(|| ErrorNucleo::validacion("correo", "falta el Message-ID"))?;

        let mut tx = self.pool.begin().await?;
        let fila = repo::entrega_por_message_id(&mut tx, &message_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("correo en la cola de entrega".into()))?;
        match fila.estado.as_str() {
            "entregado" => return Ok(RecepcionInterna::YaEntregado),
            "pendiente" => {}
            _ => {
                return Err(ErrorNucleo::Conflicto(
                    "ese correo ya se dio por no entregado".into(),
                ));
            }
        }
        let enviado = repo::mensaje_por_id(&mut tx, fila.mensaje_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))?;
        let participantes = repo::participantes(&mut tx, &[fila.mensaje_id]).await?;
        let de = participantes
            .iter()
            .find(|p| p.tipo == "de")
            .ok_or_else(|| ErrorNucleo::validacion("de", "el correo no tiene remitente"))?;
        if !de.email.eq_ignore_ascii_case(remitente) {
            return Err(ErrorNucleo::validacion(
                "remitente",
                "no es quien envió el correo",
            ));
        }
        let en_cola: Vec<String> = serde_json::from_str(&fila.destinatarios)
            .map_err(|e| ErrorNucleo::validacion("destinatarios", e.to_string()))?;
        let para: Vec<&String> = leido.para.iter().chain(&leido.cc).collect();
        if let Some(fuera) = para
            .iter()
            .find(|d| !en_cola.iter().any(|c| c.eq_ignore_ascii_case(d)))
        {
            return Err(ErrorNucleo::validacion(
                "destinatario",
                format!("{fuera} no está en la cola de entrega de ese correo"),
            ));
        }
        let lista: Vec<(&str, &str, Option<&str>)> = participantes
            .iter()
            .map(|p| (p.tipo.as_str(), p.email.as_str(), p.nombre.as_deref()))
            .collect();
        let adjuntos: Vec<u64> = repo::adjuntos_de(&mut tx, &[fila.mensaje_id])
            .await?
            .into_iter()
            .map(|(_, d)| d)
            .collect();
        let hilo = enviado
            .hilo_id
            .clone()
            .unwrap_or_else(|| enviado.message_id.clone());
        let creado_por = fila.creado_por;
        // SMTP termina siempre el texto con un salto de línea: no es parte del correo.
        let cuerpo = if enviado.cuerpo.ends_with('\n') {
            leido.cuerpo.as_str()
        } else {
            leido
                .cuerpo
                .strip_suffix('\n')
                .unwrap_or(leido.cuerpo.as_str())
        };

        let mut copias = 0;
        for direccion in &para {
            let buzon = if let Some(t) = interfaz::trabajador_por_correo(&mut tx, direccion).await?
            {
                Some(asegurar_buzon(&mut tx, &t, creado_por.unwrap_or_default()).await?)
            } else {
                repo::buzon_de_departamento_por_direccion(&mut tx, direccion).await?
            };
            let Some(buzon) = buzon.filter(activo) else {
                tracing::warn!(%direccion, "buzón inexistente o inactivo: no se entrega");
                continue;
            };
            copiar_en_buzon(
                &mut tx,
                &CopiaRecibida {
                    buzon_id: buzon.id,
                    message_id: &message_id,
                    hilo_id: &hilo,
                    asunto: &leido.asunto,
                    cuerpo,
                    momento: enviado.momento,
                    participantes: &lista,
                    adjuntos: &adjuntos,
                    creado_por,
                },
            )
            .await?;
            copias += 1;
        }
        repo::entrega_hecha(&mut tx, fila.id, Utc::now()).await?;
        // Correo recibido con éxito en los buzones de dentro (hoja del cliente, bloque 4). Sin
        // asunto ni texto (PI-112).
        let mut apunte = Apunte::new(crate::CODIGO, Accion::Recepcion, "correo_mensaje")
            .con_despues(serde_json::json!({
                "canal": "smtp_interno",
                "de": remitente,
                "para": para,
                "buzones": copias,
            }));
        if let Some(u) = creado_por {
            apunte = apunte.con_usuario(u);
        }
        auditoria::registrar(&mut tx, &apunte.con_entidad_id(fila.mensaje_id)).await?;
        tx.commit().await?;
        Ok(RecepcionInterna::Entregado(copias))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_clave_se_compara_entera() {
        let clave = ClaveEntrega::nueva().expect("clave");
        let texto = clave.0.to_string();
        assert_eq!(texto.len(), 64);
        assert!(clave.coincide(&texto));
        assert!(!clave.coincide(&texto[..63]));
        assert!(!clave.coincide(""));
        assert!(!clave.coincide(&texto.replace(&texto[..1], "z")));
        assert_ne!(
            ClaveEntrega::nueva().expect("clave").0,
            clave.0,
            "cada arranque tiene su clave"
        );
    }

    #[test]
    fn se_entra_por_el_propio_equipo() {
        let clave = ClaveEntrega::nueva().expect("clave");
        let almacen = Almacen::new(std::env::temp_dir());
        let e = EntregaInterna::new("0.0.0.0:1587".parse().expect("dir"), &clave, almacen);
        assert_eq!(e.direccion(), "127.0.0.1:1587".parse().expect("dir"));
    }
}
