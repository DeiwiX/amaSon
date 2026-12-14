//! Casos de uso del almacén: servicio y comprobación de permisos.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106), también cuando se deniega. Los permisos se preguntan a identidad por su interfaz
//! pública y se leen en cada operación (P-21).
//!
//! Los almacenes, sus existencias y sus movimientos son del departamento de almacén (matriz de
//! permisos): un permiso concedido «para su departamento» vale para quien tiene el rol en él.

use ident::permisos::{MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::MySqlPool;

use crate::CODIGO;

/// Departamento responsable del almacén.
pub const DEPARTAMENTO_ALMACEN: &str = "ALM";

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioAlmacen {
    pub(crate) pool: MySqlPool,
}

impl ServicioAlmacen {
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

/// Error 403 de una consulta (las consultas denegadas no se apuntan).
pub(crate) fn prohibido(permiso: &str) -> ErrorNucleo {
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
    prohibido(permiso)
}

/// Comprueba el texto de búsqueda de un listado: hasta 100 caracteres; vacío es no buscar.
pub(crate) fn texto_de_busqueda(buscar: Option<&str>) -> Resultado<Option<&str>> {
    let buscar = buscar.map(str::trim).filter(|t| !t.is_empty());
    if buscar.is_some_and(|t| t.chars().count() > 100) {
        return Err(ErrorNucleo::validacion(
            "buscar",
            "admite hasta 100 caracteres",
        ));
    }
    Ok(buscar)
}

/// Comprueba un texto largo opcional (admite saltos de línea): vacío equivale a no indicarlo.
pub(crate) fn texto_largo(
    campo: &str,
    valor: Option<&str>,
    maximo: usize,
) -> Resultado<Option<String>> {
    match valor.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) if t.chars().count() <= maximo => Ok(Some(t.to_string())),
        Some(_) => Err(ErrorNucleo::validacion(
            campo,
            format!("admite hasta {maximo} caracteres"),
        )),
    }
}

/// Apunta en la auditoría una operación hecha sobre datos del almacén (RF-106).
pub(crate) async fn apuntar(
    conexion: &mut sqlx::MySqlConnection,
    actor: &Sujeto,
    accion: Accion,
    entidad: &'static str,
    entidad_id: u64,
    antes: Option<Value>,
    despues: Option<Value>,
) -> Resultado<()> {
    let departamento = ident::interfaz::id_de_departamento(conexion, DEPARTAMENTO_ALMACEN).await?;
    let mut apunte = Apunte::new(CODIGO, accion, entidad)
        .con_usuario(actor.usuario_id)
        .con_entidad_id(entidad_id)
        .con_departamento(departamento);
    if let Some(a) = antes {
        apunte = apunte.con_antes(a);
    }
    if let Some(d) = despues {
        apunte = apunte.con_despues(d);
    }
    auditoria::registrar(conexion, &apunte).await
}
