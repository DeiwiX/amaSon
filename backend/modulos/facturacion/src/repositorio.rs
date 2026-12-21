//! Consultas SQL de las tablas `facturacion_*`. Es el único sitio del módulo con SQL, siempre con
//! parámetros. No comprueba permisos: eso lo hacen los casos de uso.

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::orden::{CampoOrden, Orden};
use nucleo::{ErrorNucleo, Resultado};
use sqlx::{MySqlConnection, QueryBuilder};

pub(crate) const ORDEN_RECLAMACIONES: &[CampoOrden] = &[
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
    CampoOrden {
        nombre: "tipo",
        columna: "tipo",
    },
];

pub(crate) const ORDEN_PAGOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "momento",
        columna: "momento",
    },
    CampoOrden {
        nombre: "importe",
        columna: "importe_cent",
    },
    CampoOrden {
        nombre: "tipo",
        columna: "tipo",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
];

pub(crate) const ORDEN_FACTURAS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "numero",
        columna: "f.numero",
    },
    CampoOrden {
        nombre: "fecha_emision",
        columna: "f.fecha_emision",
    },
    CampoOrden {
        nombre: "fecha_vencimiento",
        columna: "f.fecha_vencimiento",
    },
    CampoOrden {
        nombre: "total",
        columna: "f.total_cent",
    },
    CampoOrden {
        nombre: "estado_pago",
        columna: "estado_pago",
    },
];

pub(crate) const ORDEN_ALBARANES: &[CampoOrden] = &[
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

// ---------------------------------------------------------------------------------------------
// Facturas
// ---------------------------------------------------------------------------------------------

/// Factura guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaFactura {
    pub id: u64,
    pub serie: String,
    pub numero: u32,
    pub cliente_id: u64,
    pub pedido_id: Option<u64>,
    pub fecha_emision: NaiveDate,
    pub periodo_desde: Option<NaiveDate>,
    pub periodo_hasta: Option<NaiveDate>,
    pub fecha_vencimiento: NaiveDate,
    pub moneda: String,
    pub base_cent: i64,
    pub impuestos_cent: i64,
    pub total_cent: i64,
    pub estado: String,
    pub origen: String,
    pub rectifica_id: Option<u64>,
    pub emitida_por: Option<u64>,
    pub creado_en: DateTime<Utc>,
}

const SELECT_FACTURA: &str = "SELECT id, serie, numero, cliente_id, pedido_id, fecha_emision, \
     periodo_desde, periodo_hasta, fecha_vencimiento, moneda, base_cent, impuestos_cent, total_cent, \
     CAST(estado AS CHAR) AS estado, CAST(origen AS CHAR) AS origen, rectifica_id, emitida_por, \
     creado_en FROM facturacion_factura";

/// Siguiente número de una serie. Bloquea la serie hasta el final de la transacción, para que la
/// numeración sea correlativa y sin huecos (PI-66).
pub async fn siguiente_numero(conexion: &mut MySqlConnection, serie: &str) -> Resultado<u32> {
    let (maximo,): (Option<u32>,) =
        sqlx::query_as("SELECT MAX(numero) FROM facturacion_factura WHERE serie = ? FOR UPDATE")
            .bind(serie)
            .fetch_one(conexion)
            .await?;
    Ok(maximo.unwrap_or(0) + 1)
}

/// Datos de una factura nueva, ya emitida.
#[derive(Debug, Clone)]
pub struct DatosFactura<'a> {
    pub serie: &'a str,
    pub numero: u32,
    pub cliente_id: u64,
    pub pedido_id: Option<u64>,
    pub fecha_emision: NaiveDate,
    pub periodo_desde: Option<NaiveDate>,
    pub periodo_hasta: Option<NaiveDate>,
    pub fecha_vencimiento: NaiveDate,
    pub moneda: &'a str,
    pub base_cent: i64,
    pub impuestos_cent: i64,
    pub total_cent: i64,
    /// `manual`, `automatica` o `solicitud_cliente`.
    pub origen: &'a str,
    pub rectifica_id: Option<u64>,
    /// Quién la emitió; `None` si la emitió la aplicación sola.
    pub emitida_por: Option<u64>,
}

/// Inserta una factura ya emitida (PI-66: sale directa, sin borrador).
pub async fn crear_factura(conexion: &mut MySqlConnection, d: &DatosFactura<'_>) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO facturacion_factura \
         (serie, numero, cliente_id, pedido_id, fecha_emision, periodo_desde, periodo_hasta, \
          fecha_vencimiento, moneda, base_cent, impuestos_cent, total_cent, estado, origen, \
          rectifica_id, emitida_por, creado_en, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 'emitida', ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(d.serie)
    .bind(d.numero)
    .bind(d.cliente_id)
    .bind(d.pedido_id)
    .bind(d.fecha_emision)
    .bind(d.periodo_desde)
    .bind(d.periodo_hasta)
    .bind(d.fecha_vencimiento)
    .bind(d.moneda)
    .bind(d.base_cent)
    .bind(d.impuestos_cent)
    .bind(d.total_cent)
    .bind(d.origen)
    .bind(d.rectifica_id)
    .bind(d.emitida_por)
    .bind(d.emitida_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Línea de una factura nueva.
#[derive(Debug, Clone)]
pub struct DatosLineaFactura {
    pub albaran_linea_id: Option<u64>,
    pub concepto: String,
    pub cantidad: u32,
    pub precio_unitario_cent: i64,
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// Inserta las líneas de una factura, numeradas desde 1.
pub async fn crear_lineas_factura(
    conexion: &mut MySqlConnection,
    factura_id: u64,
    lineas: &[DatosLineaFactura],
) -> Resultado<()> {
    for (i, l) in lineas.iter().enumerate() {
        let numero = u16::try_from(i + 1).unwrap_or(u16::MAX);
        sqlx::query(
            "INSERT INTO facturacion_factura_linea \
             (factura_id, linea, albaran_linea_id, concepto, cantidad, precio_unitario_cent, \
              porcentaje_impuesto, base_cent, cuota_cent) \
             VALUES (?, ?, ?, ?, ?, ?, ? / 100, ?, ?)",
        )
        .bind(factura_id)
        .bind(numero)
        .bind(l.albaran_linea_id)
        .bind(&l.concepto)
        .bind(l.cantidad)
        .bind(l.precio_unitario_cent)
        .bind(l.porcentaje_centesimas)
        .bind(l.base_cent)
        .bind(l.cuota_cent)
        .execute(&mut *conexion)
        .await?;
    }
    Ok(())
}

/// Una factura por su identificador; con `bloquear`, la fila queda bloqueada.
pub async fn factura_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaFactura>> {
    let mut consulta = QueryBuilder::new(SELECT_FACTURA);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaFactura>()
        .fetch_optional(conexion)
        .await?)
}

/// Factura ordinaria emitida al pagar un pedido (PI-66), si la tiene.
pub async fn factura_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
) -> Resultado<Option<FilaFactura>> {
    let mut consulta = QueryBuilder::new(SELECT_FACTURA);
    consulta
        .push(" WHERE pedido_id = ")
        .push_bind(pedido_id)
        .push(" AND rectifica_id IS NULL AND estado = 'emitida' ORDER BY id LIMIT 1");
    Ok(consulta
        .build_query_as::<FilaFactura>()
        .fetch_optional(conexion)
        .await?)
}

/// Facturas emitidas de un cliente (ordinarias y rectificativas), por orden de emisión.
pub async fn facturas_emitidas_de_cliente(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<Vec<FilaFactura>> {
    let mut consulta = QueryBuilder::new(SELECT_FACTURA);
    consulta
        .push(" WHERE cliente_id = ")
        .push_bind(cliente_id)
        .push(" AND estado = 'emitida' ORDER BY id");
    Ok(consulta
        .build_query_as::<FilaFactura>()
        .fetch_all(conexion)
        .await?)
}

/// Rectificativas de una factura, por orden de emisión: la que la anula entera o las de sus
/// reembolsos parciales.
pub async fn rectificativas_de(
    conexion: &mut MySqlConnection,
    factura_id: u64,
) -> Resultado<Vec<FilaFactura>> {
    let mut consulta = QueryBuilder::new(SELECT_FACTURA);
    consulta
        .push(" WHERE rectifica_id = ")
        .push_bind(factura_id)
        .push(" ORDER BY id");
    Ok(consulta
        .build_query_as::<FilaFactura>()
        .fetch_all(conexion)
        .await?)
}

/// Facturas a las que se aplicó un cobro.
pub async fn facturas_de_cobro(
    conexion: &mut MySqlConnection,
    pago_id: u64,
) -> Resultado<Vec<u64>> {
    let filas: Vec<(u64,)> = sqlx::query_as(
        "SELECT factura_id FROM facturacion_pago_aplicacion \
         WHERE pago_id = ? AND factura_id IS NOT NULL ORDER BY factura_id FOR UPDATE",
    )
    .bind(pago_id)
    .fetch_all(conexion)
    .await?;
    let mut ids: Vec<_> = filas.into_iter().map(|f| f.0).collect();
    ids.dedup();
    Ok(ids)
}

/// Rectificativa de una factura, si la tiene.
pub async fn rectificativa_de(
    conexion: &mut MySqlConnection,
    factura_id: u64,
) -> Resultado<Option<FilaFactura>> {
    let mut consulta = QueryBuilder::new(SELECT_FACTURA);
    consulta
        .push(" WHERE rectifica_id = ")
        .push_bind(factura_id)
        .push(" ORDER BY id LIMIT 1");
    Ok(consulta
        .build_query_as::<FilaFactura>()
        .fetch_optional(conexion)
        .await?)
}

/// Factura con su saldo (PI-104): lo cobrado, lo pendiente y el estado de cobro.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaFacturaSaldo {
    #[sqlx(flatten)]
    pub factura: FilaFactura,
    pub cobrado_cent: i64,
    pub pendiente_cent: i64,
    /// Lo reembolsado de los cobros de la factura (decisión del 18 dic 2026).
    pub reembolsado_cent: i64,
    /// `pendiente`, `parcial`, `pagada`, `vencida`, `reembolsada` o `anulada`.
    pub estado_pago: String,
}

const SELECT_FACTURA_SALDO: &str = "SELECT f.id, f.serie, f.numero, f.cliente_id, f.pedido_id, \
     f.fecha_emision, f.periodo_desde, f.periodo_hasta, f.fecha_vencimiento, f.moneda, f.base_cent, \
     f.impuestos_cent, f.total_cent, CAST(f.estado AS CHAR) AS estado, \
     CAST(f.origen AS CHAR) AS origen, f.rectifica_id, f.emitida_por, f.creado_en, \
     CAST(COALESCE(s.cobrado_cent, 0) AS SIGNED) AS cobrado_cent, \
     CAST(COALESCE(s.pendiente_cent, f.total_cent) AS SIGNED) AS pendiente_cent, \
     CAST(COALESCE(s.reembolsado_cent, 0) AS SIGNED) AS reembolsado_cent, \
     CAST(COALESCE(s.estado_pago, 'pendiente') AS CHAR) AS estado_pago \
     FROM facturacion_factura f LEFT JOIN facturacion_v_saldo s ON s.factura_id = f.id";

/// Filtro del listado de facturas.
#[derive(Debug, Clone, Default)]
pub struct FiltroFacturas<'a> {
    pub orden: Orden,
    pub cliente_id: Option<u64>,
    pub pedido_id: Option<u64>,
    /// `A` ordinarias, `R` rectificativas.
    pub letra: Option<&'a str>,
    pub estado_pago: Option<&'a str>,
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_facturas(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroFacturas<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(c) = f.cliente_id {
        consulta.push(" AND f.cliente_id = ").push_bind(c);
    }
    if let Some(p) = f.pedido_id {
        consulta.push(" AND f.pedido_id = ").push_bind(p);
    }
    if let Some(l) = f.letra {
        consulta
            .push(" AND f.serie LIKE ")
            .push_bind(format!("{l}%"));
    }
    if let Some(e) = f.estado_pago {
        consulta
            .push(" AND COALESCE(s.estado_pago, 'pendiente') = ")
            .push_bind(e.to_string());
    }
    if let Some(d) = f.desde {
        consulta.push(" AND f.fecha_emision >= ").push_bind(d);
    }
    if let Some(h) = f.hasta {
        consulta.push(" AND f.fecha_emision <= ").push_bind(h);
    }
}

/// Página del listado de facturas, de la más reciente a la más antigua, y el total del filtro.
pub async fn listar_facturas(
    conexion: &mut MySqlConnection,
    filtro: &FiltroFacturas<'_>,
) -> Resultado<(Vec<FilaFacturaSaldo>, u64)> {
    let mut cuenta = QueryBuilder::new(
        "SELECT COUNT(*) FROM facturacion_factura f \
         LEFT JOIN facturacion_v_saldo s ON s.factura_id = f.id",
    );
    condiciones_facturas(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    let mut consulta = QueryBuilder::new(SELECT_FACTURA_SALDO);
    condiciones_facturas(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("f.fecha_emision DESC, f.id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaFacturaSaldo>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Una factura con su saldo.
pub async fn factura_con_saldo(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaFacturaSaldo>> {
    let mut consulta = QueryBuilder::new(SELECT_FACTURA_SALDO);
    consulta.push(" WHERE f.id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaFacturaSaldo>()
        .fetch_optional(conexion)
        .await?)
}

/// Línea de factura guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaLineaFactura {
    pub linea: u16,
    pub albaran_linea_id: Option<u64>,
    pub concepto: String,
    pub cantidad: u32,
    pub precio_unitario_cent: i64,
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// Líneas de una factura, en orden.
pub async fn lineas_factura(
    conexion: &mut MySqlConnection,
    factura_id: u64,
) -> Resultado<Vec<FilaLineaFactura>> {
    Ok(sqlx::query_as(
        "SELECT linea, albaran_linea_id, concepto, cantidad, precio_unitario_cent, \
         CAST(ROUND(porcentaje_impuesto * 100) AS SIGNED) AS porcentaje_centesimas, base_cent, \
         cuota_cent FROM facturacion_factura_linea WHERE factura_id = ? ORDER BY linea",
    )
    .bind(factura_id)
    .fetch_all(conexion)
    .await?)
}

/// Resumen de IVA repercutido de un trimestre (PI-101).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaIva {
    pub trimestre: u8,
    pub moneda: String,
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// IVA repercutido de un año, por trimestre, moneda y tipo.
pub async fn iva_del_anio(conexion: &mut MySqlConnection, anio: i32) -> Resultado<Vec<FilaIva>> {
    Ok(sqlx::query_as(
        "SELECT CAST(trimestre AS UNSIGNED) AS trimestre, moneda, \
         CAST(ROUND(porcentaje_impuesto * 100) AS SIGNED) AS porcentaje_centesimas, \
         CAST(base_cent AS SIGNED) AS base_cent, CAST(cuota_cent AS SIGNED) AS cuota_cent \
         FROM facturacion_v_iva_trimestre WHERE anio = ? \
         ORDER BY trimestre, moneda, porcentaje_impuesto",
    )
    .bind(anio)
    .fetch_all(conexion)
    .await?)
}

// ---------------------------------------------------------------------------------------------
// Albaranes
// ---------------------------------------------------------------------------------------------

/// Albarán guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaAlbaran {
    pub id: u64,
    pub codigo: String,
    pub pedido_id: u64,
    pub fecha: NaiveDate,
    pub estado: String,
    pub factura_id: Option<u64>,
}

const SELECT_ALBARAN: &str = "SELECT id, codigo, pedido_id, fecha, CAST(estado AS CHAR) AS estado, \
     factura_id FROM facturacion_albaran";

/// Crea un albarán y devuelve su identificador y su código (`ALB-2026-000123`).
pub async fn crear_albaran(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    fecha: NaiveDate,
    factura_id: Option<u64>,
    creado_por: u64,
) -> Resultado<(u64, String)> {
    // Código provisional único y, ya con el id, el definitivo (como en pedidos).
    let r = sqlx::query(
        "INSERT INTO facturacion_albaran (codigo, pedido_id, fecha, factura_id, creado_en, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(pedido_id)
    .bind(fecha)
    .bind(factura_id)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let codigo = crate::dominio::codigo_albaran(chrono::Datelike::year(&fecha), id);
    sqlx::query("UPDATE facturacion_albaran SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo))
}

/// Inserta las líneas de un albarán: (línea de pedido, cantidad servida).
pub async fn crear_lineas_albaran(
    conexion: &mut MySqlConnection,
    albaran_id: u64,
    lineas: &[(u64, u32)],
) -> Resultado<Vec<u64>> {
    let mut ids = Vec::with_capacity(lineas.len());
    for (pedido_linea_id, cantidad) in lineas {
        let r = sqlx::query(
            "INSERT INTO facturacion_albaran_linea (albaran_id, pedido_linea_id, cantidad) \
             VALUES (?, ?, ?)",
        )
        .bind(albaran_id)
        .bind(pedido_linea_id)
        .bind(cantidad)
        .execute(&mut *conexion)
        .await?;
        ids.push(r.last_insert_id());
    }
    Ok(ids)
}

/// Un albarán por su identificador; con `bloquear`, la fila queda bloqueada.
pub async fn albaran_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaAlbaran>> {
    let mut consulta = QueryBuilder::new(SELECT_ALBARAN);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaAlbaran>()
        .fetch_optional(conexion)
        .await?)
}

/// Filtro del listado de albaranes.
#[derive(Debug, Clone, Default)]
pub struct FiltroAlbaranes {
    pub orden: Orden,
    pub pedido_id: Option<u64>,
    pub factura_id: Option<u64>,
    /// `Some(true)`: solo los ya facturados; `Some(false)`: solo los pendientes.
    pub facturado: Option<bool>,
    pub estado: Option<String>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_albaranes(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroAlbaranes) {
    consulta.push(" WHERE 1 = 1");
    if let Some(p) = f.pedido_id {
        consulta.push(" AND pedido_id = ").push_bind(p);
    }
    if let Some(fa) = f.factura_id {
        consulta.push(" AND factura_id = ").push_bind(fa);
    }
    match f.facturado {
        Some(true) => {
            consulta.push(" AND factura_id IS NOT NULL");
        }
        Some(false) => {
            consulta.push(" AND factura_id IS NULL");
        }
        None => {}
    }
    if let Some(e) = &f.estado {
        consulta.push(" AND estado = ").push_bind(e.clone());
    }
}

/// Página del listado de albaranes, del más reciente al más antiguo, y el total del filtro.
pub async fn listar_albaranes(
    conexion: &mut MySqlConnection,
    filtro: &FiltroAlbaranes,
) -> Resultado<(Vec<FilaAlbaran>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM facturacion_albaran");
    condiciones_albaranes(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    let mut consulta = QueryBuilder::new(SELECT_ALBARAN);
    condiciones_albaranes(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("fecha DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaAlbaran>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Albaranes sin facturar ni anular con fecha hasta `hasta`, de los pedidos indicados o de
/// todos. Bloquea las filas para que no se facturen dos veces a la vez.
pub async fn albaranes_pendientes(
    conexion: &mut MySqlConnection,
    hasta: NaiveDate,
) -> Resultado<Vec<FilaAlbaran>> {
    let mut consulta = QueryBuilder::new(SELECT_ALBARAN);
    consulta
        .push(" WHERE factura_id IS NULL AND estado <> 'anulado' AND fecha <= ")
        .push_bind(hasta)
        .push(" ORDER BY fecha, id FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaAlbaran>()
        .fetch_all(conexion)
        .await?)
}

/// Albaranes por sus identificadores, bloqueados.
pub async fn albaranes_por_ids(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<FilaAlbaran>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_ALBARAN);
    consulta.push(" WHERE id IN (");
    let mut separados = consulta.separated(", ");
    for id in ids {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY fecha, id FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaAlbaran>()
        .fetch_all(conexion)
        .await?)
}

/// Liga a una factura los albaranes sin factura de un pedido (los que salieron antes de pagarlo).
pub async fn ligar_albaranes_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    factura_id: u64,
    usuario_id: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "UPDATE facturacion_albaran SET factura_id = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE pedido_id = ? AND factura_id IS NULL AND estado <> 'anulado'",
    )
    .bind(factura_id)
    .bind(usuario_id)
    .bind(pedido_id)
    .execute(conexion)
    .await?;
    Ok(r.rows_affected())
}

/// Liga un albarán a una factura.
pub async fn ligar_albaran(
    conexion: &mut MySqlConnection,
    albaran_id: u64,
    factura_id: u64,
    usuario_id: Option<u64>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE facturacion_albaran SET factura_id = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(factura_id)
    .bind(usuario_id)
    .bind(albaran_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Cambia el estado de un albarán (`entregado`, `anulado`).
pub async fn cambiar_estado_albaran(
    conexion: &mut MySqlConnection,
    albaran_id: u64,
    estado: &str,
    usuario_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE facturacion_albaran SET estado = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(usuario_id)
    .bind(albaran_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Línea de albarán guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaLineaAlbaran {
    pub id: u64,
    pub albaran_id: u64,
    pub pedido_linea_id: u64,
    pub cantidad: u32,
}

/// Líneas de varios albaranes, por albarán.
pub async fn lineas_albaranes(
    conexion: &mut MySqlConnection,
    albaranes: &[u64],
) -> Resultado<Vec<FilaLineaAlbaran>> {
    if albaranes.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT id, albaran_id, pedido_linea_id, cantidad FROM facturacion_albaran_linea \
         WHERE albaran_id IN (",
    );
    let mut separados = consulta.separated(", ");
    for id in albaranes {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY albaran_id, id");
    Ok(consulta
        .build_query_as::<FilaLineaAlbaran>()
        .fetch_all(conexion)
        .await?)
}

/// Unidades ya servidas en albaranes no anulados de cada línea de un pedido.
pub async fn servido_por_linea(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
) -> Resultado<Vec<(u64, u32)>> {
    let filas: Vec<(u64, i64)> = sqlx::query_as(
        "SELECT al.pedido_linea_id, CAST(SUM(al.cantidad) AS SIGNED) \
         FROM facturacion_albaran_linea al \
         JOIN facturacion_albaran a ON a.id = al.albaran_id AND a.estado <> 'anulado' \
         WHERE a.pedido_id = ? GROUP BY al.pedido_linea_id",
    )
    .bind(pedido_id)
    .fetch_all(conexion)
    .await?;
    Ok(filas
        .into_iter()
        .map(|(l, c)| (l, u32::try_from(c).unwrap_or(0)))
        .collect())
}

/// Indica si alguna línea del albarán ya está en una factura.
pub async fn albaran_tiene_lineas_facturadas(
    conexion: &mut MySqlConnection,
    albaran_id: u64,
) -> Resultado<bool> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM facturacion_factura_linea fl \
         JOIN facturacion_albaran_linea al ON al.id = fl.albaran_linea_id \
         WHERE al.albaran_id = ?",
    )
    .bind(albaran_id)
    .fetch_one(conexion)
    .await?;
    Ok(n > 0)
}

// ---------------------------------------------------------------------------------------------
// Pagos
// ---------------------------------------------------------------------------------------------

/// Cobro o reembolso guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPago {
    pub id: u64,
    pub cliente_id: Option<u64>,
    pub pedido_id: Option<u64>,
    pub tipo: String,
    pub momento: DateTime<Utc>,
    pub importe_cent: i64,
    pub moneda: String,
    pub modalidad: String,
    pub estado: String,
    pub referencia_redsys: Option<String>,
    pub pago_original_id: Option<u64>,
    pub reclamacion_id: Option<u64>,
    pub autorizado_por: Option<u64>,
    pub registrado_por: Option<u64>,
}

const SELECT_PAGO: &str = "SELECT id, cliente_id, pedido_id, CAST(tipo AS CHAR) AS tipo, momento, \
     importe_cent, moneda, CAST(modalidad AS CHAR) AS modalidad, CAST(estado AS CHAR) AS estado, \
     referencia_redsys, pago_original_id, reclamacion_id, autorizado_por, registrado_por \
     FROM facturacion_pago";

/// Datos de un cobro o un reembolso nuevo, ya confirmado.
#[derive(Debug, Clone)]
pub struct DatosPago<'a> {
    pub cliente_id: Option<u64>,
    pub pedido_id: Option<u64>,
    /// `cobro` o `reembolso`.
    pub tipo: &'a str,
    pub importe_cent: i64,
    pub moneda: &'a str,
    pub modalidad: &'a str,
    pub referencia_redsys: Option<&'a str>,
    pub pago_original_id: Option<u64>,
    pub reclamacion_id: Option<u64>,
    pub autorizado_por: Option<u64>,
    pub registrado_por: Option<u64>,
}

/// Inserta un pago confirmado.
pub async fn crear_pago(conexion: &mut MySqlConnection, d: &DatosPago<'_>) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO facturacion_pago \
         (cliente_id, pedido_id, tipo, momento, importe_cent, moneda, modalidad, estado, \
          referencia_redsys, pago_original_id, reclamacion_id, autorizado_por, registrado_por, \
          creado_en, creado_por) \
         VALUES (?, ?, ?, UTC_TIMESTAMP(3), ?, ?, ?, 'confirmado', ?, ?, ?, ?, ?, \
                 UTC_TIMESTAMP(3), ?)",
    )
    .bind(d.cliente_id)
    .bind(d.pedido_id)
    .bind(d.tipo)
    .bind(d.importe_cent)
    .bind(d.moneda)
    .bind(d.modalidad)
    .bind(d.referencia_redsys)
    .bind(d.pago_original_id)
    .bind(d.reclamacion_id)
    .bind(d.autorizado_por)
    .bind(d.registrado_por)
    .bind(d.registrado_por)
    .execute(conexion)
    .await;
    let r = match r {
        Err(sqlx::Error::Database(e))
            if d.pedido_id.is_some()
                && e.is_unique_violation()
                && e.message().contains("uk_facturacion_pago_pedido_id") =>
        {
            return Err(ErrorNucleo::Conflicto("el pedido ya está cobrado".into()));
        }
        otro => otro?,
    };
    Ok(r.last_insert_id())
}

/// Busca un cobro a cuenta. El índice único también protege al insertar desde una instantánea
/// anterior a otro cobro del mismo pedido.
pub async fn cobro_a_cuenta_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
) -> Resultado<Option<u64>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM facturacion_pago WHERE pedido_id = ?")
            .bind(pedido_id)
            .fetch_optional(conexion)
            .await?,
    )
}

/// Bloquea los cobros a cuenta de los pedidos cuyos albaranes se han ligado a esta factura.
pub async fn cobros_a_cuenta_de_albaranes(
    conexion: &mut MySqlConnection,
    factura_id: u64,
    cliente_id: u64,
    moneda: &str,
) -> Resultado<Vec<(u64, i64)>> {
    Ok(sqlx::query_as(
        "SELECT id, importe_cent FROM facturacion_pago \
         WHERE cliente_id = ? AND moneda = ? AND tipo = 'cobro' AND estado = 'confirmado' \
           AND pedido_id IN (SELECT pedido_id FROM facturacion_albaran WHERE factura_id = ?) \
         ORDER BY id FOR UPDATE",
    )
    .bind(cliente_id)
    .bind(moneda)
    .bind(factura_id)
    .fetch_all(conexion)
    .await?)
}

/// Total que ya se ha aplicado o devuelto. Las lecturas actuales ven los cambios confirmados
/// antes de adquirir el bloqueo del cobro.
pub async fn consumido_de_cobro_a_cuenta(
    conexion: &mut MySqlConnection,
    pago_id: u64,
) -> Resultado<i64> {
    let aplicado: Vec<i64> = sqlx::query_scalar(
        "SELECT importe_cent FROM facturacion_pago_aplicacion WHERE pago_id = ? FOR UPDATE",
    )
    .bind(pago_id)
    .fetch_all(&mut *conexion)
    .await?;
    let reembolsado = reembolsado_de(conexion, pago_id).await?;
    // Los reembolsos imputados a una factura revierten parte de lo ya aplicado.
    let devuelto_de_facturas: Vec<i64> = sqlx::query_scalar(
        "SELECT a.importe_cent FROM facturacion_pago_aplicacion a \
         JOIN facturacion_pago d ON d.id = a.pago_id \
         WHERE d.pago_original_id = ? AND d.tipo = 'reembolso' AND d.estado = 'confirmado' \
         FOR UPDATE",
    )
    .bind(pago_id)
    .fetch_all(conexion)
    .await?;
    Ok(aplicado.into_iter().sum::<i64>() + reembolsado
        - devuelto_de_facturas.into_iter().sum::<i64>())
}

/// Aplica (parte de) un pago a una factura.
pub async fn aplicar_pago(
    conexion: &mut MySqlConnection,
    pago_id: u64,
    factura_id: u64,
    importe_cent: i64,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO facturacion_pago_aplicacion (pago_id, factura_id, importe_cent) \
         VALUES (?, ?, ?)",
    )
    .bind(pago_id)
    .bind(factura_id)
    .bind(importe_cent)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Un pago por su identificador; con `bloquear`, la fila queda bloqueada.
pub async fn pago_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaPago>> {
    let mut consulta = QueryBuilder::new(SELECT_PAGO);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaPago>()
        .fetch_optional(conexion)
        .await?)
}

/// Lo ya reembolsado de un cobro, consultado bajo el bloqueo del cobro original.
pub async fn reembolsado_de(conexion: &mut MySqlConnection, pago_id: u64) -> Resultado<i64> {
    let importes: Vec<i64> = sqlx::query_scalar(
        "SELECT importe_cent FROM facturacion_pago \
         WHERE pago_original_id = ? AND tipo = 'reembolso' AND estado = 'confirmado' FOR UPDATE",
    )
    .bind(pago_id)
    .fetch_all(conexion)
    .await?;
    Ok(importes.into_iter().sum())
}

/// Pagos aplicados a una factura y los reembolsos de esos cobros.
pub async fn pagos_de_factura(
    conexion: &mut MySqlConnection,
    factura_id: u64,
) -> Resultado<Vec<FilaPago>> {
    Ok(sqlx::query_as(
        "SELECT p.id, p.cliente_id, p.pedido_id, CAST(p.tipo AS CHAR) AS tipo, p.momento, \
         CAST(COALESCE(a.importe_cent, p.importe_cent) AS SIGNED) AS importe_cent, p.moneda, \
         CAST(p.modalidad AS CHAR) AS modalidad, CAST(p.estado AS CHAR) AS estado, \
         p.referencia_redsys, p.pago_original_id, p.reclamacion_id, p.autorizado_por, \
         p.registrado_por \
         FROM facturacion_pago p \
         LEFT JOIN (SELECT pago_id, SUM(importe_cent) AS importe_cent \
                    FROM facturacion_pago_aplicacion \
                    WHERE factura_id = ? GROUP BY pago_id) a ON a.pago_id = p.id \
         WHERE a.pago_id IS NOT NULL OR (p.tipo = 'reembolso' AND p.pago_original_id IN ( \
             SELECT o.id FROM facturacion_pago_aplicacion pa \
             JOIN facturacion_pago o ON o.id = pa.pago_id \
             WHERE pa.factura_id = ? AND o.pedido_id IS NULL \
         )) ORDER BY p.momento, p.id",
    )
    .bind(factura_id)
    .bind(factura_id)
    .fetch_all(conexion)
    .await?)
}

/// Filtro del listado de pagos.
#[derive(Debug, Clone, Default)]
pub struct FiltroPagos {
    pub orden: Orden,
    pub cliente_id: Option<u64>,
    pub tipo: Option<String>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_pagos(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroPagos) {
    consulta.push(" WHERE 1 = 1");
    if let Some(c) = f.cliente_id {
        consulta.push(" AND cliente_id = ").push_bind(c);
    }
    if let Some(t) = &f.tipo {
        consulta.push(" AND tipo = ").push_bind(t.clone());
    }
}

/// Página del listado de pagos, del más reciente al más antiguo, y el total del filtro.
pub async fn listar_pagos(
    conexion: &mut MySqlConnection,
    filtro: &FiltroPagos,
) -> Resultado<(Vec<FilaPago>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM facturacion_pago");
    condiciones_pagos(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    let mut consulta = QueryBuilder::new(SELECT_PAGO);
    condiciones_pagos(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("momento DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaPago>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

// ---------------------------------------------------------------------------------------------
// Reclamaciones
// ---------------------------------------------------------------------------------------------

/// Reclamación guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaReclamacion {
    pub id: u64,
    pub codigo: String,
    pub cliente_id: u64,
    pub tipo: String,
    pub pedido_id: Option<u64>,
    pub factura_id: Option<u64>,
    pub descripcion: String,
    pub estado: String,
    pub resolucion: Option<String>,
    pub resuelta_por: Option<u64>,
    pub resuelta_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
}

const SELECT_RECLAMACION: &str = "SELECT id, codigo, cliente_id, CAST(tipo AS CHAR) AS tipo, \
     pedido_id, factura_id, descripcion, CAST(estado AS CHAR) AS estado, resolucion, resuelta_por, \
     resuelta_en, creado_en FROM facturacion_reclamacion";

/// Datos de una reclamación nueva.
#[derive(Debug, Clone)]
pub struct DatosReclamacion<'a> {
    pub cliente_id: u64,
    pub tipo: &'a str,
    pub pedido_id: Option<u64>,
    pub factura_id: Option<u64>,
    pub descripcion: &'a str,
}

/// Crea una reclamación y devuelve su identificador y su código (`REC-2026-000123`).
pub async fn crear_reclamacion(
    conexion: &mut MySqlConnection,
    d: &DatosReclamacion<'_>,
    creado_por: u64,
    anio: i32,
) -> Resultado<(u64, String)> {
    let r = sqlx::query(
        "INSERT INTO facturacion_reclamacion \
         (codigo, cliente_id, tipo, pedido_id, factura_id, descripcion, creado_en, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, ?, \
                 UTC_TIMESTAMP(3), ?)",
    )
    .bind(d.cliente_id)
    .bind(d.tipo)
    .bind(d.pedido_id)
    .bind(d.factura_id)
    .bind(d.descripcion)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let codigo = crate::dominio::codigo_reclamacion(anio, id);
    sqlx::query("UPDATE facturacion_reclamacion SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo))
}

/// Una reclamación por su identificador; con `bloquear`, la fila queda bloqueada.
pub async fn reclamacion_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaReclamacion>> {
    let mut consulta = QueryBuilder::new(SELECT_RECLAMACION);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaReclamacion>()
        .fetch_optional(conexion)
        .await?)
}

/// Filtro del listado de reclamaciones.
#[derive(Debug, Clone, Default)]
pub struct FiltroReclamaciones {
    pub orden: Orden,
    pub cliente_id: Option<u64>,
    pub estado: Option<String>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_reclamaciones(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroReclamaciones) {
    consulta.push(" WHERE 1 = 1");
    if let Some(c) = f.cliente_id {
        consulta.push(" AND cliente_id = ").push_bind(c);
    }
    if let Some(e) = &f.estado {
        consulta.push(" AND estado = ").push_bind(e.clone());
    }
}

/// Página del listado de reclamaciones, de la más reciente a la más antigua.
pub async fn listar_reclamaciones(
    conexion: &mut MySqlConnection,
    filtro: &FiltroReclamaciones,
) -> Resultado<(Vec<FilaReclamacion>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM facturacion_reclamacion");
    condiciones_reclamaciones(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    let mut consulta = QueryBuilder::new(SELECT_RECLAMACION);
    condiciones_reclamaciones(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("creado_en DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaReclamacion>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Cambia el estado de una reclamación; si queda cerrada, guarda la resolución y quién la cerró.
pub async fn cambiar_estado_reclamacion(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    resolucion: Option<&str>,
    cerrada: bool,
    usuario_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE facturacion_reclamacion SET estado = ?, resolucion = COALESCE(?, resolucion), \
         resuelta_por = IF(?, ?, resuelta_por), resuelta_en = IF(?, UTC_TIMESTAMP(3), resuelta_en), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(resolucion)
    .bind(cerrada)
    .bind(usuario_id)
    .bind(cerrada)
    .bind(usuario_id)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}
