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
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

use crate::servicio::patron_contiene;

pub(crate) const ORDEN_PEDIDOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "fecha",
        columna: "fecha",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
];

pub(crate) const ORDEN_FACTURAS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "fecha",
        columna: "f.fecha",
    },
    CampoOrden {
        nombre: "vencimiento",
        columna: "f.vencimiento",
    },
    CampoOrden {
        nombre: "numero_proveedor",
        columna: "f.numero_proveedor",
    },
    CampoOrden {
        nombre: "total",
        columna: "f.total_cent",
    },
];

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
    creado_por: Option<u64>,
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
    pub orden: Orden,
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
        .push(" ORDER BY ")
        .push(filtro.orden.sql("fecha DESC, id DESC"))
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
    creado_por: Option<u64>,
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

// ---------------------------------------------------------------------------------------------
// Facturas de proveedor, su desglose de IVA y sus pagos (PI-101)
// ---------------------------------------------------------------------------------------------

/// Factura de proveedor guardada, con lo pagado hasta ahora.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaFactura {
    pub id: u64,
    pub proveedor_id: u64,
    pub numero_proveedor: String,
    pub pedido_id: Option<u64>,
    pub fecha: NaiveDate,
    pub vencimiento: Option<NaiveDate>,
    pub moneda: String,
    pub total_cent: i64,
    pub documento_id: Option<u64>,
    pub pagado_cent: i64,
}

const SELECT_FACTURA: &str = "SELECT f.id, f.proveedor_id, f.numero_proveedor, f.pedido_id, \
     f.fecha, f.vencimiento, f.moneda, f.total_cent, f.documento_id, \
     CAST(COALESCE((SELECT SUM(p.importe_cent) FROM compras_pago p WHERE p.factura_id = f.id), 0) \
     AS SIGNED) AS pagado_cent FROM compras_factura f";

/// Una factura de proveedor por su identificador; con `bloquear`, la fila queda bloqueada hasta
/// el final de la transacción (para que dos pagos a la vez no superen el total).
pub async fn factura_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaFactura>> {
    let mut consulta = QueryBuilder::new(SELECT_FACTURA);
    consulta.push(" WHERE f.id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaFactura>()
        .fetch_optional(conexion)
        .await?)
}

/// Datos de una factura de proveedor ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosFactura<'a> {
    pub proveedor_id: u64,
    pub numero_proveedor: &'a str,
    pub pedido_id: Option<u64>,
    pub fecha: NaiveDate,
    pub vencimiento: Option<NaiveDate>,
    pub moneda: &'a str,
    pub total_cent: i64,
    pub documento_id: Option<u64>,
}

/// Inserta una factura de proveedor. Devuelve `None` si ese proveedor ya tiene una factura con
/// ese número.
pub async fn crear_factura(
    conexion: &mut MySqlConnection,
    datos: &DatosFactura<'_>,
    creado_por: u64,
) -> Resultado<Option<u64>> {
    let r = sqlx::query(
        "INSERT INTO compras_factura \
         (proveedor_id, numero_proveedor, pedido_id, fecha, vencimiento, moneda, total_cent, \
          documento_id, creado_en, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(datos.proveedor_id)
    .bind(datos.numero_proveedor)
    .bind(datos.pedido_id)
    .bind(datos.fecha)
    .bind(datos.vencimiento)
    .bind(datos.moneda)
    .bind(datos.total_cent)
    .bind(datos.documento_id)
    .bind(creado_por)
    .execute(conexion)
    .await;
    match r {
        Ok(r) => Ok(Some(r.last_insert_id())),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Cambia una factura de proveedor. Devuelve `false` si el número choca con otra factura del
/// mismo proveedor.
pub async fn modificar_factura(
    conexion: &mut MySqlConnection,
    id: u64,
    datos: &DatosFactura<'_>,
    actualizado_por: u64,
) -> Resultado<bool> {
    let r = sqlx::query(
        "UPDATE compras_factura SET proveedor_id = ?, numero_proveedor = ?, pedido_id = ?, \
         fecha = ?, vencimiento = ?, moneda = ?, total_cent = ?, documento_id = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(datos.proveedor_id)
    .bind(datos.numero_proveedor)
    .bind(datos.pedido_id)
    .bind(datos.fecha)
    .bind(datos.vencimiento)
    .bind(datos.moneda)
    .bind(datos.total_cent)
    .bind(datos.documento_id)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await;
    match r {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_unique_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Fila del desglose de IVA de una factura de proveedor.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaImpuesto {
    pub factura_id: u64,
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// Desglose de IVA de varias facturas, por factura y porcentaje.
pub async fn impuestos_de(
    conexion: &mut MySqlConnection,
    facturas: &[u64],
) -> Resultado<Vec<FilaImpuesto>> {
    if facturas.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT factura_id, CAST(ROUND(porcentaje * 100) AS SIGNED) AS porcentaje_centesimas, \
         base_cent, cuota_cent FROM compras_factura_impuesto WHERE factura_id IN (",
    );
    let mut separados = consulta.separated(", ");
    for id in facturas {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY factura_id, porcentaje DESC");
    Ok(consulta
        .build_query_as::<FilaImpuesto>()
        .fetch_all(conexion)
        .await?)
}

/// Sustituye el desglose de IVA de una factura.
pub async fn guardar_impuestos(
    conexion: &mut MySqlConnection,
    factura_id: u64,
    desglose: &[crate::dominio::TipoImpuesto],
) -> Resultado<()> {
    sqlx::query("DELETE FROM compras_factura_impuesto WHERE factura_id = ?")
        .bind(factura_id)
        .execute(&mut *conexion)
        .await?;
    for t in desglose {
        sqlx::query(
            "INSERT INTO compras_factura_impuesto (factura_id, porcentaje, base_cent, cuota_cent) \
             VALUES (?, ? / 100, ?, ?)",
        )
        .bind(factura_id)
        .bind(t.porcentaje_centesimas)
        .bind(t.base_cent)
        .bind(t.cuota_cent)
        .execute(&mut *conexion)
        .await?;
    }
    Ok(())
}

/// Filtros del listado de facturas de proveedor.
#[derive(Debug, Clone, Default)]
pub struct FiltroFacturas<'a> {
    pub orden: Orden,
    pub proveedor_id: Option<u64>,
    pub pedido_id: Option<u64>,
    /// `pendiente`, `parcial`, `pagada` o `vencida`.
    pub estado_pago: Option<&'a str>,
    /// Texto contenido en el número del proveedor.
    pub numero: Option<&'a str>,
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_facturas(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroFacturas<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(id) = filtro.proveedor_id {
        consulta.push(" AND f.proveedor_id = ").push_bind(id);
    }
    if let Some(id) = filtro.pedido_id {
        consulta.push(" AND f.pedido_id = ").push_bind(id);
    }
    if let Some(numero) = filtro.numero {
        consulta
            .push(" AND f.numero_proveedor LIKE ")
            .push_bind(patron_contiene(numero));
    }
    if let Some(d) = filtro.desde {
        consulta.push(" AND f.fecha >= ").push_bind(d);
    }
    if let Some(h) = filtro.hasta {
        consulta.push(" AND f.fecha <= ").push_bind(h);
    }
    if let Some(estado) = filtro.estado_pago {
        const PAGADO: &str = "COALESCE((SELECT SUM(p.importe_cent) FROM compras_pago p WHERE p.factura_id = f.id), 0)";
        let vencida = "(f.vencimiento IS NOT NULL AND f.vencimiento < UTC_DATE())";
        let condicion = match estado {
            "pagada" => format!(" AND {PAGADO} >= f.total_cent"),
            "vencida" => format!(" AND {PAGADO} < f.total_cent AND {vencida}"),
            "parcial" => format!(" AND {PAGADO} > 0 AND {PAGADO} < f.total_cent AND NOT {vencida}"),
            _ => format!(" AND {PAGADO} = 0 AND NOT {vencida}"),
        };
        consulta.push(condicion);
    }
}

/// Página de facturas de proveedor, de la más reciente a la más antigua, y el total.
pub async fn listar_facturas(
    conexion: &mut MySqlConnection,
    filtro: &FiltroFacturas<'_>,
) -> Resultado<(Vec<FilaFactura>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM compras_factura f");
    condiciones_facturas(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_FACTURA);
    condiciones_facturas(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("f.fecha DESC, f.id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaFactura>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Pago a un proveedor guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPago {
    pub id: u64,
    pub factura_id: u64,
    pub fecha: NaiveDate,
    pub importe_cent: i64,
    pub moneda: String,
    pub metodo: String,
    pub referencia: Option<String>,
    pub creado_por: Option<u64>,
}

/// Pagos de una factura, del más antiguo al más reciente.
pub async fn pagos_de(conexion: &mut MySqlConnection, factura_id: u64) -> Resultado<Vec<FilaPago>> {
    Ok(sqlx::query_as::<_, FilaPago>(
        "SELECT id, factura_id, fecha, importe_cent, moneda, CAST(metodo AS CHAR) AS metodo, \
         referencia, creado_por FROM compras_pago WHERE factura_id = ? ORDER BY fecha, id",
    )
    .bind(factura_id)
    .fetch_all(conexion)
    .await?)
}

/// Datos de un pago ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosPago<'a> {
    pub factura_id: u64,
    pub fecha: NaiveDate,
    pub importe_cent: i64,
    pub moneda: &'a str,
    pub metodo: &'a str,
    pub referencia: Option<&'a str>,
}

/// Inserta un pago a un proveedor y devuelve su id.
pub async fn crear_pago(
    conexion: &mut MySqlConnection,
    datos: &DatosPago<'_>,
    creado_por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO compras_pago \
         (factura_id, fecha, importe_cent, moneda, metodo, referencia, creado_en, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(datos.factura_id)
    .bind(datos.fecha)
    .bind(datos.importe_cent)
    .bind(datos.moneda)
    .bind(datos.metodo)
    .bind(datos.referencia)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Fila del resumen trimestral de IVA soportado (vista `compras_v_iva_trimestre`).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaIva {
    pub moneda: String,
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// IVA soportado de un trimestre por moneda y tipo (PI-101).
pub async fn iva_trimestre(
    conexion: &mut MySqlConnection,
    anio: i32,
    trimestre: u8,
) -> Resultado<Vec<FilaIva>> {
    Ok(sqlx::query_as::<_, FilaIva>(
        "SELECT moneda, CAST(ROUND(porcentaje * 100) AS SIGNED) AS porcentaje_centesimas, \
         CAST(base_cent AS SIGNED) AS base_cent, CAST(cuota_cent AS SIGNED) AS cuota_cent \
         FROM compras_v_iva_trimestre WHERE anio = ? AND trimestre = ? \
         ORDER BY moneda, porcentaje DESC",
    )
    .bind(anio)
    .bind(trimestre)
    .fetch_all(conexion)
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Pedido de compra automático (PI-99)
// ---------------------------------------------------------------------------------------------

/// Lo que falta por recibir de un artículo en compras abiertas a un almacén, por pedido de venta
/// (`None`: compras de existencias propias).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaEnCamino {
    pub articulo_id: u64,
    pub pedido_venta_id: Option<u64>,
    pub pendiente: i64,
}

/// Unidades pendientes de recibir de estos artículos en las compras abiertas (borrador, enviado,
/// confirmado o recibido en parte) que van a un almacén.
pub async fn en_camino(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
    articulos: &[u64],
) -> Resultado<Vec<FilaEnCamino>> {
    if articulos.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT l.articulo_id, p.pedido_venta_id, \
         CAST(SUM(l.cantidad - l.cantidad_recibida) AS SIGNED) AS pendiente \
         FROM compras_linea l JOIN compras_pedido p ON p.id = l.pedido_id \
         WHERE p.estado IN ('borrador', 'enviado', 'confirmado', 'recibido_parcial') \
         AND p.almacen_destino_id = ",
    );
    consulta
        .push_bind(almacen_id)
        .push(" AND l.articulo_id IN (");
    let mut separados = consulta.separated(", ");
    for id in articulos {
        separados.push_bind(*id);
    }
    consulta.push(") GROUP BY l.articulo_id, p.pedido_venta_id");
    Ok(consulta
        .build_query_as::<FilaEnCamino>()
        .fetch_all(conexion)
        .await?)
}

// ---------------------------------------------------------------------------------------------
// Margen y exportación (PI-99, PI-101)
// ---------------------------------------------------------------------------------------------

/// Lo comprado para un pedido de venta: compras no canceladas y su base sin IVA.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaCompraDeVenta {
    pub pedido_venta_id: u64,
    pub compras: i64,
    pub base_cent: i64,
    pub moneda: String,
    pub primera: NaiveDate,
}

/// Compras no canceladas ligadas a un pedido de venta, agrupadas por pedido, con la fecha de la
/// compra entre `desde` y `hasta` (incluidas).
pub async fn compras_por_venta(
    conexion: &mut MySqlConnection,
    desde: Option<NaiveDate>,
    hasta: Option<NaiveDate>,
) -> Resultado<Vec<FilaCompraDeVenta>> {
    let mut consulta = QueryBuilder::new(
        "SELECT p.pedido_venta_id, CAST(COUNT(DISTINCT p.id) AS SIGNED) AS compras, \
         CAST(COALESCE(SUM(l.cantidad * l.precio_unitario_cent), 0) AS SIGNED) AS base_cent, \
         MIN(p.moneda) AS moneda, MIN(p.fecha) AS primera \
         FROM compras_pedido p JOIN compras_linea l ON l.pedido_id = p.id \
         WHERE p.pedido_venta_id IS NOT NULL AND p.estado <> 'cancelado'",
    );
    if let Some(d) = desde {
        consulta.push(" AND p.fecha >= ").push_bind(d);
    }
    if let Some(h) = hasta {
        consulta.push(" AND p.fecha <= ").push_bind(h);
    }
    consulta.push(" GROUP BY p.pedido_venta_id ORDER BY primera DESC, p.pedido_venta_id DESC");
    Ok(consulta
        .build_query_as::<FilaCompraDeVenta>()
        .fetch_all(conexion)
        .await?)
}

/// Pago con el número de su factura y el proveedor, para exportarlo.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPagoExportado {
    pub fecha: NaiveDate,
    pub importe_cent: i64,
    pub moneda: String,
    pub metodo: String,
    pub referencia: Option<String>,
    pub factura_id: u64,
    pub numero_proveedor: String,
    pub proveedor_id: u64,
}

/// Pagos con fecha entre `desde` y `hasta` (incluidas), del más antiguo al más reciente.
pub async fn pagos_entre(
    conexion: &mut MySqlConnection,
    desde: Option<NaiveDate>,
    hasta: Option<NaiveDate>,
) -> Resultado<Vec<FilaPagoExportado>> {
    let mut consulta = QueryBuilder::new(
        "SELECT p.fecha, p.importe_cent, p.moneda, CAST(p.metodo AS CHAR) AS metodo, \
         p.referencia, p.factura_id, f.numero_proveedor, f.proveedor_id \
         FROM compras_pago p JOIN compras_factura f ON f.id = p.factura_id WHERE 1 = 1",
    );
    if let Some(d) = desde {
        consulta.push(" AND p.fecha >= ").push_bind(d);
    }
    if let Some(h) = hasta {
        consulta.push(" AND p.fecha <= ").push_bind(h);
    }
    consulta.push(" ORDER BY p.fecha, p.id");
    Ok(consulta
        .build_query_as::<FilaPagoExportado>()
        .fetch_all(conexion)
        .await?)
}

/// Fila del IVA soportado de un año, con su trimestre.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaIvaAnual {
    pub trimestre: i64,
    pub moneda: String,
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// IVA soportado de los cuatro trimestres de un año, por moneda y tipo (PI-101).
pub async fn iva_anio(conexion: &mut MySqlConnection, anio: i32) -> Resultado<Vec<FilaIvaAnual>> {
    Ok(sqlx::query_as::<_, FilaIvaAnual>(
        "SELECT CAST(trimestre AS SIGNED) AS trimestre, moneda, \
         CAST(ROUND(porcentaje * 100) AS SIGNED) AS porcentaje_centesimas, \
         CAST(base_cent AS SIGNED) AS base_cent, CAST(cuota_cent AS SIGNED) AS cuota_cent \
         FROM compras_v_iva_trimestre WHERE anio = ? ORDER BY trimestre, moneda, porcentaje DESC",
    )
    .bind(anio)
    .fetch_all(conexion)
    .await?)
}
