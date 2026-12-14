//! Auditoría de las lecturas denegadas (RF-106, PI-94; requisitos §8.1, regla 5).
//!
//! Los módulos apuntan ellos mismos los cambios denegados, dentro de su transacción. Las
//! consultas (`GET`) que terminan en 403 no pasaban por ningún apunte; esta capa las registra
//! para todos los módulos a la vez, sin tocar cada manejador:
//!
//! - al entrar una lectura deja en la petición una [`RanuraActor`], que rellena el extractor de
//!   sesión ([`crate::ident::SesionActual`]) cuando la comprueba;
//! - si la respuesta es 403 y trae el permiso que faltaba ([`PermisoDenegado`], lo pone
//!   [`crate::error::ErrorApi`]), se apunta una «consulta» denegada con la ruta y el permiso;
//! - si el propio módulo ya apuntó el intento durante la petición (la consulta de la auditoría
//!   lo hace), no se repite.
//!
//! No decide nada: solo deja constancia de lo que ya ha denegado el módulo. **[PROPUESTA]**

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use chrono::{DurationRound, TimeDelta, Utc};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use serde_json::json;

use crate::estado::EstadoApp;

/// Quién hace la petición, si llega a comprobarse su sesión.
#[derive(Debug, Clone, Default)]
pub struct RanuraActor(Arc<OnceLock<u64>>);

impl RanuraActor {
    pub(crate) fn anotar(&self, usuario_id: u64) {
        let _ = self.0.set(usuario_id);
    }

    fn usuario(&self) -> Option<u64> {
        self.0.get().copied()
    }
}

/// Permiso que faltaba en una respuesta 403.
#[derive(Debug, Clone)]
pub struct PermisoDenegado(pub String);

/// Largo máximo de `modulo` y `entidad` en `nucleo_auditoria`.
const LARGO_COLUMNA: usize = 64;

/// Capa de Axum (`middleware::from_fn_with_state`) montada sobre `/api/v1`.
pub async fn apuntar_lecturas_denegadas(
    State(estado): State<EstadoApp>,
    mut peticion: Request,
    siguiente: Next,
) -> Response {
    if !matches!(*peticion.method(), Method::GET | Method::HEAD) {
        return siguiente.run(peticion).await;
    }
    let ranura = RanuraActor::default();
    peticion.extensions_mut().insert(ranura.clone());
    // Sin la parte de `/api/v1`: `/terceros/clientes/7`.
    let ruta = peticion.uri().path().to_string();
    let ip = peticion
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip().to_string());
    // La columna `momento` guarda milésimas: se redondea hacia abajo para no perder el apunte
    // que el módulo haga en este mismo milisegundo.
    let inicio = Utc::now()
        .duration_trunc(TimeDelta::milliseconds(1))
        .unwrap_or_else(|_| Utc::now());

    let respuesta = siguiente.run(peticion).await;

    if respuesta.status() != StatusCode::FORBIDDEN {
        return respuesta;
    }
    let (Some(usuario), Some(PermisoDenegado(permiso))) = (
        ranura.usuario(),
        respuesta.extensions().get::<PermisoDenegado>(),
    ) else {
        return respuesta;
    };
    if let Err(e) = apuntar(&estado, usuario, &ruta, permiso, ip.as_deref(), inicio).await {
        // El 403 ya está decidido; un fallo al apuntar no debe cambiar la respuesta.
        tracing::warn!(error = %e, %ruta, "no se pudo apuntar la lectura denegada");
    }
    respuesta
}

async fn apuntar(
    estado: &EstadoApp,
    usuario: u64,
    ruta: &str,
    permiso: &str,
    ip: Option<&str>,
    inicio: chrono::DateTime<Utc>,
) -> nucleo::Resultado<()> {
    let mut conexion = estado.pool.acquire().await?;
    if auditoria::hay_denegado_desde(&mut conexion, usuario, inicio).await? {
        return Ok(());
    }
    let modulo: String = ruta
        .split('/')
        .find(|s| !s.is_empty())
        .unwrap_or("api")
        .chars()
        .take(LARGO_COLUMNA)
        .collect();
    let entidad: String = ruta.chars().take(LARGO_COLUMNA).collect();
    auditoria::registrar(
        &mut conexion,
        &Apunte::new(&modulo, Accion::Consulta, &entidad)
            .con_usuario(usuario)
            .con_ip(ip)
            .con_despues(json!({ "ruta": ruta, "permiso": permiso }))
            .con_resultado(ResultadoAccion::Denegado),
    )
    .await
}
