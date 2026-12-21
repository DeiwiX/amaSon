//! Gestión de usuarios y de sus roles (RF-11, RF-14, RN-16, RN-17).
//!
//! Aplica las reglas de permisos del §8.1 de los requisitos (ADR-0011):
//! - Un jefe solo ve y gestiona usuarios de su departamento, y solo les asigna roles de empleado;
//!   los roles de administrador y de jefe los asigna quien gestiona permisos (P-12).
//! - Las bajas de usuario son de administración (P-13) y cierran las sesiones al instante (P-21).
//! - Solo un superadministrador actúa sobre otro superadministrador o asigna ese rol (P-07), y
//!   solo él da a un jefe un rol en un departamento distinto del suyo (P-03).
//! - Los roles pueden llevar fecha de fin (P-19) y se suman (P-10).
//! - Nunca se deja el sistema sin un superadministrador activo.
//! - La eliminación definitiva (P-08, PI-98) exige la baja previa y solo borra cuentas que
//!   ningún otro registro cita, para no perder información (RNF-08).
//!
//! Cada operación lee los roles y las concesiones vigentes en ese momento, registra en la
//! auditoría tanto lo hecho como lo denegado y va en una única transacción.

use std::collections::BTreeSet;

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::permisos::{Alcance, MatrizPermisos, ROL_SUPERADMIN, Sujeto};
use crate::repositorio::{self as repo, FiltroListado};
use crate::servicio::{
    ESTADO_ACTIVO, ROLES_PRIVILEGIADOS, ServicioIdent, normalizar_login, sujeto_de, validar_login,
};
use crate::{CODIGO, permiso};

const ESTADO_BAJA: &str = "baja";
const ROL_JEFE: &str = "JEFE_DEPTO";
/// Tamaño de página máximo de los listados (ADR-0010).
pub const TAM_MAXIMO: u32 = 200;

/// Estado de una cuenta por el que se puede filtrar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoUsuario {
    Activo,
    Bloqueado,
    Baja,
}

impl EstadoUsuario {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoUsuario::Activo => "activo",
            EstadoUsuario::Bloqueado => "bloqueado",
            EstadoUsuario::Baja => "baja",
        }
    }
}

/// Filtros y página del listado de usuarios.
#[derive(Debug, Clone)]
pub struct FiltroUsuarios<'a> {
    pub orden: Option<&'a str>,
    /// Código de departamento: solo usuarios con un rol vigente en él.
    pub departamento: Option<&'a str>,
    pub estado: Option<EstadoUsuario>,
    /// Código de rol: solo usuarios con ese rol vigente, en cualquier departamento.
    pub rol: Option<&'a str>,
    /// Texto contenido en el nombre o en el correo.
    pub buscar: Option<&'a str>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroUsuarios<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            departamento: None,
            estado: None,
            rol: None,
            buscar: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Rol de un usuario tal como se muestra en el listado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsignacionRol {
    pub id: u64,
    pub rol: String,
    pub departamento: Option<String>,
    pub desde: NaiveDate,
    pub hasta: Option<NaiveDate>,
}

/// Usuario del listado. No incluye nada relativo a la contraseña.
#[derive(Debug, Clone)]
pub struct ResumenUsuario {
    pub id: u64,
    pub login: String,
    pub tipo: String,
    pub nombre_visible: String,
    pub estado: String,
    pub ultimo_acceso: Option<DateTime<Utc>>,
    /// Roles no caducados, incluidos los que empiezan o terminan en una fecha futura.
    pub roles: Vec<AsignacionRol>,
}

/// Página de un listado (ADR-0010).
#[derive(Debug, Clone)]
pub struct PaginaUsuarios {
    pub datos: Vec<ResumenUsuario>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Datos para asignar un rol a un usuario.
#[derive(Debug, Clone)]
pub struct NuevaAsignacion<'a> {
    /// Código del rol.
    pub rol: &'a str,
    /// Código del departamento en el que lo tendrá, si procede.
    pub departamento: Option<&'a str>,
    /// Último día de vigencia; `None` si es indefinido (P-19).
    pub hasta: Option<NaiveDate>,
}

/// Cambios en los datos de un usuario. Lo que va a `None` no se toca.
#[derive(Debug, Clone, Default)]
pub struct CambiosUsuario<'a> {
    /// Correo con el que entra (RF-94).
    pub login: Option<&'a str>,
    pub nombre_visible: Option<&'a str>,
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

/// Departamentos en los que el usuario tiene algún rol vigente.
fn departamentos_de(sujeto: &Sujeto) -> BTreeSet<&str> {
    sujeto
        .roles
        .iter()
        .filter_map(|r| r.departamento.as_deref())
        .collect()
}

/// Indica si un alcance cubre a un usuario entero: todos sus departamentos, o cualquier usuario
/// si el alcance es «todos». A quien no tiene departamento solo lo cubre «todos».
fn cubre_al_usuario(alcance: &Alcance, objetivo: &Sujeto) -> bool {
    match alcance {
        Alcance::Todos => true,
        Alcance::Ninguno => false,
        Alcance::Departamentos(_) => {
            let departamentos = departamentos_de(objetivo);
            !departamentos.is_empty() && departamentos.iter().all(|d| alcance.cubre(Some(d)))
        }
    }
}

/// Qué le falta al actor para asignar o retirar un rol a `objetivo`. `None` si puede.
///
/// Devuelve el permiso que se cita en el error 403.
fn falta_para_asignar(
    matriz: &MatrizPermisos,
    actor: &Sujeto,
    objetivo: &Sujeto,
    rol: &str,
    departamento: Option<&str>,
) -> Option<&'static str> {
    if !matriz
        .alcance(actor, permiso::ROLES_ASIGNAR)
        .cubre(departamento)
    {
        return Some(permiso::ROLES_ASIGNAR);
    }
    if actor.es_superadministrador() {
        return None;
    }
    // P-07: el rol de superadministrador y sus titulares son cosa de otro superadministrador.
    if rol == ROL_SUPERADMIN || objetivo.es_superadministrador() {
        return Some(permiso::PERMISOS_GESTIONAR);
    }
    // P-12: administrador y jefe los asigna quien gestiona permisos.
    if ROLES_PRIVILEGIADOS.contains(&rol)
        && !matriz.puede(actor, permiso::PERMISOS_GESTIONAR, departamento)
    {
        return Some(permiso::PERMISOS_GESTIONAR);
    }
    // P-03: dar a un jefe un rol en otro departamento es la excepción que concede el
    // superadministrador.
    let es_jefe_de_otro = objetivo
        .roles
        .iter()
        .any(|r| r.rol == ROL_JEFE && r.departamento.as_deref() != departamento);
    if es_jefe_de_otro && departamento.is_some() {
        return Some(permiso::PERMISOS_GESTIONAR);
    }
    None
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

async fn objetivo_bloqueado(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<(repo::FilaUsuario, Sujeto)> {
    let usuario = repo::usuario_por_id_bloqueando(conexion, usuario_id)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("usuario".into()))?;
    let sujeto = sujeto_de(conexion, &usuario).await?;
    Ok((usuario, sujeto))
}

impl ServicioIdent {
    /// Lista usuarios con sus roles (permiso `ident.usuarios_ver`).
    ///
    /// Quien tiene el permiso solo para su departamento ve únicamente a quienes tienen un rol
    /// vigente en él (P-02).
    pub async fn listar_usuarios(
        &self,
        actor: &Sujeto,
        filtro: &FiltroUsuarios<'_>,
    ) -> Resultado<PaginaUsuarios> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_USUARIOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = filtro.buscar.map(str::trim).filter(|t| !t.is_empty());
        if buscar.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "buscar",
                "admite hasta 100 caracteres",
            ));
        }

        let mut conexion = self.pool.acquire().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut conexion).await?);
        let alcance = matriz.alcance(actor, permiso::USUARIOS_VER);
        // Departamentos por los que se filtra: los pedidos, recortados a los que el actor ve.
        let departamentos: Option<Vec<String>> = match (&alcance, filtro.departamento) {
            (Alcance::Ninguno, _) => {
                return Err(ErrorNucleo::Prohibido {
                    permiso: permiso::USUARIOS_VER.to_string(),
                });
            }
            (Alcance::Todos, None) => None,
            (Alcance::Todos, Some(d)) => Some(vec![d.to_string()]),
            (Alcance::Departamentos(propios), None) => Some(propios.clone()),
            (Alcance::Departamentos(_), Some(d)) => {
                if !alcance.cubre(Some(d)) {
                    return Err(ErrorNucleo::Prohibido {
                        permiso: permiso::USUARIOS_VER.to_string(),
                    });
                }
                Some(vec![d.to_string()])
            }
        };

        let (filas, total) = repo::listar_usuarios(
            &mut conexion,
            &FiltroListado {
                orden,
                departamentos: departamentos.as_deref(),
                estado: filtro.estado.map(EstadoUsuario::como_texto),
                rol: filtro.rol.map(str::trim).filter(|r| !r.is_empty()),
                buscar,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let ids: Vec<u64> = filas.iter().map(|f| f.id).collect();
        let asignaciones = repo::asignaciones_de_usuarios(&mut conexion, &ids).await?;
        let datos = filas
            .into_iter()
            .map(|f| ResumenUsuario {
                roles: asignaciones
                    .iter()
                    .filter(|a| a.usuario_id == f.id)
                    .map(|a| AsignacionRol {
                        id: a.id,
                        rol: a.rol.clone(),
                        departamento: a.departamento.clone(),
                        desde: a.desde,
                        hasta: a.hasta,
                    })
                    .collect(),
                id: f.id,
                login: f.login,
                tipo: f.tipo,
                nombre_visible: f.nombre_visible,
                estado: f.estado,
                ultimo_acceso: f.ultimo_acceso,
            })
            .collect();
        Ok(PaginaUsuarios {
            datos,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Da de baja a un usuario (permiso `ident.usuarios_dar_baja`; P-13).
    ///
    /// La cuenta se conserva y admite un alta posterior (PI-98). Sus sesiones se cierran en el
    /// acto (P-21). Nadie se da de baja a sí mismo y no puede quedar el sistema sin un
    /// superadministrador activo.
    pub async fn dar_de_baja_usuario(
        &self,
        actor: &Sujeto,
        usuario_id: u64,
        ahora: DateTime<Utc>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        let alcance = matriz.alcance(actor, permiso::USUARIOS_DAR_BAJA);
        // Sin el permiso, 403 antes de buscar al usuario: no se revela si existe (QA-63).
        let encontrado = if matches!(alcance, Alcance::Ninguno) {
            None
        } else {
            Some(objetivo_bloqueado(&mut tx, usuario_id).await?)
        };
        let Some((usuario, objetivo)) = encontrado.filter(|(_, objetivo)| {
            cubre_al_usuario(&alcance, objetivo)
                && (!objetivo.es_superadministrador() || actor.es_superadministrador())
        }) else {
            return Err(denegar(
                tx,
                actor,
                Accion::Baja,
                "ident_usuario",
                Some(usuario_id),
                json!({ "cambio": "baja" }),
                permiso::USUARIOS_DAR_BAJA,
            )
            .await);
        };
        if actor.usuario_id == usuario_id {
            return Err(ErrorNucleo::Conflicto(
                "no puedes darte de baja a ti mismo".into(),
            ));
        }
        if usuario.estado == ESTADO_BAJA {
            return Err(ErrorNucleo::Conflicto(
                "el usuario ya está dado de baja".into(),
            ));
        }
        if objetivo.es_superadministrador()
            && repo::contar_activos_con_rol(&mut tx, ROL_SUPERADMIN, usuario_id).await? == 0
        {
            return Err(ErrorNucleo::Conflicto(
                "es el único superadministrador activo".into(),
            ));
        }
        repo::cambiar_estado_usuario(&mut tx, usuario_id, ESTADO_BAJA, actor.usuario_id).await?;
        let sesiones = repo::revocar_sesiones_de_usuario(&mut tx, usuario_id, None, ahora).await?;
        let departamento = repo::departamento_unico_de_usuario(&mut tx, usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Baja, "ident_usuario")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(usuario_id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": usuario.estado }))
                .con_despues(json!({ "estado": ESTADO_BAJA, "sesiones_cerradas": sesiones })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }

    /// Reactiva a un usuario dado de baja (permiso `ident.usuarios_dar_baja`; PI-98).
    ///
    /// Conserva sus roles y su contraseña; si hace falta otra, se restablece aparte (PI-69).
    pub async fn reactivar_usuario(&self, actor: &Sujeto, usuario_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        let alcance = matriz.alcance(actor, permiso::USUARIOS_DAR_BAJA);
        // Sin el permiso, 403 antes de buscar al usuario: no se revela si existe (QA-63).
        let encontrado = if matches!(alcance, Alcance::Ninguno) {
            None
        } else {
            Some(objetivo_bloqueado(&mut tx, usuario_id).await?)
        };
        // `sujeto_de` marca como inactivo a quien está de baja; sus roles siguen contando.
        let Some((usuario, _)) = encontrado.filter(|(_, objetivo)| {
            cubre_al_usuario(&alcance, objetivo)
                && (!objetivo.es_superadministrador() || actor.es_superadministrador())
        }) else {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                "ident_usuario",
                Some(usuario_id),
                json!({ "cambio": "reactivar" }),
                permiso::USUARIOS_DAR_BAJA,
            )
            .await);
        };
        if usuario.estado != ESTADO_BAJA {
            return Err(ErrorNucleo::Conflicto(
                "el usuario no está dado de baja".into(),
            ));
        }
        repo::cambiar_estado_usuario(&mut tx, usuario_id, ESTADO_ACTIVO, actor.usuario_id).await?;
        let departamento = repo::departamento_unico_de_usuario(&mut tx, usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, "ident_usuario")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(usuario_id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": ESTADO_BAJA }))
                .con_despues(json!({ "estado": ESTADO_ACTIVO })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }

    /// Modifica el correo o el nombre de un usuario (permiso `ident.usuarios_modificar`).
    ///
    /// Un jefe solo modifica a quienes trabajan únicamente en su departamento (P-03) y solo un
    /// superadministrador modifica a otro (P-07). La contraseña, el estado y los roles tienen
    /// sus propias operaciones. El cambio de correo no cierra las sesiones abiertas.
    pub async fn modificar_usuario(
        &self,
        actor: &Sujeto,
        usuario_id: u64,
        cambios: &CambiosUsuario<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        let alcance = matriz.alcance(actor, permiso::USUARIOS_MODIFICAR);
        // Sin el permiso, 403 antes de buscar al usuario: no se revela si existe (QA-63).
        let encontrado = if matches!(alcance, Alcance::Ninguno) {
            None
        } else {
            Some(objetivo_bloqueado(&mut tx, usuario_id).await?)
        };
        let Some((usuario, _)) = encontrado.filter(|(_, objetivo)| {
            cubre_al_usuario(&alcance, objetivo)
                && (!objetivo.es_superadministrador() || actor.es_superadministrador())
        }) else {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                "ident_usuario",
                Some(usuario_id),
                json!({
                    "cambia_login": cambios.login.is_some(),
                    "cambia_nombre": cambios.nombre_visible.is_some(),
                }),
                permiso::USUARIOS_MODIFICAR,
            )
            .await);
        };
        if cambios.login.is_none() && cambios.nombre_visible.is_none() {
            return Err(ErrorNucleo::validacion(
                "nombre_visible",
                "indica al menos un dato que cambiar",
            ));
        }
        let login = match cambios.login {
            Some(l) => {
                let l = normalizar_login(l);
                validar_login(&l)?;
                l
            }
            None => usuario.login.clone(),
        };
        let nombre = match cambios.nombre_visible {
            Some(n) => {
                let n = n.trim();
                if n.is_empty() || n.chars().count() > 150 {
                    return Err(ErrorNucleo::validacion(
                        "nombre_visible",
                        "es obligatorio y admite hasta 150 caracteres",
                    ));
                }
                n.to_string()
            }
            None => usuario.nombre_visible.clone(),
        };
        if login == usuario.login && nombre == usuario.nombre_visible {
            return Ok(());
        }
        if login != usuario.login && repo::existe_login_de_otro(&mut tx, &login, usuario_id).await?
        {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un usuario con ese correo".into(),
            ));
        }
        repo::modificar_usuario(&mut tx, usuario_id, &login, &nombre, actor.usuario_id).await?;
        let departamento = repo::departamento_unico_de_usuario(&mut tx, usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, "ident_usuario")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(usuario_id)
                .con_departamento(departamento)
                .con_antes(
                    json!({ "login": usuario.login, "nombre_visible": usuario.nombre_visible }),
                )
                .con_despues(json!({ "login": login, "nombre_visible": nombre })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }

    /// Elimina definitivamente a un usuario (permiso `ident.usuarios_eliminar`; P-08, PI-98).
    ///
    /// No tiene vuelta atrás, así que exige que la cuenta esté ya dada de baja. Se borran la
    /// cuenta, sus roles y sus sesiones. Si otros registros la citan (roles o permisos que
    /// concedió, jefatura de un departamento, datos de otros módulos) no se elimina, porque esos
    /// registros no se pueden perder (RNF-08): la cuenta se queda de baja.
    ///
    /// El apunte de auditoría conserva el correo y el nombre de la cuenta eliminada durante el
    /// plazo de la auditoría (provisional, PI-112).
    pub async fn eliminar_usuario(&self, actor: &Sujeto, usuario_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        let alcance = matriz.alcance(actor, permiso::USUARIOS_ELIMINAR);
        // Sin el permiso, 403 antes de buscar al usuario: no se revela si existe (QA-63).
        let encontrado = if matches!(alcance, Alcance::Ninguno) {
            None
        } else {
            Some(objetivo_bloqueado(&mut tx, usuario_id).await?)
        };
        let Some((usuario, objetivo)) = encontrado.filter(|(_, objetivo)| {
            cubre_al_usuario(&alcance, objetivo)
                && (!objetivo.es_superadministrador() || actor.es_superadministrador())
        }) else {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                "ident_usuario",
                Some(usuario_id),
                json!({ "cambio": "eliminar" }),
                permiso::USUARIOS_ELIMINAR,
            )
            .await);
        };
        if actor.usuario_id == usuario_id {
            return Err(ErrorNucleo::Conflicto(
                "no puedes eliminarte a ti mismo".into(),
            ));
        }
        if usuario.estado != ESTADO_BAJA {
            return Err(ErrorNucleo::Conflicto(
                "antes de eliminar al usuario hay que darlo de baja".into(),
            ));
        }
        let departamento = repo::departamento_unico_de_usuario(&mut tx, usuario_id).await?;
        let roles: Vec<Value> = objetivo
            .roles
            .iter()
            .map(|r| json!({ "rol": r.rol, "departamento": r.departamento }))
            .collect();
        if !repo::eliminar_usuario(&mut tx, usuario_id).await? {
            return Err(ErrorNucleo::Conflicto(
                "el usuario figura en otros registros que hay que conservar; se queda de baja"
                    .into(),
            ));
        }
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, "ident_usuario")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(usuario_id)
                .con_departamento(departamento)
                .con_antes(json!({
                    "login": usuario.login,
                    "nombre_visible": usuario.nombre_visible,
                    "tipo": usuario.tipo,
                    "roles": roles,
                })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }

    /// Asigna un rol a un usuario (permiso `ident.roles_asignar`; RN-17, P-10, P-12, P-19).
    ///
    /// Devuelve el identificador de la asignación. El rol vale desde hoy y, si se indica, hasta
    /// la fecha de fin incluida.
    pub async fn asignar_rol(
        &self,
        actor: &Sujeto,
        usuario_id: u64,
        datos: &NuevaAsignacion<'_>,
        ahora: DateTime<Utc>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        let (usuario, objetivo) = objetivo_bloqueado(&mut tx, usuario_id).await?;
        let detalle = json!({
            "rol": datos.rol,
            "departamento": datos.departamento,
            "hasta": datos.hasta.map(|f| f.to_string()),
        });
        if let Some(falta) =
            falta_para_asignar(&matriz, actor, &objetivo, datos.rol, datos.departamento)
        {
            return Err(denegar(
                tx,
                actor,
                Accion::Permiso,
                "ident_usuario_rol",
                None,
                json!({ "usuario": usuario_id, "asignar": detalle }),
                falta,
            )
            .await);
        }
        if usuario.estado == ESTADO_BAJA {
            return Err(ErrorNucleo::Conflicto(
                "el usuario está dado de baja".into(),
            ));
        }
        if datos.hasta.is_some_and(|f| f < ahora.date_naive()) {
            return Err(ErrorNucleo::validacion(
                "hasta",
                "no puede ser anterior a hoy",
            ));
        }
        let Some((rol_id, departamento_id)) =
            repo::ids_de_rol_y_departamento(&mut tx, datos.rol, datos.departamento).await?
        else {
            return Err(ErrorNucleo::validacion(
                "rol",
                "el rol o el departamento no existen o están dados de baja",
            ));
        };
        if repo::existe_asignacion_vigente(&mut tx, usuario_id, rol_id, departamento_id).await? {
            return Err(ErrorNucleo::Conflicto(
                "el usuario ya tiene ese rol en ese departamento".into(),
            ));
        }
        let id = repo::asignar_rol(
            &mut tx,
            usuario_id,
            rol_id,
            departamento_id,
            datos.hasta,
            Some(actor.usuario_id),
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Permiso, "ident_usuario_rol")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento_id)
                .con_despues(json!({ "usuario": usuario_id, "asignar": detalle })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(id)
    }

    /// Retira un rol a un usuario, con efecto inmediato (permiso `ident.roles_asignar`; P-21).
    ///
    /// Exige lo mismo que asignarlo. No se puede retirar el rol al único superadministrador
    /// activo.
    pub async fn retirar_rol(
        &self,
        actor: &Sujeto,
        usuario_id: u64,
        asignacion_id: u64,
        ahora: DateTime<Utc>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        // Sin el permiso de asignar roles, 403 antes de buscar al usuario o la asignación: no se
        // revela si existen (QA-63).
        if matches!(
            matriz.alcance(actor, permiso::ROLES_ASIGNAR),
            Alcance::Ninguno
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Permiso,
                "ident_usuario_rol",
                Some(asignacion_id),
                json!({ "usuario": usuario_id, "retirar": asignacion_id }),
                permiso::ROLES_ASIGNAR,
            )
            .await);
        }
        let (_, objetivo) = objetivo_bloqueado(&mut tx, usuario_id).await?;
        let asignacion = repo::asignacion_por_id_bloqueando(&mut tx, asignacion_id)
            .await?
            .filter(|a| a.usuario_id == usuario_id)
            .filter(|a| a.hasta.is_none_or(|f| f >= ahora.date_naive()))
            .ok_or_else(|| ErrorNucleo::NoEncontrado("rol del usuario".into()))?;
        let detalle = json!({
            "rol": asignacion.rol,
            "departamento": asignacion.departamento,
            "desde": asignacion.desde.to_string(),
            "hasta": asignacion.hasta.map(|f| f.to_string()),
        });
        // Para retirar un rol de jefe no aplica la excepción de P-03: se evalúa sin ese rol.
        let mut sin_el_rol = objetivo.clone();
        sin_el_rol
            .roles
            .retain(|r| !(r.rol == asignacion.rol && r.departamento == asignacion.departamento));
        let falta = if objetivo.es_superadministrador() && !actor.es_superadministrador() {
            Some(permiso::PERMISOS_GESTIONAR)
        } else {
            falta_para_asignar(
                &matriz,
                actor,
                &sin_el_rol,
                &asignacion.rol,
                asignacion.departamento.as_deref(),
            )
        };
        if let Some(falta) = falta {
            return Err(denegar(
                tx,
                actor,
                Accion::Permiso,
                "ident_usuario_rol",
                Some(asignacion_id),
                json!({ "usuario": usuario_id, "retirar": detalle }),
                falta,
            )
            .await);
        }
        if asignacion.rol == ROL_SUPERADMIN
            && objetivo.activo
            && repo::contar_activos_con_rol(&mut tx, ROL_SUPERADMIN, usuario_id).await? == 0
        {
            return Err(ErrorNucleo::Conflicto(
                "es el único superadministrador activo".into(),
            ));
        }
        repo::terminar_asignacion(&mut tx, asignacion_id, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Permiso, "ident_usuario_rol")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(asignacion_id)
                .con_departamento(asignacion.departamento_id)
                .con_antes(json!({ "usuario": usuario_id, "retirar": detalle })),
        )
        .await?;
        tx.commit().await?;
        crate::cache::invalidar();
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::catalogo::matriz_inicial;
    use crate::permisos::RolAsignado;

    fn sujeto(id: u64, roles: &[(&str, Option<&str>)]) -> Sujeto {
        Sujeto {
            usuario_id: id,
            activo: true,
            roles: roles.iter().map(|(r, d)| RolAsignado::new(r, *d)).collect(),
        }
    }

    #[test]
    fn a_quien_cubre_cada_alcance() {
        let m = matriz_inicial();
        let admin = sujeto(1, &[("ADMIN", Some("ADM"))]);
        let jefe = sujeto(2, &[("JEFE_DEPTO", Some("VENT"))]);
        let vendedor = sujeto(3, &[("VENTAS", Some("VENT"))]);
        let mixto = sujeto(4, &[("VENTAS", Some("VENT")), ("COMPRAS", Some("COMP"))]);
        let cliente = sujeto(5, &[("CLIENTE", None)]);

        let del_jefe = m.alcance(&jefe, permiso::USUARIOS_MODIFICAR);
        assert!(cubre_al_usuario(&del_jefe, &vendedor));
        // Alguien que también trabaja para otro departamento no es solo «suyo».
        assert!(!cubre_al_usuario(&del_jefe, &mixto));
        assert!(!cubre_al_usuario(&del_jefe, &cliente));
        let del_admin = m.alcance(&admin, permiso::USUARIOS_MODIFICAR);
        assert!(cubre_al_usuario(&del_admin, &mixto));
        assert!(cubre_al_usuario(&del_admin, &cliente));
        // P-13: el jefe no da bajas.
        assert!(!cubre_al_usuario(
            &m.alcance(&jefe, permiso::USUARIOS_DAR_BAJA),
            &vendedor
        ));
    }

    #[test]
    fn quien_asigna_cada_rol() {
        let m = matriz_inicial();
        let superadmin = sujeto(1, &[(ROL_SUPERADMIN, None)]);
        let admin = sujeto(2, &[("ADMIN", Some("ADM"))]);
        let jefe = sujeto(3, &[("JEFE_DEPTO", Some("VENT"))]);
        let vendedor = sujeto(4, &[("VENTAS", Some("VENT"))]);
        let jefe_compras = sujeto(5, &[("JEFE_DEPTO", Some("COMP"))]);
        let falta = |actor: &Sujeto, objetivo: &Sujeto, rol: &str, dep: Option<&str>| {
            falta_para_asignar(&m, actor, objetivo, rol, dep)
        };

        // P-12: el jefe asigna roles de empleado en su departamento y nada más.
        assert_eq!(falta(&jefe, &vendedor, "VENTAS", Some("VENT")), None);
        assert_eq!(
            falta(&jefe, &vendedor, "VENTAS", Some("COMP")),
            Some(permiso::ROLES_ASIGNAR)
        );
        assert_eq!(
            falta(&jefe, &vendedor, "CLIENTE", None),
            Some(permiso::ROLES_ASIGNAR)
        );
        assert_eq!(
            falta(&jefe, &vendedor, "JEFE_DEPTO", Some("VENT")),
            Some(permiso::PERMISOS_GESTIONAR)
        );
        assert_eq!(
            falta(&vendedor, &vendedor, "VENTAS", Some("VENT")),
            Some(permiso::ROLES_ASIGNAR)
        );
        // El administrador nombra jefes y administradores, pero no superadministradores (P-07).
        assert_eq!(falta(&admin, &vendedor, "JEFE_DEPTO", Some("VENT")), None);
        assert_eq!(falta(&admin, &vendedor, "ADMIN", Some("ADM")), None);
        assert_eq!(
            falta(&admin, &vendedor, ROL_SUPERADMIN, None),
            Some(permiso::PERMISOS_GESTIONAR)
        );
        assert_eq!(
            falta(&admin, &superadmin, "VENTAS", Some("VENT")),
            Some(permiso::PERMISOS_GESTIONAR)
        );
        assert_eq!(falta(&superadmin, &vendedor, ROL_SUPERADMIN, None), None);
        // P-03: dar a un jefe un rol en otro departamento lo hace el superadministrador.
        assert_eq!(
            falta(&admin, &jefe_compras, "VENTAS", Some("VENT")),
            Some(permiso::PERMISOS_GESTIONAR)
        );
        assert_eq!(falta(&admin, &jefe_compras, "COMPRAS", Some("COMP")), None);
        assert_eq!(
            falta(&superadmin, &jefe_compras, "VENTAS", Some("VENT")),
            None
        );
    }
}
