//! Casos de uso de envíos: servicio y comprobación de permisos.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106), también cuando se deniega una operación que modifica. Los permisos se preguntan a
//! identidad por su interfaz pública y se leen en cada operación (P-21).
//!
//! Las órdenes de envío son de Logística (departamento `LOG`). Un permiso concedido «para su
//! departamento» vale, por tanto, para quien tiene el rol en Logística.

use ident::permisos::{MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::MySqlPool;

use crate::CODIGO;

/// Departamento responsable de las órdenes de envío.
pub const DEPARTAMENTO_ENVIOS: &str = "LOG";

/// Entidad de la auditoría y de los avisos para las órdenes de envío.
pub const ENTIDAD_ORDEN: &str = "envios_orden";

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioEnvios {
    pub(crate) pool: MySqlPool,
}

impl ServicioEnvios {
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
pub(crate) fn permitido(matriz: &MatrizPermisos, actor: &Sujeto, permiso: &str) -> bool {
    matriz
        .alcance(actor, permiso)
        .cubre(Some(DEPARTAMENTO_ENVIOS))
}

/// Indica si el actor tiene el permiso con cualquier alcance: basta para consultar datos comunes
/// de Logística que no son de ningún departamento (tarifas, credenciales sin su clave).
pub(crate) fn tiene_permiso(matriz: &MatrizPermisos, actor: &Sujeto, permiso: &str) -> bool {
    matriz.alcance(actor, permiso) != ident::permisos::Alcance::Ninguno
}

/// Error 403 de una consulta (las consultas denegadas no se apuntan).
pub(crate) fn prohibido(permiso: &str) -> ErrorNucleo {
    ErrorNucleo::Prohibido {
        permiso: permiso.to_string(),
    }
}

/// Apunta el intento denegado sobre una orden, confirma la transacción y devuelve el error 403.
pub(crate) async fn denegar(
    tx: sqlx::Transaction<'_, sqlx::MySql>,
    actor: &Sujeto,
    accion: Accion,
    entidad_id: Option<u64>,
    detalle: Value,
    permiso: &str,
) -> ErrorNucleo {
    denegar_en(
        tx,
        actor,
        accion,
        ENTIDAD_ORDEN,
        entidad_id,
        detalle,
        permiso,
    )
    .await
}

/// Apunta el intento denegado sobre `entidad`, confirma la transacción y devuelve el error 403.
pub(crate) async fn denegar_en(
    mut tx: sqlx::Transaction<'_, sqlx::MySql>,
    actor: &Sujeto,
    accion: Accion,
    entidad: &str,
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
    prohibido(permiso)
}

/// Patrón `LIKE` que busca el texto tal cual, sin comodines del usuario.
pub(crate) fn patron_contiene(texto: &str) -> String {
    format!(
        "%{}%",
        texto
            .replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    )
}

/// Comprueba el texto de búsqueda de un listado: hasta 100 caracteres; vacío es no buscar.
pub(crate) fn texto_de_busqueda(buscar: Option<&str>) -> Resultado<Option<&str>> {
    let buscar = buscar.map(str::trim).filter(|t| !t.is_empty());
    if buscar.is_some_and(|t| t.chars().count() > 100) {
        return Err(ErrorNucleo::validacion("q", "admite hasta 100 caracteres"));
    }
    Ok(buscar)
}
