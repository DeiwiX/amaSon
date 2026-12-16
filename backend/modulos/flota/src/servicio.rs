//! Casos de uso de «Flota»: servicio y comprobación de permisos.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106), también cuando se deniega una operación que modifica. Los permisos se preguntan a
//! identidad por su interfaz pública y se leen en cada operación (P-21).
//!
//! Todos los datos de flota son del departamento de Logística: con él se comprueba el ámbito de
//! quien tiene un permiso «para su departamento». Los casos de uso están en
//! [`crate::vehiculos`], [`crate::talleres`], [`crate::mantenimientos`],
//! [`crate::asignaciones`], [`crate::mi_vehiculo`] y [`crate::avisos`].

use ident::interfaz;
use ident::permisos::{Alcance, MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::{MySqlConnection, MySqlPool};

use crate::CODIGO;
use crate::dominio::DEPARTAMENTO_LOGISTICA;

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioFlota {
    pub(crate) pool: MySqlPool,
}

impl ServicioFlota {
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

/// Matriz de permisos vigente y departamento de Logística, al que pertenecen los datos.
pub(crate) struct Contexto {
    pub(crate) matriz: MatrizPermisos,
    /// Identificador del departamento de Logística, para la auditoría.
    pub(crate) logistica: Option<u64>,
}

impl Contexto {
    pub(crate) async fn leer(conexion: &mut MySqlConnection) -> Resultado<Self> {
        let matriz = interfaz::matriz_vigente(conexion).await?;
        let logistica = interfaz::departamentos(conexion)
            .await?
            .into_iter()
            .find(|d| d.codigo == DEPARTAMENTO_LOGISTICA)
            .map(|d| d.id);
        Ok(Self { matriz, logistica })
    }

    /// Indica si el actor tiene el permiso sobre los datos de flota (de Logística).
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

    /// Apunte de auditoría del módulo con el actor y el departamento de Logística.
    pub(crate) fn apunte(
        &self,
        actor: &Sujeto,
        accion: Accion,
        entidad: &'static str,
        id: u64,
    ) -> Apunte<'static> {
        Apunte::new(CODIGO, accion, entidad)
            .con_usuario(actor.usuario_id)
            .con_entidad_id(id)
            .con_departamento(self.logistica)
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

/// Texto opcional: sin espacios alrededor, vacío = `None`, con longitud máxima.
pub(crate) fn opcional(
    campo: &str,
    valor: Option<&str>,
    maximo: usize,
) -> Resultado<Option<String>> {
    match valor.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(None),
        Some(t) => terceros::dominio::texto(campo, t, maximo).map(Some),
    }
}
