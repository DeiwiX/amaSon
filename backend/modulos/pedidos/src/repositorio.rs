//! Acceso a datos de los pedidos comerciales.
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `pedidos_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública.
//!
//! Todas las funciones reciben la conexión del llamante para ejecutarse dentro de su transacción.
//! Los porcentajes (`DECIMAL(5,2)`) se leen y se escriben en centésimas enteras (21 % → 2100).

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::Resultado;
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

use crate::servicio::patron_contiene;

pub(crate) const ORDEN_PEDIDOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "momento",
        columna: "momento",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
    CampoOrden {
        nombre: "canal",
        columna: "canal",
    },
];

pub(crate) const ORDEN_MIS_COMPRAS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "momento",
        columna: "momento",
    },
    CampoOrden {
        nombre: "pedido_codigo",
        columna: "codigo",
    },
];

/// Pedido guardado (sin sus líneas).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPedido {
    pub id: u64,
    pub codigo: String,
    pub cliente_id: u64,
    pub momento: DateTime<Utc>,
    pub canal: String,
    pub estado: String,
    pub servicio: String,
    pub direccion_entrega_id: Option<u64>,
    pub moneda: String,
    pub observaciones: Option<String>,
}

const SELECT_PEDIDO: &str = "SELECT id, codigo, cliente_id, momento, CAST(canal AS CHAR) AS canal, \
     CAST(estado AS CHAR) AS estado, CAST(servicio AS CHAR) AS servicio, direccion_entrega_id, \
     moneda, observaciones FROM pedidos_pedido";

/// Un pedido por su identificador; con `bloquear`, la fila queda bloqueada hasta el final de la
/// transacción.
pub async fn pedido_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaPedido>> {
    let mut consulta = QueryBuilder::new(SELECT_PEDIDO);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaPedido>()
        .fetch_optional(conexion)
        .await?)
}

/// Un pedido por su código (`PED-2026-000123`).
pub async fn pedido_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<FilaPedido>> {
    let mut consulta = QueryBuilder::new(SELECT_PEDIDO);
    consulta
        .push(" WHERE codigo = ")
        .push_bind(codigo.to_string());
    Ok(consulta
        .build_query_as::<FilaPedido>()
        .fetch_optional(conexion)
        .await?)
}

/// Datos de la cabecera de un pedido ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosPedido<'a> {
    pub cliente_id: u64,
    pub canal: &'a str,
    pub direccion_entrega_id: Option<u64>,
    pub moneda: &'a str,
    pub observaciones: Option<&'a str>,
}

/// Inserta la cabecera de un pedido con la fecha de ahora y le pone su código
/// `PED-2026-000123`. Devuelve su id, su código y su fecha.
pub async fn crear_pedido(
    conexion: &mut MySqlConnection,
    datos: &DatosPedido<'_>,
    creado_por: u64,
) -> Resultado<(u64, String, DateTime<Utc>)> {
    // Código provisional único y, ya con el id, el definitivo (como en terceros).
    let r = sqlx::query(
        "INSERT INTO pedidos_pedido \
         (codigo, cliente_id, momento, canal, direccion_entrega_id, moneda, observaciones, \
          creado_en, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, UTC_TIMESTAMP(3), ?, ?, ?, \
                 ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(datos.cliente_id)
    .bind(datos.canal)
    .bind(datos.direccion_entrega_id)
    .bind(datos.moneda)
    .bind(datos.observaciones)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let (momento,): (DateTime<Utc>,) =
        sqlx::query_as("SELECT momento FROM pedidos_pedido WHERE id = ?")
            .bind(id)
            .fetch_one(&mut *conexion)
            .await?;
    let codigo = crate::dominio::codigo_pedido(chrono::Datelike::year(&momento), id);
    sqlx::query("UPDATE pedidos_pedido SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo, momento))
}

/// Cambia la dirección de entrega y las observaciones de un pedido.
pub async fn modificar_pedido(
    conexion: &mut MySqlConnection,
    id: u64,
    direccion_entrega_id: Option<u64>,
    observaciones: Option<&str>,
    moneda: &str,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE pedidos_pedido SET direccion_entrega_id = ?, observaciones = ?, moneda = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(direccion_entrega_id)
    .bind(observaciones)
    .bind(moneda)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Cambia el estado de un pedido. Sin usuario, lo cambia el sistema (el envío del pedido).
pub async fn cambiar_estado(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    actualizado_por: Option<u64>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE pedidos_pedido SET estado = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Identificadores de los pedidos de un canal que aún no han terminado (ni recibidos ni
/// cancelados).
pub async fn abiertos_de_canal(conexion: &mut MySqlConnection, canal: &str) -> Resultado<Vec<u64>> {
    Ok(sqlx::query_scalar::<_, u64>(
        "SELECT id FROM pedidos_pedido \
         WHERE canal = ? AND estado NOT IN ('recibido', 'cancelado') ORDER BY id",
    )
    .bind(canal)
    .fetch_all(conexion)
    .await?)
}

/// Borra definitivamente un pedido con sus líneas (PI-98).
///
/// Devuelve `false`, sin borrar nada, si otros registros lo citan (albaranes, envíos, facturas…):
/// esos registros no se pueden perder (RNF-08).
pub async fn eliminar_pedido(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    let borrado = sqlx::query("DELETE FROM pedidos_pedido WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await;
    match borrado {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Filtros del listado de pedidos.
#[derive(Debug, Clone, Default)]
pub struct FiltroPedidos<'a> {
    pub orden: Orden,
    pub estado: Option<&'a str>,
    pub canal: Option<&'a str>,
    /// Solo los de estos clientes (`Some(&[])` no devuelve nada).
    pub clientes: Option<&'a [u64]>,
    /// Texto contenido en el código del pedido.
    pub codigo: Option<&'a str>,
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_pedidos(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroPedidos<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(estado) = filtro.estado {
        consulta
            .push(" AND estado = ")
            .push_bind(estado.to_string());
    }
    if let Some(canal) = filtro.canal {
        consulta.push(" AND canal = ").push_bind(canal.to_string());
    }
    if let Some(clientes) = filtro.clientes {
        if clientes.is_empty() {
            consulta.push(" AND 1 = 0");
        } else {
            consulta.push(" AND cliente_id IN (");
            let mut separados = consulta.separated(", ");
            for id in clientes {
                separados.push_bind(*id);
            }
            consulta.push(")");
        }
    }
    if let Some(codigo) = filtro.codigo {
        consulta
            .push(" AND codigo LIKE ")
            .push_bind(patron_contiene(codigo));
    }
    if let Some(desde) = filtro.desde {
        consulta.push(" AND momento >= ").push_bind(desde);
    }
    if let Some(hasta) = filtro.hasta {
        // Hasta el final de ese día (UTC).
        consulta
            .push(" AND momento < ")
            .push_bind(hasta)
            .push(" + INTERVAL 1 DAY");
    }
}

/// Página del listado de pedidos, del más reciente al más antiguo, y el total del filtro.
pub async fn listar_pedidos(
    conexion: &mut MySqlConnection,
    filtro: &FiltroPedidos<'_>,
) -> Resultado<(Vec<FilaPedido>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM pedidos_pedido");
    condiciones_pedidos(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_PEDIDO);
    condiciones_pedidos(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("momento DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaPedido>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

// ---------------------------------------------------------------------------------------------
// Líneas
// ---------------------------------------------------------------------------------------------

/// Línea de pedido guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaLinea {
    pub id: u64,
    pub pedido_id: u64,
    pub linea: u16,
    pub articulo_id: u64,
    pub cantidad: u32,
    pub precio_unitario_cent: i64,
    pub descuento_centesimas: i64,
    pub tipo_impuesto_id: u64,
    pub porcentaje_centesimas: i64,
}

const SELECT_LINEA: &str = "SELECT id, pedido_id, linea, articulo_id, cantidad, \
     precio_unitario_cent, CAST(ROUND(descuento_pct * 100) AS SIGNED) AS descuento_centesimas, \
     tipo_impuesto_id, CAST(ROUND(porcentaje_impuesto * 100) AS SIGNED) AS porcentaje_centesimas \
     FROM pedidos_linea";

/// Líneas de varios pedidos, por pedido y número de línea.
pub async fn lineas_de(
    conexion: &mut MySqlConnection,
    pedidos: &[u64],
) -> Resultado<Vec<FilaLinea>> {
    if pedidos.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_LINEA);
    consulta.push(" WHERE pedido_id IN (");
    let mut separados = consulta.separated(", ");
    for id in pedidos {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY pedido_id, linea");
    Ok(consulta
        .build_query_as::<FilaLinea>()
        .fetch_all(conexion)
        .await?)
}

/// Línea nueva ya comprobada, con el precio y el impuesto copiados del catálogo.
#[derive(Debug, Clone)]
pub struct DatosLinea {
    pub articulo_id: u64,
    pub cantidad: u32,
    pub precio_unitario_cent: i64,
    pub descuento_centesimas: u32,
    pub tipo_impuesto_id: u64,
    pub porcentaje_centesimas: i64,
}

/// Inserta las líneas de un pedido, numeradas desde 1.
pub async fn crear_lineas(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    lineas: &[DatosLinea],
    creado_por: u64,
) -> Resultado<()> {
    for (i, l) in lineas.iter().enumerate() {
        sqlx::query(
            "INSERT INTO pedidos_linea \
             (pedido_id, linea, articulo_id, cantidad, precio_unitario_cent, descuento_pct, \
              tipo_impuesto_id, porcentaje_impuesto, creado_por) \
             VALUES (?, ?, ?, ?, ?, ? / 100, ?, ? / 100, ?)",
        )
        .bind(pedido_id)
        .bind(u16::try_from(i + 1).unwrap_or(u16::MAX))
        .bind(l.articulo_id)
        .bind(l.cantidad)
        .bind(l.precio_unitario_cent)
        .bind(l.descuento_centesimas)
        .bind(l.tipo_impuesto_id)
        .bind(l.porcentaje_centesimas)
        .bind(creado_por)
        .execute(&mut *conexion)
        .await?;
    }
    Ok(())
}

/// Borra todas las líneas de un pedido (para sustituirlas mientras está en preparación).
pub async fn borrar_lineas(conexion: &mut MySqlConnection, pedido_id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM pedidos_linea WHERE pedido_id = ?")
        .bind(pedido_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Líneas de pedido por sus identificadores (las pide `facturacion` para sus albaranes).
pub async fn lineas_por_ids(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<FilaLinea>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_LINEA);
    consulta.push(" WHERE id IN (");
    let mut separados = consulta.separated(", ");
    for id in ids {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY pedido_id, linea");
    Ok(consulta
        .build_query_as::<FilaLinea>()
        .fetch_all(conexion)
        .await?)
}

/// Línea de un pedido en preparación, con el código y el momento de alta de su pedido.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaLineaPendiente {
    pub pedido_id: u64,
    pub codigo: String,
    pub creado_en: chrono::DateTime<chrono::Utc>,
    pub articulo_id: u64,
    pub cantidad: u32,
}

/// Líneas de los pedidos en preparación, del pedido más antiguo al más nuevo.
pub async fn lineas_en_preparacion(
    conexion: &mut MySqlConnection,
) -> Resultado<Vec<FilaLineaPendiente>> {
    Ok(sqlx::query_as::<_, FilaLineaPendiente>(
        "SELECT p.id AS pedido_id, p.codigo, p.creado_en, l.articulo_id, l.cantidad \
         FROM pedidos_pedido p JOIN pedidos_linea l ON l.pedido_id = p.id \
         WHERE p.estado = 'en_preparacion' ORDER BY p.creado_en, p.id, l.linea",
    )
    .fetch_all(conexion)
    .await?)
}
