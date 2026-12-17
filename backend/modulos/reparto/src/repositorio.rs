//! Consultas SQL sobre las tablas `reparto_*`. Es el único sitio del módulo con SQL, siempre con
//! parámetros. Trabaja con la conexión o la transacción que recibe.

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::Resultado;
use sqlx::{MySqlConnection, QueryBuilder};

// ---------------------------------------------------------------------------------------------
// Zonas y códigos postales

/// Zona de reparto.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct FilaZona {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    /// Lista JSON de códigos postales.
    pub codigos_postales: String,
    pub estado: String,
}

const SELECT_ZONA: &str = "SELECT id, codigo, nombre, CAST(codigos_postales AS CHAR) AS codigos_postales, \
     CAST(estado AS CHAR) AS estado FROM reparto_zona";

/// Zonas, de alta primero y por código.
pub async fn listar_zonas(conexion: &mut MySqlConnection) -> Resultado<Vec<FilaZona>> {
    let mut q = QueryBuilder::new(SELECT_ZONA);
    q.push(" ORDER BY estado = 'baja', codigo");
    Ok(q.build_query_as::<FilaZona>().fetch_all(conexion).await?)
}

/// Una zona por id.
pub async fn zona_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaZona>> {
    let mut q = QueryBuilder::new(SELECT_ZONA);
    q.push(" WHERE id = ").push_bind(id);
    if bloquear {
        q.push(" FOR UPDATE");
    }
    Ok(q.build_query_as::<FilaZona>()
        .fetch_optional(conexion)
        .await?)
}

/// Indica si otra zona usa ya ese código.
pub async fn codigo_zona_usado(
    conexion: &mut MySqlConnection,
    codigo: &str,
    salvo: Option<u64>,
) -> Resultado<bool> {
    let (n,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM reparto_zona WHERE codigo = ? AND id <> ?")
            .bind(codigo)
            .bind(salvo.unwrap_or(0))
            .fetch_one(conexion)
            .await?;
    Ok(n > 0)
}

/// Crea una zona. Devuelve su id.
pub async fn crear_zona(
    conexion: &mut MySqlConnection,
    codigo: &str,
    nombre: &str,
    codigos_postales: &str,
    creado_por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO reparto_zona (codigo, nombre, codigos_postales, creado_en, creado_por) \
         VALUES (?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(codigo)
    .bind(nombre)
    .bind(codigos_postales)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Cambia nombre y códigos postales de una zona.
pub async fn modificar_zona(
    conexion: &mut MySqlConnection,
    id: u64,
    nombre: &str,
    codigos_postales: &str,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE reparto_zona SET nombre = ?, codigos_postales = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(nombre)
    .bind(codigos_postales)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Da de baja (con motivo) o reactiva una zona (PI-98).
pub async fn cambiar_estado_zona(
    conexion: &mut MySqlConnection,
    id: u64,
    alta: bool,
    motivo: Option<&str>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE reparto_zona SET estado = IF(?, 'alta', 'baja'), \
         fecha_baja = IF(?, NULL, UTC_DATE()), motivo_baja = IF(?, NULL, ?), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(alta)
    .bind(alta)
    .bind(alta)
    .bind(motivo)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Apunta en la tabla de códigos postales a qué zona pertenece cada uno: los de la lista pasan a
/// la zona y los que tenía y ya no están se quedan sin zona.
pub async fn asignar_codigos_a_zona(
    conexion: &mut MySqlConnection,
    zona_id: u64,
    codigos: &[String],
) -> Resultado<()> {
    sqlx::query("UPDATE reparto_codigo_postal SET zona_id = NULL WHERE zona_id = ?")
        .bind(zona_id)
        .execute(&mut *conexion)
        .await?;
    for c in codigos {
        sqlx::query("UPDATE reparto_codigo_postal SET zona_id = ? WHERE codigo_postal = ?")
            .bind(zona_id)
            .bind(c)
            .execute(&mut *conexion)
            .await?;
    }
    Ok(())
}

/// Centro aproximado de un código postal y su zona de alta, si la tiene.
pub async fn centro_codigo_postal(
    conexion: &mut MySqlConnection,
    codigo_postal: &str,
) -> Resultado<Option<(f64, f64, Option<u64>)>> {
    Ok(sqlx::query_as(
        "SELECT CAST(c.latitud AS DOUBLE), CAST(c.longitud AS DOUBLE), \
                IF(z.estado = 'alta', z.id, NULL) \
         FROM reparto_codigo_postal c LEFT JOIN reparto_zona z ON z.id = c.zona_id \
         WHERE c.codigo_postal = ?",
    )
    .bind(codigo_postal.trim())
    .fetch_optional(conexion)
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Rutas y paradas

/// Ruta de un día.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct FilaRuta {
    pub id: u64,
    pub fecha: NaiveDate,
    pub vehiculo_id: u64,
    pub repartidor_id: u64,
    pub zona_id: Option<u64>,
    pub estado: String,
    pub distancia_estimada_m: Option<u32>,
    pub duracion_estimada_s: Option<u32>,
    pub inicio_real: Option<DateTime<Utc>>,
    pub fin_real: Option<DateTime<Utc>>,
    pub version: u32,
}

const SELECT_RUTA: &str = "SELECT id, fecha, vehiculo_id, repartidor_id, zona_id, \
     CAST(estado AS CHAR) AS estado, distancia_estimada_m, duracion_estimada_s, inicio_real, \
     fin_real, version FROM reparto_ruta";

/// Datos de una ruta nueva.
#[derive(Debug, Clone)]
pub struct NuevaRuta {
    pub fecha: NaiveDate,
    pub vehiculo_id: u64,
    pub repartidor_id: u64,
    pub zona_id: Option<u64>,
    pub generada_automaticamente: bool,
    pub distancia_estimada_m: u32,
    pub duracion_estimada_s: u32,
}

/// Crea una ruta planificada. Devuelve su id.
pub async fn crear_ruta(
    conexion: &mut MySqlConnection,
    ruta: &NuevaRuta,
    creado_por: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO reparto_ruta (fecha, vehiculo_id, repartidor_id, zona_id, \
         generada_automaticamente, criterio, distancia_estimada_m, duracion_estimada_s, \
         creado_en, creado_por) VALUES (?, ?, ?, ?, ?, 'distancia_tiempo', ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(ruta.fecha)
    .bind(ruta.vehiculo_id)
    .bind(ruta.repartidor_id)
    .bind(ruta.zona_id)
    .bind(ruta.generada_automaticamente)
    .bind(ruta.distancia_estimada_m)
    .bind(ruta.duracion_estimada_s)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Rutas de un día que no están canceladas, por id.
pub async fn rutas_del_dia(
    conexion: &mut MySqlConnection,
    fecha: NaiveDate,
) -> Resultado<Vec<FilaRuta>> {
    let mut q = QueryBuilder::new(SELECT_RUTA);
    q.push(" WHERE fecha = ")
        .push_bind(fecha)
        .push(" AND estado <> 'cancelada' ORDER BY id");
    Ok(q.build_query_as::<FilaRuta>().fetch_all(conexion).await?)
}

/// Rutas de un repartidor desde una fecha, de la más reciente a la más antigua.
pub async fn rutas_de_repartidor(
    conexion: &mut MySqlConnection,
    repartidor_id: u64,
    desde: NaiveDate,
) -> Resultado<Vec<FilaRuta>> {
    let mut q = QueryBuilder::new(SELECT_RUTA);
    q.push(" WHERE repartidor_id = ")
        .push_bind(repartidor_id)
        .push(" AND fecha >= ")
        .push_bind(desde)
        .push(" AND estado <> 'cancelada' ORDER BY fecha DESC, id DESC LIMIT 30");
    Ok(q.build_query_as::<FilaRuta>().fetch_all(conexion).await?)
}

/// Una ruta por id.
pub async fn ruta_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaRuta>> {
    let mut q = QueryBuilder::new(SELECT_RUTA);
    q.push(" WHERE id = ").push_bind(id);
    if bloquear {
        q.push(" FOR UPDATE");
    }
    Ok(q.build_query_as::<FilaRuta>()
        .fetch_optional(conexion)
        .await?)
}

/// Cambia el estado de una ruta; al empezar apunta el inicio y al acabar el fin. Sube la versión.
pub async fn cambiar_estado_ruta(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    usuario_id: Option<u64>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE reparto_ruta SET estado = ?, \
         inicio_real = IF(? = 'en_curso', UTC_TIMESTAMP(3), inicio_real), \
         fin_real = IF(? IN ('finalizada', 'cancelada'), UTC_TIMESTAMP(3), fin_real), \
         version = version + 1, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ?",
    )
    .bind(estado)
    .bind(estado)
    .bind(estado)
    .bind(usuario_id)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Sube la versión de una ruta y guarda su distancia y duración estimadas (RF-132).
pub async fn nueva_version_ruta(
    conexion: &mut MySqlConnection,
    id: u64,
    distancia_m: u32,
    duracion_s: u32,
    usuario_id: Option<u64>,
) -> Resultado<u32> {
    sqlx::query(
        "UPDATE reparto_ruta SET version = version + 1, distancia_estimada_m = ?, \
         duracion_estimada_s = ?, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ?",
    )
    .bind(distancia_m)
    .bind(duracion_s)
    .bind(usuario_id)
    .bind(id)
    .execute(&mut *conexion)
    .await?;
    let (version,): (u32,) = sqlx::query_as("SELECT version FROM reparto_ruta WHERE id = ?")
        .bind(id)
        .fetch_one(conexion)
        .await?;
    Ok(version)
}

/// Parada de una ruta.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct FilaParada {
    pub id: u64,
    pub ruta_id: u64,
    pub orden: u16,
    pub tipo: String,
    pub orden_id: Option<u64>,
    pub latitud: Option<f64>,
    pub longitud: Option<f64>,
    pub hora_estimada: Option<DateTime<Utc>>,
    pub hora_real: Option<DateTime<Utc>>,
    pub estado: String,
    pub anadida_manualmente: bool,
    pub fuera_de_ruta: bool,
}

const SELECT_PARADA: &str = "SELECT id, ruta_id, orden, CAST(tipo AS CHAR) AS tipo, orden_id, \
     CAST(latitud AS DOUBLE) AS latitud, CAST(longitud AS DOUBLE) AS longitud, hora_estimada, \
     hora_real, CAST(estado AS CHAR) AS estado, anadida_manualmente, fuera_de_ruta \
     FROM reparto_parada";

/// Datos de una parada nueva.
#[derive(Debug, Clone)]
pub struct NuevaParada<'a> {
    pub ruta_id: u64,
    pub orden: u16,
    pub tipo: &'a str,
    pub orden_id: Option<u64>,
    pub direccion_id: Option<u64>,
    pub latitud: f64,
    pub longitud: f64,
    pub hora_estimada: Option<DateTime<Utc>>,
}

/// Crea una parada. Devuelve su id.
pub async fn crear_parada(
    conexion: &mut MySqlConnection,
    parada: &NuevaParada<'_>,
    creado_por: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO reparto_parada (ruta_id, orden, tipo, direccion_id, orden_id, latitud, \
         longitud, hora_estimada, creado_en, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(parada.ruta_id)
    .bind(parada.orden)
    .bind(parada.tipo)
    .bind(parada.direccion_id)
    .bind(parada.orden_id)
    .bind(parada.latitud)
    .bind(parada.longitud)
    .bind(parada.hora_estimada)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Apunta qué paquete se entrega o se recoge en una parada.
pub async fn anadir_paquete_a_parada(
    conexion: &mut MySqlConnection,
    parada_id: u64,
    paquete_id: u64,
    accion: &str,
) -> Resultado<()> {
    sqlx::query(
        "INSERT IGNORE INTO reparto_parada_paquete (parada_id, paquete_id, accion) VALUES (?, ?, ?)",
    )
    .bind(parada_id)
    .bind(paquete_id)
    .bind(accion)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Paquetes de una parada, por id.
pub async fn paquetes_de_parada(
    conexion: &mut MySqlConnection,
    parada_id: u64,
) -> Resultado<Vec<u64>> {
    let filas: Vec<(u64,)> = sqlx::query_as(
        "SELECT paquete_id FROM reparto_parada_paquete WHERE parada_id = ? ORDER BY paquete_id",
    )
    .bind(parada_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().map(|f| f.0).collect())
}

/// Paradas de una ruta en orden.
pub async fn paradas_de_ruta(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
) -> Resultado<Vec<FilaParada>> {
    let mut q = QueryBuilder::new(SELECT_PARADA);
    q.push(" WHERE ruta_id = ")
        .push_bind(ruta_id)
        .push(" ORDER BY orden");
    Ok(q.build_query_as::<FilaParada>().fetch_all(conexion).await?)
}

/// Una parada por id.
pub async fn parada_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaParada>> {
    let mut q = QueryBuilder::new(SELECT_PARADA);
    q.push(" WHERE id = ").push_bind(id);
    if bloquear {
        q.push(" FOR UPDATE");
    }
    Ok(q.build_query_as::<FilaParada>()
        .fetch_optional(conexion)
        .await?)
}

/// Paradas pendientes de una orden en rutas planificadas o en curso.
pub async fn paradas_pendientes_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Vec<FilaParada>> {
    Ok(sqlx::query_as::<_, FilaParada>(
        "SELECT p.id, p.ruta_id, p.orden, CAST(p.tipo AS CHAR) AS tipo, p.orden_id, \
         CAST(p.latitud AS DOUBLE) AS latitud, CAST(p.longitud AS DOUBLE) AS longitud, \
         p.hora_estimada, p.hora_real, CAST(p.estado AS CHAR) AS estado, p.anadida_manualmente, \
         p.fuera_de_ruta FROM reparto_parada p JOIN reparto_ruta r ON r.id = p.ruta_id \
         WHERE p.orden_id = ? AND p.estado = 'pendiente' \
           AND r.estado IN ('planificada', 'en_curso') ORDER BY p.id",
    )
    .bind(orden_id)
    .fetch_all(conexion)
    .await?)
}

/// Órdenes que ya tienen una parada pendiente en una ruta planificada o en curso.
pub async fn ordenes_con_parada_pendiente(conexion: &mut MySqlConnection) -> Resultado<Vec<u64>> {
    let filas: Vec<(u64,)> = sqlx::query_as(
        "SELECT DISTINCT p.orden_id FROM reparto_parada p JOIN reparto_ruta r ON r.id = p.ruta_id \
         WHERE p.orden_id IS NOT NULL AND p.estado = 'pendiente' \
           AND r.estado IN ('planificada', 'en_curso')",
    )
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().map(|f| f.0).collect())
}

/// Cambia el estado de una parada; completada o fallida apunta la hora real.
pub async fn cambiar_estado_parada(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    usuario_id: Option<u64>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE reparto_parada SET estado = ?, \
         hora_real = IF(? IN ('completada', 'fallida'), UTC_TIMESTAMP(3), hora_real), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(estado)
    .bind(usuario_id)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Cambia el orden y la hora estimada de una parada.
pub async fn reordenar_parada(
    conexion: &mut MySqlConnection,
    id: u64,
    orden: u16,
    hora_estimada: Option<DateTime<Utc>>,
) -> Resultado<()> {
    sqlx::query("UPDATE reparto_parada SET orden = ?, hora_estimada = ? WHERE id = ?")
        .bind(orden)
        .bind(hora_estimada)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Número de intentos ya registrados de un paquete.
pub async fn intentos_de_paquete(conexion: &mut MySqlConnection, paquete_id: u64) -> Resultado<u8> {
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM reparto_intento WHERE paquete_id = ?")
        .bind(paquete_id)
        .fetch_one(conexion)
        .await?;
    Ok(u8::try_from(n).unwrap_or(u8::MAX))
}

/// Registra un intento de entrega o recogida de un paquete en una parada (PI-49, PI-50).
pub async fn registrar_intento(
    conexion: &mut MySqlConnection,
    paquete_id: u64,
    parada_id: u64,
    numero: u8,
    resultado: &str,
    observaciones: Option<&str>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO reparto_intento (paquete_id, parada_id, numero, momento, resultado, \
         observaciones) VALUES (?, ?, ?, UTC_TIMESTAMP(3), ?, ?)",
    )
    .bind(paquete_id)
    .bind(parada_id)
    .bind(numero)
    .bind(resultado)
    .bind(observaciones)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Último intento de una parada: `(número, resultado)`.
pub async fn ultimo_intento_de_parada(
    conexion: &mut MySqlConnection,
    parada_id: u64,
) -> Resultado<Option<(u8, String)>> {
    Ok(sqlx::query_as(
        "SELECT numero, CAST(resultado AS CHAR) FROM reparto_intento WHERE parada_id = ? \
         ORDER BY id DESC LIMIT 1",
    )
    .bind(parada_id)
    .fetch_optional(conexion)
    .await?)
}
