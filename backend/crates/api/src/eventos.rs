//! Canal de eventos en tiempo real por WebSocket: `/api/v1/eventos` (ADR-0010, RNF-12).
//!
//! Un único canal autenticado por usuario y pantalla abierta. Cada mensaje del servidor es un
//! texto JSON con la forma de ADR-0010:
//!
//! ```json
//! {"modulo": "notif", "tipo": "aviso", "datos": { ... }, "momento": "2026-12-14T12:00:00.000Z"}
//! ```
//!
//! Mensajes que envía hoy:
//!
//! | `modulo` | `tipo` | `datos` | Cuándo |
//! |---|---|---|---|
//! | `nucleo` | `conectado` | `{"usuario_id"}` | Nada más abrir el canal |
//! | `notif` | `resumen` | Igual que `GET /api/v1/notif/avisos/resumen` | Al abrir y cada vez que cambia |
//! | `notif` | `aviso` | Igual que un aviso de `GET /api/v1/notif/avisos` | Cada aviso nuevo, del más antiguo al más reciente |
//! | `reparto` | `posicion` | `{"ruta_id", "vehiculo_id", "latitud", "longitud"}` | Cada paso del simulador (2 s) por cada furgoneta en ruta (ADR-0023) |
//!
//! Las posiciones (`reparto/posicion`) solo llegan a quien tiene `reparto.posiciones_ver` y, sin
//! `vehiculo_id` y redondeadas a tres decimales (unos 100 m), al cliente dueño de una entrega a la
//! que le quedan menos de siete paradas (RN-26, PI-109; [PROVISIONAL · PI-110]).
//!
//! Los avisos llegan al momento cuando el módulo que los crea los anuncia en el bus de eventos
//! (`notif::interfaz::anunciar`), y en cualquier caso en la comprobación periódica del canal
//! ([`COMPROBACION`]), que también recoge los creados mientras el canal estaba cerrado.
//!
//! **Autenticación**, en la petición que abre el canal: la cookie de sesión (web), la cabecera
//! `Authorization: Bearer <token>` (clientes que la pueden poner) o, como los navegadores no dejan
//! poner cabeceras en un WebSocket, los subprotocolos `amason` y `amason.token.<token>`
//! (`new WebSocket(url, ["amason", "amason.token." + token])`). Sin sesión, 401 y el canal no se
//! abre. La sesión se vuelve a comprobar cada [`REVALIDACION`]: si ha caducado, se ha cerrado o
//! la cuenta se ha bloqueado, el servidor cierra el canal con el código [`CIERRE_SESION`].
//!
//! El cliente no necesita enviar nada; lo que envíe se ignora. Los pings del protocolo se
//! responden solos.

use std::time::Duration;

use axum::extract::State;
use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{CloseFrame, Message, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use chrono::{SecondsFormat, Utc};
use ident::servicio::SesionValida;
use notif::avisos::Resumen;
use notif::servicio::ServicioNotif;
use nucleo::ErrorNucleo;
use nucleo::eventos::EventoDominio;
use serde::Serialize;
use tokio::sync::broadcast::error::RecvError;
use utoipa::ToSchema;

use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{servicio as servicio_ident, token_de};
use crate::notif::{AvisoApi, ResumenAvisos};

/// Cada cuánto se miran en la BD los avisos nuevos aunque nadie los haya anunciado.
pub const COMPROBACION: Duration = Duration::from_secs(5);
/// Cada cuánto se vuelve a comprobar la sesión del canal.
pub const REVALIDACION: Duration = Duration::from_secs(60);
/// Código de cierre cuando la sesión deja de valer: el cliente debe volver a entrar.
pub const CIERRE_SESION: u16 = 4401;
/// Subprotocolo que acepta el servidor.
pub const SUBPROTOCOLO: &str = "amason";
/// Tipo del suceso con la posición de una furgoneta (`reparto/posicion`, del simulador).
const POSICION: &str = simulador::motor::SUCESO_POSICION;
/// Prefijo del subprotocolo que lleva el token de sesión.
pub const PREFIJO_TOKEN: &str = "amason.token.";

/// Mensaje del canal (ADR-0010).
#[derive(Debug, Serialize, ToSchema)]
pub struct MensajeEvento {
    /// Módulo que lo envía: `nucleo`, `notif`…
    pub modulo: String,
    /// Qué es: `conectado`, `resumen`, `aviso`…
    pub tipo: String,
    /// Datos del mensaje; su forma depende de `modulo` y `tipo`.
    #[schema(value_type = Object)]
    pub datos: serde_json::Value,
    /// Momento del mensaje, en UTC (RFC 3339).
    pub momento: String,
}

impl MensajeEvento {
    fn new(modulo: &str, tipo: &str, datos: impl Serialize) -> Self {
        Self {
            modulo: modulo.into(),
            tipo: tipo.into(),
            datos: serde_json::to_value(datos).unwrap_or(serde_json::Value::Null),
            momento: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        }
    }
}

/// Token de la sesión en los subprotocolos del WebSocket (`amason.token.<token>`).
fn token_de_subprotocolo(cabeceras: &HeaderMap) -> Option<String> {
    cabeceras
        .get_all(header::SEC_WEBSOCKET_PROTOCOL)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .find_map(|p| p.trim().strip_prefix(PREFIJO_TOKEN).map(str::to_string))
}

/// Abre el canal de eventos en tiempo real (WebSocket, ADR-0010, RNF-12).
///
/// Exige sesión: cookie, `Authorization: Bearer` o los subprotocolos `amason` y
/// `amason.token.<token>`. Los mensajes del servidor tienen la forma de `MensajeEvento`:
/// `nucleo/conectado` al abrir, `notif/resumen` al abrir y cuando cambia, y `notif/aviso` por cada
/// aviso nuevo (con la forma de `AvisoApi`). Si la sesión deja de valer, el servidor cierra con el
/// código 4401. Ver `frontend/docs/INTEGRACION.md`.
#[utoipa::path(
    get,
    path = "/api/v1/eventos",
    tag = "nucleo",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 101, description = "Canal abierto; los mensajes son textos JSON con la forma de MensajeEvento", body = MensajeEvento),
        (status = 400, description = "La petición no pide abrir un WebSocket", body = String),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 409, description = "Falta cambiar la contraseña inicial", body = crate::error::Problema)
    )
)]
pub async fn abrir_canal(
    State(estado): State<EstadoApp>,
    cabeceras: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Result<Response, ErrorApi> {
    // Primero la sesión: sin ella, 401 aunque la petición no sea un WebSocket.
    let por_subprotocolo = token_de_subprotocolo(&cabeceras);
    let token = token_de(&cabeceras)
        .or_else(|| por_subprotocolo.clone())
        .ok_or(ErrorNucleo::NoAutenticado)?;
    let sesion = servicio_ident(&estado)
        .validar_sesion(&token, Utc::now())
        .await?;
    if sesion.debe_cambiar_clave {
        return Err(ErrorApi(ErrorNucleo::Conflicto(
            "antes de continuar debes cambiar la contraseña inicial".into(),
        )));
    }
    let ws = match ws {
        Ok(ws) => ws,
        Err(rechazo) => return Ok(rechazo.into_response()),
    };
    // Si el token vino en los subprotocolos, el servidor tiene que aceptar uno: `amason`.
    let ws = if por_subprotocolo.is_some() {
        ws.protocols([SUBPROTOCOLO])
    } else {
        ws
    };
    let mut respuesta = ws.on_upgrade(move |socket| atender(socket, estado, token, sesion));
    // No se guarda en cachés intermedias.
    respuesta
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(respuesta)
}

/// Lo que el canal sabe de los avisos del usuario.
struct EstadoAvisos {
    /// Último aviso enviado (o existente al conectar).
    ultimo_id: u64,
    /// Último resumen enviado.
    resumen: Option<Resumen>,
}

/// Envía un mensaje. Devuelve `false` si el cliente ya no está.
async fn enviar(socket: &mut WebSocket, mensaje: &MensajeEvento) -> bool {
    match serde_json::to_string(mensaje) {
        Ok(texto) => socket.send(Message::Text(texto.into())).await.is_ok(),
        Err(_) => true,
    }
}

/// Indica si un evento del bus va dirigido a este usuario (`datos.usuarios` lo incluye).
fn es_para(evento: &EventoDominio, usuario_id: u64) -> bool {
    let id = usuario_id.to_string();
    evento.datos["usuarios"]
        .as_array()
        .is_some_and(|us| us.iter().any(|u| u.as_str() == Some(id.as_str())))
}

/// Mensaje con la posición de una furgoneta para este usuario, si le toca verla: completa con
/// `reparto.posiciones_ver`; redondeada y sin la furgoneta si es uno de los clientes del suceso
/// (RN-26, [PROVISIONAL · PI-110]).
fn posicion_para(
    evento: &EventoDominio,
    usuario_id: u64,
    ve_posiciones: bool,
) -> Option<MensajeEvento> {
    let d = &evento.datos;
    if ve_posiciones {
        return Some(MensajeEvento::new(
            ::reparto::CODIGO,
            evento.tipo,
            serde_json::json!({
                "ruta_id": d["ruta_id"],
                "vehiculo_id": d["vehiculo_id"],
                "latitud": d["latitud"],
                "longitud": d["longitud"],
            }),
        ));
    }
    let id = usuario_id.to_string();
    let es_cliente = d["clientes"]
        .as_array()
        .is_some_and(|cs| cs.iter().any(|c| c.as_str() == Some(id.as_str())));
    if !es_cliente {
        return None;
    }
    let redondear = |v: &serde_json::Value| v.as_f64().map(|x| (x * 1000.0).round() / 1000.0);
    Some(MensajeEvento::new(
        ::reparto::CODIGO,
        evento.tipo,
        serde_json::json!({
            "ruta_id": d["ruta_id"],
            "latitud": redondear(&d["latitud"]),
            "longitud": redondear(&d["longitud"]),
        }),
    ))
}

/// Indica si el usuario ve las posiciones de las furgonetas (`reparto.posiciones_ver`).
async fn ve_posiciones(estado: &EstadoApp, sesion: &SesionValida) -> bool {
    estado.modulo_activo(::reparto::CODIGO)
        && ::reparto::servicio::ServicioReparto::new(estado.pool.clone())
            .ve_posiciones(&sesion.sujeto)
            .await
            .unwrap_or(false)
}

/// Busca avisos nuevos y cambios en el resumen, y los envía. Devuelve `false` si el cliente ya
/// no está. Si el usuario no tiene el permiso de ver sus avisos, no envía nada (P-21: se mira en
/// cada comprobación).
async fn comprobar_avisos(
    socket: &mut WebSocket,
    servicio: &ServicioNotif,
    sesion: &SesionValida,
    estado: &mut EstadoAvisos,
) -> bool {
    let actor = &sesion.sujeto;
    match servicio.avisos_nuevos(actor, estado.ultimo_id).await {
        Ok(nuevos) => {
            for aviso in nuevos {
                estado.ultimo_id = estado.ultimo_id.max(aviso.id);
                if !enviar(
                    socket,
                    &MensajeEvento::new("notif", "aviso", AvisoApi::from(aviso)),
                )
                .await
                {
                    return false;
                }
            }
        }
        Err(ErrorNucleo::Prohibido { .. }) => return true,
        Err(e) => {
            tracing::warn!(error = %e, "canal de eventos: no se han podido leer los avisos");
            return true;
        }
    }
    match servicio.mi_resumen(actor).await {
        Ok(resumen) if estado.resumen != Some(resumen) => {
            estado.resumen = Some(resumen);
            enviar(
                socket,
                &MensajeEvento::new("notif", "resumen", ResumenAvisos::from(resumen)),
            )
            .await
        }
        Ok(_) | Err(ErrorNucleo::Prohibido { .. }) => true,
        Err(e) => {
            tracing::warn!(error = %e, "canal de eventos: no se ha podido leer el resumen");
            true
        }
    }
}

/// Atiende un canal abierto hasta que el cliente lo cierra o la sesión deja de valer.
async fn atender(
    mut socket: WebSocket,
    estado: EstadoApp,
    token: String,
    mut sesion: SesionValida,
) {
    let mut bus = estado.eventos.suscribir();
    let con_avisos = estado.modulo_activo(::notif::CODIGO);
    let servicio = ServicioNotif::new(estado.pool.clone());
    let usuario_id = sesion.sujeto.usuario_id;

    if !enviar(
        &mut socket,
        &MensajeEvento::new(
            "nucleo",
            "conectado",
            serde_json::json!({ "usuario_id": usuario_id.to_string() }),
        ),
    )
    .await
    {
        return;
    }

    // Al conectar solo se envía el resumen: los avisos anteriores se consultan por HTTP.
    let mut avisos = EstadoAvisos {
        ultimo_id: 0,
        resumen: None,
    };
    if con_avisos {
        if let Ok(r) = servicio.mi_resumen(&sesion.sujeto).await {
            avisos.ultimo_id = r.ultimo_id.unwrap_or(0);
        }
        if !comprobar_avisos(&mut socket, &servicio, &sesion, &mut avisos).await {
            return;
        }
    }

    let mut posiciones = ve_posiciones(&estado, &sesion).await;

    let mut comprobacion = tokio::time::interval(COMPROBACION);
    comprobacion.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    comprobacion.tick().await;
    let mut revalidacion = tokio::time::interval(REVALIDACION);
    revalidacion.tick().await;

    loop {
        let comprobar = tokio::select! {
            entrante = socket.recv() => match entrante {
                // Lo que mande el cliente se ignora; los pings los responde la biblioteca.
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => false,
            },
            evento = bus.recv() => match evento {
                Ok(e) if e.modulo == ::reparto::CODIGO && e.tipo == POSICION => {
                    if let Some(m) = posicion_para(&e, usuario_id, posiciones)
                        && !enviar(&mut socket, &m).await
                    {
                        break;
                    }
                    false
                }
                Ok(e) => e.modulo == ::notif::CODIGO && es_para(&e, usuario_id),
                // Se han perdido eventos: se mira la BD por si acaso.
                Err(RecvError::Lagged(_)) => true,
                Err(RecvError::Closed) => break,
            },
            _ = comprobacion.tick() => true,
            _ = revalidacion.tick() => {
                match servicio_ident(&estado).validar_sesion(&token, Utc::now()).await {
                    Ok(nueva) => {
                        sesion = nueva;
                        posiciones = ve_posiciones(&estado, &sesion).await;
                        false
                    }
                    Err(ErrorNucleo::NoAutenticado) => {
                        let _ = socket
                            .send(Message::Close(Some(CloseFrame {
                                code: CIERRE_SESION,
                                reason: "".into(),
                            })))
                            .await;
                        break;
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "canal de eventos: no se ha podido revalidar la sesión");
                        false
                    }
                }
            }
        };
        if comprobar
            && con_avisos
            && !comprobar_avisos(&mut socket, &servicio, &sesion, &mut avisos).await
        {
            break;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn token_en_los_subprotocolos() {
        let mut c = HeaderMap::new();
        assert_eq!(token_de_subprotocolo(&c), None);
        c.insert(
            header::SEC_WEBSOCKET_PROTOCOL,
            HeaderValue::from_static("amason, amason.token.abc123"),
        );
        assert_eq!(token_de_subprotocolo(&c).as_deref(), Some("abc123"));
    }

    #[test]
    fn posiciones_para_logistica_y_para_el_cliente() {
        let e = EventoDominio::new(
            "reparto",
            POSICION,
            serde_json::json!({
                "ruta_id": "3", "vehiculo_id": "5",
                "latitud": 36.721_345, "longitud": -4.421_987,
                "clientes": ["7"],
            }),
        );
        let completa = posicion_para(&e, 9, true).expect("Logística la ve");
        assert_eq!(completa.datos["vehiculo_id"], "5");
        assert_eq!(completa.datos["latitud"], 36.721_345);
        let cliente = posicion_para(&e, 7, false).expect("el cliente la ve");
        assert_eq!(cliente.datos["latitud"], 36.721);
        assert_eq!(cliente.datos["longitud"], -4.422);
        assert!(cliente.datos.get("vehiculo_id").is_none());
        assert!(posicion_para(&e, 8, false).is_none());
    }

    #[test]
    fn eventos_dirigidos_a_un_usuario() {
        let e = EventoDominio::new(
            "notif",
            "avisos_nuevos",
            serde_json::json!({ "usuarios": ["7", "9"] }),
        );
        assert!(es_para(&e, 7));
        assert!(!es_para(&e, 8));
        let sin = EventoDominio::new("notif", "avisos_nuevos", serde_json::json!({}));
        assert!(!es_para(&sin, 7));
    }
}
