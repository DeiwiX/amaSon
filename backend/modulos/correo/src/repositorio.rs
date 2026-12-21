//! Acceso a datos de «Correo corporativo».
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `correo_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública. La única excepción es la
//!   vista `correo_v_colaborador`, que el modelo de datos define en este módulo.

use chrono::{DateTime, Utc};
use nucleo::orden::{CampoOrden, Orden};
use nucleo::{ErrorNucleo, Resultado};
use sqlx::{MySqlConnection, QueryBuilder};

pub(crate) const ORDEN_MENSAJES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "momento",
        columna: "momento",
    },
    CampoOrden {
        nombre: "asunto",
        columna: "asunto",
    },
    CampoOrden {
        nombre: "leido",
        columna: "leido",
    },
    CampoOrden {
        nombre: "destacado",
        columna: "destacado",
    },
];

// ---------------------------------------------------------------------------------------------
// Buzones
// ---------------------------------------------------------------------------------------------

/// Buzón guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaBuzon {
    pub id: u64,
    pub direccion: String,
    pub estado: String,
    /// Titular, si es personal.
    pub usuario_id: Option<u64>,
    /// Departamento, si es de departamento (RF-93).
    pub departamento_id: Option<u64>,
}

const SELECT_BUZON: &str = "SELECT id, direccion, CAST(estado AS CHAR) AS estado, usuario_id, \
     departamento_id FROM correo_buzon";

/// Buzón personal de un usuario, si ya existe.
pub async fn buzon_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<FilaBuzon>> {
    let mut consulta = QueryBuilder::new(SELECT_BUZON);
    consulta
        .push(" WHERE usuario_id = ")
        .push_bind(usuario_id)
        .push(" ORDER BY id LIMIT 1");
    Ok(consulta
        .build_query_as::<FilaBuzon>()
        .fetch_optional(conexion)
        .await?)
}

/// Un buzón por su identificador.
pub async fn buzon_por_id(conexion: &mut MySqlConnection, id: u64) -> Resultado<Option<FilaBuzon>> {
    let mut consulta = QueryBuilder::new(SELECT_BUZON);
    consulta.push(" WHERE id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaBuzon>()
        .fetch_optional(conexion)
        .await?)
}

/// El buzón de departamento con esa dirección, si existe.
pub async fn buzon_de_departamento_por_direccion(
    conexion: &mut MySqlConnection,
    direccion: &str,
) -> Resultado<Option<FilaBuzon>> {
    let mut consulta = QueryBuilder::new(SELECT_BUZON);
    consulta
        .push(" WHERE departamento_id IS NOT NULL AND direccion = ")
        .push_bind(direccion.to_string());
    Ok(consulta
        .build_query_as::<FilaBuzon>()
        .fetch_optional(conexion)
        .await?)
}

/// Buzones de departamento, por dirección. Con `departamentos`, solo los de esos.
pub async fn buzones_de_departamento(
    conexion: &mut MySqlConnection,
    departamentos: Option<&[u64]>,
) -> Resultado<Vec<FilaBuzon>> {
    let mut consulta = QueryBuilder::new(SELECT_BUZON);
    consulta.push(" WHERE departamento_id IS NOT NULL");
    if let Some(ids) = departamentos {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        consulta.push(" AND departamento_id IN (");
        let mut lista = consulta.separated(", ");
        for id in ids {
            lista.push_bind(*id);
        }
        consulta.push(")");
    }
    consulta.push(" ORDER BY direccion");
    Ok(consulta
        .build_query_as::<FilaBuzon>()
        .fetch_all(conexion)
        .await?)
}

/// Buzones de departamento activos cuya dirección contiene el texto.
pub async fn buscar_buzones_de_departamento(
    conexion: &mut MySqlConnection,
    texto: Option<&str>,
    limite: u32,
) -> Resultado<Vec<FilaBuzon>> {
    let mut consulta = QueryBuilder::new(SELECT_BUZON);
    consulta.push(" WHERE departamento_id IS NOT NULL AND estado = 'activo'");
    if let Some(t) = texto {
        let patron = format!(
            "%{}%",
            t.replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        consulta.push(" AND direccion LIKE ").push_bind(patron);
    }
    consulta
        .push(" ORDER BY direccion LIMIT ")
        .push_bind(limite);
    Ok(consulta
        .build_query_as::<FilaBuzon>()
        .fetch_all(conexion)
        .await?)
}

/// Crea un buzón de departamento. Devuelve `None` si la dirección ya está en uso.
pub async fn crear_buzon_de_departamento(
    conexion: &mut MySqlConnection,
    direccion: &str,
    departamento_id: u64,
    creado_por: u64,
) -> Resultado<Option<u64>> {
    let r = sqlx::query(
        "INSERT INTO correo_buzon (direccion, departamento_id, creado_por) VALUES (?, ?, ?)",
    )
    .bind(direccion)
    .bind(departamento_id)
    .bind(creado_por)
    .execute(conexion)
    .await;
    match r {
        Ok(r) => Ok(Some(r.last_insert_id())),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Cambia el estado de un buzón (`activo`, `suspendido` o `baja`).
pub async fn cambiar_estado_de_buzon(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    estado: &str,
    por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE correo_buzon SET estado = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(por)
    .bind(buzon_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Borra un buzón que no tiene ningún correo (sus reglas se van con él). `false` si tiene
/// correo o si algo más lo usa.
pub async fn borrar_buzon_vacio(conexion: &mut MySqlConnection, buzon_id: u64) -> Resultado<bool> {
    let r = sqlx::query(
        "DELETE FROM correo_buzon WHERE id = ? \
         AND NOT EXISTS (SELECT 1 FROM correo_mensaje m WHERE m.buzon_id = ?)",
    )
    .bind(buzon_id)
    .bind(buzon_id)
    .execute(conexion)
    .await;
    match r {
        Ok(r) => Ok(r.rows_affected() == 1),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Crea el buzón personal de un usuario. Devuelve `None` si la dirección ya está en uso.
pub async fn crear_buzon(
    conexion: &mut MySqlConnection,
    direccion: &str,
    usuario_id: u64,
    creado_por: u64,
) -> Resultado<Option<u64>> {
    let r = sqlx::query(
        "INSERT INTO correo_buzon (direccion, usuario_id, creado_por) VALUES (?, ?, ?)",
    )
    .bind(direccion)
    .bind(usuario_id)
    .bind(creado_por)
    .execute(conexion)
    .await;
    match r {
        Ok(r) => Ok(Some(r.last_insert_id())),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Cambia la dirección de un buzón. Devuelve `false` si la dirección ya está en uso.
pub async fn cambiar_direccion_de_buzon(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    direccion: &str,
    por: u64,
) -> Resultado<bool> {
    let r = sqlx::query(
        "UPDATE correo_buzon SET direccion = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(direccion)
    .bind(por)
    .bind(buzon_id)
    .execute(conexion)
    .await;
    match r {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Clases con las que una dirección externa figura como colaborador validado o contacto de
/// confianza (`cliente_empresa`, `proveedor`, `punto_recogida`, `contacto`, `confianza`).
pub async fn clases_de_externo(
    conexion: &mut MySqlConnection,
    email: &str,
) -> Resultado<Vec<String>> {
    let filas: Vec<(String,)> =
        sqlx::query_as("SELECT CAST(clase AS CHAR) FROM correo_v_colaborador WHERE email = ?")
            .bind(email)
            .fetch_all(conexion)
            .await?;
    Ok(filas.into_iter().map(|f| f.0).collect())
}

// ---------------------------------------------------------------------------------------------
// Mensajes
// ---------------------------------------------------------------------------------------------

/// Copia de un correo en un buzón.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaMensaje {
    pub id: u64,
    pub sentido: String,
    pub message_id: String,
    pub hilo_id: Option<String>,
    pub asunto: String,
    /// En los listados, solo el comienzo.
    pub cuerpo: String,
    pub momento: DateTime<Utc>,
    pub carpeta: String,
    pub leido: bool,
    pub destacado: bool,
    /// UID para IMAP dentro de su carpeta ([`nuevo_uid`]).
    pub uid_imap: Option<u32>,
}

const SELECT_MENSAJE: &str = "SELECT id, CAST(sentido AS CHAR) AS sentido, message_id, hilo_id, \
     asunto, cuerpo, momento, CAST(carpeta AS CHAR) AS carpeta, leido, destacado, uid_imap \
     FROM correo_mensaje";

const SELECT_RESUMEN: &str = "SELECT id, CAST(sentido AS CHAR) AS sentido, message_id, hilo_id, \
     asunto, LEFT(cuerpo, 600) AS cuerpo, momento, CAST(carpeta AS CHAR) AS carpeta, leido, \
     destacado, uid_imap FROM correo_mensaje";

/// Toma el siguiente UID de IMAP del buzón (**[PROPUESTA]**, RNF-17).
///
/// IMAP pide que lo que entra en una carpeta tenga un UID mayor que todo lo anterior; por eso
/// cada copia toma uno nuevo al crearse, al cambiar de carpeta y al guardarse de nuevo un
/// borrador. La fila del buzón queda bloqueada hasta el final de la transacción.
pub async fn nuevo_uid(conexion: &mut MySqlConnection, buzon_id: u64) -> Resultado<u32> {
    // `LAST_INSERT_ID(expr)` devuelve el valor en la propia respuesta, sin otra consulta.
    let r = sqlx::query(
        "UPDATE correo_buzon SET siguiente_uid = LAST_INSERT_ID(siguiente_uid) + 1 WHERE id = ?",
    )
    .bind(buzon_id)
    .execute(conexion)
    .await?;
    u32::try_from(r.last_insert_id())
        .ok()
        .filter(|u| *u > 0)
        .ok_or_else(|| ErrorNucleo::Interno("contador de UID del buzón agotado".into()))
}

/// Buzón al que pertenece una copia.
async fn buzon_de_mensaje(conexion: &mut MySqlConnection, mensaje_id: u64) -> Resultado<u64> {
    sqlx::query_scalar::<_, u64>("SELECT buzon_id FROM correo_mensaje WHERE id = ?")
        .bind(mensaje_id)
        .fetch_optional(&mut *conexion)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("correo".into()))
}

/// Datos de la copia que se guarda.
#[derive(Debug, Clone)]
pub struct DatosMensaje<'a> {
    pub buzon_id: u64,
    /// `entrante` o `saliente`.
    pub sentido: &'a str,
    pub message_id: &'a str,
    pub hilo_id: &'a str,
    pub asunto: &'a str,
    pub cuerpo: &'a str,
    pub momento: DateTime<Utc>,
    pub carpeta: &'a str,
    pub leido: bool,
    /// Puntuación del filtro de spam; solo en el correo externo (RF-99).
    pub puntuacion_spam: Option<f64>,
    /// Trabajador que lo envía; `None` si llega de fuera.
    pub creado_por: Option<u64>,
}

/// Guarda la copia de un correo en un buzón y devuelve su identificador.
pub async fn crear_mensaje(conexion: &mut MySqlConnection, d: &DatosMensaje<'_>) -> Resultado<u64> {
    let uid = nuevo_uid(conexion, d.buzon_id).await?;
    let r = sqlx::query(
        "INSERT INTO correo_mensaje (buzon_id, sentido, message_id, hilo_id, asunto, cuerpo, \
         momento, carpeta, leido, puntuacion_spam, creado_por, uid_imap) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(d.buzon_id)
    .bind(d.sentido)
    .bind(d.message_id)
    .bind(d.hilo_id)
    .bind(d.asunto)
    .bind(d.cuerpo)
    .bind(d.momento)
    .bind(d.carpeta)
    .bind(d.leido)
    .bind(d.puntuacion_spam.map(|p| p.clamp(0.0, 999.99)))
    .bind(d.creado_por)
    .bind(uid)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Remitente o destinatario de un correo.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaParticipante {
    pub mensaje_id: u64,
    /// `de`, `para` o `cc`.
    pub tipo: String,
    pub email: String,
    pub nombre: Option<String>,
}

/// Guarda el remitente y los destinatarios de una copia: (papel, dirección, nombre).
pub async fn crear_participantes(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
    participantes: &[(&str, &str, Option<&str>)],
) -> Resultado<()> {
    let mut consulta =
        QueryBuilder::new("INSERT INTO correo_participante (mensaje_id, tipo, email, nombre) ");
    consulta.push_values(participantes, |mut fila, (tipo, email, nombre)| {
        fila.push_bind(mensaje_id)
            .push_bind(tipo.to_string())
            .push_bind(email.to_string())
            .push_bind(nombre.map(str::to_string));
    });
    consulta.build().execute(conexion).await?;
    Ok(())
}

/// Remitente y destinatarios de varias copias, en el orden en que se guardaron.
pub async fn participantes(
    conexion: &mut MySqlConnection,
    mensajes: &[u64],
) -> Resultado<Vec<FilaParticipante>> {
    if mensajes.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT mensaje_id, CAST(tipo AS CHAR) AS tipo, email, nombre \
         FROM correo_participante WHERE mensaje_id IN (",
    );
    let mut lista = consulta.separated(", ");
    for id in mensajes {
        lista.push_bind(*id);
    }
    consulta.push(") ORDER BY id");
    Ok(consulta
        .build_query_as::<FilaParticipante>()
        .fetch_all(conexion)
        .await?)
}

/// Una copia de un buzón, entera. Con `bloquear`, la fila queda bloqueada hasta el final de la
/// transacción.
pub async fn mensaje_de_buzon(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    mensaje_id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaMensaje>> {
    let mut consulta = QueryBuilder::new(SELECT_MENSAJE);
    consulta
        .push(" WHERE id = ")
        .push_bind(mensaje_id)
        .push(" AND buzon_id = ")
        .push_bind(buzon_id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaMensaje>()
        .fetch_optional(conexion)
        .await?)
}

/// Filtros y página de una carpeta.
#[derive(Debug, Clone)]
pub struct FiltroMensajes<'a> {
    pub orden: Orden,
    pub buzon_id: u64,
    pub carpeta: &'a str,
    pub solo_no_leidos: bool,
    pub buscar: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_mensajes(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroMensajes<'_>) {
    consulta
        .push(" WHERE buzon_id = ")
        .push_bind(filtro.buzon_id)
        .push(" AND carpeta = ")
        .push_bind(filtro.carpeta.to_string());
    if filtro.solo_no_leidos {
        consulta.push(" AND leido = FALSE");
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
            .push(" AND (asunto LIKE ")
            .push_bind(patron.clone())
            .push(" OR cuerpo LIKE ")
            .push_bind(patron.clone())
            .push(
                " OR EXISTS (SELECT 1 FROM correo_participante p \
                 WHERE p.mensaje_id = correo_mensaje.id AND (p.email LIKE ",
            )
            .push_bind(patron.clone())
            .push(" OR p.nombre LIKE ")
            .push_bind(patron)
            .push(")))");
    }
}

/// Página de una carpeta, del correo más reciente al más antiguo, y el total que cumple el filtro.
pub async fn listar_mensajes(
    conexion: &mut MySqlConnection,
    filtro: &FiltroMensajes<'_>,
) -> Resultado<(Vec<FilaMensaje>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM correo_mensaje");
    condiciones_mensajes(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_RESUMEN);
    condiciones_mensajes(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("momento DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaMensaje>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Copias de una conversación en un buzón, de la más antigua a la más reciente, sin la papelera.
pub async fn mensajes_de_hilo(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    hilo_id: &str,
) -> Resultado<Vec<FilaMensaje>> {
    let mut consulta = QueryBuilder::new(SELECT_MENSAJE);
    consulta
        .push(" WHERE buzon_id = ")
        .push_bind(buzon_id)
        .push(" AND hilo_id = ")
        .push_bind(hilo_id.to_string())
        .push(" AND carpeta <> 'papelera' ORDER BY momento, id");
    Ok(consulta
        .build_query_as::<FilaMensaje>()
        .fetch_all(conexion)
        .await?)
}

/// Marca una copia como leída o destacada. Lo que va a `None` no se toca.
pub async fn marcar_mensaje(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
    leido: Option<bool>,
    destacado: Option<bool>,
    por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE correo_mensaje SET leido = COALESCE(?, leido), \
         destacado = COALESCE(?, destacado), actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(leido)
    .bind(destacado)
    .bind(por)
    .bind(mensaje_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Mueve una copia a otra carpeta.
/// Carpeta que ocupaba un correo antes de ir a la papelera, si se sabe (QA-51).
pub async fn carpeta_anterior(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
) -> Resultado<Option<String>> {
    Ok(
        sqlx::query_scalar(
            "SELECT CAST(carpeta_anterior AS CHAR) FROM correo_mensaje WHERE id = ?",
        )
        .bind(mensaje_id)
        .fetch_one(conexion)
        .await?,
    )
}

pub async fn mover_mensaje(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
    carpeta: &str,
    por: u64,
) -> Resultado<()> {
    let buzon = buzon_de_mensaje(conexion, mensaje_id).await?;
    let uid = nuevo_uid(conexion, buzon).await?;
    sqlx::query(
        // MariaDB asigna de izquierda a derecha: `carpeta_anterior` toma la carpeta de antes.
        "UPDATE correo_mensaje SET \
         carpeta_anterior = IF(? = 'papelera', IF(carpeta = 'papelera', carpeta_anterior, carpeta), NULL), \
         carpeta = ?, uid_imap = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(carpeta)
    .bind(carpeta)
    .bind(uid)
    .bind(por)
    .bind(mensaje_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Correos sin leer en la bandeja de entrada de un buzón.
pub async fn contar_no_leidos(conexion: &mut MySqlConnection, buzon_id: u64) -> Resultado<u64> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM correo_mensaje \
         WHERE buzon_id = ? AND carpeta = 'entrada' AND leido = FALSE",
    )
    .bind(buzon_id)
    .fetch_one(conexion)
    .await?;
    Ok(u64::try_from(n).unwrap_or(0))
}

/// Total de correos y de no leídos de cada carpeta de un buzón (solo las que tienen alguno).
pub async fn totales_por_carpeta(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
) -> Resultado<Vec<(String, u64, u64)>> {
    let filas: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT CAST(carpeta AS CHAR), COUNT(*), CAST(SUM(leido = FALSE) AS SIGNED) \
         FROM correo_mensaje WHERE buzon_id = ? GROUP BY carpeta",
    )
    .bind(buzon_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas
        .into_iter()
        .map(|(c, t, n)| {
            (
                c,
                u64::try_from(t).unwrap_or(0),
                u64::try_from(n).unwrap_or(0),
            )
        })
        .collect())
}

/// Cambia el asunto, el texto, la conversación y el momento de un borrador.
pub async fn actualizar_borrador(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
    asunto: &str,
    cuerpo: &str,
    hilo_id: Option<&str>,
    momento: DateTime<Utc>,
    por: u64,
) -> Resultado<()> {
    // Para IMAP es otro correo: lleva UID nuevo.
    let buzon = buzon_de_mensaje(conexion, mensaje_id).await?;
    let uid = nuevo_uid(conexion, buzon).await?;
    sqlx::query(
        "UPDATE correo_mensaje SET asunto = ?, cuerpo = ?, hilo_id = ?, momento = ?, \
         uid_imap = ?, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(asunto)
    .bind(cuerpo)
    .bind(hilo_id)
    .bind(momento)
    .bind(uid)
    .bind(por)
    .bind(mensaje_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Quita el remitente y los destinatarios de una copia (para volver a guardarlos).
pub async fn borrar_participantes(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
) -> Resultado<()> {
    sqlx::query("DELETE FROM correo_participante WHERE mensaje_id = ?")
        .bind(mensaje_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Borra una copia. Solo se usa con los borradores que se acaban de enviar: el correo queda
/// guardado en «enviados» (RNF-08).
pub async fn borrar_mensaje(conexion: &mut MySqlConnection, mensaje_id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM correo_mensaje WHERE id = ? AND carpeta = 'borradores'")
        .bind(mensaje_id)
        .execute(conexion)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Reglas del filtro (RF-99)
// ---------------------------------------------------------------------------------------------

/// Regla guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaRegla {
    pub id: u64,
    pub nombre: String,
    /// JSON.
    pub condicion: String,
    pub accion: String,
    pub prioridad: i16,
    pub activa: bool,
    pub creado_en: DateTime<Utc>,
    pub actualizado_en: Option<DateTime<Utc>>,
}

const SELECT_REGLA: &str = "SELECT id, nombre, condicion, CAST(accion AS CHAR) AS accion, \
     prioridad, activa, creado_en, actualizado_en FROM correo_regla";

/// Reglas globales (sin buzón), por prioridad. Con `solo_activas`, solo las que se aplican.
pub async fn reglas_globales(
    conexion: &mut MySqlConnection,
    solo_activas: bool,
) -> Resultado<Vec<FilaRegla>> {
    let mut consulta = QueryBuilder::new(SELECT_REGLA);
    consulta.push(" WHERE buzon_id IS NULL");
    if solo_activas {
        consulta.push(" AND activa = TRUE");
    }
    consulta.push(" ORDER BY prioridad, id");
    Ok(consulta
        .build_query_as::<FilaRegla>()
        .fetch_all(conexion)
        .await?)
}

/// Una regla global, bloqueada hasta el final de la transacción.
pub async fn regla_global_bloqueando(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaRegla>> {
    let mut consulta = QueryBuilder::new(SELECT_REGLA);
    consulta
        .push(" WHERE buzon_id IS NULL AND id = ")
        .push_bind(id)
        .push(" FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaRegla>()
        .fetch_optional(conexion)
        .await?)
}

/// Datos de una regla que se guarda.
#[derive(Debug, Clone)]
pub struct DatosRegla<'a> {
    pub nombre: &'a str,
    /// JSON.
    pub condicion: &'a str,
    pub accion: &'a str,
    pub prioridad: i16,
    pub activa: bool,
}

/// Crea una regla global y devuelve su identificador.
pub async fn crear_regla(
    conexion: &mut MySqlConnection,
    d: &DatosRegla<'_>,
    por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO correo_regla (buzon_id, nombre, condicion, accion, prioridad, activa, \
         creado_por) VALUES (NULL, ?, ?, ?, ?, ?, ?)",
    )
    .bind(d.nombre)
    .bind(d.condicion)
    .bind(d.accion)
    .bind(d.prioridad)
    .bind(d.activa)
    .bind(por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Sustituye los datos de una regla.
pub async fn modificar_regla(
    conexion: &mut MySqlConnection,
    id: u64,
    d: &DatosRegla<'_>,
    por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE correo_regla SET nombre = ?, condicion = ?, accion = ?, prioridad = ?, \
         activa = ?, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(d.nombre)
    .bind(d.condicion)
    .bind(d.accion)
    .bind(d.prioridad)
    .bind(d.activa)
    .bind(por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Borra una regla. Las reglas son configuración: su historia queda en la auditoría.
pub async fn borrar_regla(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM correo_regla WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Adjuntos (guardados en la gestión documental)
// ---------------------------------------------------------------------------------------------

/// Adjunto de una copia: (mensaje, documento).
pub async fn adjuntos_de(
    conexion: &mut MySqlConnection,
    mensajes: &[u64],
) -> Resultado<Vec<(u64, u64)>> {
    if mensajes.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT mensaje_id, documento_id FROM correo_adjunto WHERE mensaje_id IN (",
    );
    let mut lista = consulta.separated(", ");
    for id in mensajes {
        lista.push_bind(*id);
    }
    consulta.push(") ORDER BY id");
    Ok(consulta
        .build_query_as::<(u64, u64)>()
        .fetch_all(conexion)
        .await?)
}

/// Une un documento a una copia.
pub async fn crear_adjunto(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
    documento_id: u64,
) -> Resultado<()> {
    sqlx::query("INSERT INTO correo_adjunto (mensaje_id, documento_id) VALUES (?, ?)")
        .bind(mensaje_id)
        .bind(documento_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Quita un documento de una copia. Devuelve `false` si no estaba. El documento se conserva en
/// la gestión documental (RNF-08).
pub async fn quitar_adjunto(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
    documento_id: u64,
) -> Resultado<bool> {
    let r = sqlx::query("DELETE FROM correo_adjunto WHERE mensaje_id = ? AND documento_id = ?")
        .bind(mensaje_id)
        .bind(documento_id)
        .execute(conexion)
        .await?;
    Ok(r.rows_affected() > 0)
}

// ---------------------------------------------------------------------------------------------
// Cola de envío por SMTP y correo recogido por POP3
// ---------------------------------------------------------------------------------------------

/// Correo pendiente de salir por SMTP.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaSalida {
    pub id: u64,
    /// Copia en «enviados» del remitente.
    pub mensaje_id: u64,
    /// Lista JSON de direcciones de fuera.
    pub destinatarios: String,
    pub intentos: i16,
}

/// Pone en la cola de salida la copia enviada de un correo con destinatarios de fuera.
pub async fn encolar_salida(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
    destinatarios: &[String],
    momento: DateTime<Utc>,
    creado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO correo_salida (mensaje_id, destinatarios, proximo_intento, creado_por) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(mensaje_id)
    .bind(serde_json::Value::from(destinatarios.to_vec()).to_string())
    .bind(momento)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(())
}

/// El siguiente correo que toca enviar, bloqueado hasta el final de la transacción. Los que ya
/// está enviando otro proceso se saltan (`SKIP LOCKED`).
pub async fn siguiente_salida(
    conexion: &mut MySqlConnection,
    ahora: DateTime<Utc>,
) -> Resultado<Option<FilaSalida>> {
    Ok(sqlx::query_as::<_, FilaSalida>(
        "SELECT id, mensaje_id, destinatarios, intentos FROM correo_salida \
         WHERE estado = 'pendiente' AND proximo_intento <= ? \
         ORDER BY proximo_intento, id LIMIT 1 FOR UPDATE SKIP LOCKED",
    )
    .bind(ahora)
    .fetch_optional(conexion)
    .await?)
}

/// Marca un correo de la cola como aceptado por el servidor SMTP.
pub async fn salida_enviada(
    conexion: &mut MySqlConnection,
    id: u64,
    momento: DateTime<Utc>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE correo_salida SET estado = 'enviado', intentos = intentos + 1, enviado_en = ?, \
         ultimo_error = NULL, actualizado_en = ? WHERE id = ?",
    )
    .bind(momento)
    .bind(momento)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Apunta un intento fallido: se reintenta en `proximo`, o queda en `error` si es definitivo.
pub async fn salida_fallida(
    conexion: &mut MySqlConnection,
    id: u64,
    error: &str,
    definitivo: bool,
    proximo: DateTime<Utc>,
    momento: DateTime<Utc>,
) -> Resultado<()> {
    let error: String = error.chars().take(500).collect();
    sqlx::query(
        "UPDATE correo_salida SET estado = ?, intentos = intentos + 1, ultimo_error = ?, \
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

/// Situación del envío por SMTP de varias copias: (mensaje, estado).
pub async fn estados_salida(
    conexion: &mut MySqlConnection,
    mensajes: &[u64],
) -> Resultado<Vec<(u64, String)>> {
    if mensajes.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT mensaje_id, CAST(estado AS CHAR) FROM correo_salida WHERE mensaje_id IN (",
    );
    let mut lista = consulta.separated(", ");
    for id in mensajes {
        lista.push_bind(*id);
    }
    consulta.push(")");
    Ok(consulta
        .build_query_as::<(u64, String)>()
        .fetch_all(conexion)
        .await?)
}

// ---------------------------------------------------------------------------------------------
// Cola de entrega por SMTP del correo entre trabajadores ([`crate::interna`])
// ---------------------------------------------------------------------------------------------

/// Correo de dentro pendiente de entregar por el SMTP propio.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaEntrega {
    pub id: u64,
    /// Copia en «enviados» del remitente.
    pub mensaje_id: u64,
    /// Lista JSON de direcciones de dentro.
    pub destinatarios: String,
    pub estado: String,
    pub intentos: i16,
    pub creado_por: Option<u64>,
}

const SELECT_ENTREGA: &str = "SELECT e.id, e.mensaje_id, e.destinatarios, \
     CAST(e.estado AS CHAR) AS estado, e.intentos, e.creado_por FROM correo_entrega e";

/// Pone en la cola de entrega la copia enviada de un correo con destinatarios de dentro.
pub async fn encolar_entrega(
    conexion: &mut MySqlConnection,
    mensaje_id: u64,
    destinatarios: &[String],
    momento: DateTime<Utc>,
    creado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO correo_entrega (mensaje_id, destinatarios, proximo_intento, creado_por) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(mensaje_id)
    .bind(serde_json::Value::from(destinatarios.to_vec()).to_string())
    .bind(momento)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Reserva el siguiente correo que toca entregar: lo aparta hasta `reservado_hasta` y lo
/// devuelve. La reserva se confirma enseguida para no tener la fila bloqueada mientras el
/// servidor SMTP propio la entrega (lo hace en su propia transacción).
pub async fn reservar_entrega(
    conexion: &mut MySqlConnection,
    ahora: DateTime<Utc>,
    reservado_hasta: DateTime<Utc>,
) -> Resultado<Option<FilaEntrega>> {
    let mut consulta = QueryBuilder::new(SELECT_ENTREGA);
    consulta
        .push(" WHERE e.estado = 'pendiente' AND e.proximo_intento <= ")
        .push_bind(ahora)
        .push(" ORDER BY e.proximo_intento, e.id LIMIT 1 FOR UPDATE SKIP LOCKED");
    let fila = consulta
        .build_query_as::<FilaEntrega>()
        .fetch_optional(&mut *conexion)
        .await?;
    if let Some(f) = &fila {
        sqlx::query("UPDATE correo_entrega SET proximo_intento = ? WHERE id = ?")
            .bind(reservado_hasta)
            .bind(f.id)
            .execute(conexion)
            .await?;
    }
    Ok(fila)
}

/// La entrega de un correo por su `Message-ID`, bloqueada hasta el final de la transacción.
pub async fn entrega_por_message_id(
    conexion: &mut MySqlConnection,
    message_id: &str,
) -> Resultado<Option<FilaEntrega>> {
    let mut consulta = QueryBuilder::new(SELECT_ENTREGA);
    consulta
        .push(" JOIN correo_mensaje m ON m.id = e.mensaje_id WHERE m.message_id = ")
        .push_bind(message_id)
        .push(" ORDER BY e.id DESC LIMIT 1 FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaEntrega>()
        .fetch_optional(conexion)
        .await?)
}

/// Marca un correo de la cola como entregado en los buzones.
pub async fn entrega_hecha(
    conexion: &mut MySqlConnection,
    id: u64,
    momento: DateTime<Utc>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE correo_entrega SET estado = 'entregado', intentos = intentos + 1, \
         entregado_en = ?, ultimo_error = NULL, actualizado_en = ? WHERE id = ?",
    )
    .bind(momento)
    .bind(momento)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Apunta un intento fallido si el correo sigue pendiente: se reintenta en `proximo`, o queda en
/// `error` si es definitivo. Si mientras tanto ya se entregó, no lo toca.
pub async fn entrega_fallida(
    conexion: &mut MySqlConnection,
    id: u64,
    error: &str,
    definitivo: bool,
    proximo: DateTime<Utc>,
    momento: DateTime<Utc>,
) -> Resultado<()> {
    let error: String = error.chars().take(500).collect();
    sqlx::query(
        "UPDATE correo_entrega SET estado = ?, intentos = intentos + 1, ultimo_error = ?, \
         proximo_intento = ?, actualizado_en = ? WHERE id = ? AND estado = 'pendiente'",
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

/// Una copia por su identificador, sin mirar de qué buzón es (para la cola de salida).
pub async fn mensaje_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaMensaje>> {
    let mut consulta = QueryBuilder::new(SELECT_MENSAJE);
    consulta.push(" WHERE id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaMensaje>()
        .fetch_optional(conexion)
        .await?)
}

/// Correo del buzón con ese `Message-ID` (el más reciente si hubiera varios).
pub async fn id_por_message_id(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    message_id: &str,
) -> Resultado<Option<u64>> {
    Ok(sqlx::query_scalar::<_, u64>(
        "SELECT id FROM correo_mensaje WHERE buzon_id = ? AND message_id = ? \
         ORDER BY id DESC LIMIT 1",
    )
    .bind(buzon_id)
    .bind(message_id)
    .fetch_optional(conexion)
    .await?)
}

/// Indica si el buzón ya tiene un correo con ese identificador (correo recogido dos veces).
pub async fn existe_message_id(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    message_id: &str,
) -> Resultado<bool> {
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT COUNT(*) FROM correo_mensaje WHERE buzon_id = ? AND message_id = ?",
    )
    .bind(buzon_id)
    .bind(message_id)
    .fetch_one(conexion)
    .await?
        > 0)
}

/// Conversación del buzón a la que pertenece alguno de esos identificadores (cabeceras
/// `In-Reply-To` y `References` de un correo que llega de fuera).
pub async fn hilo_de_referencias(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    referencias: &[String],
) -> Resultado<Option<String>> {
    if referencias.is_empty() {
        return Ok(None);
    }
    let mut consulta = QueryBuilder::new(
        "SELECT COALESCE(hilo_id, message_id) FROM correo_mensaje WHERE buzon_id = ",
    );
    consulta.push_bind(buzon_id);
    consulta.push(" AND message_id IN (");
    let mut lista = consulta.separated(", ");
    for r in referencias {
        lista.push_bind(r.as_str());
    }
    consulta.push(") ORDER BY momento DESC LIMIT 1");
    Ok(consulta
        .build_query_scalar::<String>()
        .fetch_optional(conexion)
        .await?)
}

/// Lo mínimo de una copia para los programas de correo (POP3 e IMAP).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaIndice {
    pub id: u64,
    pub uid_imap: u32,
    pub leido: bool,
    pub destacado: bool,
    pub momento: DateTime<Utc>,
}

/// Todas las copias de una carpeta, por UID de menor a mayor.
pub async fn indice_carpeta(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    carpeta: &str,
) -> Resultado<Vec<FilaIndice>> {
    Ok(sqlx::query_as::<_, FilaIndice>(
        "SELECT id, COALESCE(uid_imap, id) AS uid_imap, leido, destacado, momento \
         FROM correo_mensaje WHERE buzon_id = ? AND carpeta = ? ORDER BY uid_imap, id",
    )
    .bind(buzon_id)
    .bind(carpeta)
    .fetch_all(conexion)
    .await?)
}

/// Varias copias de un buzón, con su texto completo.
pub async fn mensajes_de_buzon(
    conexion: &mut MySqlConnection,
    buzon_id: u64,
    ids: &[u64],
) -> Resultado<Vec<FilaMensaje>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_MENSAJE);
    consulta
        .push(" WHERE buzon_id = ")
        .push_bind(buzon_id)
        .push(" AND id IN (");
    let mut lista = consulta.separated(", ");
    for id in ids {
        lista.push_bind(*id);
    }
    consulta.push(")");
    Ok(consulta
        .build_query_as::<FilaMensaje>()
        .fetch_all(conexion)
        .await?)
}

/// Siguiente UID que tomará el buzón (`UIDNEXT` de IMAP).
pub async fn siguiente_uid(conexion: &mut MySqlConnection, buzon_id: u64) -> Resultado<u32> {
    Ok(
        sqlx::query_scalar::<_, u32>("SELECT siguiente_uid FROM correo_buzon WHERE id = ?")
            .bind(buzon_id)
            .fetch_optional(conexion)
            .await?
            .unwrap_or(1),
    )
}
