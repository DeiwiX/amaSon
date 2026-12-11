//! Bus de eventos de dominio en proceso.
//!
//! Permite que un módulo avise a otros (y a los clientes conectados por WebSocket, RNF-12) sin
//! depender de ellos. Es un canal de difusión en memoria: si nadie escucha, el evento se pierde.
//! Lo que deba sobrevivir a un reinicio se guarda además en BD dentro de la misma transacción.

use chrono::{DateTime, Utc};
use serde::Serialize;
use tokio::sync::broadcast;

/// Evento publicado por un módulo.
#[derive(Debug, Clone, Serialize)]
pub struct EventoDominio {
    /// Módulo que lo publica (`envios`).
    pub modulo: &'static str,
    /// Tipo de evento (`estado_cambiado`).
    pub tipo: &'static str,
    /// Datos del evento en JSON.
    pub datos: serde_json::Value,
    pub momento: DateTime<Utc>,
}

impl EventoDominio {
    pub fn new(modulo: &'static str, tipo: &'static str, datos: serde_json::Value) -> Self {
        Self {
            modulo,
            tipo,
            datos,
            momento: Utc::now(),
        }
    }
}

/// Bus de eventos compartido por todo el servidor.
#[derive(Clone)]
pub struct BusEventos {
    emisor: broadcast::Sender<EventoDominio>,
}

impl BusEventos {
    /// Crea un bus que retiene hasta `capacidad` eventos para suscriptores lentos.
    pub fn new(capacidad: usize) -> Self {
        let (emisor, _) = broadcast::channel(capacidad.max(1));
        Self { emisor }
    }

    /// Publica un evento. Devuelve cuántos suscriptores lo recibirán.
    pub fn publicar(&self, evento: EventoDominio) -> usize {
        tracing::debug!(
            modulo = evento.modulo,
            tipo = evento.tipo,
            "evento publicado"
        );
        self.emisor.send(evento).unwrap_or(0)
    }

    /// Se suscribe a todos los eventos publicados a partir de ahora.
    pub fn suscribir(&self) -> broadcast::Receiver<EventoDominio> {
        self.emisor.subscribe()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[tokio::test]
    async fn publica_y_recibe() {
        let bus = BusEventos::new(8);
        assert_eq!(
            bus.publicar(EventoDominio::new("x", "y", serde_json::json!({}))),
            0
        );
        let mut rx = bus.suscribir();
        let n = bus.publicar(EventoDominio::new(
            "envios",
            "estado_cambiado",
            serde_json::json!({"id": 1}),
        ));
        assert_eq!(n, 1);
        let e = rx.recv().await.expect("evento");
        assert_eq!(e.tipo, "estado_cambiado");
        assert_eq!(e.datos["id"], 1);
    }
}
