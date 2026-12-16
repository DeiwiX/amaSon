//! Casos de uso de «Recursos humanos»: servicio y comprobación de permisos.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106), también cuando se deniega una operación que modifica. Los permisos se preguntan a
//! identidad por su interfaz pública y se leen en cada operación (P-21).
//!
//! El departamento de un dato de RR. HH. es el del empleado (matriz de permisos): con él se
//! comprueba el ámbito de quien tiene un permiso «para su departamento». Los casos de uso están en
//! [`crate::empleados`], [`crate::horarios`], [`crate::ausencias`] y [`crate::documentos`].

use std::collections::HashMap;

use ident::interfaz::{self, Departamento};
use ident::permisos::{Alcance, MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::{MySqlConnection, MySqlPool};

use crate::CODIGO;

/// Departamento al que pertenecen los documentos de RR. HH. en la gestión documental: RR. HH.
/// está dentro de administración (P-18).
pub const DEPARTAMENTO_ADMINISTRACION: &str = "ADM";

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioRrhh {
    pub(crate) pool: MySqlPool,
}

impl ServicioRrhh {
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

/// Departamentos de amaSón por identificador, para traducir el de cada ficha a su código.
pub(crate) struct Departamentos(HashMap<u64, Departamento>);

impl Departamentos {
    pub(crate) async fn leer(conexion: &mut MySqlConnection) -> Resultado<Self> {
        Ok(Self(
            interfaz::departamentos(conexion)
                .await?
                .into_iter()
                .map(|d| (d.id, d))
                .collect(),
        ))
    }

    pub(crate) fn codigo(&self, id: u64) -> Option<&str> {
        self.0.get(&id).map(|d| d.codigo.as_str())
    }

    pub(crate) fn nombre(&self, id: u64) -> String {
        self.0
            .get(&id)
            .map(|d| d.nombre.clone())
            .unwrap_or_default()
    }

    /// Identificador de un departamento de alta por su código.
    pub(crate) fn id_de_alta(&self, codigo: &str) -> Option<u64> {
        self.0
            .values()
            .find(|d| d.de_alta && d.codigo == codigo)
            .map(|d| d.id)
    }

    /// `None` si el alcance es «todos»; si no, los identificadores de los departamentos que
    /// cubre (puede ir vacío).
    pub(crate) fn ids_del_alcance(&self, alcance: &Alcance) -> Option<Vec<u64>> {
        match alcance {
            Alcance::Todos => None,
            Alcance::Ninguno => Some(Vec::new()),
            Alcance::Departamentos(codigos) => Some(
                self.0
                    .values()
                    .filter(|d| codigos.contains(&d.codigo))
                    .map(|d| d.id)
                    .collect(),
            ),
        }
    }
}

/// Indica si el actor tiene el permiso sobre un dato del departamento del empleado.
pub(crate) fn permitido(
    matriz: &MatrizPermisos,
    actor: &Sujeto,
    permiso: &str,
    departamento: Option<&str>,
) -> bool {
    matriz.alcance(actor, permiso).cubre(departamento)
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
