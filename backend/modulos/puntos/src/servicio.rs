//! Casos de uso de «Puntos de recogida»: servicio y comprobación de permisos.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106), también cuando se deniega una operación que modifica. Los permisos se preguntan a
//! identidad por su interfaz pública y se leen en cada operación (P-21).
//!
//! Los puntos son datos de logística (matriz de permisos): un permiso concedido «para su
//! departamento» vale para quien tiene el rol en logística. Los casos de uso están en
//! [`crate::puntos`].

use ident::permisos::{MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::MySqlPool;

use crate::CODIGO;

/// Departamento responsable de los puntos de recogida.
pub const DEPARTAMENTO_PUNTOS: &str = "LOG";

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioPuntos {
    pub(crate) pool: MySqlPool,
}

impl ServicioPuntos {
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

/// Indica si el actor tiene el permiso sobre los puntos (datos de logística).
pub(crate) fn permitido(matriz: &MatrizPermisos, actor: &Sujeto, permiso: &str) -> bool {
    matriz
        .alcance(actor, permiso)
        .cubre(Some(DEPARTAMENTO_PUNTOS))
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
    ErrorNucleo::Prohibido {
        permiso: permiso.to_string(),
    }
}
