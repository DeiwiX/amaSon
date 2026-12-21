//! Casos de uso de «Rutas y reparto»: servicio, comprobación de permisos y parámetros.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106), también cuando se deniega una operación que modifica. Los permisos se preguntan a
//! identidad por su interfaz pública y se leen en cada operación (P-21).
//!
//! Todos los datos de reparto son del departamento de Logística: con él se comprueba el ámbito de
//! quien tiene un permiso «para su departamento».

use chrono::Duration;
use ident::interfaz;
use ident::permisos::{Alcance, MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado, parametros};
use serde_json::Value;
use sqlx::{MySqlConnection, MySqlPool};

use crate::CODIGO;
use crate::dominio::LineaRecta;

/// Departamento responsable de los datos de reparto.
pub const DEPARTAMENTO_LOGISTICA: &str = "LOG";
/// Entidades de la auditoría.
pub const ENTIDAD_ZONA: &str = "zona";
pub const ENTIDAD_RUTA: &str = "ruta";
pub const ENTIDAD_PARADA: &str = "parada";

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioReparto {
    pub(crate) pool: MySqlPool,
}

impl ServicioReparto {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

/// Matriz de permisos vigente y departamento de Logística, al que pertenecen los datos.
pub(crate) struct Contexto {
    pub(crate) matriz: MatrizPermisos,
    /// Identificador del departamento de Logística, para la auditoría.
    pub(crate) logistica: Option<u64>,
}

impl Contexto {
    pub(crate) async fn leer(conexion: &mut MySqlConnection) -> Resultado<Self> {
        let matriz = interfaz::matriz_vigente(conexion).await?;
        let logistica = interfaz::id_de_departamento(conexion, DEPARTAMENTO_LOGISTICA).await?;
        Ok(Self { matriz, logistica })
    }

    /// Indica si el actor tiene el permiso sobre los datos de reparto (de Logística).
    pub(crate) fn puede(&self, actor: &Sujeto, permiso: &str) -> bool {
        self.matriz
            .alcance(actor, permiso)
            .cubre(Some(DEPARTAMENTO_LOGISTICA))
    }

    /// Para los listados: sin el permiso, 403; con él pero para otro departamento (un jefe de
    /// otro departamento), `false`, y el listado sale vacío porque todo es de Logística.
    pub(crate) fn ve_listado(&self, actor: &Sujeto, permiso: &str) -> Resultado<bool> {
        let alcance = self.matriz.alcance(actor, permiso);
        if alcance == Alcance::Ninguno {
            return Err(sin_permiso(permiso));
        }
        Ok(alcance.cubre(Some(DEPARTAMENTO_LOGISTICA)))
    }

    /// Indica si el actor tiene un permiso «lo suyo» (repartidor, cliente).
    pub(crate) fn puede_lo_suyo(&self, actor: &Sujeto, permiso: &str) -> bool {
        self.matriz.puede(actor, permiso, None)
    }

    /// Apunte de auditoría del módulo con el actor y el departamento de Logística.
    pub(crate) fn apunte(
        &self,
        actor: Option<u64>,
        accion: Accion,
        entidad: &'static str,
        id: u64,
    ) -> Apunte<'static> {
        let apunte = Apunte::new(CODIGO, accion, entidad)
            .con_entidad_id(id)
            .con_departamento(self.logistica);
        match actor {
            Some(u) => apunte.con_usuario(u),
            None => apunte,
        }
    }
}

pub(crate) fn sin_permiso(permiso: &str) -> ErrorNucleo {
    ErrorNucleo::Prohibido {
        permiso: permiso.to_string(),
    }
}

/// Apunta el intento denegado, confirma la transacción y devuelve el error 403.
pub(crate) async fn denegar(
    mut tx: sqlx::Transaction<'_, sqlx::MySql>,
    actor: &Sujeto,
    accion: Accion,
    entidad: &'static str,
    entidad_id: Option<u64>,
    detalle: Value,
    permiso: &str,
) -> ErrorNucleo {
    let mut apunte = Apunte::new(CODIGO, accion, entidad)
        .con_usuario(actor.usuario_id)
        .con_despues(detalle)
        .con_resultado(ResultadoAccion::Denegado);
    if let Some(id) = entidad_id {
        apunte = apunte.con_entidad_id(id);
    }
    if let Err(e) = auditoria::registrar(&mut tx, &apunte).await {
        return e;
    }
    if let Err(e) = tx.commit().await {
        return e.into();
    }
    sin_permiso(permiso)
}

/// Lee un parámetro numérico (`nucleo_parametro`); sin él o mal escrito, el valor por defecto.
pub(crate) async fn parametro_f64(
    conexion: &mut MySqlConnection,
    clave: &str,
    defecto: f64,
) -> Resultado<f64> {
    Ok(parametros::por_clave(conexion, clave)
        .await?
        .and_then(|p| p.valor.trim().replace(',', ".").parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(defecto))
}

/// Lee un parámetro de texto; sin él, el valor por defecto.
pub(crate) async fn parametro_texto(
    conexion: &mut MySqlConnection,
    clave: &str,
    defecto: &str,
) -> Resultado<String> {
    Ok(parametros::por_clave(conexion, clave)
        .await?
        .map(|p| p.valor)
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| defecto.to_string()))
}

/// Cálculo de distancias con los parámetros vigentes (ADR-0023).
pub(crate) async fn enrutador(conexion: &mut MySqlConnection) -> Resultado<LineaRecta> {
    Ok(LineaRecta::new(
        parametro_f64(conexion, "reparto.factor_rodeo", 1.3).await?,
        parametro_f64(conexion, "reparto.velocidad_media_kmh", 25.0).await?,
    ))
}

/// Tiempo que se estima en cada parada (`reparto.minutos_servicio`).
pub(crate) async fn tiempo_servicio(conexion: &mut MySqlConnection) -> Resultado<Duration> {
    let minutos = parametro_f64(conexion, "reparto.minutos_servicio", 3.0).await?;
    Ok(Duration::seconds((minutos.max(0.0) * 60.0).round() as i64))
}

/// Intentos de entrega permitidos (`reparto.intentos_max`, PI-50).
pub(crate) async fn intentos_max(conexion: &mut MySqlConnection) -> Resultado<u8> {
    let n = parametro_f64(conexion, "reparto.intentos_max", 2.0).await?;
    Ok(n.clamp(1.0, 2.0) as u8)
}

/// Avisa al repartidor de una ruta (si tiene cuenta) con un aviso crítico que debe confirmar: un
/// cambio de ruta o una cancelación (RF-55, PI-107). Devuelve su usuario si se le avisó.
/// [PROVISIONAL · RF-139] títulos y textos en el código hasta que haya contenidos en la BD.
pub(crate) async fn avisar_repartidor(
    conexion: &mut MySqlConnection,
    ruta: &crate::repositorio::FilaRuta,
    evento: &str,
    titulo: &str,
    cuerpo: &str,
) -> Resultado<Option<u64>> {
    let Some(usuario_id) = rrhh::interfaz::empleado(conexion, ruta.repartidor_id)
        .await?
        .and_then(|e| e.usuario_id)
    else {
        return Ok(None);
    };
    let aviso = notif::interfaz::NuevoAviso::new(evento, titulo)
        .critico()
        .con_cuerpo(cuerpo)
        .sobre("reparto_ruta", ruta.id)
        .con_confirmacion();
    notif::interfaz::avisar(
        conexion,
        &notif::interfaz::Destino::Usuario(usuario_id),
        &aviso,
    )
    .await?;
    Ok(Some(usuario_id))
}

/// Avisa a quien tiene un permiso sobre los datos de Logística (el superadministrador solo si
/// tiene además un rol con el permiso). Devuelve los identificadores de los avisos creados, no
/// los de los usuarios (ver `notif::interfaz::avisar_a_usuarios`).
pub(crate) async fn avisar_a_logistica(
    conexion: &mut MySqlConnection,
    permiso: &str,
    evento: &str,
    titulo: &str,
    cuerpo: &str,
    referencia: (&str, u64),
) -> Resultado<Vec<u64>> {
    let aviso = notif::interfaz::NuevoAviso::new(evento, titulo)
        .con_cuerpo(cuerpo)
        .sobre(referencia.0, referencia.1);
    notif::interfaz::avisar_a_quien_puede(conexion, permiso, Some(DEPARTAMENTO_LOGISTICA), &aviso)
        .await
}
