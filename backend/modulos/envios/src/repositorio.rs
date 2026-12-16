//! Acceso a datos de las órdenes de envío.
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `envios_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública.
//!
//! Todas las funciones reciben la conexión del llamante para ejecutarse dentro de su transacción.

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::Resultado;
use sqlx::{MySql, MySqlConnection, QueryBuilder};

use crate::dominio::DestinoValido;

/// Orden de envío guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaOrden {
    pub id: u64,
    pub codigo: String,
    pub pedido_id: u64,
    pub pedido_codigo: String,
    pub cliente_usuario_id: Option<u64>,
    pub origen: String,
    pub almacen_id: Option<u64>,
    pub unidades: u32,
    pub destinatario: String,
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    pub pais: String,
    pub plazo_entrega: NaiveDate,
    pub estado: String,
    pub creado_en: DateTime<Utc>,
    pub actualizado_en: Option<DateTime<Utc>>,
}

const SELECT_ORDEN: &str = "SELECT id, codigo, pedido_id, pedido_codigo, cliente_usuario_id, \
     CAST(origen AS CHAR) AS origen, almacen_id, unidades, destinatario, linea1, linea2, \
     codigo_postal, localidad, provincia, pais, plazo_entrega, CAST(estado AS CHAR) AS estado, \
     creado_en, actualizado_en FROM envios_orden";

/// Datos de una orden nueva ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosOrden<'a> {
    pub pedido_id: u64,
    pub pedido_codigo: &'a str,
    pub cliente_usuario_id: Option<u64>,
    pub origen: &'a str,
    pub almacen_id: Option<u64>,
    pub unidades: u32,
    pub destino: &'a DestinoValido,
    pub direccion_destino_id: Option<u64>,
    pub plazo_entrega: NaiveDate,
    pub estado: &'a str,
}

/// Inserta una orden con la fecha de ahora y le pone su código `ENV-2026-000123`.
/// Devuelve su id y su código.
pub async fn crear_orden(
    conexion: &mut MySqlConnection,
    datos: &DatosOrden<'_>,
    creado_por: u64,
) -> Resultado<(u64, String)> {
    // Código provisional único y, ya con el id, el definitivo (como en pedidos).
    let r = sqlx::query(
        "INSERT INTO envios_orden \
         (codigo, pedido_id, pedido_codigo, cliente_usuario_id, origen, almacen_id, unidades, \
          destinatario, linea1, linea2, codigo_postal, localidad, provincia, pais, \
          direccion_destino_id, plazo_entrega, estado, creado_en, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, \
                 ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(datos.pedido_id)
    .bind(datos.pedido_codigo)
    .bind(datos.cliente_usuario_id)
    .bind(datos.origen)
    .bind(datos.almacen_id)
    .bind(datos.unidades)
    .bind(&datos.destino.destinatario)
    .bind(&datos.destino.linea1)
    .bind(&datos.destino.linea2)
    .bind(&datos.destino.codigo_postal)
    .bind(&datos.destino.localidad)
    .bind(&datos.destino.provincia)
    .bind(&datos.destino.pais)
    .bind(datos.direccion_destino_id)
    .bind(datos.plazo_entrega)
    .bind(datos.estado)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let (creado_en,): (DateTime<Utc>,) =
        sqlx::query_as("SELECT creado_en FROM envios_orden WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *conexion)
            .await?;
    let codigo = crate::dominio::codigo_orden(chrono::Datelike::year(&creado_en), id);
    sqlx::query("UPDATE envios_orden SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo))
}

/// Una orden por su identificador; con `bloquear`, la fila queda bloqueada hasta el final de la
/// transacción.
pub async fn orden_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaOrden>> {
    let mut consulta = QueryBuilder::new(SELECT_ORDEN);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaOrden>()
        .fetch_optional(conexion)
        .await?)
}

/// La orden más reciente de un pedido, por el id del pedido.
pub async fn ultima_orden_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
) -> Resultado<Option<FilaOrden>> {
    let mut consulta = QueryBuilder::new(SELECT_ORDEN);
    consulta
        .push(" WHERE pedido_id = ")
        .push_bind(pedido_id)
        .push(" ORDER BY id DESC LIMIT 1");
    Ok(consulta
        .build_query_as::<FilaOrden>()
        .fetch_optional(conexion)
        .await?)
}

/// La orden más reciente de un pedido, por su número (`PED-2026-000123`).
pub async fn ultima_orden_por_numero_pedido(
    conexion: &mut MySqlConnection,
    numero: &str,
) -> Resultado<Option<FilaOrden>> {
    let mut consulta = QueryBuilder::new(SELECT_ORDEN);
    consulta
        .push(" WHERE pedido_codigo = ")
        .push_bind(numero.to_string())
        .push(" ORDER BY id DESC LIMIT 1");
    Ok(consulta
        .build_query_as::<FilaOrden>()
        .fetch_optional(conexion)
        .await?)
}

/// Las órdenes de varios pedidos, de la más antigua a la más reciente.
pub async fn ordenes_de_pedidos(
    conexion: &mut MySqlConnection,
    pedidos: &[u64],
) -> Resultado<Vec<FilaOrden>> {
    if pedidos.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_ORDEN);
    consulta.push(" WHERE pedido_id IN (");
    let mut separados = consulta.separated(", ");
    for id in pedidos {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY id");
    Ok(consulta
        .build_query_as::<FilaOrden>()
        .fetch_all(conexion)
        .await?)
}

/// Filtros del listado de órdenes.
#[derive(Debug, Clone, Default)]
pub struct FiltroOrdenes<'a> {
    pub estado: Option<&'a str>,
    /// Patrón `LIKE` ya escapado: busca en el código de la orden, el número de pedido, el
    /// destinatario, la localidad y el código postal.
    pub patron: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_ordenes(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroOrdenes<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(estado) = filtro.estado {
        consulta
            .push(" AND estado = ")
            .push_bind(estado.to_string());
    }
    if let Some(patron) = filtro.patron {
        consulta.push(" AND (");
        for (i, columna) in [
            "codigo",
            "pedido_codigo",
            "destinatario",
            "localidad",
            "codigo_postal",
        ]
        .into_iter()
        .enumerate()
        {
            if i > 0 {
                consulta.push(" OR ");
            }
            consulta
                .push(columna)
                .push(" LIKE ")
                .push_bind(patron.to_string());
        }
        consulta.push(")");
    }
}

/// Página del listado de órdenes, de la más reciente a la más antigua, y el total del filtro.
pub async fn listar_ordenes(
    conexion: &mut MySqlConnection,
    filtro: &FiltroOrdenes<'_>,
) -> Resultado<(Vec<FilaOrden>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM envios_orden");
    condiciones_ordenes(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_ORDEN);
    condiciones_ordenes(&mut consulta, filtro);
    consulta
        .push(" ORDER BY creado_en DESC, id DESC LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaOrden>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Cambia el estado de una orden.
pub async fn cambiar_estado(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_orden SET estado = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Historial
// ---------------------------------------------------------------------------------------------

/// Evento del historial de una orden.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaEvento {
    pub id: u64,
    pub orden_id: u64,
    pub estado: String,
    pub momento: DateTime<Utc>,
    pub usuario_id: Option<u64>,
    pub nota: Option<String>,
}

/// Apunta un evento en el historial de una orden (solo inserción, RF-25).
pub async fn apuntar_evento(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    estado: &str,
    usuario_id: Option<u64>,
    nota: Option<&str>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_orden_evento (orden_id, estado, momento, usuario_id, nota) \
         VALUES (?, ?, UTC_TIMESTAMP(3), ?, ?)",
    )
    .bind(orden_id)
    .bind(estado)
    .bind(usuario_id)
    .bind(nota)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Historial de una orden, del más antiguo al más reciente.
pub async fn eventos_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Vec<FilaEvento>> {
    Ok(sqlx::query_as::<_, FilaEvento>(
        "SELECT id, orden_id, CAST(estado AS CHAR) AS estado, momento, usuario_id, nota \
         FROM envios_orden_evento WHERE orden_id = ? ORDER BY momento, id",
    )
    .bind(orden_id)
    .fetch_all(conexion)
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Envíos de particulares: tipos de paquete, tarifas, envíos, paquetes y trazabilidad (HU-87)
// ---------------------------------------------------------------------------------------------

/// Tipo de paquete de alta, con el precio más bajo de sus tarifas a domicilio vigentes.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaTipoPaquete {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub peso_max_g: Option<u32>,
    pub largo_max_mm: Option<u32>,
    pub ancho_max_mm: Option<u32>,
    pub alto_max_mm: Option<u32>,
    pub precio_desde_cent: Option<i64>,
    pub moneda: Option<String>,
}

const SELECT_TIPO: &str = "SELECT t.id, t.codigo, t.nombre, t.peso_max_g, t.largo_max_mm, \
     t.ancho_max_mm, t.alto_max_mm, \
     (SELECT MIN(f.precio_cent) FROM envios_tarifa f WHERE f.tipo_paquete_id = t.id \
        AND f.modalidad = 'domicilio' AND f.vigente_desde <= ? \
        AND (f.vigente_hasta IS NULL OR f.vigente_hasta >= ?)) AS precio_desde_cent, \
     (SELECT MIN(f.moneda) FROM envios_tarifa f WHERE f.tipo_paquete_id = t.id \
        AND f.modalidad = 'domicilio') AS moneda \
     FROM envios_tipo_paquete t";

/// Tipos de paquete de alta, de menor a mayor peso máximo.
pub async fn tipos_paquete_de_alta(
    conexion: &mut MySqlConnection,
    hoy: NaiveDate,
) -> Resultado<Vec<FilaTipoPaquete>> {
    let mut consulta = QueryBuilder::new(SELECT_TIPO);
    consulta.push(" WHERE t.estado = 'alta' ORDER BY t.peso_max_g, t.codigo");
    Ok(consulta
        .build_query_as::<FilaTipoPaquete>()
        .bind(hoy)
        .bind(hoy)
        .fetch_all(conexion)
        .await?)
}

/// Un tipo de paquete de alta por su código.
pub async fn tipo_paquete_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
    hoy: NaiveDate,
) -> Resultado<Option<FilaTipoPaquete>> {
    let mut consulta = QueryBuilder::new(SELECT_TIPO);
    consulta.push(" WHERE t.estado = 'alta' AND t.codigo = ?");
    Ok(consulta
        .build_query_as::<FilaTipoPaquete>()
        .bind(hoy)
        .bind(hoy)
        .bind(codigo.to_string())
        .fetch_optional(conexion)
        .await?)
}

/// Tarifa aplicable.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaTarifa {
    pub id: u64,
    pub precio_cent: i64,
    pub moneda: String,
}

/// Tarifa vigente hoy para un tipo, una modalidad y un peso. Los tramos van de
/// `peso_desde_g` (sin incluir) a `peso_hasta_g` (incluido); si se solapan, la más barata.
pub async fn tarifa_vigente(
    conexion: &mut MySqlConnection,
    tipo_paquete_id: u64,
    modalidad: &str,
    peso_g: u32,
    hoy: NaiveDate,
) -> Resultado<Option<FilaTarifa>> {
    Ok(sqlx::query_as::<_, FilaTarifa>(
        "SELECT id, precio_cent, moneda FROM envios_tarifa \
         WHERE tipo_paquete_id = ? AND modalidad = ? AND peso_desde_g < ? \
           AND (peso_hasta_g IS NULL OR peso_hasta_g >= ?) \
           AND vigente_desde <= ? AND (vigente_hasta IS NULL OR vigente_hasta >= ?) \
         ORDER BY precio_cent, id LIMIT 1",
    )
    .bind(tipo_paquete_id)
    .bind(modalidad)
    .bind(peso_g)
    .bind(peso_g)
    .bind(hoy)
    .bind(hoy)
    .fetch_optional(conexion)
    .await?)
}

/// Datos de un envío nuevo ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosEnvio<'a> {
    pub etiqueta: &'a str,
    pub cliente_id: Option<u64>,
    pub pedido_id: Option<u64>,
    pub remitente_nombre: &'a str,
    pub direccion_origen_id: Option<u64>,
    pub destinatario_nombre: &'a str,
    pub destinatario_telefono: Option<&'a str>,
    pub destinatario_email: Option<&'a str>,
    pub direccion_destino_id: Option<u64>,
    pub punto_destino_id: Option<u64>,
    pub tarifa_id: Option<u64>,
    pub precio_cent: Option<i64>,
    pub moneda: &'a str,
    pub estado: &'a str,
    pub fecha_estimada: Option<NaiveDate>,
}

/// Inserta un envío y le pone su código de seguimiento `AMS-2026-000123`.
pub async fn crear_envio(
    conexion: &mut MySqlConnection,
    d: &DatosEnvio<'_>,
    creado_por: u64,
) -> Resultado<(u64, String)> {
    let r = sqlx::query(
        "INSERT INTO envios_envio \
         (codigo_seguimiento, etiqueta, cliente_id, pedido_id, remitente_nombre, \
          direccion_origen_id, destinatario_nombre, destinatario_telefono, destinatario_email, \
          direccion_destino_id, punto_destino_id, tarifa_id, precio_cent, moneda, pagado, \
          estado_codigo, fecha_estimada, creado_en, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, \
                 ?, ?, ?, FALSE, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(d.etiqueta)
    .bind(d.cliente_id)
    .bind(d.pedido_id)
    .bind(d.remitente_nombre)
    .bind(d.direccion_origen_id)
    .bind(d.destinatario_nombre)
    .bind(d.destinatario_telefono)
    .bind(d.destinatario_email)
    .bind(d.direccion_destino_id)
    .bind(d.punto_destino_id)
    .bind(d.tarifa_id)
    .bind(d.precio_cent)
    .bind(d.moneda)
    .bind(d.estado)
    .bind(d.fecha_estimada)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let (creado_en,): (DateTime<Utc>,) =
        sqlx::query_as("SELECT creado_en FROM envios_envio WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *conexion)
            .await?;
    let codigo = crate::envio::codigo_seguimiento(chrono::Datelike::year(&creado_en), id);
    sqlx::query("UPDATE envios_envio SET codigo_seguimiento = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo))
}

/// Inserta un paquete del envío y le pone su QR `PAQ-2026-000123`. Devuelve su id y su QR.
pub async fn crear_paquete(
    conexion: &mut MySqlConnection,
    envio_id: u64,
    tipo_paquete_id: u64,
    peso_g: u32,
    estado: &str,
    creado_por: u64,
) -> Resultado<(u64, String)> {
    let r = sqlx::query(
        "INSERT INTO envios_paquete (envio_id, codigo_qr, tipo_paquete_id, peso_g, estado_codigo, \
          creado_en, creado_por) \
         VALUES (?, CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 30)), ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(envio_id)
    .bind(tipo_paquete_id)
    .bind(peso_g)
    .bind(estado)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let qr = crate::envio::codigo_qr(chrono::Datelike::year(&Utc::now()), id);
    sqlx::query("UPDATE envios_paquete SET codigo_qr = ? WHERE id = ?")
        .bind(&qr)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, qr))
}

/// Apunta un evento de trazabilidad en todos los paquetes de un envío (solo inserción, RF-25).
/// `origen`: `app_repartidor`, `panel`, `punto_recogida`, `almacen`, `cinta` o `sistema`.
pub async fn apuntar_evento_envio(
    conexion: &mut MySqlConnection,
    envio_id: u64,
    estado: &str,
    origen: &str,
    usuario_id: Option<u64>,
    observaciones: Option<&str>,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO envios_evento (paquete_id, estado_codigo, momento, origen, usuario_id, \
          observaciones) \
         SELECT id, ?, UTC_TIMESTAMP(3), ?, ?, ? FROM envios_paquete WHERE envio_id = ?",
    )
    .bind(estado)
    .bind(origen)
    .bind(usuario_id)
    .bind(observaciones)
    .bind(envio_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Envío guardado, con los datos de su primer paquete.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaEnvio {
    pub id: u64,
    pub codigo_seguimiento: String,
    pub etiqueta: String,
    pub cliente_id: Option<u64>,
    pub pedido_id: Option<u64>,
    pub remitente_nombre: String,
    pub direccion_origen_id: Option<u64>,
    pub destinatario_nombre: String,
    pub destinatario_telefono: Option<String>,
    pub destinatario_email: Option<String>,
    pub direccion_destino_id: Option<u64>,
    pub precio_cent: Option<i64>,
    pub moneda: String,
    pub pagado: bool,
    pub estado_codigo: String,
    pub fecha_estimada: Option<NaiveDate>,
    pub entregado_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
    pub actualizado_en: Option<DateTime<Utc>>,
    pub tipo_paquete: Option<String>,
    pub peso_g: Option<u32>,
    pub codigo_qr: Option<String>,
}

const SELECT_ENVIO: &str = "SELECT e.id, e.codigo_seguimiento, CAST(e.etiqueta AS CHAR) AS etiqueta, \
     e.cliente_id, e.pedido_id, e.remitente_nombre, e.direccion_origen_id, e.destinatario_nombre, \
     e.destinatario_telefono, e.destinatario_email, e.direccion_destino_id, e.precio_cent, \
     e.moneda, e.pagado, e.estado_codigo, e.fecha_estimada, e.entregado_en, e.creado_en, \
     e.actualizado_en, \
     (SELECT t.codigo FROM envios_paquete p JOIN envios_tipo_paquete t ON t.id = p.tipo_paquete_id \
        WHERE p.envio_id = e.id ORDER BY p.id LIMIT 1) AS tipo_paquete, \
     (SELECT p.peso_g FROM envios_paquete p WHERE p.envio_id = e.id ORDER BY p.id LIMIT 1) AS peso_g, \
     (SELECT p.codigo_qr FROM envios_paquete p WHERE p.envio_id = e.id ORDER BY p.id LIMIT 1) AS codigo_qr \
     FROM envios_envio e";

/// Un envío por su identificador; con `bloquear`, la fila queda bloqueada.
pub async fn envio_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaEnvio>> {
    let mut consulta = QueryBuilder::new(SELECT_ENVIO);
    consulta.push(" WHERE e.id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaEnvio>()
        .fetch_optional(conexion)
        .await?)
}

/// Un envío por su código de seguimiento.
pub async fn envio_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<FilaEnvio>> {
    let mut consulta = QueryBuilder::new(SELECT_ENVIO);
    consulta
        .push(" WHERE e.codigo_seguimiento = ")
        .push_bind(codigo.to_string());
    Ok(consulta
        .build_query_as::<FilaEnvio>()
        .fetch_optional(conexion)
        .await?)
}

/// Filtros del listado de envíos.
#[derive(Debug, Clone, Default)]
pub struct FiltroEnvios<'a> {
    pub cliente_id: Option<u64>,
    pub etiqueta: Option<&'a str>,
    pub estado: Option<&'a str>,
    /// Patrón `LIKE` ya escapado: código de seguimiento, remitente o destinatario.
    pub patron: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_envios(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroEnvios<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(c) = f.cliente_id {
        consulta.push(" AND e.cliente_id = ").push_bind(c);
    }
    if let Some(et) = f.etiqueta {
        consulta
            .push(" AND e.etiqueta = ")
            .push_bind(et.to_string());
    }
    if let Some(es) = f.estado {
        consulta
            .push(" AND e.estado_codigo = ")
            .push_bind(es.to_string());
    }
    if let Some(p) = f.patron {
        consulta
            .push(" AND (e.codigo_seguimiento LIKE ")
            .push_bind(p.to_string())
            .push(" OR e.remitente_nombre LIKE ")
            .push_bind(p.to_string())
            .push(" OR e.destinatario_nombre LIKE ")
            .push_bind(p.to_string())
            .push(")");
    }
}

/// Página de envíos, del más reciente al más antiguo, y el total del filtro.
pub async fn listar_envios(
    conexion: &mut MySqlConnection,
    f: &FiltroEnvios<'_>,
) -> Resultado<(Vec<FilaEnvio>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM envios_envio e");
    condiciones_envios(&mut cuenta, f);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    let mut consulta = QueryBuilder::new(SELECT_ENVIO);
    condiciones_envios(&mut consulta, f);
    consulta
        .push(" ORDER BY e.creado_en DESC, e.id DESC LIMIT ")
        .push_bind(f.limite)
        .push(" OFFSET ")
        .push_bind(f.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaEnvio>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Cambia el estado de un envío y de todos sus paquetes.
pub async fn cambiar_estado_envio(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    entregado: bool,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_envio SET estado_codigo = ?, \
         entregado_en = IF(?, UTC_TIMESTAMP(3), entregado_en), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(entregado)
    .bind(actualizado_por)
    .bind(id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query(
        "UPDATE envios_paquete SET estado_codigo = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE envio_id = ?",
    )
    .bind(estado)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Marca un envío como pagado (copia del pago confirmado, **[PROVISIONAL] PI-112**).
pub async fn marcar_envio_pagado(
    conexion: &mut MySqlConnection,
    id: u64,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_envio SET pagado = TRUE, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Paso de la trazabilidad de un envío (el de su primer paquete).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaEventoEnvio {
    pub estado_codigo: String,
    pub momento: DateTime<Utc>,
    pub origen: String,
    pub usuario_id: Option<u64>,
    pub observaciones: Option<String>,
}

/// Trazabilidad de un envío, del paso más antiguo al más reciente.
pub async fn eventos_de_envio(
    conexion: &mut MySqlConnection,
    envio_id: u64,
) -> Resultado<Vec<FilaEventoEnvio>> {
    Ok(sqlx::query_as::<_, FilaEventoEnvio>(
        "SELECT v.estado_codigo, v.momento, CAST(v.origen AS CHAR) AS origen, v.usuario_id, \
         v.observaciones FROM envios_evento v \
         WHERE v.paquete_id = (SELECT MIN(p.id) FROM envios_paquete p WHERE p.envio_id = ?) \
         ORDER BY v.momento, v.id",
    )
    .bind(envio_id)
    .fetch_all(conexion)
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Mantenimiento de tarifas (RF-24, PI-15) [PROVISIONAL · PI-15]
// ---------------------------------------------------------------------------------------------

/// Tramo de tarifa con su tipo de paquete.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaTramoTarifa {
    pub id: u64,
    pub tipo_codigo: String,
    pub tipo_nombre: String,
    pub modalidad: String,
    pub peso_desde_g: u32,
    pub peso_hasta_g: Option<u32>,
    pub precio_cent: i64,
    pub moneda: String,
    pub vigente_desde: NaiveDate,
    pub vigente_hasta: Option<NaiveDate>,
}

const SELECT_TRAMO: &str = "SELECT t.id, p.codigo AS tipo_codigo, p.nombre AS tipo_nombre, \
     CAST(t.modalidad AS CHAR) AS modalidad, t.peso_desde_g, t.peso_hasta_g, t.precio_cent, \
     t.moneda, t.vigente_desde, t.vigente_hasta \
     FROM envios_tarifa t JOIN envios_tipo_paquete p ON p.id = t.tipo_paquete_id";

/// Tramos de tarifa; con `solo_vigentes`, los que valen hoy o más adelante.
pub async fn listar_tramos(
    conexion: &mut MySqlConnection,
    solo_vigentes: bool,
    hoy: NaiveDate,
) -> Resultado<Vec<FilaTramoTarifa>> {
    let mut q = QueryBuilder::<MySql>::new(SELECT_TRAMO);
    if solo_vigentes {
        q.push(" WHERE t.vigente_hasta IS NULL OR t.vigente_hasta >= ")
            .push_bind(hoy);
    }
    q.push(" ORDER BY p.codigo, t.modalidad, t.vigente_desde, t.peso_desde_g, t.id");
    Ok(q.build_query_as::<FilaTramoTarifa>()
        .fetch_all(conexion)
        .await?)
}

/// Un tramo por su id, bloqueado para modificarlo.
pub async fn tramo_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaTramoTarifa>> {
    let mut q = QueryBuilder::<MySql>::new(SELECT_TRAMO);
    q.push(" WHERE t.id = ").push_bind(id).push(" FOR UPDATE");
    Ok(q.build_query_as::<FilaTramoTarifa>()
        .fetch_optional(conexion)
        .await?)
}

/// Datos de un tramo nuevo ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosTramo<'a> {
    pub tipo_paquete_id: u64,
    pub modalidad: &'a str,
    pub peso_desde_g: u32,
    pub peso_hasta_g: Option<u32>,
    pub precio_cent: i64,
    pub moneda: &'a str,
    pub vigente_desde: NaiveDate,
}

/// ¿Hay otro tramo del mismo tipo y modalidad que se solape en peso y en fechas?
pub async fn tramo_solapado(conexion: &mut MySqlConnection, d: &DatosTramo<'_>) -> Resultado<bool> {
    let hasta = d.peso_hasta_g.unwrap_or(u32::MAX);
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM envios_tarifa \
         WHERE tipo_paquete_id = ? AND modalidad = ? \
           AND peso_desde_g < ? AND (peso_hasta_g IS NULL OR peso_hasta_g > ?) \
           AND (vigente_hasta IS NULL OR vigente_hasta >= ?)",
    )
    .bind(d.tipo_paquete_id)
    .bind(d.modalidad)
    .bind(hasta)
    .bind(d.peso_desde_g)
    .bind(d.vigente_desde)
    .fetch_one(conexion)
    .await?;
    Ok(n > 0)
}

/// Inserta un tramo y devuelve su id.
pub async fn crear_tramo(
    conexion: &mut MySqlConnection,
    d: &DatosTramo<'_>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_tarifa (tipo_paquete_id, modalidad, peso_desde_g, peso_hasta_g, \
         precio_cent, moneda, vigente_desde, creado_en, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(d.tipo_paquete_id)
    .bind(d.modalidad)
    .bind(d.peso_desde_g)
    .bind(d.peso_hasta_g)
    .bind(d.precio_cent)
    .bind(d.moneda)
    .bind(d.vigente_desde)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Cierra la vigencia de un tramo: deja de valer después de `hasta`.
pub async fn cerrar_tramo(
    conexion: &mut MySqlConnection,
    id: u64,
    hasta: NaiveDate,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_tarifa SET vigente_hasta = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(hasta)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Credenciales de la API para empresas (RL2 §3) [PROVISIONAL · PI-121, PI-123]
// ---------------------------------------------------------------------------------------------

/// Credencial de la API (sin la clave).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaCredencial {
    pub id: u64,
    pub cliente_id: u64,
    pub nombre: String,
    pub prefijo: String,
    pub estado: String,
    pub ultimo_uso_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
    pub revocada_en: Option<DateTime<Utc>>,
}

const SELECT_CREDENCIAL: &str = "SELECT id, cliente_id, nombre, prefijo, CAST(estado AS CHAR) AS estado, \
     ultimo_uso_en, creado_en, revocada_en FROM envios_credencial_api";

/// Inserta una credencial y devuelve su id.
pub async fn crear_credencial(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    nombre: &str,
    prefijo: &str,
    clave_hash: &str,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_credencial_api (cliente_id, nombre, prefijo, clave_hash, creado_en, \
         creado_por) VALUES (?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(cliente_id)
    .bind(nombre)
    .bind(prefijo)
    .bind(clave_hash)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Credenciales activas de un cliente.
pub async fn credenciales_activas(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<i64> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM envios_credencial_api WHERE cliente_id = ? AND estado = 'activa'",
    )
    .bind(cliente_id)
    .fetch_one(conexion)
    .await?;
    Ok(n)
}

/// Credenciales, de un cliente o de todos, de la más reciente a la más antigua.
pub async fn listar_credenciales(
    conexion: &mut MySqlConnection,
    cliente_id: Option<u64>,
) -> Resultado<Vec<FilaCredencial>> {
    let mut q = QueryBuilder::<MySql>::new(SELECT_CREDENCIAL);
    if let Some(c) = cliente_id {
        q.push(" WHERE cliente_id = ").push_bind(c);
    }
    q.push(" ORDER BY id DESC LIMIT 500");
    Ok(q.build_query_as::<FilaCredencial>()
        .fetch_all(conexion)
        .await?)
}

/// Una credencial por su id; con `bloquear`, para modificarla.
pub async fn credencial_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaCredencial>> {
    let mut q = QueryBuilder::<MySql>::new(SELECT_CREDENCIAL);
    q.push(" WHERE id = ").push_bind(id);
    if bloquear {
        q.push(" FOR UPDATE");
    }
    Ok(q.build_query_as::<FilaCredencial>()
        .fetch_optional(conexion)
        .await?)
}

/// Credencial activa con ese hash de clave.
pub async fn credencial_activa_por_hash(
    conexion: &mut MySqlConnection,
    clave_hash: &str,
) -> Resultado<Option<FilaCredencial>> {
    let mut q = QueryBuilder::<MySql>::new(SELECT_CREDENCIAL);
    q.push(" WHERE estado = 'activa' AND clave_hash = ")
        .push_bind(clave_hash);
    Ok(q.build_query_as::<FilaCredencial>()
        .fetch_optional(conexion)
        .await?)
}

/// Apunta el último uso de una credencial.
pub async fn usar_credencial(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("UPDATE envios_credencial_api SET ultimo_uso_en = UTC_TIMESTAMP(3) WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Revoca una credencial (no se borra, RNF-08).
pub async fn revocar_credencial(
    conexion: &mut MySqlConnection,
    id: u64,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_credencial_api SET estado = 'revocada', revocada_en = UTC_TIMESTAMP(3), \
         revocada_por = ? WHERE id = ?",
    )
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}
