//! Acceso a datos de «Notificaciones».
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `notif_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública.
//! - Nada se borra (RNF-08): un aviso leído o confirmado se queda con su fecha.

use chrono::{DateTime, Utc};
use nucleo::Resultado;
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

use crate::dominio::{AdjuntoValido, AvisoValido, Canal};

pub(crate) const ORDEN_AVISOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "creado_en",
        columna: "creado_en",
    },
    CampoOrden {
        nombre: "prioridad",
        columna: "prioridad",
    },
    CampoOrden {
        nombre: "titulo",
        columna: "titulo",
    },
    CampoOrden {
        nombre: "leido_en",
        columna: "leido_en",
    },
];

/// Columnas de un aviso, en el orden de [`FilaAviso`].
const COLUMNAS: &str = "id, usuario_id, destino_externo, CAST(canal AS CHAR) AS canal, evento, \
     CAST(prioridad AS CHAR) AS prioridad, titulo, cuerpo, entidad, entidad_id, \
     requiere_confirmacion, enviada_en, leida_en, confirmada_en, creado_en";

/// Aviso guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaAviso {
    pub id: u64,
    pub usuario_id: Option<u64>,
    pub destino_externo: Option<String>,
    pub canal: String,
    pub evento: String,
    pub prioridad: String,
    pub titulo: String,
    pub cuerpo: Option<String>,
    pub entidad: Option<String>,
    pub entidad_id: Option<u64>,
    pub requiere_confirmacion: bool,
    pub enviada_en: Option<DateTime<Utc>>,
    pub leida_en: Option<DateTime<Utc>>,
    pub confirmada_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
}

/// Destinatario de una fila nueva: usuario con cuenta o dirección externa.
pub enum Para<'a> {
    Usuario(u64),
    Externo(&'a str),
}

/// Guarda el mismo aviso para varios destinatarios. Se da por entregado al guardarlo: en la
/// aplicación queda en el buzón de avisos y el correo es simulado (PI-86). Devuelve los
/// identificadores, en el orden de `destinos`.
pub async fn insertar(
    conexion: &mut MySqlConnection,
    destinos: &[Para<'_>],
    canal: Canal,
    aviso: &AvisoValido,
) -> Resultado<Vec<u64>> {
    let mut ids = Vec::with_capacity(destinos.len());
    // Una sentencia por destinatario: así cada fila tiene su identificador seguro, sea cual sea
    // el modo de autoincremento del servidor. Los avisos de grupo son de pocas personas.
    for destino in destinos {
        let (usuario, externo) = match destino {
            Para::Usuario(id) => (Some(*id), None),
            Para::Externo(correo) => (None, Some(*correo)),
        };
        let r = sqlx::query(
            "INSERT INTO notif_notificacion (usuario_id, destino_externo, canal, evento, \
             prioridad, titulo, cuerpo, entidad, entidad_id, requiere_confirmacion, enviada_en, \
             creado_por) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
        )
        .bind(usuario)
        .bind(externo)
        .bind(canal.como_texto())
        .bind(&aviso.evento)
        .bind(aviso.prioridad.como_texto())
        .bind(&aviso.titulo)
        .bind(aviso.cuerpo.as_deref())
        .bind(aviso.entidad.as_ref().map(|e| e.0.as_str()))
        .bind(aviso.entidad.as_ref().map(|e| e.1))
        .bind(aviso.requiere_confirmacion)
        .bind(aviso.creado_por)
        .execute(&mut *conexion)
        .await?;
        ids.push(r.last_insert_id());
    }
    Ok(ids)
}

/// Deja un aviso en la cola de correo real ([`crate::correo`]).
pub async fn encolar_correo(
    conexion: &mut MySqlConnection,
    notificacion_id: u64,
    destino: &str,
    adjunto: Option<&AdjuntoValido>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO notif_correo (notificacion_id, destino, adjunto_nombre, adjunto_tipo, \
         adjunto) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(notificacion_id)
    .bind(destino)
    .bind(adjunto.map(|a| a.nombre.as_str()))
    .bind(adjunto.map(|a| a.tipo.as_str()))
    .bind(adjunto.map(|a| a.datos.as_slice()))
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Un correo de la cola con el aviso que lleva.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaCorreo {
    pub id: u64,
    pub notificacion_id: u64,
    pub destino: String,
    pub adjunto_nombre: Option<String>,
    pub adjunto_tipo: Option<String>,
    pub adjunto: Option<Vec<u8>>,
    pub intentos: i16,
    pub titulo: String,
    pub cuerpo: Option<String>,
    pub creado_en: DateTime<Utc>,
}

/// El siguiente correo pendiente al que le toca intentarlo, bloqueado hasta el final de la
/// transacción para que dos servidores no lo envíen a la vez.
pub async fn siguiente_correo(
    conexion: &mut MySqlConnection,
    ahora: DateTime<Utc>,
) -> Resultado<Option<FilaCorreo>> {
    Ok(sqlx::query_as(
        "SELECT c.id, c.notificacion_id, c.destino, c.adjunto_nombre, c.adjunto_tipo, \
         c.adjunto, c.intentos, n.titulo, n.cuerpo, c.creado_en \
         FROM notif_correo c JOIN notif_notificacion n ON n.id = c.notificacion_id \
         WHERE c.estado = 'pendiente' AND c.proximo_intento <= ? \
         ORDER BY c.proximo_intento, c.id LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .bind(ahora)
    .fetch_optional(conexion)
    .await?)
}

/// Apunta que el servidor SMTP ha aceptado el correo.
pub async fn correo_enviado(
    conexion: &mut MySqlConnection,
    id: u64,
    momento: DateTime<Utc>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE notif_correo SET estado = 'enviado', intentos = intentos + 1, \
         enviado_en = ?, ultimo_error = NULL, actualizado_en = ? WHERE id = ?",
    )
    .bind(momento)
    .bind(momento)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Apunta un intento fallido: se vuelve a intentar en `proximo` o, si es `definitivo`, se da por
/// fallido (queda guardado con su error, RNF-08).
pub async fn correo_fallido(
    conexion: &mut MySqlConnection,
    id: u64,
    error: &str,
    definitivo: bool,
    proximo: DateTime<Utc>,
    momento: DateTime<Utc>,
) -> Resultado<()> {
    let error: String = error.chars().take(500).collect();
    sqlx::query(
        "UPDATE notif_correo SET estado = ?, intentos = intentos + 1, ultimo_error = ?, \
         proximo_intento = ?, actualizado_en = ? WHERE id = ?",
    )
    .bind(if definitivo { "error" } else { "pendiente" })
    .bind(error)
    .bind(proximo)
    .bind(momento)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Estado del envío por correo de un aviso: `pendiente`, `enviado` o `error`.
pub async fn estado_correo(
    conexion: &mut MySqlConnection,
    notificacion_id: u64,
) -> Resultado<Option<String>> {
    let fila: Option<(String,)> =
        sqlx::query_as("SELECT CAST(estado AS CHAR) FROM notif_correo WHERE notificacion_id = ?")
            .bind(notificacion_id)
            .fetch_optional(conexion)
            .await?;
    Ok(fila.map(|f| f.0))
}

/// Filtros de los avisos de un usuario.
#[derive(Debug, Clone, Default)]
pub struct FiltroAvisos<'a> {
    pub orden: Orden,
    pub solo_no_leidos: bool,
    pub solo_sin_confirmar: bool,
    pub prioridad: Option<&'a str>,
    /// Eventos que empiezan por este texto (`envios.` para todos los de envíos).
    pub evento: Option<&'a str>,
}

fn filtrar(consulta: &mut QueryBuilder<sqlx::MySql>, usuario_id: u64, f: &FiltroAvisos<'_>) {
    consulta.push(" WHERE usuario_id = ");
    consulta.push_bind(usuario_id);
    if f.solo_no_leidos {
        consulta.push(" AND leida_en IS NULL");
    }
    if f.solo_sin_confirmar {
        consulta.push(" AND requiere_confirmacion = TRUE AND confirmada_en IS NULL");
    }
    if let Some(p) = f.prioridad {
        consulta.push(" AND prioridad = ");
        consulta.push_bind(p);
    }
    if let Some(e) = f.evento {
        let patron = format!(
            "{}%",
            e.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        consulta.push(" AND evento LIKE ");
        consulta.push_bind(patron);
    }
}

/// Avisos de un usuario, del más reciente al más antiguo, y cuántos cumplen el filtro.
pub async fn avisos_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    filtro: &FiltroAvisos<'_>,
    pagina: u32,
    tam: u32,
) -> Resultado<(Vec<FilaAviso>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM notif_notificacion");
    filtrar(&mut cuenta, usuario_id, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(format!("SELECT {COLUMNAS} FROM notif_notificacion"));
    filtrar(&mut consulta, usuario_id, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("creado_en DESC, id DESC"))
        .push(" LIMIT ");
    consulta.push_bind(tam);
    consulta.push(" OFFSET ");
    consulta.push_bind(u64::from(pagina - 1) * u64::from(tam));
    let filas = consulta
        .build_query_as::<FilaAviso>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Avisos de un usuario posteriores a `despues_de`, del más antiguo al más reciente, como mucho
/// `limite`. Es lo que el canal de eventos envía al momento (RNF-12).
pub async fn avisos_posteriores(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
    despues_de: u64,
    limite: u32,
) -> Resultado<Vec<FilaAviso>> {
    Ok(sqlx::query_as::<_, FilaAviso>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNAS} FROM notif_notificacion WHERE usuario_id = ? AND id > ? \
         ORDER BY id LIMIT ?"
    )))
    .bind(usuario_id)
    .bind(despues_de)
    .bind(limite)
    .fetch_all(conexion)
    .await?)
}

/// Un aviso de un usuario. Con `bloquear`, la fila queda bloqueada hasta el final de la
/// transacción. Un aviso de otro usuario no se encuentra.
pub async fn aviso_de_usuario(
    conexion: &mut MySqlConnection,
    id: u64,
    usuario_id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaAviso>> {
    let mut sql =
        format!("SELECT {COLUMNAS} FROM notif_notificacion WHERE id = ? AND usuario_id = ?");
    if bloquear {
        sql.push_str(" FOR UPDATE");
    }
    Ok(sqlx::query_as::<_, FilaAviso>(sqlx::AssertSqlSafe(sql))
        .bind(id)
        .bind(usuario_id)
        .fetch_optional(conexion)
        .await?)
}

/// Marca un aviso como leído, si no lo estaba.
pub async fn marcar_leido(conexion: &mut MySqlConnection, id: u64, por: u64) -> Resultado<()> {
    sqlx::query(
        "UPDATE notif_notificacion SET leida_en = UTC_TIMESTAMP(3), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ? AND leida_en IS NULL",
    )
    .bind(por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Marca como leídos todos los avisos sin leer de un usuario, salvo los que esperan
/// confirmación (esos solo se dan por leídos al confirmarlos). Devuelve cuántos.
pub async fn marcar_todos_leidos(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "UPDATE notif_notificacion SET leida_en = UTC_TIMESTAMP(3), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE usuario_id = ? AND leida_en IS NULL \
           AND NOT (requiere_confirmacion = TRUE AND confirmada_en IS NULL)",
    )
    .bind(usuario_id)
    .bind(usuario_id)
    .execute(conexion)
    .await?;
    Ok(r.rows_affected())
}

/// Confirma un aviso y lo da por leído.
pub async fn confirmar(conexion: &mut MySqlConnection, id: u64, por: u64) -> Resultado<()> {
    sqlx::query(
        "UPDATE notif_notificacion SET confirmada_en = UTC_TIMESTAMP(3), \
         leida_en = COALESCE(leida_en, UTC_TIMESTAMP(3)), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ? AND confirmada_en IS NULL",
    )
    .bind(por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Recuento de los avisos de un usuario.
#[derive(Debug, Clone, Default, sqlx::FromRow)]
pub struct FilaResumen {
    pub no_leidos: i64,
    pub criticos_no_leidos: i64,
    pub sin_confirmar: i64,
    pub ultimo_id: Option<u64>,
}

/// Sin leer, críticos sin leer, pendientes de confirmar y el aviso más reciente de un usuario.
pub async fn resumen(conexion: &mut MySqlConnection, usuario_id: u64) -> Resultado<FilaResumen> {
    Ok(sqlx::query_as::<_, FilaResumen>(
        "SELECT \
           CAST(COALESCE(SUM(leida_en IS NULL), 0) AS SIGNED) AS no_leidos, \
           CAST(COALESCE(SUM(leida_en IS NULL AND prioridad = 'critica'), 0) AS SIGNED) \
             AS criticos_no_leidos, \
           CAST(COALESCE(SUM(requiere_confirmacion = TRUE AND confirmada_en IS NULL), 0) \
             AS SIGNED) AS sin_confirmar, \
           MAX(id) AS ultimo_id \
         FROM notif_notificacion WHERE usuario_id = ?",
    )
    .bind(usuario_id)
    .fetch_one(conexion)
    .await?)
}

/// Avisos de un registro (`entidad`, `entidad_id`), del más antiguo al más reciente.
pub async fn avisos_de_entidad(
    conexion: &mut MySqlConnection,
    entidad: &str,
    entidad_id: u64,
) -> Resultado<Vec<FilaAviso>> {
    Ok(sqlx::query_as::<_, FilaAviso>(sqlx::AssertSqlSafe(format!(
        "SELECT {COLUMNAS} FROM notif_notificacion WHERE entidad = ? AND entidad_id = ? \
         ORDER BY id"
    )))
    .bind(entidad)
    .bind(entidad_id)
    .fetch_all(conexion)
    .await?)
}
