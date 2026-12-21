//! Acceso a la gestión documental por SFTP (RF-141, PI-117; RF-02, RF-16, RF-106).
//!
//! Servidor SSH integrado en el backend que solo ofrece el subsistema `sftp`: ni terminal ni
//! órdenes remotas. Con un cliente SFTP cualquiera (FileZilla, WinSCP, `sftp`) se suben y bajan
//! los documentos de `docs` con la cuenta corporativa de siempre:
//!
//! - **Entrada:** correo corporativo y contraseña, comprobados por `ident` como en la aplicación
//!   (mismo bloqueo por intentos fallidos y misma auditoría de accesos). Quien aún tiene que
//!   cambiar la contraseña inicial no entra hasta cambiarla en la aplicación.
//! - **Permisos y auditoría:** cada orden pasa por los casos de uso de `docs`, que comprueban los
//!   permisos por departamento en cada operación (P-16, P-21) y dejan su apunte (PI-94).
//! - **Árbol:** `/<DEPARTAMENTO>/<carpeta>/…/<documento>`; ver [`sistema`].
//!
//! No hay FTP sin cifrar: usuario y contraseña viajarían a la vista (PI-117). La capa no tiene
//! reglas de negocio, igual que `api` (ADR-0004).

pub mod ruta;
pub mod sistema;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use docs::almacen::Almacen;
use docs::servicio::ServicioDocs;
use ident::repositorio::TipoSesion;
use ident::servicio::{Origen, ServicioIdent};
use nucleo::{ErrorNucleo, Resultado};
use russh::keys::PrivateKey;
use russh::keys::ssh_key::LineEnding;
use russh::keys::ssh_key::private::{Ed25519Keypair, KeypairData};
use russh::server::{Auth, ChannelOpenHandle, Msg, Server as _, Session};
use russh::{Channel, ChannelId, MethodKind, MethodSet};
use sqlx::MySqlPool;

use crate::sistema::SesionSftp;

/// Programa que figura en la auditoría como origen de la sesión.
pub const AGENTE: &str = "sftp";

/// Módulo con el que se apunta en la auditoría lo que se hace por SFTP (hoja del cliente, bloque
/// 4); la entrada y la salida las apunta `ident` con `"canal": "sftp"`.
pub const CODIGO_AUDITORIA: &str = "sftp";

/// Lee la clave del servidor o, si no existe, crea una Ed25519 y la guarda (formato OpenSSH).
/// La huella de esta clave es la que los clientes guardan la primera vez que se conectan: si se
/// pierde, avisarán de que el servidor ha cambiado.
pub fn clave_del_servidor(ruta: &Path) -> Resultado<PrivateKey> {
    if ruta.exists() {
        return PrivateKey::read_openssh_file(ruta).map_err(|e| {
            ErrorNucleo::Interno(format!("clave del servidor SFTP {}: {e}", ruta.display()))
        });
    }
    let mut semilla = [0u8; 32];
    getrandom::fill(&mut semilla)
        .map_err(|e| ErrorNucleo::Interno(format!("generar la clave del servidor SFTP: {e}")))?;
    let clave = PrivateKey::new(
        KeypairData::Ed25519(Ed25519Keypair::from_seed(&semilla)),
        "amason-sftp",
    )
    .map_err(|e| ErrorNucleo::Interno(format!("clave del servidor SFTP: {e}")))?;
    if let Some(carpeta) = ruta.parent() {
        std::fs::create_dir_all(carpeta).map_err(|e| {
            ErrorNucleo::NoDisponible(format!(
                "carpeta de la clave SFTP {}: {e}",
                carpeta.display()
            ))
        })?;
    }
    clave
        .write_openssh_file(ruta, LineEnding::LF)
        .map_err(|e| ErrorNucleo::NoDisponible(format!("guardar la clave SFTP: {e}")))?;
    tracing::info!(ruta = %ruta.display(), "clave nueva del servidor SFTP");
    Ok(clave)
}

/// Configuración SSH: solo contraseña, espera tras un fallo y desconexión por inactividad.
pub fn configuracion(clave: PrivateKey) -> russh::server::Config {
    let mut metodos = MethodSet::empty();
    metodos.push(MethodKind::Password);
    russh::server::Config {
        methods: metodos,
        auth_rejection_time: Duration::from_secs(2),
        auth_rejection_time_initial: Some(Duration::from_secs(0)),
        max_auth_attempts: 3,
        inactivity_timeout: Some(Duration::from_secs(30 * 60)),
        keys: vec![clave],
        ..Default::default()
    }
}

/// Servidor SFTP: crea una sesión por conexión.
#[derive(Clone)]
pub struct ServidorSftp {
    pool: MySqlPool,
    almacen: Almacen,
}

impl ServidorSftp {
    pub fn new(pool: MySqlPool, almacen: Almacen) -> Self {
        Self { pool, almacen }
    }

    /// Atiende conexiones en el socket hasta que el proceso termina.
    pub async fn servir(
        mut self,
        oyente: tokio::net::TcpListener,
        config: russh::server::Config,
    ) -> Resultado<()> {
        self.run_on_socket(Arc::new(config), &oyente)
            .await
            .map_err(|e| ErrorNucleo::NoDisponible(format!("servidor SFTP: {e}")))
    }
}

impl russh::server::Server for ServidorSftp {
    type Handler = ConexionSsh;

    fn new_client(&mut self, direccion: Option<SocketAddr>) -> ConexionSsh {
        ConexionSsh {
            pool: self.pool.clone(),
            almacen: self.almacen.clone(),
            ip: direccion.map(|d| d.ip().to_string()),
            token: None,
            usuario_id: None,
            canales: Vec::new(),
        }
    }

    fn handle_session_error(&mut self, error: russh::Error) {
        tracing::debug!(%error, "conexión SFTP terminada con error");
    }
}

/// Una conexión SSH.
pub struct ConexionSsh {
    pool: MySqlPool,
    almacen: Almacen,
    ip: Option<String>,
    /// Token de la sesión de `ident`, una vez dentro.
    token: Option<String>,
    /// Quién ha entrado.
    usuario_id: Option<u64>,
    canales: Vec<Channel<Msg>>,
}

impl ConexionSsh {
    fn ident(&self) -> ServicioIdent {
        ServicioIdent::new(self.pool.clone())
    }
}

impl Drop for ConexionSsh {
    /// Al desconectar se cierra la sesión de `ident` (queda en la auditoría).
    fn drop(&mut self) {
        if let Some(token) = self.token.take() {
            let ident = self.ident();
            if let Ok(rt) = tokio::runtime::Handle::try_current() {
                rt.spawn(async move {
                    if let Err(e) = ident.cerrar_sesion(&token, Utc::now()).await {
                        tracing::warn!(error = %e, "no se pudo cerrar la sesión SFTP");
                    }
                });
            }
        }
    }
}

impl russh::server::Handler for ConexionSsh {
    type Error = russh::Error;

    async fn auth_password(&mut self, usuario: &str, clave: &str) -> Result<Auth, Self::Error> {
        let origen = Origen {
            tipo: TipoSesion::Aplicacion,
            ip: self.ip.as_deref(),
            agente: Some(AGENTE),
        };
        match self
            .ident()
            .iniciar_sesion_protocolo(usuario, clave, origen, Utc::now())
            .await
        {
            Ok(s) if !s.debe_cambiar_clave => {
                self.token = Some(s.token);
                self.usuario_id = Some(s.usuario_id);
                Ok(Auth::Accept)
            }
            Ok(s) => {
                // Primero hay que cambiar la contraseña inicial en la aplicación.
                let _ = self.ident().cerrar_sesion(&s.token, Utc::now()).await;
                Ok(Auth::reject())
            }
            Err(_) => Ok(Auth::reject()),
        }
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _session: &mut Session,
    ) -> Result<(), Self::Error> {
        self.canales.push(channel);
        reply.accept().await;
        Ok(())
    }

    async fn channel_eof(
        &mut self,
        channel: ChannelId,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.close(channel)?;
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        channel_id: ChannelId,
        nombre: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        let posicion = self.canales.iter().position(|c| c.id() == channel_id);
        match (nombre, posicion, self.token.clone(), self.usuario_id) {
            ("sftp", Some(i), Some(token), Some(usuario_id)) => {
                let canal = self.canales.swap_remove(i);
                session.channel_success(channel_id)?;
                let sesion = SesionSftp::new(
                    ServicioDocs::new(self.pool.clone(), self.almacen.clone()),
                    self.ident(),
                    token,
                    sistema::Quien {
                        pool: self.pool.clone(),
                        usuario_id,
                        ip: self.ip.clone(),
                    },
                );
                russh_sftp::server::run(canal.into_stream(), sesion).await;
            }
            _ => session.channel_failure(channel_id)?,
        }
        Ok(())
    }
}
