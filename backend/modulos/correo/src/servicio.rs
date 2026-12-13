//! Casos de uso de «Correo corporativo»: servicio, permisos y buzón del trabajador.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`] y trabaja dentro de una transacción. Los permisos se preguntan a identidad
//! por su interfaz pública y se leen en cada operación (P-21).
//!
//! Todo trabajador tiene un correo corporativo (RF-95): su dirección es su nombre de acceso y su
//! buzón se crea solo, la primera vez que lo abre o que alguien le escribe.
//!
//! El contenido del correo no se copia en la auditoría: el propio correo queda guardado en los
//! buzones. Sí se apuntan los intentos denegados (RF-106).

use ident::interfaz::{self, Trabajador};
use ident::permisos::{MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::{MySqlConnection, MySqlPool};

use crate::repositorio::{self as repo, FilaBuzon};
use crate::{CODIGO, permiso};

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

const ESTADO_ACTIVO: &str = "activo";

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioCorreo {
    pub(crate) pool: MySqlPool,
}

impl ServicioCorreo {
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

/// Indica si el actor puede usar su propio buzón (`correo.mi_buzon_usar`).
pub(crate) fn puede_usar_su_buzon(matriz: &MatrizPermisos, actor: &Sujeto) -> bool {
    matriz.puede(actor, permiso::MI_BUZON_USAR, None)
}

/// Error 403 por no poder usar el buzón propio.
pub(crate) fn sin_buzon() -> ErrorNucleo {
    ErrorNucleo::Prohibido {
        permiso: permiso::MI_BUZON_USAR.to_string(),
    }
}

/// Apunta el envío denegado, confirma la transacción y devuelve el error 403.
pub(crate) async fn denegar_envio(
    mut tx: sqlx::Transaction<'_, sqlx::MySql>,
    actor: &Sujeto,
    permiso: &str,
) -> ErrorNucleo {
    let apunte = Apunte::new(CODIGO, Accion::Alta, "correo_mensaje")
        .con_usuario(actor.usuario_id)
        .con_despues(json!({ "cambio": "enviar", "permiso": permiso }))
        .con_resultado(ResultadoAccion::Denegado);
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

/// El trabajador que hay detrás del actor. Quien no es trabajador no tiene correo corporativo.
pub(crate) async fn trabajador_actual(
    conexion: &mut MySqlConnection,
    actor: &Sujeto,
) -> Resultado<Trabajador> {
    interfaz::trabajador_por_id(conexion, actor.usuario_id)
        .await?
        .ok_or_else(sin_buzon)
}

/// Devuelve el buzón personal de un trabajador; si aún no existe, lo crea (RF-95).
///
/// La dirección del buzón sigue al correo corporativo del trabajador si este cambia.
pub(crate) async fn asegurar_buzon(
    conexion: &mut MySqlConnection,
    trabajador: &Trabajador,
    por: u64,
) -> Resultado<FilaBuzon> {
    let direccion = trabajador.correo.to_lowercase();
    if let Some(mut buzon) = repo::buzon_de_usuario(conexion, trabajador.id).await? {
        if buzon.direccion != direccion
            && repo::cambiar_direccion_de_buzon(conexion, buzon.id, &direccion, por).await?
        {
            buzon.direccion = direccion;
        }
        return Ok(buzon);
    }
    match repo::crear_buzon(conexion, &direccion, trabajador.id, por).await? {
        Some(id) => Ok(FilaBuzon {
            id,
            direccion,
            estado: ESTADO_ACTIVO.to_string(),
        }),
        // Otra petición lo ha creado a la vez, o la dirección es de otro buzón.
        None => repo::buzon_de_usuario(conexion, trabajador.id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::Conflicto(format!("la dirección {direccion} ya la usa otro buzón"))
            }),
    }
}

/// Indica si el buzón admite correo.
pub(crate) fn activo(buzon: &FilaBuzon) -> bool {
    buzon.estado == ESTADO_ACTIVO
}
