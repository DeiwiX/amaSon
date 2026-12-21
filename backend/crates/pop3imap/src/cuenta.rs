//! Entrada con la cuenta corporativa, igual que en SFTP: `ident` comprueba usuario y contraseña
//! (con el mismo bloqueo por intentos fallidos y la misma auditoría de accesos) y `correo`, que
//! puede usar su buzón.

use std::time::Duration;

use chrono::Utc;
use correo::servicio::ServicioCorreo;
use ident::permisos::Sujeto;
use ident::repositorio::TipoSesion;
use ident::servicio::{Origen, ServicioIdent};
use nucleo::{ErrorNucleo, Resultado};
use sqlx::MySqlPool;

/// Espera tras un intento fallido, para frenar a quien prueba contraseñas.
pub(crate) const ESPERA_FALLO: Duration = Duration::from_secs(2);

/// Sesión abierta de un trabajador.
pub(crate) struct Cuenta {
    ident: ServicioIdent,
    pub correo: ServicioCorreo,
    token: String,
    /// Dirección del buzón.
    pub direccion: String,
}

/// Por qué no se ha podido entrar.
pub(crate) enum Rechazo {
    /// Usuario o contraseña no válidos, cuenta bloqueada o contraseña inicial sin cambiar.
    Credenciales,
    /// Ha entrado, pero no puede usar el correo (permiso `correo.mi_buzon_usar`).
    SinPermiso,
    /// Fallo del servidor o de la base de datos.
    Interno(ErrorNucleo),
}

impl Cuenta {
    pub(crate) async fn entrar(
        pool: &MySqlPool,
        usuario: &str,
        clave: &str,
        ip: &str,
        agente: &'static str,
    ) -> Result<Self, Rechazo> {
        let ident = ServicioIdent::new(pool.clone());
        let origen = Origen {
            tipo: TipoSesion::Aplicacion,
            ip: (!ip.is_empty()).then_some(ip),
            agente: Some(agente),
        };
        let sesion = match ident
            .iniciar_sesion_protocolo(usuario, clave, origen, Utc::now())
            .await
        {
            Ok(s) => s,
            Err(
                ErrorNucleo::NoAutenticado
                | ErrorNucleo::Validacion { .. }
                | ErrorNucleo::Prohibido { .. }
                | ErrorNucleo::Conflicto(_),
            ) => return Err(Rechazo::Credenciales),
            Err(e) => return Err(Rechazo::Interno(e)),
        };
        let cerrar = |ident: ServicioIdent, token: String| async move {
            let _ = ident.cerrar_sesion(&token, Utc::now()).await;
        };
        if sesion.debe_cambiar_clave {
            // Primero hay que cambiar la contraseña inicial en la aplicación.
            cerrar(ident, sesion.token).await;
            return Err(Rechazo::Credenciales);
        }
        let mut cuenta = Self {
            ident,
            correo: ServicioCorreo::new(pool.clone()),
            token: sesion.token,
            direccion: String::new(),
        };
        let actor = match cuenta.actor().await {
            Ok(a) => a,
            Err(e) => {
                cuenta.salir().await;
                return Err(Rechazo::Interno(e));
            }
        };
        match cuenta.correo.abrir_buzon_remoto(&actor).await {
            Ok(d) => cuenta.direccion = d,
            Err(e) => {
                cuenta.salir().await;
                return Err(match e {
                    ErrorNucleo::Prohibido { .. } | ErrorNucleo::NoEncontrado(_) => {
                        Rechazo::SinPermiso
                    }
                    otro => Rechazo::Interno(otro),
                });
            }
        }
        Ok(cuenta)
    }

    /// El trabajador, con sus permisos de ahora (la sesión puede haber caducado o la cuenta
    /// haberse bloqueado mientras tanto).
    pub(crate) async fn actor(&self) -> Resultado<Sujeto> {
        Ok(self
            .ident
            .validar_sesion(&self.token, Utc::now())
            .await?
            .sujeto)
    }

    /// Cierra la sesión de `ident` (queda en la auditoría).
    pub(crate) async fn salir(self) {
        if let Err(e) = self.ident.cerrar_sesion(&self.token, Utc::now()).await {
            tracing::warn!(error = %e, "no se pudo cerrar la sesión del programa de correo");
        }
    }
}
