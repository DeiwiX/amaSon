//! Casos de uso de identidad: sesiones, contraseñas y alta de usuarios.
//!
//! Cada función pública es un caso de uso completo: comprueba el permiso (denegado por defecto),
//! valida con las reglas de dominio, trabaja dentro de una transacción y deja su apunte en la
//! auditoría (RF-106). Aquí no hay HTTP: la capa `api` traduce las peticiones a estas llamadas.
//!
//! Reglas de seguridad (ADR-0009):
//! - Un inicio de sesión fallido responde siempre lo mismo, exista o no la cuenta y esté o no
//!   bloqueada; el motivo real solo queda en la auditoría.
//! - Ni las contraseñas, ni los tokens, ni sus hashes salen de este módulo ni se anotan.
//! - Los valores de duración y bloqueo son provisionales, a concretar con API y frontend.
//! - Una cuenta solo puede estar abierta en un equipo a la vez (`ident.sesion_unica`): si ya hay
//!   una sesión usada en los últimos `ident.sesion_minutos_inactividad` minutos, el nuevo inicio de
//!   sesión se rechaza con [`SESION_EN_USO`]. Solo se comprueba con la contraseña correcta, así que
//!   no revela nada a quien no la sabe.

use std::sync::atomic::{AtomicBool, Ordering};

use chrono::{DateTime, Duration, Utc};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::parametros;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::{MySqlConnection, MySqlPool};

use crate::bloqueo::{EstadoIntentos, PoliticaBloqueo};
use crate::permisos::{MatrizPermisos, ROL_SUPERADMIN, Sujeto};
use crate::repositorio::{self as repo, AltaSesion, AltaUsuario, FilaUsuario};
use crate::{CODIGO, cache, contrasenas, permiso, tokens};

pub use crate::repositorio::{TipoSesion, TipoUsuario};

/// Roles que solo puede asignar quien gestiona permisos (P-12).
pub(crate) const ROLES_PRIVILEGIADOS: &[&str] = &["ADMIN", "JEFE_DEPTO"];

pub(crate) const ESTADO_ACTIVO: &str = "activo";

/// Duración de las sesiones (provisional).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PoliticaSesion {
    /// Horas que dura una sesión web.
    pub horas_web: i64,
    /// Días que dura el token de la aplicación; cada renovación lo alarga.
    pub dias_aplicacion: i64,
}

impl Default for PoliticaSesion {
    fn default() -> Self {
        Self {
            horas_web: 8,
            dias_aplicacion: 30,
        }
    }
}

impl PoliticaSesion {
    fn caducidad(&self, tipo: TipoSesion, ahora: DateTime<Utc>) -> DateTime<Utc> {
        self.caducidad_al_entrar(tipo, false, ahora)
    }

    /// Una sesión web con «Mantener la sesión iniciada» dura lo mismo que la de la aplicación.
    fn caducidad_al_entrar(
        &self,
        tipo: TipoSesion,
        mantener: bool,
        ahora: DateTime<Utc>,
    ) -> DateTime<Utc> {
        match tipo {
            TipoSesion::Web if !mantener => ahora + Duration::hours(self.horas_web),
            _ => ahora + Duration::days(self.dias_aplicacion),
        }
    }
}

/// Mensaje del conflicto con el que [`ServicioIdent::iniciar_sesion`] rechaza entrar en una cuenta
/// que ya está abierta en otro equipo. La API lo reconoce para responder con su propio código.
pub const SESION_EN_USO: &str = "sesion_en_uso";

/// Agentes con los que entran los servicios de red propios (SFTP, POP3, IMAP y SMTP). Sus sesiones
/// no cuentan para la regla de una sola sesión por cuenta.
pub const AGENTES_DE_PROTOCOLO: &[&str] = &["sftp", "pop3", "imap", "smtp"];

fn es_agente_de_protocolo(agente: &str) -> bool {
    AGENTES_DE_PROTOCOLO.contains(&agente)
}

/// Parámetro: una cuenta solo puede estar abierta en un equipo a la vez.
pub const PARAMETRO_SESION_UNICA: &str = "ident.sesion_unica";
/// Parámetro: minutos sin uso tras los que una sesión se da por abandonada.
pub const PARAMETRO_MINUTOS_INACTIVIDAD: &str = "ident.sesion_minutos_inactividad";
/// Valor de [`PARAMETRO_MINUTOS_INACTIVIDAD`] si falta o no es válido.
pub const MINUTOS_INACTIVIDAD_DEFECTO: i64 = 5;

/// La regla de una sola sesión por cuenta está encendida en este proceso.
static SESION_UNICA_ENCENDIDA: AtomicBool = AtomicBool::new(false);

/// Enciende la regla de una sola sesión por cuenta. Lo llama el servidor al arrancar; las pruebas
/// trabajan sin ella (entran varias veces con la misma cuenta y a la vez) salvo las que la prueban.
/// Una vez encendida, la gobiernan los parámetros `ident.sesion_unica` e
/// `ident.sesion_minutos_inactividad`.
pub fn encender_sesion_unica() {
    SESION_UNICA_ENCENDIDA.store(true, Ordering::SeqCst);
}

/// Si la regla de una sola sesión por cuenta está activa, los minutos sin uso tras los que una
/// sesión se da por abandonada; `None` si está desactivada. Sin el parámetro, activa.
async fn sesion_unica(conexion: &mut MySqlConnection) -> Resultado<Option<i64>> {
    let activa = parametros::por_clave(conexion, PARAMETRO_SESION_UNICA)
        .await?
        .is_none_or(|p| p.valor.trim() != "false");
    if !activa {
        return Ok(None);
    }
    let minutos = parametros::por_clave(conexion, PARAMETRO_MINUTOS_INACTIVIDAD)
        .await?
        .and_then(|p| p.valor.trim().parse::<i64>().ok())
        .filter(|m| (1..=24 * 60).contains(m))
        .unwrap_or(MINUTOS_INACTIVIDAD_DEFECTO);
    Ok(Some(minutos))
}

/// Desde dónde llega la petición.
#[derive(Debug, Clone, Copy)]
pub struct Origen<'a> {
    pub tipo: TipoSesion,
    pub ip: Option<&'a str>,
    pub agente: Option<&'a str>,
}

/// Lo que la persona elige al entrar (RF-152).
#[derive(Debug, Clone, Copy, Default)]
pub struct Preferencias<'a> {
    /// «Mantener la sesión iniciada». En web, la sesión dura como la de la aplicación y la cookie
    /// sobrevive al cierre del navegador; sin marcarla, dura `horas_web` y la cookie es de sesión.
    pub mantener: bool,
    /// Identificador al azar que la aplicación guarda en el equipo. Quien vuelve a entrar desde el
    /// mismo equipo sustituye su sesión anterior en vez de quedarse fuera (RF-151). Se ignora si
    /// no tiene entre 16 y 128 caracteres.
    pub equipo: Option<&'a str>,
}

/// Resultado de iniciar o renovar una sesión. El token solo se entrega aquí, una vez.
#[derive(Clone)]
pub struct SesionIniciada {
    pub token: String,
    pub expira_en: DateTime<Utc>,
    pub usuario_id: u64,
    pub nombre_visible: String,
    /// Si es `true`, lo único que debe permitirse es cambiar la contraseña.
    pub debe_cambiar_clave: bool,
}

// El token no debe acabar en un registro por un `{:?}` descuidado.
impl std::fmt::Debug for SesionIniciada {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SesionIniciada")
            .field("token", &"<oculto>")
            .field("expira_en", &self.expira_en)
            .field("usuario_id", &self.usuario_id)
            .field("debe_cambiar_clave", &self.debe_cambiar_clave)
            .finish()
    }
}

/// Sesión comprobada: quién es y qué roles tiene en este momento.
#[derive(Debug, Clone)]
pub struct SesionValida {
    pub sesion_id: u64,
    pub sujeto: Sujeto,
    pub login: String,
    pub nombre_visible: String,
    pub debe_cambiar_clave: bool,
}

/// Datos para dar de alta un usuario.
#[derive(Debug, Clone)]
pub struct NuevoUsuario<'a> {
    /// Correo corporativo, o correo del cliente o del comercio (RF-94).
    pub login: &'a str,
    pub nombre_visible: &'a str,
    pub tipo: TipoUsuario,
    /// Código del rol inicial.
    pub rol: &'a str,
    /// Código del departamento en el que tendrá el rol, si procede.
    pub departamento: Option<&'a str>,
    /// Contraseña inicial; el usuario tendrá que cambiarla en su primer acceso.
    pub clave_inicial: &'a str,
}

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioIdent {
    pub(crate) pool: MySqlPool,
    bloqueo: PoliticaBloqueo,
    sesiones: PoliticaSesion,
}

/// Pasa el login a su forma canónica: sin espacios alrededor y en minúsculas.
pub fn normalizar_login(login: &str) -> String {
    login.trim().to_lowercase()
}

pub(crate) fn validar_login(login: &str) -> Resultado<()> {
    let partes: Vec<&str> = login.split('@').collect();
    let valido = login.len() <= 254
        && partes.len() == 2
        && !partes[0].is_empty()
        && partes[1].contains('.')
        && !partes[1].starts_with('.')
        && !partes[1].ends_with('.')
        && !login.chars().any(|c| c.is_whitespace() || c.is_control());
    if valido {
        Ok(())
    } else {
        Err(ErrorNucleo::validacion(
            "login",
            "debe ser una dirección de correo",
        ))
    }
}

/// Comprueba una contraseña fuera del hilo asíncrono: Argon2 tarda a propósito.
async fn verificar_clave(clave: &str, hash: Option<String>) -> Resultado<bool> {
    let clave = clave.to_owned();
    tokio::task::spawn_blocking(move || match hash {
        Some(h) => contrasenas::verificar(&clave, &h),
        None => {
            // Cuenta inexistente o sin contraseña: se hace el mismo trabajo para que el tiempo
            // de respuesta no delate si el correo existe.
            let _ = contrasenas::generar_hash(&clave);
            false
        }
    })
    .await
    .map_err(|e| ErrorNucleo::Interno(format!("comprobación de contraseña: {e}")))
}

async fn cifrar_clave(clave: &str) -> Resultado<String> {
    let clave = clave.to_owned();
    tokio::task::spawn_blocking(move || contrasenas::generar_hash(&clave))
        .await
        .map_err(|e| ErrorNucleo::Interno(format!("cifrado de contraseña: {e}")))?
}

pub(crate) async fn sujeto_de(
    conexion: &mut MySqlConnection,
    usuario: &FilaUsuario,
) -> Resultado<Sujeto> {
    Ok(Sujeto {
        usuario_id: usuario.id,
        activo: usuario.estado == ESTADO_ACTIVO,
        roles: repo::roles_vigentes(conexion, usuario.id).await?,
    })
}

impl ServicioIdent {
    pub fn new(pool: MySqlPool) -> Self {
        Self {
            pool,
            bloqueo: PoliticaBloqueo::default(),
            sesiones: PoliticaSesion::default(),
        }
    }

    pub fn con_politicas(mut self, bloqueo: PoliticaBloqueo, sesiones: PoliticaSesion) -> Self {
        self.bloqueo = bloqueo;
        self.sesiones = sesiones;
        self
    }

    /// Inicia sesión con correo y contraseña (RF-11, RF-94).
    ///
    /// Si algo falla devuelve siempre [`ErrorNucleo::NoAutenticado`], sin distinguir el motivo.
    ///
    /// Una cuenta solo puede estar abierta en un equipo a la vez: ver [`SESION_EN_USO`].
    pub async fn iniciar_sesion(
        &self,
        login: &str,
        clave: &str,
        origen: Origen<'_>,
        ahora: DateTime<Utc>,
    ) -> Resultado<SesionIniciada> {
        self.iniciar_sesion_con(login, clave, origen, Preferencias::default(), ahora)
            .await
    }

    /// Como [`Self::iniciar_sesion`], con lo que la persona elige al entrar (RF-152).
    pub async fn iniciar_sesion_con(
        &self,
        login: &str,
        clave: &str,
        origen: Origen<'_>,
        preferencias: Preferencias<'_>,
        ahora: DateTime<Utc>,
    ) -> Resultado<SesionIniciada> {
        // Un agente HTTP que se haga pasar por un servicio de red no se libra de la regla.
        let origen = Origen {
            agente: origen.agente.filter(|a| !es_agente_de_protocolo(a)),
            ..origen
        };
        self.abrir_sesion(login, clave, origen, preferencias, true, ahora)
            .await
    }

    /// Inicia sesión desde un servicio de red propio (SFTP, POP3, IMAP o SMTP; RNF-17).
    ///
    /// Es la misma persona con su programa de correo o de archivos, así que ni comprueba ni cuenta
    /// para la regla de una sola sesión por cuenta. `agente` debe ser uno de
    /// [`AGENTES_DE_PROTOCOLO`].
    pub async fn iniciar_sesion_protocolo(
        &self,
        login: &str,
        clave: &str,
        origen: Origen<'_>,
        ahora: DateTime<Utc>,
    ) -> Resultado<SesionIniciada> {
        if !origen.agente.is_some_and(es_agente_de_protocolo) {
            return Err(ErrorNucleo::Interno(
                "iniciar_sesion_protocolo sin agente de protocolo".into(),
            ));
        }
        self.abrir_sesion(login, clave, origen, Preferencias::default(), false, ahora)
            .await
    }

    async fn abrir_sesion(
        &self,
        login: &str,
        clave: &str,
        origen: Origen<'_>,
        preferencias: Preferencias<'_>,
        comprobar_sesion_unica: bool,
        ahora: DateTime<Utc>,
    ) -> Resultado<SesionIniciada> {
        let equipo_hash = preferencias
            .equipo
            .map(str::trim)
            .filter(|e| (16..=128).contains(&e.chars().count()))
            .map(tokens::hash);
        let login = normalizar_login(login);
        let mut tx = self.pool.begin().await?;
        let usuario = repo::usuario_por_login_bloqueando(&mut tx, &login).await?;

        // Por qué programa entra (SFTP, POP3…), para filtrar la auditoría por canal (hoja del
        // cliente, bloque 4). En la aplicación no se apunta.
        let canal = origen.agente.filter(|a| es_agente_de_protocolo(a));
        let con_canal = |mut v: serde_json::Value| {
            if let Some(c) = canal {
                v["canal"] = json!(c);
            }
            v
        };
        let fallo = |motivo: &'static str, usuario_id: Option<u64>| {
            let mut apunte = Apunte::new(CODIGO, Accion::FalloSesion, "ident_usuario")
                .con_despues(con_canal(json!({ "motivo": motivo })))
                .con_ip(origen.ip)
                .con_resultado(ResultadoAccion::Denegado);
            if let Some(id) = usuario_id {
                apunte = apunte.con_usuario(id).con_entidad_id(id);
            }
            apunte
        };

        let Some(usuario) = usuario else {
            verificar_clave(clave, None).await?;
            auditoria::registrar(&mut tx, &fallo("cuenta_desconocida", None)).await?;
            tx.commit().await?;
            return Err(ErrorNucleo::NoAutenticado);
        };

        let intentos = EstadoIntentos {
            fallidos_seguidos: u32::from(usuario.intentos_fallidos),
            bloqueada_hasta: usuario.bloqueado_hasta,
        };
        let motivo_previo = if usuario.estado != ESTADO_ACTIVO {
            Some("cuenta_no_activa")
        } else if self.bloqueo.esta_bloqueada(&intentos, ahora) {
            Some("bloqueo_temporal")
        } else {
            None
        };
        if let Some(motivo) = motivo_previo {
            verificar_clave(clave, None).await?;
            auditoria::registrar(&mut tx, &fallo(motivo, Some(usuario.id))).await?;
            tx.commit().await?;
            return Err(ErrorNucleo::NoAutenticado);
        }

        if !verificar_clave(clave, usuario.clave_hash.clone()).await? {
            let nuevo = self.bloqueo.tras_fallo(&intentos, ahora);
            repo::guardar_intentos(
                &mut tx,
                usuario.id,
                u16::try_from(nuevo.fallidos_seguidos).unwrap_or(u16::MAX),
                nuevo.bloqueada_hasta,
            )
            .await?;
            let motivo = if nuevo.bloqueada_hasta.is_some() {
                "clave_incorrecta_y_bloqueo"
            } else {
                "clave_incorrecta"
            };
            auditoria::registrar(&mut tx, &fallo(motivo, Some(usuario.id))).await?;
            tx.commit().await?;
            return Err(ErrorNucleo::NoAutenticado);
        }

        let regla = if comprobar_sesion_unica && SESION_UNICA_ENCENDIDA.load(Ordering::SeqCst) {
            sesion_unica(&mut tx).await?
        } else {
            None
        };
        if let Some(minutos) = regla {
            let limite = ahora - Duration::minutes(minutos);
            let abiertas = repo::sesiones_abiertas_de_usuario(&mut tx, usuario.id, ahora).await?;
            // Desde el mismo equipo no se bloquea: es la misma persona que vuelve (RF-152).
            let mismo_equipo = |s: &repo::SesionAbierta| {
                equipo_hash.is_some() && s.equipo_hash.as_deref() == equipo_hash.as_deref()
            };
            if abiertas
                .iter()
                .any(|s| !mismo_equipo(s) && s.ultimo_uso_en.is_some_and(|uso| uso > limite))
            {
                auditoria::registrar(&mut tx, &fallo("sesion_en_uso", Some(usuario.id))).await?;
                tx.commit().await?;
                return Err(ErrorNucleo::Conflicto(SESION_EN_USO.to_string()));
            }
            // Las del mismo equipo se sustituyen; las que llevan más de `minutos` sin usarse se
            // dan por abandonadas. Unas y otras se cierran.
            for abandonada in abiertas {
                let evento = if mismo_equipo(&abandonada) {
                    "sustituida_mismo_equipo"
                } else {
                    "cierre_por_inactividad"
                };
                repo::revocar_sesion(&mut tx, abandonada.id, ahora).await?;
                auditoria::registrar(
                    &mut tx,
                    &Apunte::new(CODIGO, Accion::Acceso, "ident_sesion")
                        .con_usuario(usuario.id)
                        .con_entidad_id(abandonada.id)
                        .con_despues(json!({ "evento": evento }))
                        .con_ip(origen.ip),
                )
                .await?;
            }
        }

        repo::registrar_acceso(&mut tx, usuario.id, ahora).await?;
        let token = tokens::generar()?;
        let expira_en =
            self.sesiones
                .caducidad_al_entrar(origen.tipo, preferencias.mantener, ahora);
        let sesion_id = repo::crear_sesion(
            &mut tx,
            &AltaSesion {
                usuario_id: usuario.id,
                tipo: origen.tipo,
                token_hash: &tokens::hash(&token),
                expira_en,
                ip: origen.ip,
                agente: origen.agente,
                equipo_hash: equipo_hash.as_deref(),
            },
        )
        .await?;
        // Cuenta como usada desde ya: otro equipo no puede entrar mientras tanto.
        repo::tocar_sesion(&mut tx, sesion_id, ahora).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::InicioSesion, "ident_sesion")
                .con_usuario(usuario.id)
                .con_entidad_id(sesion_id)
                .con_despues(con_canal(json!({ "tipo": origen.tipo.como_texto() })))
                .con_ip(origen.ip),
        )
        .await?;
        tx.commit().await?;

        Ok(SesionIniciada {
            token,
            expira_en,
            usuario_id: usuario.id,
            nombre_visible: usuario.nombre_visible,
            debe_cambiar_clave: usuario.debe_cambiar_clave,
        })
    }

    /// Comprueba el token de una petición y devuelve quién es y qué roles tiene.
    ///
    /// Es lo primero que hace cada petición con sesión, así que va con prisa (RNF-03): si la
    /// sesión se comprobó hace unos segundos se toma de la memoria ([`crate::cache`]); si no,
    /// bastan dos consultas (sesión con usuario, y roles) y apuntar el último uso.
    pub async fn validar_sesion(
        &self,
        token: &str,
        ahora: DateTime<Utc>,
    ) -> Resultado<SesionValida> {
        if !tokens::tiene_forma_valida(token) {
            return Err(ErrorNucleo::NoAutenticado);
        }
        let hash = tokens::hash(token);
        if let Some(sesion) = cache::sesion(&hash, ahora) {
            return Ok(sesion);
        }
        // Se lee antes de consultar: si algo cambia mientras tanto, no se guarda (P-21).
        let generacion = cache::generacion();
        let mut conexion = self.pool.acquire().await?;
        let Some(fila) = repo::sesion_y_usuario_por_token_hash(&mut conexion, &hash).await? else {
            drop(conexion);
            // Puede ser un token ya sustituido: eso revoca la sesión entera (renovar_sesion).
            let mut tx = self.pool.begin().await?;
            self.revocar_si_es_token_antiguo(&mut tx, &hash, ahora)
                .await?;
            tx.commit().await?;
            cache::invalidar();
            return Err(ErrorNucleo::NoAutenticado);
        };
        if fila.revocada_en.is_some() || fila.expira_en <= ahora || fila.estado != ESTADO_ACTIVO {
            return Err(ErrorNucleo::NoAutenticado);
        }
        let roles = repo::roles_vigentes(&mut conexion, fila.usuario_id).await?;
        repo::tocar_sesion(&mut conexion, fila.sesion_id, ahora).await?;
        let sesion = SesionValida {
            sesion_id: fila.sesion_id,
            sujeto: Sujeto {
                usuario_id: fila.usuario_id,
                activo: true,
                roles,
            },
            login: fila.login,
            nombre_visible: fila.nombre_visible,
            debe_cambiar_clave: fila.debe_cambiar_clave,
        };
        cache::guardar_sesion(&hash, generacion, fila.expira_en, &sesion);
        Ok(sesion)
    }

    /// Cambia el token de una sesión de la aplicación por otro nuevo y alarga su caducidad.
    ///
    /// Si alguien presenta un token ya sustituido, la sesión se revoca entera: o bien se lo han
    /// robado al usuario, o bien el ladrón es quien renovó primero.
    pub async fn renovar_sesion(
        &self,
        token: &str,
        ahora: DateTime<Utc>,
    ) -> Resultado<SesionIniciada> {
        if !tokens::tiene_forma_valida(token) {
            return Err(ErrorNucleo::NoAutenticado);
        }
        let hash = tokens::hash(token);
        let mut tx = self.pool.begin().await?;
        let Some(sesion) = repo::sesion_por_token_hash(&mut tx, &hash).await? else {
            self.revocar_si_es_token_antiguo(&mut tx, &hash, ahora)
                .await?;
            tx.commit().await?;
            crate::cache::invalidar();
            return Err(ErrorNucleo::NoAutenticado);
        };
        if sesion.revocada_en.is_some()
            || sesion.expira_en <= ahora
            || sesion.tipo != TipoSesion::Aplicacion.como_texto()
        {
            return Err(ErrorNucleo::NoAutenticado);
        }
        let usuario = repo::usuario_por_id(&mut tx, sesion.usuario_id)
            .await?
            .filter(|u| u.estado == ESTADO_ACTIVO)
            .ok_or(ErrorNucleo::NoAutenticado)?;
        let nuevo = tokens::generar()?;
        let expira_en = self.sesiones.caducidad(TipoSesion::Aplicacion, ahora);
        repo::rotar_token(
            &mut tx,
            sesion.id,
            &tokens::hash(&nuevo),
            &hash,
            expira_en,
            ahora,
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(SesionIniciada {
            token: nuevo,
            expira_en,
            usuario_id: usuario.id,
            nombre_visible: usuario.nombre_visible,
            debe_cambiar_clave: usuario.debe_cambiar_clave,
        })
    }

    async fn revocar_si_es_token_antiguo(
        &self,
        conexion: &mut MySqlConnection,
        hash: &str,
        ahora: DateTime<Utc>,
    ) -> Resultado<()> {
        if let Some(sesion) = repo::sesion_por_token_anterior(conexion, hash).await? {
            repo::revocar_sesion(conexion, sesion.id, ahora).await?;
            auditoria::registrar(
                conexion,
                &Apunte::new(CODIGO, Accion::Acceso, "ident_sesion")
                    .con_usuario(sesion.usuario_id)
                    .con_entidad_id(sesion.id)
                    .con_despues(json!({ "motivo": "token_reutilizado", "revocada": true }))
                    .con_resultado(ResultadoAccion::Denegado),
            )
            .await?;
        }
        Ok(())
    }

    /// Cierra la sesión del token. No falla si el token no existe o ya estaba cerrada.
    pub async fn cerrar_sesion(&self, token: &str, ahora: DateTime<Utc>) -> Resultado<()> {
        if !tokens::tiene_forma_valida(token) {
            return Ok(());
        }
        let mut tx = self.pool.begin().await?;
        if let Some(sesion) = repo::sesion_por_token_hash(&mut tx, &tokens::hash(token)).await? {
            if sesion.revocada_en.is_none() {
                repo::revocar_sesion(&mut tx, sesion.id, ahora).await?;
                let mut despues = json!({ "evento": "cierre_sesion" });
                if let Some(a) = repo::agente_de_sesion(&mut tx, sesion.id)
                    .await?
                    .filter(|a| es_agente_de_protocolo(a))
                {
                    despues["canal"] = json!(a);
                }
                auditoria::registrar(
                    &mut tx,
                    &Apunte::new(CODIGO, Accion::CierreSesion, "ident_sesion")
                        .con_usuario(sesion.usuario_id)
                        .con_entidad_id(sesion.id)
                        .con_despues(despues),
                )
                .await?;
            }
        }
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }

    /// El usuario cambia su propia contraseña. Cierra sus demás sesiones.
    ///
    /// Devuelve `true` si era la contraseña inicial (o una restablecida) que tenía que cambiar:
    /// con eso la API sabe que es su primera entrada de verdad y le da la bienvenida (pedido del
    /// Product Owner del 18 dic 2026). Que la bienvenida llegue una sola vez lo deciden los
    /// módulos que la envían.
    pub async fn cambiar_clave(
        &self,
        sesion: &SesionValida,
        clave_actual: &str,
        clave_nueva: &str,
        ahora: DateTime<Utc>,
    ) -> Resultado<bool> {
        let usuario_id = sesion.sujeto.usuario_id;
        let mut tx = self.pool.begin().await?;
        let usuario = repo::usuario_por_id(&mut tx, usuario_id)
            .await?
            .filter(|u| u.estado == ESTADO_ACTIVO)
            .ok_or(ErrorNucleo::NoAutenticado)?;
        if !verificar_clave(clave_actual, usuario.clave_hash.clone()).await? {
            return Err(ErrorNucleo::validacion(
                "contrasena_actual",
                "no es correcta",
            ));
        }
        contrasenas::validar_politica(clave_nueva, &usuario.login)?;
        if clave_nueva == clave_actual {
            return Err(ErrorNucleo::validacion(
                "contrasena",
                "debe ser distinta de la actual",
            ));
        }
        let hash = cifrar_clave(clave_nueva).await?;
        repo::actualizar_clave(&mut tx, usuario_id, &hash, false, usuario_id).await?;
        repo::revocar_sesiones_de_usuario(&mut tx, usuario_id, Some(sesion.sesion_id), ahora)
            .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, "ident_usuario")
                .con_usuario(usuario_id)
                .con_entidad_id(usuario_id)
                .con_despues(json!({ "cambio": "contrasena" })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(usuario.debe_cambiar_clave)
    }

    /// Da de alta un usuario con su rol inicial (PI-68: administración y jefatura).
    ///
    /// El actor necesita `ident.usuarios_crear` sobre el departamento del nuevo usuario. Para
    /// asignar un rol privilegiado necesita además `ident.permisos_gestionar`, y el rol de
    /// superadministrador solo lo asigna otro superadministrador (provisional, PI-67).
    pub async fn crear_usuario(&self, actor: &Sujeto, datos: &NuevoUsuario<'_>) -> Resultado<u64> {
        let login = normalizar_login(datos.login);
        let nombre = datos.nombre_visible.trim();
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);

        let puede_asignar_rol = if datos.rol == ROL_SUPERADMIN {
            actor.es_superadministrador()
        } else if ROLES_PRIVILEGIADOS.contains(&datos.rol) {
            matriz.puede(actor, permiso::PERMISOS_GESTIONAR, datos.departamento)
        } else {
            true
        };
        // Sin departamento (clientes, comercios, superadministradores) solo da altas quien tiene
        // el permiso para todos: un jefe solo crea empleados de su departamento (P-12).
        let puede_crear = matriz
            .alcance(actor, permiso::USUARIOS_CREAR)
            .cubre(datos.departamento);
        let permiso_que_falta = if !puede_crear {
            Some(permiso::USUARIOS_CREAR)
        } else if !puede_asignar_rol {
            Some(permiso::PERMISOS_GESTIONAR)
        } else {
            None
        };
        if let Some(permiso) = permiso_que_falta {
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Alta, "ident_usuario")
                    .con_usuario(actor.usuario_id)
                    .con_despues(json!({
                        "permiso": permiso,
                        "rol": datos.rol,
                        "departamento": datos.departamento,
                    }))
                    .con_resultado(ResultadoAccion::Denegado),
            )
            .await?;
            tx.commit().await?;
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso.to_string(),
            });
        }

        validar_login(&login)?;
        if nombre.is_empty() || nombre.chars().count() > 150 {
            return Err(ErrorNucleo::validacion(
                "nombre_visible",
                "es obligatorio y admite hasta 150 caracteres",
            ));
        }
        contrasenas::validar_politica(datos.clave_inicial, &login)?;
        let Some((rol_id, departamento_id)) =
            repo::ids_de_rol_y_departamento(&mut tx, datos.rol, datos.departamento).await?
        else {
            return Err(ErrorNucleo::validacion(
                "rol",
                "el rol o el departamento no existen o están dados de baja",
            ));
        };
        if repo::existe_login(&mut tx, &login).await? {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un usuario con ese correo".into(),
            ));
        }

        let hash = cifrar_clave(datos.clave_inicial).await?;
        let id = repo::crear_usuario(
            &mut tx,
            &AltaUsuario {
                login: &login,
                tipo: datos.tipo,
                nombre_visible: nombre,
                clave_hash: &hash,
                creado_por: Some(actor.usuario_id),
            },
        )
        .await?;
        repo::asignar_rol(
            &mut tx,
            id,
            rol_id,
            departamento_id,
            None,
            Some(actor.usuario_id),
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, "ident_usuario")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento_id)
                .con_despues(json!({
                    "login": login,
                    "tipo": datos.tipo.como_texto(),
                    "rol": datos.rol,
                    "departamento": datos.departamento,
                })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(id)
    }

    /// Administración restablece la contraseña de otro usuario (PI-69).
    ///
    /// El usuario tendrá que cambiarla al entrar y se cierran todas sus sesiones.
    pub async fn restablecer_clave(
        &self,
        actor: &Sujeto,
        usuario_id: u64,
        clave_nueva: &str,
        ahora: DateTime<Utc>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        let usuario = repo::usuario_por_id(&mut tx, usuario_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("usuario".into()))?;
        let objetivo = sujeto_de(&mut tx, &usuario).await?;
        let permitido = matriz.puede(actor, permiso::CONTRASENAS_RESTABLECER, None)
            && (!objetivo.es_superadministrador() || actor.es_superadministrador());
        if !permitido {
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Modificacion, "ident_usuario")
                    .con_usuario(actor.usuario_id)
                    .con_entidad_id(usuario_id)
                    .con_despues(json!({ "cambio": "restablecer_contrasena" }))
                    .con_resultado(ResultadoAccion::Denegado),
            )
            .await?;
            tx.commit().await?;
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::CONTRASENAS_RESTABLECER.to_string(),
            });
        }
        contrasenas::validar_politica(clave_nueva, &usuario.login)?;
        let hash = cifrar_clave(clave_nueva).await?;
        repo::actualizar_clave(&mut tx, usuario_id, &hash, true, actor.usuario_id).await?;
        repo::revocar_sesiones_de_usuario(&mut tx, usuario_id, None, ahora).await?;
        let departamento = repo::departamento_unico_de_usuario(&mut tx, usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, "ident_usuario")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(usuario_id)
                .con_departamento(departamento)
                .con_despues(json!({ "cambio": "restablecer_contrasena" })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }

    /// Crea el primer superadministrador de una instalación nueva.
    ///
    /// Solo funciona mientras no exista ningún usuario con ese rol; después, las altas se hacen
    /// desde la aplicación. Lo usa la orden `amason alta-superadmin`.
    pub async fn crear_primer_superadministrador(
        &self,
        login: &str,
        nombre_visible: &str,
        clave: &str,
    ) -> Resultado<u64> {
        let login = normalizar_login(login);
        let nombre = nombre_visible.trim();
        validar_login(&login)?;
        if nombre.is_empty() || nombre.chars().count() > 150 {
            return Err(ErrorNucleo::validacion(
                "nombre_visible",
                "es obligatorio y admite hasta 150 caracteres",
            ));
        }
        contrasenas::validar_politica(clave, &login)?;
        let mut tx = self.pool.begin().await?;
        if repo::existe_usuario_con_rol(&mut tx, ROL_SUPERADMIN).await? {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un superadministrador; las altas se hacen desde la aplicación".into(),
            ));
        }
        let Some((rol_id, _)) =
            repo::ids_de_rol_y_departamento(&mut tx, ROL_SUPERADMIN, None).await?
        else {
            return Err(ErrorNucleo::Interno(
                "falta el rol SUPERADMIN: ejecuta antes las migraciones".into(),
            ));
        };
        if repo::existe_login(&mut tx, &login).await? {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un usuario con ese correo".into(),
            ));
        }
        let hash = cifrar_clave(clave).await?;
        let id = repo::crear_usuario(
            &mut tx,
            &AltaUsuario {
                login: &login,
                tipo: TipoUsuario::Interno,
                nombre_visible: nombre,
                clave_hash: &hash,
                creado_por: None,
            },
        )
        .await?;
        repo::asignar_rol(&mut tx, id, rol_id, None, None, None).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, "ident_usuario")
                .con_entidad_id(id)
                .con_despues(
                    json!({ "login": login, "rol": ROL_SUPERADMIN, "origen": "instalacion" }),
                ),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(id)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn login_canonico_y_valido() {
        assert_eq!(
            normalizar_login("  Ana.Ruiz@Amason.Example "),
            "ana.ruiz@amason.example"
        );
        for bueno in ["ana@amason.example", "a.b-c+d@sub.dominio.es"] {
            assert!(validar_login(bueno).is_ok(), "{bueno}");
        }
        for malo in [
            "",
            "ana",
            "ana@",
            "@amason.example",
            "ana@amason",
            "a b@c.es",
            "a@b@c.es",
            "ana@.es",
        ] {
            assert!(validar_login(malo).is_err(), "{malo}");
        }
    }

    #[test]
    fn caducidad_por_tipo_de_sesion() {
        let p = PoliticaSesion::default();
        let t = Utc::now();
        assert_eq!(p.caducidad(TipoSesion::Web, t), t + Duration::hours(8));
        assert_eq!(
            p.caducidad(TipoSesion::Aplicacion, t),
            t + Duration::days(30)
        );
    }

    #[test]
    fn el_token_no_aparece_al_depurar() {
        let s = SesionIniciada {
            token: "secreto".into(),
            expira_en: Utc::now(),
            usuario_id: 1,
            nombre_visible: "Ana".into(),
            debe_cambiar_clave: false,
        };
        assert!(!format!("{s:?}").contains("secreto"));
    }
}
