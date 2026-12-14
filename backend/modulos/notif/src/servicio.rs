//! Casos de uso de «Notificaciones»: servicio y utilidades comunes.
//!
//! Los casos de uso del usuario están en [`crate::avisos`] y los que usan otros módulos para
//! crear avisos, en [`crate::interfaz`]. Los permisos se preguntan a identidad por su interfaz
//! pública y se leen en cada operación (P-21).

use chrono::{DateTime, Utc};
use ident::permisos::{MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlPool;

use crate::dominio::{Canal, Prioridad};
use crate::repositorio::FilaAviso;
use crate::{CODIGO, permiso};

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Tabla de los avisos, como entidad de la auditoría.
pub(crate) const ENTIDAD: &str = "notif_notificacion";

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioNotif {
    pub(crate) pool: MySqlPool,
}

impl ServicioNotif {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

/// Página de un listado (ADR-0010).
#[derive(Debug, Clone)]
pub struct Pagina<T> {
    pub datos: Vec<T>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Un aviso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aviso {
    pub id: u64,
    /// Destinatario con cuenta; `None` si va a una dirección externa.
    pub usuario_id: Option<u64>,
    /// Dirección de quien no tiene cuenta. Solo se rellena para los módulos que consultan los
    /// avisos de un registro; al usuario no se le muestra.
    pub destino_externo: Option<String>,
    pub canal: Canal,
    pub evento: String,
    pub prioridad: Prioridad,
    pub titulo: String,
    pub cuerpo: Option<String>,
    /// Registro relacionado: (tabla, identificador).
    pub entidad: Option<(String, u64)>,
    pub requiere_confirmacion: bool,
    pub enviado_en: Option<DateTime<Utc>>,
    pub leido_en: Option<DateTime<Utc>>,
    pub confirmado_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
}

impl Aviso {
    /// Espera una confirmación que aún no ha llegado (PI-107).
    pub fn pendiente_de_confirmar(&self) -> bool {
        self.requiere_confirmacion && self.confirmado_en.is_none()
    }
}

impl From<FilaAviso> for Aviso {
    fn from(f: FilaAviso) -> Self {
        Self {
            id: f.id,
            usuario_id: f.usuario_id,
            destino_externo: f.destino_externo,
            canal: Canal::desde_texto(&f.canal).unwrap_or(Canal::App),
            evento: f.evento,
            prioridad: Prioridad::desde_texto(&f.prioridad).unwrap_or(Prioridad::Normal),
            titulo: f.titulo,
            cuerpo: f.cuerpo,
            entidad: f.entidad.zip(f.entidad_id),
            requiere_confirmacion: f.requiere_confirmacion,
            enviado_en: f.enviada_en,
            leido_en: f.leida_en,
            confirmado_en: f.confirmada_en,
            creado_en: f.creado_en,
        }
    }
}

/// Comprueba la página y el tamaño de un listado (ADR-0010).
pub(crate) fn validar_paginacion(pagina: u32, tam: u32) -> Resultado<()> {
    if pagina == 0 {
        return Err(ErrorNucleo::validacion("pagina", "empieza en 1"));
    }
    if tam == 0 || tam > TAM_MAXIMO {
        return Err(ErrorNucleo::validacion(
            "tam",
            format!("debe estar entre 1 y {TAM_MAXIMO}"),
        ));
    }
    Ok(())
}

/// Indica si el actor puede consultar y gestionar sus propios avisos.
pub(crate) fn puede_ver_los_suyos(matriz: &MatrizPermisos, actor: &Sujeto) -> bool {
    matriz.puede(actor, permiso::MIS_AVISOS_VER, None)
}

/// Error 403 por no tener `notif.mis_avisos_ver`.
pub(crate) fn sin_permiso() -> ErrorNucleo {
    ErrorNucleo::Prohibido {
        permiso: permiso::MIS_AVISOS_VER.to_string(),
    }
}

/// Apunta un cambio denegado, confirma la transacción y devuelve el error 403 (RF-106).
pub(crate) async fn denegar(
    mut tx: sqlx::Transaction<'_, sqlx::MySql>,
    actor: &Sujeto,
    cambio: &str,
    id: Option<u64>,
) -> ErrorNucleo {
    let mut apunte = Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
        .con_usuario(actor.usuario_id)
        .con_despues(json!({ "cambio": cambio }))
        .con_resultado(ResultadoAccion::Denegado);
    if let Some(id) = id {
        apunte = apunte.con_entidad_id(id);
    }
    if let Err(e) = auditoria::registrar(&mut tx, &apunte).await {
        return e;
    }
    if let Err(e) = tx.commit().await {
        return e.into();
    }
    sin_permiso()
}
