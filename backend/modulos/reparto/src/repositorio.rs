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

/// Primera zona de alta (salvo `salvo`) que ya declara alguno de estos códigos postales, con el
/// código postal repetido. Bloquea las zonas de alta hasta el final de la transacción, para que
/// dos altas a la vez no se repartan el mismo código postal (QA-39).
pub async fn zona_de_alta_con_codigo_postal(
    conexion: &mut MySqlConnection,
    codigos: &[String],
    salvo: Option<u64>,
) -> Resultado<Option<(String, String)>> {
    let zonas: Vec<(u64, String, String)> = sqlx::query_as(
        "SELECT id, codigo, CAST(codigos_postales AS CHAR) FROM reparto_zona \
         WHERE estado = 'alta' AND id <> ? ORDER BY codigo FOR UPDATE",
    )
    .bind(salvo.unwrap_or(0))
    .fetch_all(conexion)
    .await?;
    for (_, codigo, lista) in zonas {
        let suyos: Vec<String> = serde_json::from_str(&lista).unwrap_or_default();
        if let Some(cp) = codigos.iter().find(|c| suyos.contains(c)) {
            return Ok(Some((cp.clone(), codigo)));
        }
    }
    Ok(None)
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
    /// Número del servicio por base y tipo de vehículo (`MLG-F-000001`).
    pub codigo_servicio: Option<String>,
    pub estado: String,
    pub distancia_estimada_m: Option<u32>,
    pub duracion_estimada_s: Option<u32>,
    pub inicio_real: Option<DateTime<Utc>>,
    pub fin_real: Option<DateTime<Utc>>,
    pub version: u32,
}

const SELECT_RUTA: &str = "SELECT id, fecha, vehiculo_id, repartidor_id, zona_id, codigo_servicio, \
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
    /// Base del vehículo (`MLG`).
    pub base: String,
    /// `furgoneta` o `monovolumen`.
    pub tipo_vehiculo: String,
}

/// Letra del tipo de vehículo en el código del servicio.
pub fn letra_tipo(tipo: &str) -> char {
    if tipo == "monovolumen" { 'M' } else { 'F' }
}

/// Código de un servicio: base, letra del tipo y número con seis cifras (`MLG-F-000001`).
pub fn codigo_servicio(base: &str, tipo: &str, numero: u32) -> String {
    format!("{base}-{}-{numero:06}", letra_tipo(tipo))
}

/// Reserva el siguiente número de servicio de una base y un tipo de vehículo. Va en la misma
/// transacción que crea la ruta: la fila del contador queda bloqueada hasta el final.
pub async fn siguiente_numero_servicio(
    conexion: &mut MySqlConnection,
    base: &str,
    tipo: &str,
) -> Resultado<u32> {
    sqlx::query(
        "INSERT INTO reparto_contador_servicio (base, tipo_vehiculo, ultimo) VALUES (?, ?, 1) \
         ON DUPLICATE KEY UPDATE ultimo = ultimo + 1",
    )
    .bind(base)
    .bind(tipo)
    .execute(&mut *conexion)
    .await?;
    let n: u32 = sqlx::query_scalar(
        "SELECT ultimo FROM reparto_contador_servicio WHERE base = ? AND tipo_vehiculo = ?",
    )
    .bind(base)
    .bind(tipo)
    .fetch_one(conexion)
    .await?;
    Ok(n)
}

/// Crea una ruta planificada. Devuelve su id.
pub async fn crear_ruta(
    conexion: &mut MySqlConnection,
    ruta: &NuevaRuta,
    creado_por: Option<u64>,
) -> Resultado<u64> {
    let numero = siguiente_numero_servicio(&mut *conexion, &ruta.base, &ruta.tipo_vehiculo).await?;
    let r = sqlx::query(
        "INSERT INTO reparto_ruta (fecha, vehiculo_id, repartidor_id, zona_id, base, \
         tipo_vehiculo, numero_servicio, codigo_servicio, generada_automaticamente, criterio, \
         distancia_estimada_m, duracion_estimada_s, creado_en, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 'distancia_tiempo', ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(ruta.fecha)
    .bind(ruta.vehiculo_id)
    .bind(ruta.repartidor_id)
    .bind(ruta.zona_id)
    .bind(&ruta.base)
    .bind(&ruta.tipo_vehiculo)
    .bind(numero)
    .bind(codigo_servicio(&ruta.base, &ruta.tipo_vehiculo, numero))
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

/// Rutas en marcha: las que están en curso y las planificadas de ese día, por id.
pub async fn rutas_en_marcha(
    conexion: &mut MySqlConnection,
    hoy: NaiveDate,
) -> Resultado<Vec<FilaRuta>> {
    let mut q = QueryBuilder::new(SELECT_RUTA);
    q.push(" WHERE estado = 'en_curso' OR (estado = 'planificada' AND fecha = ")
        .push_bind(hoy)
        .push(") ORDER BY id");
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

/// Apunta desde dónde se inició una ruta (`panel`, `app_repartidor` o `sistema`, ADR-0023).
pub async fn marcar_iniciada_desde(
    conexion: &mut MySqlConnection,
    id: u64,
    origen: &str,
) -> Resultado<()> {
    sqlx::query("UPDATE reparto_ruta SET iniciada_desde = ? WHERE id = ?")
        .bind(origen)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Ruta en marcha vista por el simulador (ADR-0023).
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct FilaRutaSimulable {
    pub id: u64,
    pub fecha: NaiveDate,
    pub vehiculo_id: u64,
    pub estado: String,
    pub version: u32,
    /// Quién la creó; nadie si la planificó el sistema (el simulador), no una persona.
    pub creado_por: Option<u64>,
    /// `panel`, `app_repartidor`, `sistema` o nada si no se ha iniciado (o es anterior).
    pub iniciada_desde: Option<String>,
}

/// Rutas en curso y planificadas de `hoy`, por id, con lo que necesita el simulador.
pub async fn rutas_para_simular(
    conexion: &mut MySqlConnection,
    hoy: NaiveDate,
) -> Resultado<Vec<FilaRutaSimulable>> {
    Ok(sqlx::query_as::<_, FilaRutaSimulable>(
        "SELECT id, fecha, vehiculo_id, CAST(estado AS CHAR) AS estado, version, \
         creado_por, CAST(iniciada_desde AS CHAR) AS iniciada_desde \
         FROM reparto_ruta \
         WHERE estado = 'en_curso' OR (estado = 'planificada' AND fecha = ?) ORDER BY id",
    )
    .bind(hoy)
    .fetch_all(conexion)
    .await?)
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
    /// Algún intento fallido de la parada tiene foto del justificante (hoja del cliente). Las
    /// consultas que no la piden (paradas pendientes) la dejan en `false`.
    #[sqlx(default)]
    pub con_justificante: bool,
}

const SELECT_PARADA: &str = "SELECT id, ruta_id, orden, CAST(tipo AS CHAR) AS tipo, orden_id, \
     CAST(latitud AS DOUBLE) AS latitud, CAST(longitud AS DOUBLE) AS longitud, hora_estimada, \
     hora_real, CAST(estado AS CHAR) AS estado, anadida_manualmente, fuera_de_ruta, \
     EXISTS (SELECT 1 FROM reparto_intento i WHERE i.parada_id = reparto_parada.id \
     AND i.justificante_documento_id IS NOT NULL) AS con_justificante \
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
    /// Añadida a mano por alguien (RF-132), con quién la añadió.
    pub anadida_por: Option<u64>,
    /// Se avisa pero se permite (RN-25, PI-108).
    pub fuera_de_ruta: bool,
}

/// Crea una parada. Devuelve su id.
pub async fn crear_parada(
    conexion: &mut MySqlConnection,
    parada: &NuevaParada<'_>,
    creado_por: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO reparto_parada (ruta_id, orden, tipo, direccion_id, orden_id, latitud, \
         longitud, hora_estimada, anadida_manualmente, anadida_por, fuera_de_ruta, creado_en, \
         creado_por) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(parada.ruta_id)
    .bind(parada.orden)
    .bind(parada.tipo)
    .bind(parada.direccion_id)
    .bind(parada.orden_id)
    .bind(parada.latitud)
    .bind(parada.longitud)
    .bind(parada.hora_estimada)
    .bind(parada.anadida_por.is_some())
    .bind(parada.anadida_por)
    .bind(parada.fuera_de_ruta)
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

/// Prueba de entrega de un intento (RN-02). El documento va solo enmascarado (PI-112).
pub(crate) async fn guardar_prueba_entrega(
    conexion: &mut MySqlConnection,
    intento_id: u64,
    prueba: &crate::rutas::PruebaValida,
    firma_documento_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO reparto_prueba_entrega (intento_id, receptor_nombre, \
         receptor_es_destinatario, autorizacion, documento_tipo, documento_cifrado, \
         documento_metodo, firma_documento_id) VALUES (?, ?, ?, ?, ?, ?, 'manual', ?)",
    )
    .bind(intento_id)
    .bind(&prueba.nombre)
    .bind(prueba.es_destinatario)
    .bind(prueba.autorizacion.as_deref())
    .bind(prueba.tipo)
    .bind(prueba.enmascarado.as_bytes())
    .bind(firma_documento_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Paquetes de una parada con lo que se hace con cada uno: `(paquete, entregar|recoger)`.
pub async fn paquetes_con_accion(
    conexion: &mut MySqlConnection,
    parada_id: u64,
) -> Resultado<Vec<(u64, String)>> {
    Ok(sqlx::query_as(
        "SELECT paquete_id, CAST(accion AS CHAR) FROM reparto_parada_paquete \
         WHERE parada_id = ? ORDER BY paquete_id",
    )
    .bind(parada_id)
    .fetch_all(conexion)
    .await?)
}

/// Lecturas de los bultos de una ruta, de la más antigua a la más reciente:
/// `(paquete, acción)`.
pub async fn lecturas_de_ruta(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
) -> Resultado<Vec<(u64, String)>> {
    Ok(sqlx::query_as(
        "SELECT paquete_id, CAST(accion AS CHAR) FROM reparto_lectura \
         WHERE ruta_id = ? ORDER BY id",
    )
    .bind(ruta_id)
    .fetch_all(conexion)
    .await?)
}

/// Apunta la lectura del QR de un bulto (RF-21, RF-25).
pub async fn registrar_lectura(
    conexion: &mut MySqlConnection,
    paquete_id: u64,
    ruta_id: u64,
    parada_id: Option<u64>,
    usuario_id: u64,
    accion: &str,
    observaciones: Option<&str>,
) -> Resultado<(u64, DateTime<Utc>)> {
    let r = sqlx::query(
        "INSERT INTO reparto_lectura (paquete_id, ruta_id, parada_id, usuario_id, accion, \
         momento, observaciones) VALUES (?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(paquete_id)
    .bind(ruta_id)
    .bind(parada_id)
    .bind(usuario_id)
    .bind(accion)
    .bind(observaciones)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let (momento,): (DateTime<Utc>,) =
        sqlx::query_as("SELECT momento FROM reparto_lectura WHERE id = ?")
            .bind(id)
            .fetch_one(conexion)
            .await?;
    Ok((id, momento))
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

/// Resultado del último intento de entrega de cualquiera de estos paquetes.
pub async fn ultimo_intento_de_entrega(
    conexion: &mut MySqlConnection,
    paquete_ids: &[u64],
) -> Resultado<Option<String>> {
    if paquete_ids.is_empty() {
        return Ok(None);
    }
    let mut consulta = QueryBuilder::new(
        "SELECT CAST(i.resultado AS CHAR) FROM reparto_intento i \
         JOIN reparto_parada p ON p.id = i.parada_id \
         WHERE p.tipo = 'entrega' AND i.paquete_id IN (",
    );
    let mut ids = consulta.separated(", ");
    for id in paquete_ids {
        ids.push_bind(*id);
    }
    ids.push_unseparated(") ORDER BY i.momento DESC, i.id DESC LIMIT 1");
    Ok(consulta
        .build_query_scalar()
        .fetch_optional(conexion)
        .await?)
}

/// Deja libre el número de orden `desde` en una ruta: las paradas con ese número o mayor suben
/// uno (en dos pasos, para no chocar con la clave única `(ruta_id, orden)`).
pub async fn hacer_hueco(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    desde: u16,
) -> Resultado<()> {
    sqlx::query("UPDATE reparto_parada SET orden = orden + 10000 WHERE ruta_id = ? AND orden >= ?")
        .bind(ruta_id)
        .bind(desde)
        .execute(&mut *conexion)
        .await?;
    sqlx::query(
        "UPDATE reparto_parada SET orden = orden - 9999 WHERE ruta_id = ? AND orden >= 10000",
    )
    .bind(ruta_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Cambia el número de orden de una parada (para moverla a mano). Usa un número libre
/// intermedio para no chocar con la clave única.
pub async fn mover_parada(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    parada_id: u64,
    desde: u16,
    hasta: u16,
) -> Resultado<()> {
    sqlx::query("UPDATE reparto_parada SET orden = 0 WHERE id = ?")
        .bind(parada_id)
        .execute(&mut *conexion)
        .await?;
    if hasta < desde {
        sqlx::query(
            "UPDATE reparto_parada SET orden = orden + 10001 \
             WHERE ruta_id = ? AND orden >= ? AND orden < ?",
        )
        .bind(ruta_id)
        .bind(hasta)
        .bind(desde)
        .execute(&mut *conexion)
        .await?;
    } else {
        sqlx::query(
            "UPDATE reparto_parada SET orden = orden + 9999 \
             WHERE ruta_id = ? AND orden > ? AND orden <= ?",
        )
        .bind(ruta_id)
        .bind(desde)
        .bind(hasta)
        .execute(&mut *conexion)
        .await?;
    }
    sqlx::query(
        "UPDATE reparto_parada SET orden = orden - 10000 WHERE ruta_id = ? AND orden > 10000",
    )
    .bind(ruta_id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query("UPDATE reparto_parada SET orden = ? WHERE id = ?")
        .bind(hasta)
        .bind(parada_id)
        .execute(conexion)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Decisiones pendientes (RN-25, PI-108)

/// Decisión sobre una orden que no cabe en ninguna ruta sin quedar fuera de ruta.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct FilaDecision {
    pub id: u64,
    pub orden_id: u64,
    pub ruta_propuesta_id: Option<u64>,
    pub coste_m: Option<u32>,
    pub coste_pct: Option<f64>,
    pub motivo: String,
    pub estado: String,
    pub resuelta_por: Option<u64>,
    pub resuelta_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
}

const SELECT_DECISION: &str = "SELECT id, orden_id, ruta_propuesta_id, coste_m, \
     CAST(coste_pct AS DOUBLE) AS coste_pct, motivo, CAST(estado AS CHAR) AS estado, resuelta_por, \
     resuelta_en, creado_en FROM reparto_decision";

/// Crea una decisión pendiente. Devuelve su id.
pub async fn crear_decision(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    ruta_propuesta_id: Option<u64>,
    coste_m: Option<u32>,
    coste_pct: Option<f64>,
    motivo: &str,
    creado_por: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO reparto_decision (orden_id, ruta_propuesta_id, coste_m, coste_pct, motivo, \
         creado_en, creado_por) VALUES (?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(orden_id)
    .bind(ruta_propuesta_id)
    .bind(coste_m)
    .bind(coste_pct.map(|p| p.min(999.99)))
    .bind(motivo)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Decisiones, las pendientes primero y de la más antigua a la más reciente.
pub async fn listar_decisiones(
    conexion: &mut MySqlConnection,
    solo_pendientes: bool,
) -> Resultado<Vec<FilaDecision>> {
    let mut q = QueryBuilder::new(SELECT_DECISION);
    if solo_pendientes {
        q.push(" WHERE estado = 'pendiente'");
    }
    q.push(" ORDER BY estado <> 'pendiente', creado_en, id LIMIT 200");
    Ok(q.build_query_as::<FilaDecision>()
        .fetch_all(conexion)
        .await?)
}

/// Una decisión por id.
pub async fn decision_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaDecision>> {
    let mut q = QueryBuilder::new(SELECT_DECISION);
    q.push(" WHERE id = ").push_bind(id);
    if bloquear {
        q.push(" FOR UPDATE");
    }
    Ok(q.build_query_as::<FilaDecision>()
        .fetch_optional(conexion)
        .await?)
}

/// Indica si una orden tiene ya una decisión pendiente.
pub async fn decision_pendiente_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<bool> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM reparto_decision WHERE orden_id = ? AND estado = 'pendiente'",
    )
    .bind(orden_id)
    .fetch_one(conexion)
    .await?;
    Ok(n > 0)
}

/// Resuelve una decisión (aceptada o pospuesta).
pub async fn resolver_decision(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    usuario_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE reparto_decision SET estado = ?, resuelta_por = ?, resuelta_en = UTC_TIMESTAMP(3), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(usuario_id)
    .bind(usuario_id)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Alertas (RF-41, RN-14) y posiciones (PI-35)

/// Alerta de una ruta.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct FilaAlerta {
    pub id: u64,
    pub ruta_id: u64,
    pub tipo: String,
    pub momento: DateTime<Utc>,
    pub valor: Option<f64>,
    pub clave_agrupacion: String,
    pub estado: String,
    pub atendida_por: Option<u64>,
    pub atendida_en: Option<DateTime<Utc>>,
}

const SELECT_ALERTA: &str = "SELECT id, ruta_id, CAST(tipo AS CHAR) AS tipo, momento, \
     CAST(valor AS DOUBLE) AS valor, clave_agrupacion, CAST(estado AS CHAR) AS estado, \
     atendida_por, atendida_en FROM reparto_alerta";

/// Última alerta de un tipo en una ruta.
pub async fn ultima_alerta(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    tipo: &str,
) -> Resultado<Option<FilaAlerta>> {
    let mut q = QueryBuilder::new(SELECT_ALERTA);
    q.push(" WHERE ruta_id = ")
        .push_bind(ruta_id)
        .push(" AND tipo = ")
        .push_bind(tipo)
        .push(" ORDER BY id DESC LIMIT 1");
    Ok(q.build_query_as::<FilaAlerta>()
        .fetch_optional(conexion)
        .await?)
}

/// Cuántas alertas de un tipo tiene una ruta (para la clave del episodio siguiente).
pub async fn contar_alertas(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    tipo: &str,
) -> Resultado<u32> {
    let (n,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM reparto_alerta WHERE ruta_id = ? AND tipo = ?")
            .bind(ruta_id)
            .bind(tipo)
            .fetch_one(conexion)
            .await?;
    Ok(u32::try_from(n).unwrap_or(u32::MAX))
}

/// Crea una alerta, o no hace nada si ese episodio (misma clave) ya la tiene. Devuelve su id si es
/// nueva.
pub async fn crear_alerta(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    tipo: &str,
    valor: Option<f64>,
    clave: &str,
) -> Resultado<Option<u64>> {
    let r = sqlx::query(
        "INSERT IGNORE INTO reparto_alerta (ruta_id, tipo, momento, valor, clave_agrupacion, creado_en) \
         VALUES (?, ?, UTC_TIMESTAMP(3), ?, ?, UTC_TIMESTAMP(3))",
    )
    .bind(ruta_id)
    .bind(tipo)
    .bind(valor.map(|v| v.min(99_999_999.0)))
    .bind(clave)
    .execute(conexion)
    .await?;
    Ok((r.rows_affected() > 0).then(|| r.last_insert_id()))
}

/// Sube el valor de una alerta abierta si el nuevo es mayor (el desvío máximo del episodio).
pub async fn subir_valor_alerta(
    conexion: &mut MySqlConnection,
    id: u64,
    valor: f64,
) -> Resultado<()> {
    sqlx::query("UPDATE reparto_alerta SET valor = GREATEST(COALESCE(valor, 0), ?) WHERE id = ?")
        .bind(valor.min(99_999_999.0))
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Alertas, las abiertas primero y de la más reciente a la más antigua.
pub async fn listar_alertas(
    conexion: &mut MySqlConnection,
    estado: Option<&str>,
) -> Resultado<Vec<FilaAlerta>> {
    let mut q = QueryBuilder::new(SELECT_ALERTA);
    if let Some(e) = estado {
        q.push(" WHERE estado = ").push_bind(e.to_string());
    }
    q.push(" ORDER BY estado = 'cerrada', id DESC LIMIT 200");
    Ok(q.build_query_as::<FilaAlerta>().fetch_all(conexion).await?)
}

/// Una alerta por id.
pub async fn alerta_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaAlerta>> {
    let mut q = QueryBuilder::new(SELECT_ALERTA);
    q.push(" WHERE id = ").push_bind(id);
    if bloquear {
        q.push(" FOR UPDATE");
    }
    Ok(q.build_query_as::<FilaAlerta>()
        .fetch_optional(conexion)
        .await?)
}

/// Marca una alerta como vista o cerrada por un usuario.
pub async fn cambiar_estado_alerta(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    usuario_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE reparto_alerta SET estado = ?, atendida_por = ?, atendida_en = UTC_TIMESTAMP(3), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(usuario_id)
    .bind(usuario_id)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Guarda una posición de un vehículo (serie temporal: solo inserción; la misma marca de tiempo
/// no se repite).
#[allow(clippy::too_many_arguments)]
pub async fn guardar_posicion(
    conexion: &mut MySqlConnection,
    vehiculo_id: u64,
    momento: DateTime<Utc>,
    ruta_id: Option<u64>,
    latitud: f64,
    longitud: f64,
    velocidad_kmh: Option<f64>,
    origen: &str,
) -> Resultado<()> {
    sqlx::query(
        "INSERT IGNORE INTO reparto_posicion (vehiculo_id, momento, ruta_id, latitud, longitud, \
         velocidad_kmh, origen) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(vehiculo_id)
    .bind(momento)
    .bind(ruta_id)
    .bind(latitud)
    .bind(longitud)
    .bind(velocidad_kmh.map(|v| v.clamp(0.0, 9_999.0)))
    .bind(origen)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Última posición guardada de una ruta: `(momento, latitud, longitud)`.
pub async fn ultima_posicion_de_ruta(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
) -> Resultado<Option<(DateTime<Utc>, f64, f64)>> {
    Ok(sqlx::query_as(
        "SELECT momento, CAST(latitud AS DOUBLE), CAST(longitud AS DOUBLE) FROM reparto_posicion \
         WHERE ruta_id = ? ORDER BY momento DESC LIMIT 1",
    )
    .bind(ruta_id)
    .fetch_optional(conexion)
    .await?)
}

/// Pasa una ruta a otro repartidor y otra furgoneta. Sube la versión.
pub async fn cambiar_repartidor_ruta(
    conexion: &mut MySqlConnection,
    id: u64,
    repartidor_id: u64,
    vehiculo_id: u64,
    usuario_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE reparto_ruta SET repartidor_id = ?, vehiculo_id = ?, version = version + 1, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(repartidor_id)
    .bind(vehiculo_id)
    .bind(usuario_id)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Foto del justificante más reciente de una parada: (documento, intento).
pub(crate) async fn justificante_de_parada(
    conexion: &mut MySqlConnection,
    parada_id: u64,
) -> Resultado<Option<(u64, u64)>> {
    Ok(sqlx::query_as(
        "SELECT justificante_documento_id, id FROM reparto_intento \
         WHERE parada_id = ? AND justificante_documento_id IS NOT NULL \
         ORDER BY id DESC LIMIT 1",
    )
    .bind(parada_id)
    .fetch_optional(conexion)
    .await?)
}

/// Apunta la foto del justificante en los intentos fallidos de una parada.
pub(crate) async fn guardar_justificante(
    conexion: &mut MySqlConnection,
    intentos: &[u64],
    documento_id: u64,
) -> Resultado<()> {
    for id in intentos {
        sqlx::query("UPDATE reparto_intento SET justificante_documento_id = ? WHERE id = ?")
            .bind(documento_id)
            .bind(id)
            .execute(&mut *conexion)
            .await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Servicios por punto (hoja del cliente, 21 dic 2026; ADR-0027)
// ---------------------------------------------------------------------------------------------

/// Servicio guardado, con el código de su ruta del día si la tiene.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaServicio {
    pub punto_id: u64,
    pub codigo: u32,
    pub fecha: NaiveDate,
    pub tipo: String,
    pub vehiculo_id: u64,
    pub ruta_fija_id: Option<u64>,
    pub ruta_id: Option<u64>,
    pub ruta_codigo: Option<String>,
    pub observaciones: Option<String>,
}

const SELECT_SERVICIO: &str = "SELECT s.punto_id, s.codigo, s.fecha, CAST(s.tipo AS CHAR) AS tipo, \
     s.vehiculo_id, s.ruta_fija_id, s.ruta_id, r.codigo_servicio AS ruta_codigo, s.observaciones \
     FROM reparto_servicio s LEFT JOIN reparto_ruta r ON r.id = s.ruta_id";

/// Datos de un servicio, ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosServicio<'a> {
    pub fecha: NaiveDate,
    pub tipo: &'a str,
    pub vehiculo_id: u64,
    pub ruta_fija_id: Option<u64>,
    pub ruta_id: Option<u64>,
    pub observaciones: Option<&'a str>,
}

/// Campos por los que se puede ordenar el listado de servicios (ADR-0010).
pub(crate) const ORDEN_SERVICIOS: &[nucleo::orden::CampoOrden] = &[
    nucleo::orden::CampoOrden {
        nombre: "fecha",
        columna: "s.fecha",
    },
    nucleo::orden::CampoOrden {
        nombre: "punto",
        columna: "s.punto_id",
    },
    nucleo::orden::CampoOrden {
        nombre: "codigo",
        columna: "s.codigo",
    },
    nucleo::orden::CampoOrden {
        nombre: "tipo",
        columna: "s.tipo",
    },
    nucleo::orden::CampoOrden {
        nombre: "vehiculo",
        columna: "s.vehiculo_id",
    },
];

/// Filtros del listado de servicios.
#[derive(Debug, Clone, Default)]
pub struct FiltroServicios {
    pub orden: nucleo::orden::Orden,
    pub punto_id: Option<u64>,
    pub vehiculo_id: Option<u64>,
    pub ruta_fija_id: Option<u64>,
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar_servicios(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroServicios) {
    consulta.push(" WHERE 1 = 1");
    if let Some(p) = f.punto_id {
        consulta.push(" AND s.punto_id = ").push_bind(p);
    }
    if let Some(v) = f.vehiculo_id {
        consulta.push(" AND s.vehiculo_id = ").push_bind(v);
    }
    if let Some(r) = f.ruta_fija_id {
        consulta.push(" AND s.ruta_fija_id = ").push_bind(r);
    }
    if let Some(d) = f.desde {
        consulta.push(" AND s.fecha >= ").push_bind(d);
    }
    if let Some(h) = f.hasta {
        consulta.push(" AND s.fecha <= ").push_bind(h);
    }
}

pub async fn listar_servicios(
    conexion: &mut MySqlConnection,
    f: &FiltroServicios,
) -> Resultado<(Vec<FilaServicio>, u64)> {
    let mut contar = QueryBuilder::new("SELECT COUNT(*) FROM reparto_servicio s");
    filtrar_servicios(&mut contar, f);
    let total: i64 = contar
        .build_query_scalar()
        .fetch_one(&mut *conexion)
        .await?;
    let mut consulta = QueryBuilder::new(SELECT_SERVICIO);
    filtrar_servicios(&mut consulta, f);
    consulta
        .push(" ORDER BY ")
        .push(f.orden.sql("s.fecha DESC, s.punto_id, s.codigo DESC"))
        .push(" LIMIT ")
        .push_bind(f.limite)
        .push(" OFFSET ")
        .push_bind(f.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaServicio>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

pub async fn servicio_por_clave(
    conexion: &mut MySqlConnection,
    punto_id: u64,
    codigo: u32,
    bloquear: bool,
) -> Resultado<Option<FilaServicio>> {
    if bloquear {
        sqlx::query(
            "SELECT codigo FROM reparto_servicio WHERE punto_id = ? AND codigo = ? FOR UPDATE",
        )
        .bind(punto_id)
        .bind(codigo)
        .fetch_optional(&mut *conexion)
        .await?;
    }
    let mut consulta = QueryBuilder::new(SELECT_SERVICIO);
    consulta
        .push(" WHERE s.punto_id = ")
        .push_bind(punto_id)
        .push(" AND s.codigo = ")
        .push_bind(codigo);
    Ok(consulta
        .build_query_as::<FilaServicio>()
        .fetch_optional(conexion)
        .await?)
}

/// Siguiente número de servicio del punto. Bloquea los servicios del punto hasta el final de la
/// transacción, para que dos altas a la vez no se lleven el mismo número.
pub async fn siguiente_codigo_servicio(
    conexion: &mut MySqlConnection,
    punto_id: u64,
) -> Resultado<u32> {
    let maximo: Option<u32> = sqlx::query_scalar(
        "SELECT codigo FROM reparto_servicio WHERE punto_id = ? ORDER BY codigo DESC LIMIT 1 \
         FOR UPDATE",
    )
    .bind(punto_id)
    .fetch_optional(conexion)
    .await?;
    Ok(maximo.unwrap_or(0) + 1)
}

pub async fn crear_servicio(
    conexion: &mut MySqlConnection,
    punto_id: u64,
    codigo: u32,
    d: &DatosServicio<'_>,
    usuario: Option<u64>,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO reparto_servicio (punto_id, codigo, fecha, tipo, vehiculo_id, ruta_fija_id, \
         ruta_id, observaciones, creado_por) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(punto_id)
    .bind(codigo)
    .bind(d.fecha)
    .bind(d.tipo)
    .bind(d.vehiculo_id)
    .bind(d.ruta_fija_id)
    .bind(d.ruta_id)
    .bind(d.observaciones)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(())
}

pub async fn modificar_servicio(
    conexion: &mut MySqlConnection,
    punto_id: u64,
    codigo: u32,
    d: &DatosServicio<'_>,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE reparto_servicio SET fecha = ?, tipo = ?, vehiculo_id = ?, ruta_fija_id = ?, \
         ruta_id = ?, observaciones = ?, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE punto_id = ? AND codigo = ?",
    )
    .bind(d.fecha)
    .bind(d.tipo)
    .bind(d.vehiculo_id)
    .bind(d.ruta_fija_id)
    .bind(d.ruta_id)
    .bind(d.observaciones)
    .bind(usuario)
    .bind(punto_id)
    .bind(codigo)
    .execute(conexion)
    .await?;
    Ok(())
}

pub async fn eliminar_servicio(
    conexion: &mut MySqlConnection,
    punto_id: u64,
    codigo: u32,
) -> Resultado<()> {
    sqlx::query("DELETE FROM reparto_servicio WHERE punto_id = ? AND codigo = ?")
        .bind(punto_id)
        .bind(codigo)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Indica si la ruta del día ya tiene un servicio en el punto.
pub async fn ruta_tiene_servicio_en(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    punto_id: u64,
) -> Resultado<bool> {
    Ok(sqlx::query_scalar::<_, u32>(
        "SELECT codigo FROM reparto_servicio WHERE ruta_id = ? AND punto_id = ? LIMIT 1",
    )
    .bind(ruta_id)
    .bind(punto_id)
    .fetch_optional(conexion)
    .await?
    .is_some())
}
