//! Casos de uso de «Clientes, proveedores y solicitudes»: servicio y comprobación de permisos.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106), también cuando se deniega. Los permisos se preguntan a identidad por su interfaz
//! pública y se leen en cada operación (P-21).
//!
//! Los datos de este módulo no llevan departamento propio: los clientes son de ventas, los
//! proveedores de compras y las solicitudes de administración (matriz de permisos). Un permiso
//! concedido «para su departamento» vale, por tanto, para quien tiene el rol en ese departamento.

use ident::permisos::{MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::MySqlPool;

use crate::CODIGO;

/// Departamento responsable de los clientes.
pub const DEPARTAMENTO_CLIENTES: &str = "VENT";

/// Departamento responsable de los proveedores.
pub const DEPARTAMENTO_PROVEEDORES: &str = "COMP";

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioTerceros {
    pub(crate) pool: MySqlPool,
}

impl ServicioTerceros {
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

/// Indica si el actor tiene el permiso sobre los datos del departamento responsable.
pub(crate) fn permitido(
    matriz: &MatrizPermisos,
    actor: &Sujeto,
    permiso: &str,
    departamento: &str,
) -> bool {
    matriz.alcance(actor, permiso).cubre(Some(departamento))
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
