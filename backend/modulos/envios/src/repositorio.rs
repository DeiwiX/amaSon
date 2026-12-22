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
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

use crate::dominio::{DestinoValido, RecogidaValida};

pub(crate) const ORDEN_ORDENES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "creada_en",
        columna: "creado_en",
    },
    CampoOrden {
        nombre: "actualizada_en",
        columna: "actualizado_en",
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
        nombre: "plazo_entrega",
        columna: "plazo_entrega",
    },
];

pub(crate) const ORDEN_DIRECTOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "creada_en",
        columna: "creado_en",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
];

/// Orden de envío guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaOrden {
    pub id: u64,
    pub codigo: String,
    pub tipo: String,
    pub orden_origen_id: Option<u64>,
    pub motivo: Option<String>,
    pub pago_vuelta: String,
    /// Vacío en un envío directo (RF-145).
    pub pedido_id: Option<u64>,
    pub pedido_codigo: String,
    pub cliente_usuario_id: Option<u64>,
    pub origen: String,
    /// Punto de entrega donde se recoge la mercancía (hoja del cliente; ADR-0027).
    pub punto_origen_id: Option<u64>,
    pub almacen_id: Option<u64>,
    pub unidades: u32,
    pub destinatario: String,
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    pub pais: String,
    pub direccion_destino_id: Option<u64>,
    /// Punto de recogida al que va la entrega (RF-64).
    pub punto_destino_id: Option<u64>,
    pub plazo_entrega: NaiveDate,
    pub estado: String,
    pub creado_en: DateTime<Utc>,
    pub actualizado_en: Option<DateTime<Utc>>,
}

const SELECT_ORDEN: &str = "SELECT id, codigo, CAST(tipo AS CHAR) AS tipo, orden_origen_id, \
     motivo, CAST(pago_vuelta AS CHAR) AS pago_vuelta, pedido_id, pedido_codigo, cliente_usuario_id, \
     CAST(origen AS CHAR) AS origen, punto_origen_id, almacen_id, unidades, destinatario, linea1, linea2, \
     codigo_postal, localidad, provincia, pais, direccion_destino_id, punto_destino_id, \
     plazo_entrega, CAST(estado AS CHAR) AS estado, creado_en, actualizado_en FROM envios_orden";

/// Datos de una orden nueva ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosOrden<'a> {
    pub tipo: &'a str,
    pub orden_origen_id: Option<u64>,
    pub motivo: Option<&'a str>,
    pub pago_vuelta: &'a str,
    pub pedido_id: Option<u64>,
    pub pedido_codigo: &'a str,
    pub cliente_usuario_id: Option<u64>,
    pub origen: &'a str,
    pub almacen_id: Option<u64>,
    pub unidades: u32,
    pub destino: &'a DestinoValido,
    pub direccion_destino_id: Option<u64>,
    pub punto_destino_id: Option<u64>,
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
         (codigo, tipo, orden_origen_id, motivo, pago_vuelta, pedido_id, pedido_codigo, \
          cliente_usuario_id, origen, almacen_id, unidades, \
          destinatario, linea1, linea2, codigo_postal, localidad, provincia, pais, \
          direccion_destino_id, punto_destino_id, plazo_entrega, estado, creado_en, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, \
                 ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(datos.tipo)
    .bind(datos.orden_origen_id)
    .bind(datos.motivo)
    .bind(datos.pago_vuelta)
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
    .bind(datos.punto_destino_id)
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
    let tipo = crate::dominio::TipoOrden::desde_texto(datos.tipo)
        .unwrap_or(crate::dominio::TipoOrden::Entrega);
    let codigo = crate::dominio::codigo_de_tipo(tipo, chrono::Datelike::year(&creado_en), id);
    // Un envío directo no tiene pedido: su número es también su código de seguimiento público.
    sqlx::query(
        "UPDATE envios_orden SET codigo = ?, \
         pedido_codigo = IF(tipo = 'directo', ?, pedido_codigo) WHERE id = ?",
    )
    .bind(&codigo)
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

/// La orden más reciente de un tipo (`entrega` o `devolucion`) de un pedido; con `bloquear`, la
/// fila queda bloqueada hasta el final de la transacción.
pub async fn ultima_orden_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    tipo: &str,
    bloquear: bool,
) -> Resultado<Option<FilaOrden>> {
    let mut consulta = QueryBuilder::new(SELECT_ORDEN);
    consulta
        .push(" WHERE pedido_id = ")
        .push_bind(pedido_id)
        .push(" AND tipo = ")
        .push_bind(tipo.to_string())
        .push(" ORDER BY id DESC LIMIT 1");
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaOrden>()
        .fetch_optional(conexion)
        .await?)
}

/// La orden más reciente de un tipo de un pedido, por su número (`PED-2026-000123`).
pub async fn ultima_orden_por_numero_pedido(
    conexion: &mut MySqlConnection,
    numero: &str,
    tipo: &str,
) -> Resultado<Option<FilaOrden>> {
    let mut consulta = QueryBuilder::new(SELECT_ORDEN);
    consulta
        .push(" WHERE pedido_codigo = ")
        .push_bind(numero.to_string())
        .push(" AND tipo = ")
        .push_bind(tipo.to_string())
        .push(" ORDER BY id DESC LIMIT 1");
    Ok(consulta
        .build_query_as::<FilaOrden>()
        .fetch_optional(conexion)
        .await?)
}

/// Las órdenes de varios pedidos (de los dos tipos), de la más antigua a la más reciente.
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
    pub orden: Orden,
    pub tipo: Option<&'a str>,
    pub estado: Option<&'a str>,
    /// Patrón `LIKE` ya escapado: busca en el código de la orden, el número de pedido, el
    /// destinatario, la localidad y el código postal.
    pub patron: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_ordenes(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroOrdenes<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(tipo) = filtro.tipo {
        consulta.push(" AND tipo = ").push_bind(tipo.to_string());
    }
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
        .push(" ORDER BY ")
        .push(filtro.orden.sql("creado_en DESC, id DESC"))
        .push(" LIMIT ")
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
    actualizado_por: Option<u64>,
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
    origen: &str,
    nota: Option<&str>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_orden_evento (orden_id, estado, momento, usuario_id, origen, nota) \
         VALUES (?, ?, UTC_TIMESTAMP(3), ?, ?, ?)",
    )
    .bind(orden_id)
    .bind(estado)
    .bind(usuario_id)
    .bind(origen)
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
// Recogidas (PI-120)
// ---------------------------------------------------------------------------------------------

/// Sitio de recogida guardado en una orden.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaRecogida {
    pub id: u64,
    pub orden_id: u64,
    pub proveedor_id: Option<u64>,
    pub nombre: String,
    pub telefono: Option<String>,
    pub linea1: String,
    pub linea2: Option<String>,
    pub codigo_postal: String,
    pub localidad: String,
    pub provincia: String,
    pub pais: String,
    pub unidades: u32,
}

/// Guarda los sitios de recogida de una orden.
pub async fn crear_recogidas(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    recogidas: &[RecogidaValida],
) -> Resultado<()> {
    for r in recogidas {
        sqlx::query(
            "INSERT INTO envios_orden_recogida \
             (orden_id, proveedor_id, nombre, telefono, linea1, linea2, codigo_postal, localidad, \
              provincia, pais, unidades) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(orden_id)
        .bind(r.proveedor_id)
        .bind(&r.direccion.destinatario)
        .bind(&r.telefono)
        .bind(&r.direccion.linea1)
        .bind(&r.direccion.linea2)
        .bind(&r.direccion.codigo_postal)
        .bind(&r.direccion.localidad)
        .bind(&r.direccion.provincia)
        .bind(&r.direccion.pais)
        .bind(r.unidades)
        .execute(&mut *conexion)
        .await?;
    }
    Ok(())
}

/// Sitios de recogida de una orden, en el orden en que se guardaron.
pub async fn recogidas_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Vec<FilaRecogida>> {
    Ok(sqlx::query_as::<_, FilaRecogida>(
        "SELECT id, orden_id, proveedor_id, nombre, telefono, linea1, linea2, codigo_postal, \
         localidad, provincia, pais, unidades FROM envios_orden_recogida \
         WHERE orden_id = ? ORDER BY id",
    )
    .bind(orden_id)
    .fetch_all(conexion)
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Avisos al Marketplace (PI-122)
// ---------------------------------------------------------------------------------------------

/// Aviso guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaAviso {
    pub id: u64,
    pub tipo: String,
    pub contenido: String,
    pub creado_en: DateTime<Utc>,
    pub intentos: u32,
}

/// Guarda un aviso pendiente. Devuelve su número.
pub async fn apuntar_aviso(
    conexion: &mut MySqlConnection,
    tipo: &str,
    orden_id: u64,
    contenido: &str,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_aviso (tipo, orden_id, contenido, creado_en, siguiente_intento) \
         VALUES (?, ?, ?, UTC_TIMESTAMP(3), UTC_TIMESTAMP(3))",
    )
    .bind(tipo)
    .bind(orden_id)
    .bind(contenido)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Avisos sin entregar desde el más antiguo, hasta el primero que todavía no toca reintentar.
pub async fn avisos_pendientes(
    conexion: &mut MySqlConnection,
    limite: u32,
) -> Resultado<Vec<FilaAviso>> {
    let filas: Vec<(u64, String, String, DateTime<Utc>, u32, bool)> = sqlx::query_as(
        "SELECT id, tipo, contenido, creado_en, intentos, \
         siguiente_intento <= UTC_TIMESTAMP(3) AS toca \
         FROM envios_aviso WHERE entregado_en IS NULL ORDER BY id LIMIT ?",
    )
    .bind(limite)
    .fetch_all(conexion)
    .await?;
    Ok(filas
        .into_iter()
        .take_while(|f| f.5)
        .map(|(id, tipo, contenido, creado_en, intentos, _)| FilaAviso {
            id,
            tipo,
            contenido,
            creado_en,
            intentos,
        })
        .collect())
}

/// Marca un aviso como entregado.
pub async fn marcar_aviso_entregado(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_aviso SET entregado_en = UTC_TIMESTAMP(3), ultimo_error = NULL \
         WHERE id = ? AND entregado_en IS NULL",
    )
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Apunta un fallo y deja el siguiente intento para dentro de `espera` segundos.
pub async fn marcar_aviso_fallido(
    conexion: &mut MySqlConnection,
    id: u64,
    espera: u64,
    error: &str,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_aviso SET intentos = intentos + 1, ultimo_error = ?, \
         siguiente_intento = UTC_TIMESTAMP(3) + INTERVAL ? SECOND \
         WHERE id = ? AND entregado_en IS NULL",
    )
    .bind(error)
    .bind(espera)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Número de avisos sin entregar.
pub async fn avisos_sin_entregar(conexion: &mut MySqlConnection) -> Resultado<u64> {
    let (n,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM envios_aviso WHERE entregado_en IS NULL")
            .fetch_one(conexion)
            .await?;
    Ok(u64::try_from(n).unwrap_or(0))
}

// ---------------------------------------------------------------------------------------------
// Envíos y paquetes de cada orden (RF-20, RF-21, ADR-0023)

/// Tipos de paquete de alta con su peso máximo.
pub async fn tipos_paquete(
    conexion: &mut MySqlConnection,
) -> Resultado<Vec<crate::dominio::TipoPaquete>> {
    let filas: Vec<(u64, Option<u32>)> = sqlx::query_as(
        "SELECT id, peso_max_g FROM envios_tipo_paquete WHERE estado = 'alta' ORDER BY id",
    )
    .fetch_all(conexion)
    .await?;
    Ok(filas
        .into_iter()
        .filter_map(|(id, peso)| {
            peso.map(|peso_max_g| crate::dominio::TipoPaquete { id, peso_max_g })
        })
        .collect())
}

/// Datos de un envío nuevo de una orden.
#[derive(Debug, Clone)]
pub struct DatosEnvio<'a> {
    pub orden_id: u64,
    pub codigo_seguimiento: &'a str,
    pub etiqueta: &'a str,
    pub pedido_id: Option<u64>,
    pub remitente_nombre: &'a str,
    pub destinatario_nombre: &'a str,
    pub direccion_destino_id: Option<u64>,
    pub punto_destino_id: Option<u64>,
    pub estado: &'a str,
    pub fecha_estimada: NaiveDate,
}

/// Crea el envío de una orden. Devuelve su id.
pub async fn crear_envio(
    conexion: &mut MySqlConnection,
    datos: &DatosEnvio<'_>,
    creado_por: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_envio (codigo_seguimiento, orden_id, etiqueta, pedido_id, \
         remitente_nombre, destinatario_nombre, direccion_destino_id, punto_destino_id, moneda, \
         estado_codigo, fecha_estimada, creado_en, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'EUR', ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(datos.codigo_seguimiento)
    .bind(datos.orden_id)
    .bind(datos.etiqueta)
    .bind(datos.pedido_id)
    .bind(datos.remitente_nombre)
    .bind(datos.destinatario_nombre)
    .bind(datos.direccion_destino_id)
    .bind(datos.punto_destino_id)
    .bind(datos.estado)
    .bind(datos.fecha_estimada)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Crea un paquete de un envío. Devuelve su id.
#[allow(clippy::too_many_arguments)]
pub async fn crear_paquete(
    conexion: &mut MySqlConnection,
    envio_id: u64,
    codigo_qr: &str,
    tipo_paquete_id: u64,
    peso_g: u32,
    estado: &str,
    almacen_id: Option<u64>,
    creado_por: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_paquete (envio_id, codigo_qr, tipo_paquete_id, peso_g, estado_codigo, \
         almacen_id, creado_en, creado_por) VALUES (?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(envio_id)
    .bind(codigo_qr)
    .bind(tipo_paquete_id)
    .bind(peso_g)
    .bind(estado)
    .bind(almacen_id)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Envío de una orden, si lo tiene: `(id, pedido_id)`.
pub async fn envio_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Option<(u64, Option<u64>)>> {
    Ok(
        sqlx::query_as("SELECT id, pedido_id FROM envios_envio WHERE orden_id = ?")
            .bind(orden_id)
            .fetch_optional(conexion)
            .await?,
    )
}

/// Peso total de los paquetes de una orden, si tiene alguno con peso.
pub async fn peso_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Option<u32>> {
    let (peso,): (Option<i64>,) = sqlx::query_as(
        "SELECT CAST(SUM(p.peso_g) AS SIGNED) FROM envios_paquete p \
         JOIN envios_envio e ON e.id = p.envio_id WHERE e.orden_id = ?",
    )
    .bind(orden_id)
    .fetch_one(conexion)
    .await?;
    Ok(peso.and_then(|p| u32::try_from(p).ok()))
}

/// Pasa el envío de una orden y sus paquetes al estado de la orden y apunta un evento de
/// trazabilidad por paquete (RF-25). Con `entregado`, guarda la hora de entrega del envío.
pub async fn sincronizar_envio(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    estado: &str,
    origen: &str,
    usuario_id: Option<u64>,
    nota: Option<&str>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_envio SET estado_codigo = ?, \
         entregado_en = IF(? = 'entregada', UTC_TIMESTAMP(3), entregado_en), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE orden_id = ?",
    )
    .bind(estado)
    .bind(estado)
    .bind(usuario_id)
    .bind(orden_id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query(
        "UPDATE envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
         SET p.estado_codigo = ?, \
             p.almacen_id = IF(? IN ('en_transito', 'en_reparto', 'en_punto', 'entregada'), NULL, p.almacen_id), \
             p.actualizado_en = UTC_TIMESTAMP(3), p.actualizado_por = ? \
         WHERE e.orden_id = ?",
    )
    .bind(estado)
    .bind(estado)
    .bind(usuario_id)
    .bind(orden_id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query(
        "INSERT INTO envios_evento (paquete_id, estado_codigo, momento, origen, usuario_id, observaciones) \
         SELECT p.id, ?, UTC_TIMESTAMP(3), ?, ?, ? FROM envios_paquete p \
         JOIN envios_envio e ON e.id = p.envio_id WHERE e.orden_id = ?",
    )
    .bind(estado)
    .bind(origen)
    .bind(usuario_id)
    .bind(nota)
    .bind(orden_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Marca como preparados los paquetes de una orden que aún no lo estaban. Devuelve cuántos.
pub async fn marcar_preparada(conexion: &mut MySqlConnection, orden_id: u64) -> Resultado<u64> {
    let r = sqlx::query(
        "UPDATE envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
         SET p.preparado_en = UTC_TIMESTAMP(3), p.actualizado_en = UTC_TIMESTAMP(3) \
         WHERE e.orden_id = ? AND p.preparado_en IS NULL",
    )
    .bind(orden_id)
    .execute(conexion)
    .await?;
    Ok(r.rows_affected())
}

/// Cuándo se prepararon en el almacén los paquetes de una orden (el último que se preparó); nulo
/// si alguno sigue sin preparar o la orden no tiene paquetes.
pub async fn preparada_en(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Option<DateTime<Utc>>> {
    let fila: (i64, i64, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT COUNT(*), COUNT(p.preparado_en), MAX(p.preparado_en) \
         FROM envios_paquete p JOIN envios_envio e ON e.id = p.envio_id WHERE e.orden_id = ?",
    )
    .bind(orden_id)
    .fetch_one(conexion)
    .await?;
    Ok(match fila {
        (total, preparados, momento) if total > 0 && total == preparados => momento,
        _ => None,
    })
}

/// Paquete preparado que espera ruta.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct FilaPaqueteListo {
    pub paquete_id: u64,
    pub envio_id: u64,
    pub orden_id: u64,
    pub codigo_qr: String,
    pub peso_g: Option<u32>,
    pub caracteristicas: Option<String>,
    /// Cuándo se preparó en el almacén; nulo si llegó recogida del vendedor.
    pub preparado_en: Option<DateTime<Utc>>,
}

/// Paquetes que esperan ruta en un almacén: los preparados de las órdenes que salen de él y
/// siguen en preparación, y los recogidos al vendedor que ya han entrado en él (al planificar
/// pasan a «en tránsito», ADR-0023).
pub async fn paquetes_listos(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
) -> Resultado<Vec<FilaPaqueteListo>> {
    Ok(sqlx::query_as::<_, FilaPaqueteListo>(
        "SELECT p.id AS paquete_id, p.envio_id, o.id AS orden_id, p.codigo_qr, p.peso_g, \
                CAST(p.caracteristicas AS CHAR) AS caracteristicas, p.preparado_en \
         FROM envios_paquete p \
         JOIN envios_envio e ON e.id = p.envio_id \
         JOIN envios_orden o ON o.id = e.orden_id \
         WHERE (o.almacen_id = ? AND o.estado = 'en_preparacion' AND p.preparado_en IS NOT NULL) \
            OR (o.estado = 'recogida' AND o.tipo = 'entrega' AND p.almacen_id = ?) \
         ORDER BY p.preparado_en IS NULL, p.preparado_en, p.id",
    )
    .bind(almacen_id)
    .bind(almacen_id)
    .fetch_all(conexion)
    .await?)
}

/// Identificador del paquete con ese código QR.
pub async fn paquete_por_qr(
    conexion: &mut MySqlConnection,
    codigo_qr: &str,
) -> Resultado<Option<u64>> {
    Ok(
        sqlx::query_scalar::<_, u64>("SELECT id FROM envios_paquete WHERE codigo_qr = ?")
            .bind(codigo_qr)
            .fetch_optional(conexion)
            .await?,
    )
}

/// Código QR de un paquete.
pub async fn codigo_qr_de_paquete(
    conexion: &mut MySqlConnection,
    paquete_id: u64,
) -> Resultado<Option<String>> {
    Ok(
        sqlx::query_scalar::<_, String>("SELECT codigo_qr FROM envios_paquete WHERE id = ?")
            .bind(paquete_id)
            .fetch_optional(conexion)
            .await?,
    )
}

/// Apunta una cancelación (RN-10, RF-74).
#[allow(clippy::too_many_arguments)]
pub async fn apuntar_cancelacion(
    conexion: &mut MySqlConnection,
    envio_id: Option<u64>,
    pedido_id: Option<u64>,
    solicitada_por: u64,
    estado_al_cancelar: &str,
    durante_reparto: bool,
    motivo: Option<&str>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_cancelacion (envio_id, pedido_id, solicitada_por, momento, \
         estado_al_cancelar, durante_reparto, motivo, creado_en, creado_por) \
         VALUES (?, ?, ?, UTC_TIMESTAMP(3), ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(envio_id)
    .bind(pedido_id)
    .bind(solicitada_por)
    .bind(estado_al_cancelar)
    .bind(durante_reparto)
    .bind(motivo)
    .bind(solicitada_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Vuelve a dejar en el almacén los paquetes de una orden y, si se canceló en reparto, apunta la
/// hora de vuelta (RN-10). Devuelve cuántos paquetes entraron.
pub async fn registrar_entrada_almacen(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    almacen_id: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "UPDATE envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
         SET p.almacen_id = ?, p.actualizado_en = UTC_TIMESTAMP(3) \
         WHERE e.orden_id = ? AND p.punto_id IS NULL",
    )
    .bind(almacen_id)
    .bind(orden_id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query(
        "UPDATE envios_cancelacion c JOIN envios_envio e ON e.id = c.envio_id \
         SET c.retorno_almacen_en = UTC_TIMESTAMP(3), c.actualizado_en = UTC_TIMESTAMP(3) \
         WHERE e.orden_id = ? AND c.durante_reparto AND c.retorno_almacen_en IS NULL",
    )
    .bind(orden_id)
    .execute(conexion)
    .await?;
    Ok(r.rows_affected())
}

/// Órdenes con mercancía por recoger (en el vendedor o, en una devolución o un envío directo, en
/// casa del cliente): recibidas o con la recogida pendiente; las devoluciones y los envíos
/// directos, solo una vez pagados (RF-57, RF-145).
pub async fn ordenes_por_recoger(conexion: &mut MySqlConnection) -> Resultado<Vec<u64>> {
    let filas: Vec<(u64,)> = sqlx::query_as(
        "SELECT id FROM envios_orden \
         WHERE estado IN ('recibida', 'recogida_pendiente') AND origen IN ('vendedor', 'cliente') \
           AND pago_vuelta <> 'pendiente' \
         ORDER BY id",
    )
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().map(|f| f.0).collect())
}

/// Paquetes de una orden: `(id, peso_g)`, por id.
pub async fn paquetes_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Vec<(u64, Option<u32>)>> {
    Ok(sqlx::query_as(
        "SELECT p.id, p.peso_g FROM envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
         WHERE e.orden_id = ? ORDER BY p.id",
    )
    .bind(orden_id)
    .fetch_all(conexion)
    .await?)
}

/// Orden que puede mover el simulador: sus datos y desde cuándo está en su estado.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct FilaOrdenSimulable {
    pub id: u64,
    pub tipo: String,
    pub origen: String,
    pub estado: String,
    pub almacen_id: Option<u64>,
    /// Último cambio de la orden (o su alta, si no ha cambiado).
    pub cambiada_en: DateTime<Utc>,
    /// Paquetes ya preparados en el almacén.
    pub preparados: i64,
}

/// Órdenes creadas desde un instante que no han terminado (ni entregadas, ni devueltas, ni
/// canceladas), por id. Las usa el simulador (ADR-0023, D-08).
pub async fn ordenes_simulables(
    conexion: &mut MySqlConnection,
    desde: DateTime<Utc>,
) -> Resultado<Vec<FilaOrdenSimulable>> {
    Ok(sqlx::query_as::<_, FilaOrdenSimulable>(
        "SELECT o.id, CAST(o.tipo AS CHAR) AS tipo, CAST(o.origen AS CHAR) AS origen, \
                CAST(o.estado AS CHAR) AS estado, o.almacen_id, \
                COALESCE(o.actualizado_en, o.creado_en) AS cambiada_en, \
                (SELECT COUNT(*) FROM envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
                  WHERE e.orden_id = o.id AND p.preparado_en IS NOT NULL) AS preparados \
         FROM envios_orden o \
         WHERE o.creado_en >= ? \
           AND o.estado NOT IN ('entregada', 'devuelta', 'cancelada') \
         ORDER BY o.id",
    )
    .bind(desde)
    .fetch_all(conexion)
    .await?)
}

/// Cuenta del cliente al que avisar de una orden, si la tiene.
pub async fn cliente_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Option<u64>> {
    let fila: Option<(Option<u64>,)> =
        sqlx::query_as("SELECT cliente_usuario_id FROM envios_orden WHERE id = ?")
            .bind(orden_id)
            .fetch_optional(conexion)
            .await?;
    Ok(fila.and_then(|f| f.0))
}

// ---------------------------------------------------------------------------------------------
// Entrega en un punto de recogida (RF-64)

/// Los paquetes de una orden llegan a un punto: quedan en él desde ahora (PI-45) y el evento de
/// llegada que se acaba de apuntar lleva el punto.
pub async fn paquetes_en_punto(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    punto_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
         SET p.punto_id = ?, p.llegada_punto_en = UTC_TIMESTAMP(3), p.almacen_id = NULL, \
             p.ubicacion_id = NULL \
         WHERE e.orden_id = ?",
    )
    .bind(punto_id)
    .bind(orden_id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query(
        "UPDATE envios_evento v JOIN envios_paquete p ON p.id = v.paquete_id \
         JOIN envios_envio e ON e.id = p.envio_id \
         SET v.punto_id = ? \
         WHERE e.orden_id = ? AND v.estado_codigo = 'en_punto' AND v.punto_id IS NULL",
    )
    .bind(punto_id)
    .bind(orden_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Los paquetes de una orden salen del punto (entregados al cliente o de vuelta al almacén). La
/// hora de llegada se queda como historia.
pub async fn paquetes_fuera_de_punto(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
         SET p.punto_id = NULL WHERE e.orden_id = ?",
    )
    .bind(orden_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Guarda quién recogió la orden en el punto (PI-48).
pub async fn apuntar_entrega_en_punto(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    punto_id: u64,
    recogida: &crate::dominio::RecogidaEnPunto,
    usuario_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO envios_entrega_punto (orden_id, punto_id, nombre, documento, firma, momento, \
         usuario_id) VALUES (?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(orden_id)
    .bind(punto_id)
    .bind(&recogida.nombre)
    .bind(&recogida.documento)
    .bind(&recogida.firma)
    .bind(usuario_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Orden que va a un punto o está en él, como la ve el comercio (P-14: sin teléfono, dirección
/// ni contenido).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPaqueteDePunto {
    pub id: u64,
    pub codigo: String,
    pub destinatario: String,
    pub estado: String,
    pub bultos: i64,
    /// Cuándo llegó al punto, si ya llegó.
    pub llegada_en: Option<DateTime<Utc>>,
    /// Cuándo se recogió, si ya se recogió.
    pub recogida_en: Option<DateTime<Utc>>,
}

/// Órdenes de un punto: las que van de camino (en tránsito o en reparto), las que esperan en él y
/// las recogidas en los últimos `dias_historial` días. Primero las que esperan, por llegada.
pub async fn paquetes_de_punto(
    conexion: &mut MySqlConnection,
    punto_id: u64,
    dias_historial: u32,
) -> Resultado<Vec<FilaPaqueteDePunto>> {
    Ok(sqlx::query_as::<_, FilaPaqueteDePunto>(
        "SELECT o.id, o.codigo, o.destinatario, CAST(o.estado AS CHAR) AS estado, \
                (SELECT COUNT(*) FROM envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
                  WHERE e.orden_id = o.id) AS bultos, \
                (SELECT MAX(p.llegada_punto_en) FROM envios_paquete p \
                  JOIN envios_envio e ON e.id = p.envio_id WHERE e.orden_id = o.id) AS llegada_en, \
                x.momento AS recogida_en \
         FROM envios_orden o \
         LEFT JOIN envios_entrega_punto x ON x.orden_id = o.id \
         WHERE o.punto_destino_id = ? \
           AND (o.estado IN ('en_transito', 'en_reparto', 'en_punto', 'incidencia') \
                OR (x.momento IS NOT NULL AND x.momento >= UTC_TIMESTAMP(3) - INTERVAL ? DAY)) \
         ORDER BY FIELD(o.estado, 'en_punto', 'incidencia', 'en_reparto', 'en_transito', 'entregada'), \
                  o.id",
    )
    .bind(punto_id)
    .bind(dias_historial)
    .fetch_all(conexion)
    .await?)
}

/// Una orden por su código (`ENV-2026-000123`), bloqueada hasta el final de la transacción.
pub async fn orden_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<FilaOrden>> {
    let mut consulta = QueryBuilder::new(SELECT_ORDEN);
    consulta
        .push(" WHERE codigo = ")
        .push_bind(codigo)
        .push(" FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaOrden>()
        .fetch_optional(conexion)
        .await?)
}

/// Cuándo llegaron al punto los paquetes de una orden (el último), si llegaron.
pub async fn llegada_a_punto(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Option<DateTime<Utc>>> {
    let (llegada,): (Option<DateTime<Utc>>,) = sqlx::query_as(
        "SELECT MAX(p.llegada_punto_en) FROM envios_paquete p \
         JOIN envios_envio e ON e.id = p.envio_id WHERE e.orden_id = ?",
    )
    .bind(orden_id)
    .fetch_one(conexion)
    .await?;
    Ok(llegada)
}

/// Órdenes que ocupan un punto: van de camino hacia él o esperan en él.
pub async fn ocupacion_de_punto(conexion: &mut MySqlConnection, punto_id: u64) -> Resultado<u64> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM envios_orden WHERE punto_destino_id = ? \
         AND estado NOT IN ('entregada', 'devuelta', 'cancelada')",
    )
    .bind(punto_id)
    .fetch_one(conexion)
    .await?;
    Ok(u64::try_from(n).unwrap_or(0))
}

// ---------------------------------------------------------------------------------------------
// Tipos de paquete y tarifas por tramos (RF-23, RF-24, PI-15)
// ---------------------------------------------------------------------------------------------

/// Tipo de paquete.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaTipoPaquete {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub peso_max_g: Option<u32>,
    pub largo_max_mm: Option<u32>,
    pub ancho_max_mm: Option<u32>,
    pub alto_max_mm: Option<u32>,
    pub estado: String,
    pub motivo_baja: Option<String>,
}

const SELECT_TIPO: &str = "SELECT id, codigo, nombre, peso_max_g, largo_max_mm, ancho_max_mm, \
     alto_max_mm, CAST(estado AS CHAR) AS estado, motivo_baja FROM envios_tipo_paquete";

/// Tipos de paquete; con `solo_alta`, los que están de alta.
pub async fn listar_tipos_paquete(
    conexion: &mut MySqlConnection,
    solo_alta: bool,
) -> Resultado<Vec<FilaTipoPaquete>> {
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_TIPO);
    if solo_alta {
        q.push(" WHERE estado = 'alta'");
    }
    q.push(" ORDER BY COALESCE(peso_max_g, 4294967295), codigo");
    Ok(q.build_query_as::<FilaTipoPaquete>()
        .fetch_all(conexion)
        .await?)
}

/// Un tipo de paquete por su código, de alta o de baja.
pub async fn tipo_paquete_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<FilaTipoPaquete>> {
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_TIPO);
    q.push(" WHERE codigo = ").push_bind(codigo);
    Ok(q.build_query_as::<FilaTipoPaquete>()
        .fetch_optional(conexion)
        .await?)
}

/// Datos de un tipo de paquete nuevo ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosTipoPaquete<'a> {
    pub codigo: &'a str,
    pub nombre: &'a str,
    pub peso_max_g: Option<u32>,
    pub largo_max_mm: Option<u32>,
    pub ancho_max_mm: Option<u32>,
    pub alto_max_mm: Option<u32>,
}

/// Inserta un tipo de paquete y devuelve su id.
pub async fn crear_tipo_paquete(
    conexion: &mut MySqlConnection,
    d: &DatosTipoPaquete<'_>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_tipo_paquete (codigo, nombre, peso_max_g, largo_max_mm, ancho_max_mm, \
         alto_max_mm, creado_en, creado_por) VALUES (?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(d.codigo)
    .bind(d.nombre)
    .bind(d.peso_max_g)
    .bind(d.largo_max_mm)
    .bind(d.ancho_max_mm)
    .bind(d.alto_max_mm)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Da de baja (con motivo) o reactiva un tipo de paquete.
pub async fn cambiar_alta_tipo_paquete(
    conexion: &mut MySqlConnection,
    id: u64,
    alta: bool,
    motivo: Option<&str>,
    usuario: u64,
) -> Resultado<()> {
    if alta {
        sqlx::query(
            "UPDATE envios_tipo_paquete SET estado = 'alta', fecha_baja = NULL, motivo_baja = NULL, \
             actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
        )
        .bind(usuario)
        .bind(id)
        .execute(conexion)
        .await?;
    } else {
        sqlx::query(
            "UPDATE envios_tipo_paquete SET estado = 'baja', fecha_baja = UTC_DATE(), \
             motivo_baja = ?, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
        )
        .bind(motivo)
        .bind(usuario)
        .bind(id)
        .execute(conexion)
        .await?;
    }
    Ok(())
}

/// Tramo de tarifa con su tipo de paquete.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaTramoTarifa {
    pub id: u64,
    pub tipo_paquete_id: u64,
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

const SELECT_TRAMO: &str = "SELECT t.id, t.tipo_paquete_id, p.codigo AS tipo_codigo, \
     p.nombre AS tipo_nombre, CAST(t.modalidad AS CHAR) AS modalidad, t.peso_desde_g, \
     t.peso_hasta_g, t.precio_cent, t.moneda, t.vigente_desde, t.vigente_hasta \
     FROM envios_tarifa t JOIN envios_tipo_paquete p ON p.id = t.tipo_paquete_id";

/// Tramos de tarifa; con `solo_vigentes`, los que valen hoy o más adelante.
pub async fn listar_tramos(
    conexion: &mut MySqlConnection,
    solo_vigentes: bool,
    hoy: NaiveDate,
) -> Resultado<Vec<FilaTramoTarifa>> {
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_TRAMO);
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
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_TRAMO);
    q.push(" WHERE t.id = ").push_bind(id).push(" FOR UPDATE");
    Ok(q.build_query_as::<FilaTramoTarifa>()
        .fetch_optional(conexion)
        .await?)
}

/// Tramo que vale un día para un tipo, una modalidad y un peso (desde sin incluir, hasta
/// incluido; el primer tramo de un tipo empieza en 0 e incluye el 0).
pub async fn tramo_aplicable(
    conexion: &mut MySqlConnection,
    tipo_paquete_id: u64,
    modalidad: &str,
    peso_g: u32,
    dia: NaiveDate,
) -> Resultado<Option<FilaTramoTarifa>> {
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_TRAMO);
    q.push(" WHERE t.tipo_paquete_id = ")
        .push_bind(tipo_paquete_id)
        .push(" AND t.modalidad = ")
        .push_bind(modalidad)
        .push(" AND (t.peso_desde_g < ")
        .push_bind(peso_g)
        .push(" OR t.peso_desde_g = 0) AND (t.peso_hasta_g IS NULL OR t.peso_hasta_g >= ")
        .push_bind(peso_g)
        .push(") AND t.vigente_desde <= ")
        .push_bind(dia)
        .push(" AND (t.vigente_hasta IS NULL OR t.vigente_hasta >= ")
        .push_bind(dia)
        .push(") ORDER BY t.peso_desde_g DESC, t.vigente_desde DESC LIMIT 1");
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

/// ¿Hay otro tramo del mismo tipo y modalidad que se solape en peso mientras ambos valen?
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
// Envíos directos (RF-145)
// ---------------------------------------------------------------------------------------------

/// Datos del cliente y del precio de un envío directo.
#[derive(Debug, Clone)]
pub struct DatosEnvioDirecto<'a> {
    pub cliente_id: u64,
    pub tarifa_id: u64,
    pub precio_cent: i64,
    pub moneda: &'a str,
    pub destinatario_telefono: Option<&'a str>,
    pub destinatario_email: Option<&'a str>,
    /// Largo, ancho y alto de su único paquete.
    pub medidas_mm: [Option<u32>; 3],
}

/// Completa el envío de una orden directa con su cliente, su tarifa y su precio.
pub async fn completar_envio_directo(
    conexion: &mut MySqlConnection,
    envio_id: u64,
    d: &DatosEnvioDirecto<'_>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_envio SET etiqueta = 'particular', cliente_id = ?, tarifa_id = ?, \
         precio_cent = ?, moneda = ?, destinatario_telefono = ?, destinatario_email = ? \
         WHERE id = ?",
    )
    .bind(d.cliente_id)
    .bind(d.tarifa_id)
    .bind(d.precio_cent)
    .bind(d.moneda)
    .bind(d.destinatario_telefono)
    .bind(d.destinatario_email)
    .bind(envio_id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query(
        "UPDATE envios_paquete SET largo_mm = ?, ancho_mm = ?, alto_mm = ? WHERE envio_id = ?",
    )
    .bind(d.medidas_mm[0])
    .bind(d.medidas_mm[1])
    .bind(d.medidas_mm[2])
    .bind(envio_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Envío de una orden directa con su precio y su cliente.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaEnvioDirecto {
    pub orden_id: u64,
    pub envio_id: u64,
    pub cliente_id: Option<u64>,
    pub tipo_paquete: Option<String>,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    pub precio_cent: Option<i64>,
    pub moneda: String,
    pub pagado: bool,
}

const SELECT_ENVIO_DIRECTO: &str = "SELECT e.orden_id, e.id AS envio_id, e.cliente_id, \
     (SELECT t.codigo FROM envios_paquete q JOIN envios_tipo_paquete t ON t.id = q.tipo_paquete_id \
      WHERE q.envio_id = e.id ORDER BY q.id LIMIT 1) AS tipo_paquete, \
     (SELECT CAST(SUM(q.peso_g) AS UNSIGNED) FROM envios_paquete q WHERE q.envio_id = e.id) AS peso_g, \
     (SELECT q.largo_mm FROM envios_paquete q WHERE q.envio_id = e.id ORDER BY q.id LIMIT 1) AS largo_mm, \
     (SELECT q.ancho_mm FROM envios_paquete q WHERE q.envio_id = e.id ORDER BY q.id LIMIT 1) AS ancho_mm, \
     (SELECT q.alto_mm FROM envios_paquete q WHERE q.envio_id = e.id ORDER BY q.id LIMIT 1) AS alto_mm, \
     e.precio_cent, e.moneda, e.pagado \
     FROM envios_envio e JOIN envios_orden o ON o.id = e.orden_id WHERE o.tipo = 'directo'";

/// Envío de una orden directa.
pub async fn envio_directo_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Option<FilaEnvioDirecto>> {
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_ENVIO_DIRECTO);
    q.push(" AND o.id = ").push_bind(orden_id);
    Ok(q.build_query_as::<FilaEnvioDirecto>()
        .fetch_optional(conexion)
        .await?)
}

/// Órdenes directas de un cliente, de la más reciente a la más antigua, y cuántas hay.
pub async fn ordenes_directas_de_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    limite: u32,
    desplazamiento: u64,
    orden: &Orden,
) -> Resultado<(Vec<FilaOrden>, u64)> {
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_ORDEN);
    q.push(
        " WHERE tipo = 'directo' AND id IN (SELECT orden_id FROM envios_envio \
         WHERE orden_id IS NOT NULL AND cliente_id = ",
    )
    .push_bind(cliente_id)
    .push(") ORDER BY ")
    .push(orden.sql("id DESC"))
    .push(" LIMIT ")
    .push_bind(limite)
    .push(" OFFSET ")
    .push_bind(desplazamiento);
    let filas = q
        .build_query_as::<FilaOrden>()
        .fetch_all(&mut *conexion)
        .await?;
    let (total,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM envios_orden o JOIN envios_envio e ON e.orden_id = o.id \
         WHERE o.tipo = 'directo' AND e.cliente_id = ?",
    )
    .bind(cliente_id)
    .fetch_one(conexion)
    .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Marca pagado un envío directo (pago simulado, PI-112): la orden y su envío.
pub async fn marcar_directo_pagado(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_orden SET pago_vuelta = 'simulado', actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(usuario)
    .bind(orden_id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query(
        "UPDATE envios_envio SET pagado = TRUE, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE orden_id = ?",
    )
    .bind(usuario)
    .bind(orden_id)
    .execute(conexion)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Credenciales de la API para empresas (RF-147) [PROVISIONAL · PI-121, PI-123]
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

/// Claves activas de un cliente, leídas con bloqueo: ve las que otra transacción acaba de
/// confirmar, aunque esta ya hubiera leído antes (QA-36).
pub async fn credenciales_activas(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<i64> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM (SELECT id FROM envios_credencial_api \
         WHERE cliente_id = ? AND estado = 'activa' FOR UPDATE) AS activas",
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
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_CREDENCIAL);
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
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_CREDENCIAL);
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
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_CREDENCIAL);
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

// ---------------------------------------------------------------------------------------------
// Extras de la tarifa (RF-24, PI-15)
// ---------------------------------------------------------------------------------------------

/// Extra de la tarifa.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaExtra {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub precio_cent: i64,
    pub moneda: String,
    pub estado: String,
    pub motivo_baja: Option<String>,
}

const SELECT_EXTRA: &str = "SELECT id, codigo, nombre, precio_cent, moneda, \
     CAST(estado AS CHAR) AS estado, motivo_baja FROM envios_extra";

/// Extras; con `solo_alta`, los que se pueden contratar.
pub async fn listar_extras(
    conexion: &mut MySqlConnection,
    solo_alta: bool,
) -> Resultado<Vec<FilaExtra>> {
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_EXTRA);
    if solo_alta {
        q.push(" WHERE estado = 'alta'");
    }
    q.push(" ORDER BY codigo");
    Ok(q.build_query_as::<FilaExtra>().fetch_all(conexion).await?)
}

/// Un extra por su código, de alta o de baja.
pub async fn extra_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<FilaExtra>> {
    let mut q = QueryBuilder::<sqlx::MySql>::new(SELECT_EXTRA);
    q.push(" WHERE codigo = ").push_bind(codigo);
    Ok(q.build_query_as::<FilaExtra>()
        .fetch_optional(conexion)
        .await?)
}

/// Inserta un extra y devuelve su id.
pub async fn crear_extra(
    conexion: &mut MySqlConnection,
    codigo: &str,
    nombre: &str,
    precio_cent: i64,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO envios_extra (codigo, nombre, precio_cent, creado_en, creado_por) \
         VALUES (?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(codigo)
    .bind(nombre)
    .bind(precio_cent)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Da de baja (con motivo) o reactiva un extra.
pub async fn cambiar_alta_extra(
    conexion: &mut MySqlConnection,
    id: u64,
    alta: bool,
    motivo: Option<&str>,
    usuario: u64,
) -> Resultado<()> {
    let sql = if alta {
        "UPDATE envios_extra SET estado = 'alta', fecha_baja = NULL, motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    } else {
        "UPDATE envios_extra SET estado = 'baja', fecha_baja = UTC_DATE(), motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    };
    sqlx::query(sql)
        .bind(if alta { None } else { motivo })
        .bind(usuario)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Apunta los extras contratados en un envío con el precio de ese momento.
pub async fn apuntar_extras_de_envio(
    conexion: &mut MySqlConnection,
    envio_id: u64,
    extras: &[FilaExtra],
) -> Resultado<()> {
    for x in extras {
        sqlx::query(
            "INSERT INTO envios_envio_extra (envio_id, extra_id, precio_cent, moneda) \
             VALUES (?, ?, ?, ?)",
        )
        .bind(envio_id)
        .bind(x.id)
        .bind(x.precio_cent)
        .bind(&x.moneda)
        .execute(&mut *conexion)
        .await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Pedidos entre puntos (hoja del cliente, 21 dic 2026; ADR-0027)
// ---------------------------------------------------------------------------------------------

/// Fija el punto de origen y el de destino de una orden y de su envío. Con punto de destino, la
/// dirección de entrega es la del punto (`destino`).
pub async fn fijar_puntos_de_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    punto_origen_id: Option<u64>,
    punto_destino_id: Option<u64>,
    destino: &DestinoValido,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_orden SET punto_origen_id = ?, punto_destino_id = ?, destinatario = ?, \
         linea1 = ?, linea2 = ?, codigo_postal = ?, localidad = ?, provincia = ?, pais = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(punto_origen_id)
    .bind(punto_destino_id)
    .bind(&destino.destinatario)
    .bind(&destino.linea1)
    .bind(&destino.linea2)
    .bind(&destino.codigo_postal)
    .bind(&destino.localidad)
    .bind(&destino.provincia)
    .bind(&destino.pais)
    .bind(usuario)
    .bind(orden_id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query(
        "UPDATE envios_envio SET punto_origen_id = ?, punto_destino_id = ?, \
         destinatario_nombre = ?, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE orden_id = ?",
    )
    .bind(punto_origen_id)
    .bind(punto_destino_id)
    .bind(&destino.destinatario)
    .bind(usuario)
    .bind(orden_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Sustituye los sitios de recogida de una orden.
pub async fn sustituir_recogidas(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    recogidas: &[RecogidaValida],
) -> Resultado<()> {
    sqlx::query("DELETE FROM envios_orden_recogida WHERE orden_id = ?")
        .bind(orden_id)
        .execute(&mut *conexion)
        .await?;
    crear_recogidas(conexion, orden_id, recogidas).await
}

/// Cambia las unidades y el plazo de entrega de una orden (y la fecha estimada de su envío).
pub async fn modificar_unidades_y_plazo(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    unidades: u32,
    plazo_entrega: NaiveDate,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE envios_orden SET unidades = ?, plazo_entrega = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(unidades)
    .bind(plazo_entrega)
    .bind(usuario)
    .bind(orden_id)
    .execute(&mut *conexion)
    .await?;
    sqlx::query("UPDATE envios_envio SET fecha_estimada = ? WHERE orden_id = ?")
        .bind(plazo_entrega)
        .bind(orden_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Pasos del historial de una orden.
pub async fn cuantos_eventos(conexion: &mut MySqlConnection, orden_id: u64) -> Resultado<u64> {
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM envios_orden_evento WHERE orden_id = ?")
        .bind(orden_id)
        .fetch_one(conexion)
        .await?;
    Ok(u64::try_from(n).unwrap_or(0))
}

/// Borra una orden que no ha empezado a moverse, con su envío, sus paquetes, su historial, sus
/// recogidas y sus avisos. Devuelve `false` si algo de fuera la cita (por ejemplo, una ruta).
pub async fn eliminar_orden_sin_mover(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<bool> {
    let pasos = [
        "DELETE ev FROM envios_evento ev JOIN envios_paquete p ON p.id = ev.paquete_id \
         JOIN envios_envio e ON e.id = p.envio_id WHERE e.orden_id = ?",
        "DELETE p FROM envios_paquete p JOIN envios_envio e ON e.id = p.envio_id \
         WHERE e.orden_id = ?",
        "DELETE x FROM envios_envio_extra x JOIN envios_envio e ON e.id = x.envio_id \
         WHERE e.orden_id = ?",
        "DELETE c FROM envios_cancelacion c JOIN envios_envio e ON e.id = c.envio_id \
         WHERE e.orden_id = ?",
        "DELETE FROM envios_envio WHERE orden_id = ?",
        "DELETE FROM envios_aviso WHERE orden_id = ?",
        "DELETE FROM envios_orden_recogida WHERE orden_id = ?",
        "DELETE FROM envios_orden_evento WHERE orden_id = ?",
        "DELETE FROM envios_orden WHERE id = ?",
    ];
    for sql in pasos {
        match sqlx::query(sql)
            .bind(orden_id)
            .execute(&mut *conexion)
            .await
        {
            Ok(_) => {}
            Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => return Ok(false),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(true)
}
