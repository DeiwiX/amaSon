//! Acceso a datos de identidad.
//!
//! Solo este fichero contiene SQL del módulo. Las tablas llevan el prefijo `ident_` y solo este
//! módulo escribe en ellas. Las consultas van siempre con parámetros. Todas las funciones reciben
//! la conexión del llamante para poder ejecutarse dentro de su transacción.

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::Resultado;
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

use crate::permisos::{Ambito, Concesion, RolAsignado};

pub(crate) const ORDEN_USUARIOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "nombre_visible",
        columna: "u.nombre_visible",
    },
    CampoOrden {
        nombre: "correo",
        columna: "u.login",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
    CampoOrden {
        nombre: "tipo",
        columna: "tipo",
    },
    CampoOrden {
        nombre: "ultimo_acceso",
        columna: "u.ultimo_acceso",
    },
];

pub(crate) const ORDEN_CONCESIONES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "permiso",
        columna: "p.codigo",
    },
    CampoOrden {
        nombre: "ambito",
        columna: "rp.ambito",
    },
    CampoOrden {
        nombre: "departamento",
        columna: "d.codigo",
    },
];

pub(crate) const ORDEN_ROLES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "nombre",
        columna: "nombre",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
];

pub(crate) const ORDEN_PERMISOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "modulo",
        columna: "modulo",
    },
];

pub(crate) const ORDEN_DEPARTAMENTOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "nombre",
        columna: "nombre",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
];

/// Clase de usuario (`ident_usuario.tipo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoUsuario {
    Interno,
    Cliente,
    Comercio,
}

impl TipoUsuario {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoUsuario::Interno => "interno",
            TipoUsuario::Cliente => "cliente",
            TipoUsuario::Comercio => "comercio",
        }
    }
}

/// Clase de sesión (`ident_sesion.tipo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoSesion {
    /// Sesión del navegador, identificada por una cookie.
    Web,
    /// Sesión de la aplicación (token de renovación rotatorio).
    Aplicacion,
}

impl TipoSesion {
    pub fn como_texto(self) -> &'static str {
        match self {
            TipoSesion::Web => "web",
            TipoSesion::Aplicacion => "aplicacion",
        }
    }
}

/// Fila de `ident_usuario` con lo necesario para autenticar.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaUsuario {
    pub id: u64,
    pub login: String,
    pub tipo: String,
    pub nombre_visible: String,
    pub clave_hash: Option<String>,
    pub debe_cambiar_clave: bool,
    pub estado: String,
    pub intentos_fallidos: u16,
    pub bloqueado_hasta: Option<DateTime<Utc>>,
}

/// Busca un usuario por su login y bloquea la fila hasta el final de la transacción, para que dos
/// intentos simultáneos no se pisen al contar fallos.
pub async fn usuario_por_login_bloqueando(
    conexion: &mut MySqlConnection,
    login: &str,
) -> Resultado<Option<FilaUsuario>> {
    Ok(sqlx::query_as::<_, FilaUsuario>(
        "SELECT id, login, tipo, nombre_visible, clave_hash, debe_cambiar_clave, \
         estado, intentos_fallidos, bloqueado_hasta \
         FROM ident_usuario WHERE login = ? FOR UPDATE",
    )
    .bind(login)
    .fetch_optional(conexion)
    .await?)
}

/// Busca un usuario por su identificador.
pub async fn usuario_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaUsuario>> {
    Ok(sqlx::query_as::<_, FilaUsuario>(
        "SELECT id, login, tipo, nombre_visible, clave_hash, debe_cambiar_clave, \
         estado, intentos_fallidos, bloqueado_hasta \
         FROM ident_usuario WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?)
}

/// Guarda el contador de intentos fallidos y el fin del bloqueo temporal.
pub async fn guardar_intentos(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    intentos: u16,
    bloqueado_hasta: Option<DateTime<Utc>>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE ident_usuario SET intentos_fallidos = ?, bloqueado_hasta = ?, \
         actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(intentos)
    .bind(bloqueado_hasta)
    .bind(usuario_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Anota un acceso correcto: pone a cero los intentos y guarda la fecha.
pub async fn registrar_acceso(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    ahora: DateTime<Utc>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE ident_usuario SET intentos_fallidos = 0, bloqueado_hasta = NULL, \
         ultimo_acceso = ? WHERE id = ?",
    )
    .bind(ahora)
    .bind(usuario_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Datos para dar de alta un usuario.
#[derive(Debug, Clone)]
pub struct AltaUsuario<'a> {
    pub login: &'a str,
    pub tipo: TipoUsuario,
    pub nombre_visible: &'a str,
    pub clave_hash: &'a str,
    pub creado_por: Option<u64>,
}

/// Inserta un usuario, que deberá cambiar su contraseña en el primer acceso. Devuelve su id.
pub async fn crear_usuario(
    conexion: &mut MySqlConnection,
    alta: &AltaUsuario<'_>,
) -> Resultado<u64> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    let r = sqlx::query(
        "INSERT INTO ident_usuario \
         (login, tipo, nombre_visible, clave_hash, debe_cambiar_clave, creado_por) \
         VALUES (?, ?, ?, ?, TRUE, ?)",
    )
    .bind(alta.login)
    .bind(alta.tipo.como_texto())
    .bind(alta.nombre_visible)
    .bind(alta.clave_hash)
    .bind(alta.creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Marca que el usuario ya no tiene que cambiar la contraseña al entrar: la eligió él (p. ej. al
/// pedir el alta como cliente, PI-68).
pub async fn no_debe_cambiar_clave(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<()> {
    sqlx::query("UPDATE ident_usuario SET debe_cambiar_clave = FALSE WHERE id = ?")
        .bind(usuario_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Indica si ya existe un usuario con ese login.
pub async fn existe_login(conexion: &mut MySqlConnection, login: &str) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as("SELECT id FROM ident_usuario WHERE login = ?")
        .bind(login)
        .fetch_optional(conexion)
        .await?;
    Ok(fila.is_some())
}

/// Indica si ese nombre de acceso es de una cuenta de cliente del portal que no está de baja.
pub async fn es_cliente_del_portal(conexion: &mut MySqlConnection, login: &str) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT id FROM ident_usuario WHERE login = ? AND tipo = 'cliente' AND estado <> 'baja'",
    )
    .bind(login)
    .fetch_optional(conexion)
    .await?;
    Ok(fila.is_some())
}

/// Indica si hay algún usuario no dado de baja con ese rol vigente.
pub async fn existe_usuario_con_rol(conexion: &mut MySqlConnection, rol: &str) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT u.id FROM ident_usuario u \
         JOIN ident_usuario_rol ur ON ur.usuario_id = u.id \
         JOIN ident_rol r ON r.id = ur.rol_id \
         WHERE r.codigo = ? AND u.estado <> 'baja' \
           AND (ur.hasta IS NULL OR ur.hasta >= UTC_DATE()) LIMIT 1",
    )
    .bind(rol)
    .fetch_optional(conexion)
    .await?;
    Ok(fila.is_some())
}

/// Cambia la contraseña de un usuario.
pub async fn actualizar_clave(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    clave_hash: &str,
    debe_cambiar_clave: bool,
    actualizado_por: u64,
) -> Resultado<()> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    sqlx::query(
        "UPDATE ident_usuario SET clave_hash = ?, debe_cambiar_clave = ?, intentos_fallidos = 0, \
         bloqueado_hasta = NULL, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ?",
    )
    .bind(clave_hash)
    .bind(debe_cambiar_clave)
    .bind(actualizado_por)
    .bind(usuario_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Identificadores de un rol y un departamento dados sus códigos, si existen y están de alta.
pub async fn ids_de_rol_y_departamento(
    conexion: &mut MySqlConnection,
    rol: &str,
    departamento: Option<&str>,
) -> Resultado<Option<(u64, Option<u64>)>> {
    let rol_id: Option<(u64,)> =
        sqlx::query_as("SELECT id FROM ident_rol WHERE codigo = ? AND estado = 'alta'")
            .bind(rol)
            .fetch_optional(&mut *conexion)
            .await?;
    let Some((rol_id,)) = rol_id else {
        return Ok(None);
    };
    let Some(departamento) = departamento else {
        return Ok(Some((rol_id, None)));
    };
    let dep: Option<(u64,)> =
        sqlx::query_as("SELECT id FROM ident_departamento WHERE codigo = ? AND estado = 'alta'")
            .bind(departamento)
            .fetch_optional(conexion)
            .await?;
    Ok(dep.map(|(d,)| (rol_id, Some(d))))
}

/// Asigna un rol a un usuario, opcionalmente en un departamento y con fecha de fin, vigente
/// desde hoy. Devuelve el identificador de la asignación.
pub async fn asignar_rol(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    rol_id: u64,
    departamento_id: Option<u64>,
    hasta: Option<NaiveDate>,
    concedido_por: Option<u64>,
) -> Resultado<u64> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    let r = sqlx::query(
        "INSERT INTO ident_usuario_rol \
         (usuario_id, rol_id, departamento_id, desde, hasta, concedido_por, creado_por) \
         VALUES (?, ?, ?, UTC_DATE(), ?, ?, ?)",
    )
    .bind(usuario_id)
    .bind(rol_id)
    .bind(departamento_id)
    .bind(hasta)
    .bind(concedido_por)
    .bind(concedido_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Roles vigentes hoy de un usuario, con su departamento. No incluye roles dados de baja.
pub async fn roles_vigentes(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Vec<RolAsignado>> {
    let filas: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT r.codigo, d.codigo \
         FROM ident_usuario_rol ur \
         JOIN ident_rol r ON r.id = ur.rol_id AND r.estado = 'alta' \
         LEFT JOIN ident_departamento d ON d.id = ur.departamento_id \
         WHERE ur.usuario_id = ? AND ur.desde <= UTC_DATE() \
           AND (ur.hasta IS NULL OR ur.hasta >= UTC_DATE())",
    )
    .bind(usuario_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas
        .into_iter()
        .map(|(rol, departamento)| RolAsignado { rol, departamento })
        .collect())
}

/// Todas las concesiones de permisos a roles (`ident_rol_permiso`).
pub async fn concesiones(conexion: &mut MySqlConnection) -> Resultado<Vec<Concesion>> {
    let filas: Vec<(String, Option<String>, String, String)> = sqlx::query_as(
        "SELECT r.codigo, d.codigo, p.codigo, rp.ambito \
         FROM ident_rol_permiso rp \
         JOIN ident_rol r ON r.id = rp.rol_id AND r.estado = 'alta' \
         JOIN ident_permiso p ON p.id = rp.permiso_id \
         LEFT JOIN ident_departamento d ON d.id = rp.departamento_id",
    )
    .fetch_all(conexion)
    .await?;
    Ok(filas
        .into_iter()
        .map(|(rol, departamento, permiso, ambito)| Concesion {
            rol,
            departamento,
            permiso,
            // Un valor desconocido se trata como el más restrictivo.
            ambito: Ambito::desde_texto(&ambito).unwrap_or(Ambito::DepartamentoPropio),
        })
        .collect())
}

/// Fila de `ident_sesion`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaSesion {
    pub id: u64,
    pub usuario_id: u64,
    pub tipo: String,
    pub expira_en: DateTime<Utc>,
    pub revocada_en: Option<DateTime<Utc>>,
}

/// Datos para abrir una sesión.
#[derive(Debug, Clone)]
pub struct AltaSesion<'a> {
    pub usuario_id: u64,
    pub tipo: TipoSesion,
    pub token_hash: &'a str,
    pub expira_en: DateTime<Utc>,
    pub ip: Option<&'a str>,
    pub agente: Option<&'a str>,
    /// Huella del identificador del equipo, si la aplicación lo manda.
    pub equipo_hash: Option<&'a str>,
}

/// Inserta una sesión y devuelve su id.
pub async fn crear_sesion(conexion: &mut MySqlConnection, alta: &AltaSesion<'_>) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO ident_sesion (usuario_id, tipo, token_hash, expira_en, ip, agente, equipo_hash) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(alta.usuario_id)
    .bind(alta.tipo.como_texto())
    .bind(alta.token_hash)
    .bind(alta.expira_en)
    .bind(alta.ip)
    // La columna admite 255 caracteres; un agente más largo se recorta.
    .bind(alta.agente.map(|a| a.chars().take(255).collect::<String>()))
    .bind(alta.equipo_hash)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Busca la sesión cuyo token vigente tiene ese hash, bloqueando la fila.
/// Programa con el que se abrió una sesión (`sftp`, `pop3`…), si se apuntó.
pub async fn agente_de_sesion(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<String>> {
    Ok(
        sqlx::query_scalar::<_, Option<String>>("SELECT agente FROM ident_sesion WHERE id = ?")
            .bind(id)
            .fetch_optional(conexion)
            .await?
            .flatten(),
    )
}

pub async fn sesion_por_token_hash(
    conexion: &mut MySqlConnection,
    token_hash: &str,
) -> Resultado<Option<FilaSesion>> {
    Ok(sqlx::query_as::<_, FilaSesion>(
        "SELECT id, usuario_id, tipo, expira_en, revocada_en \
         FROM ident_sesion WHERE token_hash = ? FOR UPDATE",
    )
    .bind(token_hash)
    .fetch_optional(conexion)
    .await?)
}

/// Sesión y usuario de un token, en una sola consulta y sin bloquear filas: es lo que se
/// consulta en cada petición, así que va en un único viaje a la BD (RNF-03, RNF-18).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaSesionUsuario {
    pub sesion_id: u64,
    pub usuario_id: u64,
    pub expira_en: DateTime<Utc>,
    pub revocada_en: Option<DateTime<Utc>>,
    pub login: String,
    pub nombre_visible: String,
    pub debe_cambiar_clave: bool,
    pub estado: String,
}

/// Busca la sesión del token junto con su usuario (ver [`FilaSesionUsuario`]).
pub async fn sesion_y_usuario_por_token_hash(
    conexion: &mut MySqlConnection,
    token_hash: &str,
) -> Resultado<Option<FilaSesionUsuario>> {
    Ok(sqlx::query_as::<_, FilaSesionUsuario>(
        "SELECT s.id AS sesion_id, s.usuario_id, s.expira_en, s.revocada_en, \
         u.login, u.nombre_visible, u.debe_cambiar_clave, u.estado \
         FROM ident_sesion s JOIN ident_usuario u ON u.id = s.usuario_id \
         WHERE s.token_hash = ?",
    )
    .bind(token_hash)
    .fetch_optional(conexion)
    .await?)
}

/// Busca la sesión cuyo token ANTERIOR (ya rotado) tiene ese hash. Si aparece, alguien está
/// reutilizando un token viejo.
pub async fn sesion_por_token_anterior(
    conexion: &mut MySqlConnection,
    token_hash: &str,
) -> Resultado<Option<FilaSesion>> {
    Ok(sqlx::query_as::<_, FilaSesion>(
        "SELECT id, usuario_id, tipo, expira_en, revocada_en \
         FROM ident_sesion WHERE token_anterior_hash = ? LIMIT 1 FOR UPDATE",
    )
    .bind(token_hash)
    .fetch_optional(conexion)
    .await?)
}

/// Anota el último uso de una sesión.
pub async fn tocar_sesion(
    conexion: &mut MySqlConnection,
    sesion_id: u64,
    ahora: DateTime<Utc>,
) -> Resultado<()> {
    sqlx::query("UPDATE ident_sesion SET ultimo_uso_en = ? WHERE id = ?")
        .bind(ahora)
        .bind(sesion_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Sesión vigente de un usuario, con su último uso.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct SesionAbierta {
    pub id: u64,
    pub tipo: String,
    pub ultimo_uso_en: Option<DateTime<Utc>>,
    pub equipo_hash: Option<String>,
}

/// Sesiones sin revocar ni caducar de un usuario, bloqueando sus filas. No cuenta las de los
/// servicios de red propios (`servicio::AGENTES_DE_PROTOCOLO`).
pub async fn sesiones_abiertas_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    ahora: DateTime<Utc>,
) -> Resultado<Vec<SesionAbierta>> {
    Ok(sqlx::query_as::<_, SesionAbierta>(
        "SELECT id, tipo, ultimo_uso_en, equipo_hash FROM ident_sesion \
         WHERE usuario_id = ? AND revocada_en IS NULL AND expira_en > ? \
         AND (agente IS NULL OR agente NOT IN ('sftp', 'pop3', 'imap', 'smtp')) FOR UPDATE",
    )
    .bind(usuario_id)
    .bind(ahora)
    .fetch_all(conexion)
    .await?)
}

/// Sustituye el token de una sesión por otro y recuerda el anterior para detectar su reutilización.
pub async fn rotar_token(
    conexion: &mut MySqlConnection,
    sesion_id: u64,
    hash_nuevo: &str,
    hash_anterior: &str,
    expira_en: DateTime<Utc>,
    ahora: DateTime<Utc>,
) -> Resultado<()> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    sqlx::query(
        "UPDATE ident_sesion SET token_hash = ?, token_anterior_hash = ?, expira_en = ?, \
         ultimo_uso_en = ? WHERE id = ?",
    )
    .bind(hash_nuevo)
    .bind(hash_anterior)
    .bind(expira_en)
    .bind(ahora)
    .bind(sesion_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Revoca una sesión. No hace nada si ya estaba revocada.
pub async fn revocar_sesion(
    conexion: &mut MySqlConnection,
    sesion_id: u64,
    ahora: DateTime<Utc>,
) -> Resultado<()> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    sqlx::query("UPDATE ident_sesion SET revocada_en = ? WHERE id = ? AND revocada_en IS NULL")
        .bind(ahora)
        .bind(sesion_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Revoca todas las sesiones abiertas de un usuario, salvo (si se indica) una. Devuelve cuántas.
pub async fn revocar_sesiones_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    salvo_sesion: Option<u64>,
    ahora: DateTime<Utc>,
) -> Resultado<u64> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    let r = sqlx::query(
        "UPDATE ident_sesion SET revocada_en = ? \
         WHERE usuario_id = ? AND revocada_en IS NULL AND id <> ?",
    )
    .bind(ahora)
    .bind(usuario_id)
    .bind(salvo_sesion.unwrap_or(0))
    .execute(conexion)
    .await?;
    Ok(r.rows_affected())
}

// ---------------------------------------------------------------------------------------------
// Gestión de usuarios y roles
// ---------------------------------------------------------------------------------------------

/// Como [`usuario_por_id`], pero bloquea la fila hasta el final de la transacción.
pub async fn usuario_por_id_bloqueando(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaUsuario>> {
    Ok(sqlx::query_as::<_, FilaUsuario>(
        "SELECT id, login, tipo, nombre_visible, clave_hash, debe_cambiar_clave, \
         estado, intentos_fallidos, bloqueado_hasta \
         FROM ident_usuario WHERE id = ? FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?)
}

/// Cambia el estado de una cuenta (`activo` o `baja`) y limpia el bloqueo por intentos.
pub async fn cambiar_estado_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    estado: &str,
    actualizado_por: u64,
) -> Resultado<()> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    sqlx::query(
        "UPDATE ident_usuario SET estado = ?, intentos_fallidos = 0, bloqueado_hasta = NULL, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(actualizado_por)
    .bind(usuario_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Indica si otro usuario distinto de `salvo_usuario` tiene ya ese login.
pub async fn existe_login_de_otro(
    conexion: &mut MySqlConnection,
    login: &str,
    salvo_usuario: u64,
) -> Resultado<bool> {
    let fila: Option<(u64,)> =
        sqlx::query_as("SELECT id FROM ident_usuario WHERE login = ? AND id <> ?")
            .bind(login)
            .bind(salvo_usuario)
            .fetch_optional(conexion)
            .await?;
    Ok(fila.is_some())
}

/// Cambia el correo y el nombre visible de un usuario.
pub async fn modificar_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    login: &str,
    nombre_visible: &str,
    actualizado_por: u64,
) -> Resultado<()> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    sqlx::query(
        "UPDATE ident_usuario SET login = ?, nombre_visible = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(login)
    .bind(nombre_visible)
    .bind(actualizado_por)
    .bind(usuario_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Borra definitivamente a un usuario, con sus roles y sus sesiones (PI-98).
///
/// Devuelve `false`, sin borrar nada, si otros registros lo citan (roles o permisos que concedió,
/// jefatura de un departamento, datos de otros módulos): esos registros no se pueden perder
/// (RNF-08).
pub async fn eliminar_usuario(conexion: &mut MySqlConnection, usuario_id: u64) -> Resultado<bool> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    let borrado = sqlx::query("DELETE FROM ident_usuario WHERE id = ?")
        .bind(usuario_id)
        .execute(conexion)
        .await;
    match borrado {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Cuenta los usuarios activos con el rol vigente, sin contar a `salvo_usuario`. Bloquea las
/// asignaciones leídas para que dos operaciones simultáneas no dejen el rol sin titulares.
pub async fn contar_activos_con_rol(
    conexion: &mut MySqlConnection,
    rol: &str,
    salvo_usuario: u64,
) -> Resultado<u64> {
    let filas: Vec<(u64,)> = sqlx::query_as(
        "SELECT DISTINCT u.id FROM ident_usuario u \
         JOIN ident_usuario_rol ur ON ur.usuario_id = u.id \
         JOIN ident_rol r ON r.id = ur.rol_id \
         WHERE r.codigo = ? AND u.estado = 'activo' AND u.id <> ? \
           AND ur.desde <= UTC_DATE() AND (ur.hasta IS NULL OR ur.hasta >= UTC_DATE()) \
         FOR UPDATE",
    )
    .bind(rol)
    .bind(salvo_usuario)
    .fetch_all(conexion)
    .await?;
    Ok(filas.len() as u64)
}

/// Filtros del listado de usuarios.
#[derive(Debug, Clone, Default)]
pub struct FiltroListado<'a> {
    pub orden: Orden,
    /// `None`: sin límite por departamento. `Some`: solo usuarios con un rol vigente en alguno.
    pub departamentos: Option<&'a [String]>,
    pub estado: Option<&'a str>,
    /// Código de rol que el usuario debe tener vigente.
    pub rol: Option<&'a str>,
    /// Texto que debe aparecer en el nombre o en el correo.
    pub buscar: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

/// Fila del listado de usuarios. Nunca incluye la contraseña.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaResumenUsuario {
    pub id: u64,
    pub login: String,
    pub tipo: String,
    pub nombre_visible: String,
    pub estado: String,
    pub ultimo_acceso: Option<DateTime<Utc>>,
}

fn condiciones_listado(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroListado<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(estado) = filtro.estado {
        consulta.push(" AND u.estado = ").push_bind(estado);
    }
    if let Some(rol) = filtro.rol {
        consulta
            .push(
                " AND EXISTS (SELECT 1 FROM ident_usuario_rol ur \
                 JOIN ident_rol r ON r.id = ur.rol_id \
                 WHERE ur.usuario_id = u.id AND ur.desde <= UTC_DATE() \
                   AND (ur.hasta IS NULL OR ur.hasta >= UTC_DATE()) AND r.codigo = ",
            )
            .push_bind(rol)
            .push(")");
    }
    if let Some(texto) = filtro.buscar {
        // Los comodines del usuario se buscan como texto literal.
        let patron = format!(
            "%{}%",
            texto
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        consulta
            .push(" AND (u.nombre_visible LIKE ")
            .push_bind(patron.clone())
            .push(" OR u.login LIKE ")
            .push_bind(patron)
            .push(")");
    }
    if let Some(departamentos) = filtro.departamentos {
        consulta.push(
            " AND EXISTS (SELECT 1 FROM ident_usuario_rol ur \
             JOIN ident_departamento d ON d.id = ur.departamento_id \
             WHERE ur.usuario_id = u.id AND ur.desde <= UTC_DATE() \
               AND (ur.hasta IS NULL OR ur.hasta >= UTC_DATE()) AND d.codigo IN (",
        );
        let mut lista = consulta.separated(", ");
        for d in departamentos {
            lista.push_bind(d.as_str());
        }
        consulta.push("))");
    }
}

/// Página del listado de usuarios, ordenada por nombre, y el total que cumple el filtro.
pub async fn listar_usuarios(
    conexion: &mut MySqlConnection,
    filtro: &FiltroListado<'_>,
) -> Resultado<(Vec<FilaResumenUsuario>, u64)> {
    // Una lista vacía de departamentos no puede devolver nada (y `IN ()` no es SQL válido).
    if filtro.departamentos.is_some_and(<[String]>::is_empty) {
        return Ok((Vec::new(), 0));
    }
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM ident_usuario u");
    condiciones_listado(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(
        "SELECT u.id, u.login, CAST(u.tipo AS CHAR) AS tipo, u.nombre_visible, \
         CAST(u.estado AS CHAR) AS estado, u.ultimo_acceso FROM ident_usuario u",
    );
    condiciones_listado(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("u.nombre_visible, u.id"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaResumenUsuario>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Asignación de un rol a un usuario (`ident_usuario_rol`), con los códigos ya resueltos.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaAsignacion {
    pub id: u64,
    pub usuario_id: u64,
    pub rol: String,
    pub departamento: Option<String>,
    pub departamento_id: Option<u64>,
    pub desde: NaiveDate,
    pub hasta: Option<NaiveDate>,
}

const SELECT_ASIGNACION: &str = "SELECT ur.id, ur.usuario_id, r.codigo AS rol, \
     d.codigo AS departamento, ur.departamento_id, ur.desde, ur.hasta \
     FROM ident_usuario_rol ur \
     JOIN ident_rol r ON r.id = ur.rol_id \
     LEFT JOIN ident_departamento d ON d.id = ur.departamento_id";

/// Asignaciones no caducadas de varios usuarios, para pintarlas en el listado.
pub async fn asignaciones_de_usuarios(
    conexion: &mut MySqlConnection,
    usuarios: &[u64],
) -> Resultado<Vec<FilaAsignacion>> {
    if usuarios.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_ASIGNACION);
    consulta.push(" WHERE (ur.hasta IS NULL OR ur.hasta >= UTC_DATE()) AND ur.usuario_id IN (");
    let mut lista = consulta.separated(", ");
    for id in usuarios {
        lista.push_bind(*id);
    }
    consulta.push(") ORDER BY ur.usuario_id, ur.id");
    Ok(consulta
        .build_query_as::<FilaAsignacion>()
        .fetch_all(conexion)
        .await?)
}

/// Una asignación por su identificador, bloqueada hasta el final de la transacción.
pub async fn asignacion_por_id_bloqueando(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaAsignacion>> {
    let sql = format!("{SELECT_ASIGNACION} WHERE ur.id = ? FOR UPDATE");
    Ok(
        sqlx::query_as::<_, FilaAsignacion>(sqlx::AssertSqlSafe(sql))
            .bind(id)
            .fetch_optional(conexion)
            .await?,
    )
}

/// Indica si el usuario ya tiene ese rol en ese departamento sin caducar.
pub async fn existe_asignacion_vigente(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    rol_id: u64,
    departamento_id: Option<u64>,
) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT id FROM ident_usuario_rol \
         WHERE usuario_id = ? AND rol_id = ? AND departamento_id <=> ? \
           AND (hasta IS NULL OR hasta >= UTC_DATE()) LIMIT 1",
    )
    .bind(usuario_id)
    .bind(rol_id)
    .bind(departamento_id)
    .fetch_optional(conexion)
    .await?;
    Ok(fila.is_some())
}

/// Termina una asignación con efecto inmediato: si empezó antes de hoy queda cerrada con fecha de
/// ayer; si empezó hoy se borra la fila (el historial queda en la auditoría).
pub async fn terminar_asignacion(
    conexion: &mut MySqlConnection,
    id: u64,
    actualizado_por: u64,
) -> Resultado<()> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    let cerradas = sqlx::query(
        "UPDATE ident_usuario_rol SET hasta = UTC_DATE() - INTERVAL 1 DAY, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ? AND desde < UTC_DATE()",
    )
    .bind(actualizado_por)
    .bind(id)
    .execute(&mut *conexion)
    .await?
    .rows_affected();
    if cerradas == 0 {
        sqlx::query("DELETE FROM ident_usuario_rol WHERE id = ?")
            .bind(id)
            .execute(conexion)
            .await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Roles, catálogo de permisos y concesiones
// ---------------------------------------------------------------------------------------------

/// Fila de `ident_rol`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaRol {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub es_sistema: bool,
    pub estado: String,
}

const SELECT_ROL: &str =
    "SELECT id, codigo, nombre, descripcion, es_sistema, estado FROM ident_rol";

/// Todos los roles, de alta y de baja, por código.
pub async fn roles(conexion: &mut MySqlConnection) -> Resultado<Vec<FilaRol>> {
    Ok(
        sqlx::query_as::<_, FilaRol>(sqlx::AssertSqlSafe(format!("{SELECT_ROL} ORDER BY codigo")))
            .fetch_all(conexion)
            .await?,
    )
}

/// Un rol por su código, bloqueado hasta el final de la transacción.
pub async fn rol_por_codigo_bloqueando(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<FilaRol>> {
    Ok(sqlx::query_as::<_, FilaRol>(sqlx::AssertSqlSafe(format!(
        "{SELECT_ROL} WHERE codigo = ? FOR UPDATE"
    )))
    .bind(codigo)
    .fetch_optional(conexion)
    .await?)
}

/// Crea un rol que no es de sistema. Devuelve su identificador.
pub async fn crear_rol(
    conexion: &mut MySqlConnection,
    codigo: &str,
    nombre: &str,
    descripcion: Option<&str>,
    creado_por: u64,
) -> Resultado<u64> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    let r = sqlx::query(
        "INSERT INTO ident_rol (codigo, nombre, descripcion, es_sistema, creado_por) \
         VALUES (?, ?, ?, FALSE, ?)",
    )
    .bind(codigo)
    .bind(nombre)
    .bind(descripcion)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Cambia el nombre y la descripción de un rol.
pub async fn modificar_rol(
    conexion: &mut MySqlConnection,
    rol_id: u64,
    nombre: &str,
    descripcion: Option<&str>,
    actualizado_por: u64,
) -> Resultado<()> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    sqlx::query(
        "UPDATE ident_rol SET nombre = ?, descripcion = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(nombre)
    .bind(descripcion)
    .bind(actualizado_por)
    .bind(rol_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Da de baja (`alta = false`) o reactiva un rol. La baja guarda la fecha; el alta la borra.
pub async fn cambiar_estado_rol(
    conexion: &mut MySqlConnection,
    rol_id: u64,
    alta: bool,
    actualizado_por: u64,
) -> Resultado<()> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    let sql = if alta {
        "UPDATE ident_rol SET estado = 'alta', fecha_baja = NULL, motivo_baja = NULL, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    } else {
        "UPDATE ident_rol SET estado = 'baja', fecha_baja = UTC_DATE(), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    };
    sqlx::query(sql)
        .bind(actualizado_por)
        .bind(rol_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Usuarios con el rol asignado y sin caducar (vigente hoy o con inicio futuro). Bloquea las
/// asignaciones leídas para que no se asigne el rol mientras se da de baja.
pub async fn contar_titulares_de_rol(
    conexion: &mut MySqlConnection,
    rol_id: u64,
) -> Resultado<u64> {
    let filas: Vec<(u64,)> = sqlx::query_as(
        "SELECT DISTINCT usuario_id FROM ident_usuario_rol \
         WHERE rol_id = ? AND (hasta IS NULL OR hasta >= UTC_DATE()) FOR UPDATE",
    )
    .bind(rol_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas.len() as u64)
}

/// Fila de `ident_departamento`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaDepartamento {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub estado: String,
}

/// Todos los departamentos, por código.
pub async fn departamentos(conexion: &mut MySqlConnection) -> Resultado<Vec<FilaDepartamento>> {
    Ok(sqlx::query_as::<_, FilaDepartamento>(
        "SELECT id, codigo, nombre, estado FROM ident_departamento ORDER BY codigo",
    )
    .fetch_all(conexion)
    .await?)
}

/// Fila de `ident_permiso`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPermiso {
    pub id: u64,
    pub codigo: String,
    pub modulo: String,
    pub descripcion: Option<String>,
    pub sensible: bool,
}

/// Catálogo de permisos, por código; opcionalmente solo los de un módulo.
pub async fn permisos(
    conexion: &mut MySqlConnection,
    modulo: Option<&str>,
) -> Resultado<Vec<FilaPermiso>> {
    Ok(sqlx::query_as::<_, FilaPermiso>(
        "SELECT id, codigo, modulo, descripcion, sensible FROM ident_permiso \
         WHERE (? IS NULL OR modulo = ?) ORDER BY codigo",
    )
    .bind(modulo)
    .bind(modulo)
    .fetch_all(conexion)
    .await?)
}

/// Un permiso del catálogo por su código.
pub async fn permiso_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<FilaPermiso>> {
    Ok(sqlx::query_as::<_, FilaPermiso>(
        "SELECT id, codigo, modulo, descripcion, sensible FROM ident_permiso WHERE codigo = ?",
    )
    .bind(codigo)
    .fetch_optional(conexion)
    .await?)
}

/// Identificador de un departamento de alta, dado su código.
pub async fn departamento_de_alta(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<u64>> {
    let fila: Option<(u64,)> =
        sqlx::query_as("SELECT id FROM ident_departamento WHERE codigo = ? AND estado = 'alta'")
            .bind(codigo)
            .fetch_optional(conexion)
            .await?;
    Ok(fila.map(|(id,)| id))
}

/// Concesión de un permiso a un rol, con los códigos ya resueltos.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaConcesion {
    pub id: u64,
    pub rol_id: u64,
    pub permiso: String,
    pub sensible: bool,
    pub departamento: Option<String>,
    pub ambito: String,
}

const SELECT_CONCESION: &str = "SELECT rp.id, rp.rol_id, p.codigo AS permiso, p.sensible, \
     d.codigo AS departamento, rp.ambito \
     FROM ident_rol_permiso rp \
     JOIN ident_permiso p ON p.id = rp.permiso_id \
     LEFT JOIN ident_departamento d ON d.id = rp.departamento_id";

/// Concesiones de un rol, por permiso y departamento.
pub async fn concesiones_de_rol(
    conexion: &mut MySqlConnection,
    rol_id: u64,
) -> Resultado<Vec<FilaConcesion>> {
    Ok(
        sqlx::query_as::<_, FilaConcesion>(sqlx::AssertSqlSafe(format!(
            "{SELECT_CONCESION} WHERE rp.rol_id = ? ORDER BY p.codigo, d.codigo, rp.id"
        )))
        .bind(rol_id)
        .fetch_all(conexion)
        .await?,
    )
}

/// Una concesión por su identificador, bloqueada hasta el final de la transacción.
pub async fn concesion_por_id_bloqueando(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaConcesion>> {
    Ok(
        sqlx::query_as::<_, FilaConcesion>(sqlx::AssertSqlSafe(format!(
            "{SELECT_CONCESION} WHERE rp.id = ? FOR UPDATE"
        )))
        .bind(id)
        .fetch_optional(conexion)
        .await?,
    )
}

/// Indica si el rol ya tiene el permiso para ese departamento (o para cualquiera, si es `None`).
pub async fn existe_concesion(
    conexion: &mut MySqlConnection,
    rol_id: u64,
    permiso_id: u64,
    departamento_id: Option<u64>,
) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT id FROM ident_rol_permiso \
         WHERE rol_id = ? AND permiso_id = ? AND departamento_clave = COALESCE(?, 0)",
    )
    .bind(rol_id)
    .bind(permiso_id)
    .bind(departamento_id)
    .fetch_optional(conexion)
    .await?;
    Ok(fila.is_some())
}

/// Concede un permiso a un rol. Devuelve el identificador de la concesión.
pub async fn crear_concesion(
    conexion: &mut MySqlConnection,
    rol_id: u64,
    permiso_id: u64,
    departamento_id: Option<u64>,
    ambito: Ambito,
    concedido_por: u64,
) -> Resultado<u64> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    let r = sqlx::query(
        "INSERT INTO ident_rol_permiso \
         (rol_id, permiso_id, departamento_id, ambito, concedido_por, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(rol_id)
    .bind(permiso_id)
    .bind(departamento_id)
    .bind(ambito.como_texto())
    .bind(concedido_por)
    .bind(concedido_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Retira una concesión.
pub async fn borrar_concesion(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    // Cambia quién puede qué: se olvida lo recordado (P-21).
    crate::cache::invalidar();
    sqlx::query("DELETE FROM ident_rol_permiso WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Apoyo a la consulta de auditoría
// ---------------------------------------------------------------------------------------------

/// Departamento del usuario si tiene roles vigentes en uno solo; `None` si no tiene o son varios.
/// Sirve para anotar en la auditoría a qué departamento afecta un cambio sobre ese usuario.
pub async fn departamento_unico_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<u64>> {
    let filas: Vec<(u64,)> = sqlx::query_as(
        "SELECT DISTINCT departamento_id FROM ident_usuario_rol \
         WHERE usuario_id = ? AND departamento_id IS NOT NULL \
           AND desde <= UTC_DATE() AND (hasta IS NULL OR hasta >= UTC_DATE()) LIMIT 2",
    )
    .bind(usuario_id)
    .fetch_all(conexion)
    .await?;
    Ok(match filas.as_slice() {
        [(unico,)] => Some(*unico),
        _ => None,
    })
}

/// Usuarios con algún rol vigente hoy en alguno de esos departamentos.
pub async fn usuarios_con_rol_en(
    conexion: &mut MySqlConnection,
    departamentos: &[u64],
) -> Resultado<Vec<u64>> {
    if departamentos.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT DISTINCT usuario_id FROM ident_usuario_rol \
         WHERE desde <= UTC_DATE() AND (hasta IS NULL OR hasta >= UTC_DATE()) \
           AND departamento_id IN (",
    );
    let mut lista = consulta.separated(", ");
    for id in departamentos {
        lista.push_bind(*id);
    }
    consulta.push(") ORDER BY usuario_id");
    let filas: Vec<(u64,)> = consulta.build_query_as().fetch_all(conexion).await?;
    Ok(filas.into_iter().map(|(id,)| id).collect())
}

/// Correo y nombre de varios usuarios: (id, login, nombre visible).
pub async fn nombres_de_usuarios(
    conexion: &mut MySqlConnection,
    usuarios: &[u64],
) -> Resultado<Vec<(u64, String, String)>> {
    if usuarios.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta =
        QueryBuilder::new("SELECT id, login, nombre_visible FROM ident_usuario WHERE id IN (");
    let mut lista = consulta.separated(", ");
    for id in usuarios {
        lista.push_bind(*id);
    }
    consulta.push(")");
    Ok(consulta.build_query_as().fetch_all(conexion).await?)
}

// ---------------------------------------------------------------------------------------------
// Trabajadores, para otros módulos
// ---------------------------------------------------------------------------------------------

/// Cuenta interna que no está de baja: (id, login, nombre visible).
pub async fn trabajador_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<(u64, String, String)>> {
    Ok(sqlx::query_as(
        "SELECT id, login, nombre_visible FROM ident_usuario \
         WHERE id = ? AND tipo = 'interno' AND estado <> 'baja'",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?)
}

/// Cuenta interna que no está de baja, por su login: (id, login, nombre visible).
pub async fn trabajador_por_login(
    conexion: &mut MySqlConnection,
    login: &str,
) -> Resultado<Option<(u64, String, String)>> {
    Ok(sqlx::query_as(
        "SELECT id, login, nombre_visible FROM ident_usuario \
         WHERE login = ? AND tipo = 'interno' AND estado <> 'baja'",
    )
    .bind(login)
    .fetch_optional(conexion)
    .await?)
}

/// Cuenta de comercio colaborador que no está de baja: (id, login, nombre visible).
pub async fn comercio_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<(u64, String, String)>> {
    Ok(sqlx::query_as(
        "SELECT id, login, nombre_visible FROM ident_usuario \
         WHERE id = ? AND tipo = 'comercio' AND estado <> 'baja'",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?)
}

/// Cuentas internas que no están de baja y cuyo nombre o login contiene el texto, por nombre.
pub async fn buscar_trabajadores(
    conexion: &mut MySqlConnection,
    texto: Option<&str>,
    limite: u32,
) -> Resultado<Vec<(u64, String, String)>> {
    let mut consulta = QueryBuilder::new(
        "SELECT id, login, nombre_visible FROM ident_usuario \
         WHERE tipo = 'interno' AND estado <> 'baja'",
    );
    if let Some(texto) = texto {
        // Los comodines del usuario se buscan como texto literal.
        let patron = format!(
            "%{}%",
            texto
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        consulta
            .push(" AND (nombre_visible LIKE ")
            .push_bind(patron.clone())
            .push(" OR login LIKE ")
            .push_bind(patron)
            .push(")");
    }
    consulta
        .push(" ORDER BY nombre_visible, id LIMIT ")
        .push_bind(limite);
    Ok(consulta.build_query_as().fetch_all(conexion).await?)
}

// ---------------------------------------------------------------------------------------------
// Destinatarios de avisos, para otros módulos (notif)
// ---------------------------------------------------------------------------------------------

/// Roles vigentes hoy de todas las cuentas activas: (usuario, rol, departamento).
pub async fn roles_vigentes_de_activos(
    conexion: &mut MySqlConnection,
) -> Resultado<Vec<(u64, String, Option<String>)>> {
    Ok(sqlx::query_as(
        "SELECT ur.usuario_id, r.codigo, d.codigo \
         FROM ident_usuario_rol ur \
         JOIN ident_usuario u ON u.id = ur.usuario_id AND u.estado = 'activo' \
         JOIN ident_rol r ON r.id = ur.rol_id AND r.estado = 'alta' \
         LEFT JOIN ident_departamento d ON d.id = ur.departamento_id \
         WHERE ur.desde <= UTC_DATE() AND (ur.hasta IS NULL OR ur.hasta >= UTC_DATE()) \
         ORDER BY ur.usuario_id",
    )
    .fetch_all(conexion)
    .await?)
}

/// Correo y nombre de una cuenta activa de fuera (cliente o comercio), por su identificador.
/// Las cuentas internas no cuentan: su nombre de acceso es el correo corporativo.
pub async fn contacto_externo(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<(String, String)>> {
    Ok(sqlx::query_as(
        "SELECT login, nombre_visible FROM ident_usuario \
         WHERE id = ? AND estado = 'activo' AND tipo IN ('cliente', 'comercio')",
    )
    .bind(id)
    .fetch_optional(conexion)
    .await?)
}

/// Indica si existe una cuenta activa con ese identificador.
pub async fn usuario_activo(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    let fila: Option<(u64,)> =
        sqlx::query_as("SELECT id FROM ident_usuario WHERE id = ? AND estado = 'activo'")
            .bind(id)
            .fetch_optional(conexion)
            .await?;
    Ok(fila.is_some())
}
