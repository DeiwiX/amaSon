//! Casos de uso de «Facturación y cobros»: servicio y comprobación de permisos.
//!
//! Cada caso de uso comprueba el permiso (denegado por defecto), valida con las reglas de
//! [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106), también cuando se deniega una operación que modifica. Los permisos se preguntan a
//! identidad por su interfaz pública y se leen en cada operación (P-21).
//!
//! Los datos de facturación son del departamento de Contabilidad: con él se comprueba el ámbito
//! de quien tiene un permiso «para su departamento». Ventas ve además los albaranes de sus pedidos
//! (P-09). Los casos de uso están en [`crate::albaranes`], [`crate::facturas`], [`crate::pagos`],
//! [`crate::condiciones`], [`crate::reclamaciones`], [`crate::portal`] y [`crate::cierre`].

use ident::interfaz;
use ident::permisos::{MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::{MySqlConnection, MySqlPool};

use crate::CODIGO;
use crate::dominio::{DEPARTAMENTO_CONTABILIDAD, DEPARTAMENTO_VENTAS};

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioFacturacion {
    pub(crate) pool: MySqlPool,
}

impl ServicioFacturacion {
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

impl<T> Pagina<T> {
    /// Página sin datos: para quien tiene el permiso, pero en otro departamento que no ve nada
    /// de Contabilidad (los pagos y las reclamaciones son de Contabilidad).
    pub(crate) fn vacia(pagina: u32, tam: u32) -> Self {
        Self {
            datos: Vec::new(),
            pagina,
            tam,
            total: 0,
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

/// Desplazamiento de una página.
pub(crate) fn desplazamiento(pagina: u32, tam: u32) -> u64 {
    u64::from(pagina - 1) * u64::from(tam)
}

/// Matriz de permisos vigente y departamento de Contabilidad, al que pertenecen los datos.
pub(crate) struct Contexto {
    pub(crate) matriz: MatrizPermisos,
    /// Identificador del departamento de Contabilidad, para la auditoría.
    pub(crate) contabilidad: Option<u64>,
}

impl Contexto {
    pub(crate) async fn leer(conexion: &mut MySqlConnection) -> Resultado<Self> {
        let matriz = interfaz::matriz_vigente(conexion).await?;
        let contabilidad =
            interfaz::id_de_departamento(conexion, DEPARTAMENTO_CONTABILIDAD).await?;
        Ok(Self {
            matriz,
            contabilidad,
        })
    }

    /// Indica si el actor tiene el permiso sobre los datos de facturación (de Contabilidad).
    pub(crate) fn puede(&self, actor: &Sujeto, permiso: &str) -> bool {
        self.matriz
            .alcance(actor, permiso)
            .cubre(Some(DEPARTAMENTO_CONTABILIDAD))
    }

    /// Ver albaranes: Contabilidad, o Ventas con los de sus pedidos (P-09).
    pub(crate) fn ve_albaranes(&self, actor: &Sujeto, permiso: &str) -> bool {
        let alcance = self.matriz.alcance(actor, permiso);
        alcance.cubre(Some(DEPARTAMENTO_CONTABILIDAD)) || alcance.cubre(Some(DEPARTAMENTO_VENTAS))
    }

    /// Para los permisos «lo suyo» (cliente) y los que no dependen del departamento del recurso:
    /// basta con tenerlo concedido, con cualquier ámbito.
    pub(crate) fn tiene(&self, actor: &Sujeto, permiso: &str) -> bool {
        self.matriz.puede(actor, permiso, None)
    }

    /// Apunte de auditoría del módulo con el actor y el departamento de Contabilidad.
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
            .con_departamento(self.contabilidad)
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

/// Comprueba que el actor tiene el permiso; si no, apunta el intento denegado y devuelve 403.
/// Si lo tiene, devuelve la transacción para seguir.
pub(crate) async fn exigir<'t>(
    tx: sqlx::Transaction<'t, sqlx::MySql>,
    ctx: &Contexto,
    actor: &Sujeto,
    permiso: &str,
    accion: Accion,
    entidad: &'static str,
    entidad_id: Option<u64>,
) -> Resultado<sqlx::Transaction<'t, sqlx::MySql>> {
    if ctx.puede(actor, permiso) {
        Ok(tx)
    } else {
        Err(denegar(tx, actor, accion, entidad, entidad_id, Value::Null, permiso).await)
    }
}
