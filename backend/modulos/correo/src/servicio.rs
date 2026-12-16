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

use std::sync::Arc;

use ident::interfaz::{self, Trabajador};
use ident::permisos::{Alcance, MatrizPermisos, Sujeto};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::{MySqlConnection, MySqlPool};

use crate::interna::EntregaInterna;
use crate::publica::CuentaPublica;
use crate::repositorio::{self as repo, FilaBuzon};
use crate::{CODIGO, permiso};

/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

const ESTADO_ACTIVO: &str = "activo";

/// Casos de uso del módulo.
#[derive(Debug, Clone)]
pub struct ServicioCorreo {
    pub(crate) pool: MySqlPool,
    /// Cuenta real por la que entra y sale el correo de fuera, si se ha configurado
    /// (`AMASON_CORREO_CUENTA`, [`crate::publica`]).
    pub(crate) publica: Option<Arc<CuentaPublica>>,
    /// Entrega del correo de dentro por el SMTP propio, si está en marcha ([`crate::interna`]).
    pub(crate) entrega: Option<Arc<EntregaInterna>>,
}

impl ServicioCorreo {
    pub fn new(pool: MySqlPool) -> Self {
        Self {
            pool,
            publica: None,
            entrega: None,
        }
    }

    /// Usa una cuenta real para el correo de fuera ([`crate::publica`]).
    pub fn con_cuenta_publica(mut self, publica: Option<Arc<CuentaPublica>>) -> Self {
        self.publica = publica;
        self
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
            usuario_id: Some(trabajador.id),
            departamento_id: None,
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

/// Departamento de un buzón: (código, nombre).
pub(crate) async fn departamento_de(
    conexion: &mut MySqlConnection,
    departamento_id: u64,
) -> Resultado<Option<(String, String)>> {
    Ok(interfaz::departamentos(conexion)
        .await?
        .into_iter()
        .find(|d| d.id == departamento_id)
        .map(|d| (d.codigo, d.nombre)))
}

/// Departamentos cuyos buzones puede usar el actor (`correo.buzon_departamento_usar`):
/// `None` si todos; si no, sus identificadores.
pub(crate) async fn departamentos_accesibles(
    conexion: &mut MySqlConnection,
    matriz: &MatrizPermisos,
    actor: &Sujeto,
) -> Resultado<Option<Vec<u64>>> {
    Ok(
        match matriz.alcance(actor, permiso::BUZON_DEPARTAMENTO_USAR) {
            Alcance::Todos => None,
            Alcance::Ninguno => Some(Vec::new()),
            Alcance::Departamentos(codigos) => Some(
                interfaz::departamentos(conexion)
                    .await?
                    .into_iter()
                    .filter(|d| codigos.contains(&d.codigo))
                    .map(|d| d.id)
                    .collect(),
            ),
        },
    )
}

/// El buzón con el que trabaja el actor (RF-93): el suyo si `buzon` es `None` (que puede no
/// existir todavía), o el indicado si es el suyo o el de un departamento al que tiene acceso.
///
/// - Su buzón exige `correo.mi_buzon_usar`.
/// - Uno de departamento exige `correo.buzon_departamento_usar` sobre ese departamento.
/// - El buzón personal de otro no existe para él (404).
pub(crate) async fn elegir_buzon(
    conexion: &mut MySqlConnection,
    matriz: &MatrizPermisos,
    actor: &Sujeto,
    buzon: Option<u64>,
) -> Resultado<Option<FilaBuzon>> {
    let Some(id) = buzon else {
        if !puede_usar_su_buzon(matriz, actor) {
            return Err(sin_buzon());
        }
        return repo::buzon_de_usuario(conexion, actor.usuario_id).await;
    };
    let no_existe = || ErrorNucleo::NoEncontrado("buzón".into());
    let fila = repo::buzon_por_id(conexion, id)
        .await?
        .ok_or_else(no_existe)?;
    match (fila.usuario_id, fila.departamento_id) {
        (Some(titular), _) if titular == actor.usuario_id => {
            if !puede_usar_su_buzon(matriz, actor) {
                return Err(sin_buzon());
            }
        }
        (_, Some(departamento)) => {
            let (codigo, _) = departamento_de(conexion, departamento)
                .await?
                .ok_or_else(no_existe)?;
            matriz.exigir(actor, permiso::BUZON_DEPARTAMENTO_USAR, Some(&codigo))?;
        }
        _ => return Err(no_existe()),
    }
    Ok(Some(fila))
}

/// Buzón desde el que escribe el actor, ya creado si es el suyo, y nombre con el que firma:
/// el suyo, o «Departamento (su nombre)» en un buzón de departamento.
pub(crate) async fn buzon_para_escribir(
    conexion: &mut MySqlConnection,
    matriz: &MatrizPermisos,
    actor: &Sujeto,
    yo: &Trabajador,
    buzon: Option<u64>,
) -> Resultado<(FilaBuzon, String)> {
    let fila = match buzon {
        None => {
            if !puede_usar_su_buzon(matriz, actor) {
                return Err(sin_buzon());
            }
            asegurar_buzon(conexion, yo, actor.usuario_id).await?
        }
        Some(_) => elegir_buzon(conexion, matriz, actor, buzon)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("buzón".into()))?,
    };
    if !activo(&fila) {
        return Err(ErrorNucleo::Conflicto(
            "ese buzón no está activo; habla con administración".into(),
        ));
    }
    let nombre = match fila.departamento_id {
        Some(d) => match departamento_de(conexion, d).await? {
            Some((_, departamento)) => format!("{departamento} ({})", yo.nombre),
            None => yo.nombre.clone(),
        },
        None => yo.nombre.clone(),
    };
    Ok((fila, nombre))
}
