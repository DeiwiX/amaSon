//! Acceso a datos de las compras a proveedores.
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `compras_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública.
//!
//! Todas las funciones reciben la conexión del llamante para ejecutarse dentro de su transacción.
//! Los porcentajes (`DECIMAL(5,2)`) se leen y se escriben en centésimas enteras (21 % → 2100).

use chrono::NaiveDate;
use nucleo::Resultado;
use sqlx::{MySqlConnection, QueryBuilder};

use crate::servicio::patron_contiene;

/// Pedido de compra guardado (sin sus líneas).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPedido {
    pub id: u64,
    pub codigo: String,
    pub proveedor_id: u64,
    pub pedido_venta_id: Option<u64>,
    pub almacen_destino_id: u64,
    pub fecha: NaiveDate,
    pub estado: String,
    pub moneda: String,
}

const SELECT_PEDIDO: &str = "SELECT id, codigo, proveedor_id, pedido_venta_id, \
     almacen_destino_id, fecha, CAST(estado AS CHAR) AS estado, moneda FROM compras_pedido";

/// Un pedido de compra por su identificador; con `bloquear`, la fila queda bloqueada hasta el
/// final de la transacción.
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

/// Datos de la cabecera de un pedido de compra ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosPedido<'a> {
    pub proveedor_id: u64,
    pub pedido_venta_id: Option<u64>,
    pub almacen_destino_id: u64,
    pub moneda: &'a str,
}

/// Inserta la cabecera de un pedido de compra en borrador con la fecha de hoy (UTC) y le pone su
/// código `COM-2026-000123`. Devuelve su id, su código y su fecha.
pub async fn crear_pedido(
    conexion: &mut MySqlConnection,
    datos: &DatosPedido<'_>,
    creado_por: u64,
) -> Resultado<(u64, String, NaiveDate)> {
    // Código provisional único y, ya con el id, el definitivo (como en pedidos).
    let r = sqlx::query(
        "INSERT INTO compras_pedido \
         (codigo, proveedor_id, pedido_venta_id, almacen_destino_id, fecha, estado, moneda, \
          creado_en, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, UTC_DATE(), \
                 'borrador', ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(datos.proveedor_id)
    .bind(datos.pedido_venta_id)
    .bind(datos.almacen_destino_id)
    .bind(datos.moneda)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let (fecha,): (NaiveDate,) = sqlx::query_as("SELECT fecha FROM compras_pedido WHERE id = ?")
        .bind(id)
        .fetch_one(&mut *conexion)
        .await?;
    let codigo = crate::dominio::codigo_compra(chrono::Datelike::year(&fecha), id);
    sqlx::query("UPDATE compras_pedido SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo, fecha))
}

/// Cambia la cabecera de un pedido de compra.
pub async fn modificar_pedido(
    conexion: &mut MySqlConnection,
    id: u64,
    datos: &DatosPedido<'_>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE compras_pedido SET proveedor_id = ?, pedido_venta_id = ?, \
         almacen_destino_id = ?, moneda = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(datos.proveedor_id)
    .bind(datos.pedido_venta_id)
    .bind(datos.almacen_destino_id)
    .bind(datos.moneda)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Cambia el estado de un pedido de compra.
pub async fn cambiar_estado(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE compras_pedido SET estado = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Borra definitivamente un pedido de compra con sus líneas (PI-98).
///
/// Devuelve `false`, sin borrar nada, si otros registros lo citan (facturas de proveedor): esos
/// registros no se pueden perder (RNF-08).
pub async fn eliminar_pedido(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    let borrado = sqlx::query("DELETE FROM compras_pedido WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await;
    match borrado {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Filtros del listado de pedidos de compra.
#[derive(Debug, Clone, Default)]
pub struct FiltroPedidos<'a> {
    pub estado: Option<&'a str>,
    pub proveedor_id: Option<u64>,
    pub almacen_destino_id: Option<u64>,
    pub pedido_venta_id: Option<u64>,
    /// Solo los que tienen alguna línea de estos artículos (`Some(&[])` no devuelve nada).
    pub articulos: Option<&'a [u64]>,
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
    if let Some(id) = filtro.proveedor_id {
        consulta.push(" AND proveedor_id = ").push_bind(id);
    }
    if let Some(id) = filtro.almacen_destino_id {
        consulta.push(" AND almacen_destino_id = ").push_bind(id);
    }
    if let Some(id) = filtro.pedido_venta_id {
        consulta.push(" AND pedido_venta_id = ").push_bind(id);
    }
    if let Some(articulos) = filtro.articulos {
        if articulos.is_empty() {
            consulta.push(" AND 1 = 0");
        } else {
            consulta.push(
                " AND EXISTS (SELECT 1 FROM compras_linea l \
                 WHERE l.pedido_id = compras_pedido.id AND l.articulo_id IN (",
            );
            let mut separados = consulta.separated(", ");
            for id in articulos {
                separados.push_bind(*id);
            }
            consulta.push("))");
        }
    }
    if let Some(codigo) = filtro.codigo {
        consulta
            .push(" AND codigo LIKE ")
            .push_bind(patron_contiene(codigo));
    }
    if let Some(desde) = filtro.desde {
        consulta.push(" AND fecha >= ").push_bind(desde);
    }
    if let Some(hasta) = filtro.hasta {
        consulta.push(" AND fecha <= ").push_bind(hasta);
    }
}

/// Página del listado de pedidos de compra, del más reciente al más antiguo, y el total del
/// filtro.
pub async fn listar_pedidos(
    conexion: &mut MySqlConnection,
    filtro: &FiltroPedidos<'_>,
) -> Resultado<(Vec<FilaPedido>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM compras_pedido");
    condiciones_pedidos(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_PEDIDO);
    condiciones_pedidos(&mut consulta, filtro);
    consulta
        .push(" ORDER BY fecha DESC, id DESC LIMIT ")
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

/// Línea de pedido de compra guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaLinea {
    pub id: u64,
    pub pedido_id: u64,
    pub linea: u16,
    pub articulo_id: u64,
    pub cantidad: u32,
    pub precio_unitario_cent: i64,
    pub porcentaje_centesimas: i64,
    pub cantidad_recibida: u32,
}

const SELECT_LINEA: &str = "SELECT id, pedido_id, linea, articulo_id, cantidad, \
     precio_unitario_cent, CAST(ROUND(porcentaje_impuesto * 100) AS SIGNED) AS \
     porcentaje_centesimas, cantidad_recibida FROM compras_linea";

/// Líneas de varios pedidos de compra, por pedido y número de línea.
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

/// Línea nueva ya comprobada, con el precio de compra y el impuesto copiados del catálogo (o el
/// precio acordado con el proveedor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatosLinea {
    pub articulo_id: u64,
    pub cantidad: u32,
    pub precio_unitario_cent: i64,
    pub porcentaje_centesimas: i64,
}

/// Inserta las líneas de un pedido de compra, numeradas desde 1.
pub async fn crear_lineas(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    lineas: &[DatosLinea],
    creado_por: u64,
) -> Resultado<()> {
    for (i, l) in lineas.iter().enumerate() {
        sqlx::query(
            "INSERT INTO compras_linea \
             (pedido_id, linea, articulo_id, cantidad, precio_unitario_cent, \
              porcentaje_impuesto, creado_por) \
             VALUES (?, ?, ?, ?, ?, ? / 100, ?)",
        )
        .bind(pedido_id)
        .bind(u16::try_from(i + 1).unwrap_or(u16::MAX))
        .bind(l.articulo_id)
        .bind(l.cantidad)
        .bind(l.precio_unitario_cent)
        .bind(l.porcentaje_centesimas)
        .bind(creado_por)
        .execute(&mut *conexion)
        .await?;
    }
    Ok(())
}

/// Borra todas las líneas de un pedido de compra (para sustituirlas mientras es un borrador).
pub async fn borrar_lineas(conexion: &mut MySqlConnection, pedido_id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM compras_linea WHERE pedido_id = ?")
        .bind(pedido_id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Suma `cantidad` a lo recibido de una línea, sin pasar de lo pedido. Devuelve `false`, sin
/// cambiar nada, si se pasaría (el CHECK del modelo también lo impide).
pub async fn sumar_recibida(
    conexion: &mut MySqlConnection,
    linea_id: u64,
    cantidad: u32,
    actualizado_por: u64,
) -> Resultado<bool> {
    let r = sqlx::query(
        "UPDATE compras_linea SET cantidad_recibida = cantidad_recibida + ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ? AND cantidad_recibida + ? <= cantidad",
    )
    .bind(cantidad)
    .bind(actualizado_por)
    .bind(linea_id)
    .bind(cantidad)
    .execute(conexion)
    .await?;
    Ok(r.rows_affected() == 1)
}
