//! Servicio del Marketplace y utilidades comunes de sus casos de uso.
//!
//! Cada caso de uso con sesión comprueba el permiso (denegado por defecto), valida con las reglas
//! de [`crate::dominio`], trabaja dentro de una transacción y deja su apunte en la auditoría
//! (RF-106), también cuando se deniega. Los permisos se preguntan a identidad por su interfaz
//! pública y se leen en cada operación (P-21). El escaparate es público y no comprueba permisos.

use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::Value;
use sqlx::MySqlPool;

use crate::CODIGO;

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioMarketplace {
    pub(crate) pool: MySqlPool,
}

impl ServicioMarketplace {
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
pub(crate) fn validar_paginacion(pagina: u32, tam: u32, maximo: u32) -> Resultado<()> {
    if pagina == 0 {
        return Err(ErrorNucleo::validacion("pagina", "empieza en 1"));
    }
    if tam == 0 || tam > maximo {
        return Err(ErrorNucleo::validacion(
            "tam",
            format!("debe estar entre 1 y {maximo}"),
        ));
    }
    Ok(())
}

/// Desplazamiento de una página.
pub(crate) fn desplazamiento(pagina: u32, tam: u32) -> u64 {
    u64::from(pagina.saturating_sub(1)) * u64::from(tam)
}

/// Error 403 de una consulta (las consultas denegadas las apunta la capa `api`, PI-94).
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
    detalle: Value,
    permiso: &str,
) -> ErrorNucleo {
    let apunte = Apunte::new(CODIGO, accion, entidad)
        .con_usuario(actor.usuario_id)
        .con_despues(detalle)
        .con_resultado(ResultadoAccion::Denegado);
    if let Err(e) = auditoria::registrar(&mut tx, &apunte).await {
        return e;
    }
    if let Err(e) = tx.commit().await {
        return e.into();
    }
    prohibido(permiso)
}

/// Comprueba el texto de búsqueda: hasta 100 caracteres; vacío es no buscar.
pub(crate) fn texto_de_busqueda(buscar: Option<&str>) -> Resultado<Option<&str>> {
    let buscar = buscar.map(str::trim).filter(|t| !t.is_empty());
    if buscar.is_some_and(|t| t.chars().count() > 100) {
        return Err(ErrorNucleo::validacion("q", "admite hasta 100 caracteres"));
    }
    Ok(buscar)
}
