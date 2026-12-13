//! Acceso a datos de identidad.
//!
//! Solo este fichero contiene SQL del módulo. Las tablas llevan el prefijo `ident_` y solo este
//! módulo escribe en ellas. Las consultas van siempre con parámetros. Todas las funciones reciben
//! la conexión del llamante para poder ejecutarse dentro de su transacción.

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::Resultado;
use sqlx::{MySqlConnection, QueryBuilder};

use crate::permisos::{Ambito, Concesion, RolAsignado};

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

/// Indica si ya existe un usuario con ese login.
pub async fn existe_login(conexion: &mut MySqlConnection, login: &str) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as("SELECT id FROM ident_usuario WHERE login = ?")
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
}

/// Inserta una sesión y devuelve su id.
pub async fn crear_sesion(conexion: &mut MySqlConnection, alta: &AltaSesion<'_>) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO ident_sesion (usuario_id, tipo, token_hash, expira_en, ip, agente) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(alta.usuario_id)
    .bind(alta.tipo.como_texto())
    .bind(alta.token_hash)
    .bind(alta.expira_en)
    .bind(alta.ip)
    // La columna admite 255 caracteres; un agente más largo se recorta.
    .bind(alta.agente.map(|a| a.chars().take(255).collect::<String>()))
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Busca la sesión cuyo token vigente tiene ese hash, bloqueando la fila.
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

/// Sustituye el token de una sesión por otro y recuerda el anterior para detectar su reutilización.
pub async fn rotar_token(
    conexion: &mut MySqlConnection,
    sesion_id: u64,
    hash_nuevo: &str,
    hash_anterior: &str,
    expira_en: DateTime<Utc>,
    ahora: DateTime<Utc>,
) -> Resultado<()> {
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
    /// `None`: sin límite por departamento. `Some`: solo usuarios con un rol vigente en alguno.
    pub departamentos: Option<&'a [String]>,
    pub estado: Option<&'a str>,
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
        .push(" ORDER BY u.nombre_visible, u.id LIMIT ")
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
    pub desde: NaiveDate,
    pub hasta: Option<NaiveDate>,
}

const SELECT_ASIGNACION: &str = "SELECT ur.id, ur.usuario_id, r.codigo AS rol, \
     d.codigo AS departamento, ur.desde, ur.hasta \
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
