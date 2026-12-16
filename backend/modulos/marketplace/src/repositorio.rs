//! Acceso a datos de «Marketplace».
//!
//! Solo este fichero contiene SQL del módulo. Sus tablas son las de los vendedores externos, sus
//! ofertas, las ventas divididas por vendedor y las valoraciones (`marketplace_*`,
//! **[PROPUESTA · RL2]**). El pedido de cada compra lo sigue guardando `pedidos` y la orden de
//! envío `envios`, cada uno en las suyas (ADR-0004, RL2 §4 y §5). Consultas siempre con
//! parámetros.

use chrono::{DateTime, Utc};
use nucleo::Resultado;
use sqlx::{MySqlConnection, QueryBuilder};

// ---------------------------------------------------------------------------------------------
// Vendedores
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaVendedor {
    pub id: u64,
    pub codigo: String,
    pub razon_social: String,
    pub documento_fiscal: String,
    pub email: String,
    pub telefono: Option<String>,
    pub usuario_id: Option<u64>,
    pub estado: String,
    pub comision_centesimas: u32,
    pub motivo: Option<String>,
    pub resuelto_en: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
}

const SELECT_VENDEDOR: &str = "SELECT id, codigo, razon_social, documento_fiscal, email, telefono, \
     usuario_id, CAST(estado AS CHAR) AS estado, comision_centesimas, motivo, resuelto_en, creado_en \
     FROM marketplace_vendedor";

/// Datos de una solicitud de alta de vendedor ya comprobados.
pub struct DatosVendedor<'a> {
    pub razon_social: &'a str,
    pub documento_fiscal: &'a str,
    pub email: &'a str,
    pub telefono: Option<&'a str>,
}

/// Inserta un vendedor pendiente y le pone su código `VEN-000123`.
pub async fn crear_vendedor(
    conexion: &mut MySqlConnection,
    d: &DatosVendedor<'_>,
    creado_por: Option<u64>,
) -> Resultado<(u64, String)> {
    let r = sqlx::query(
        "INSERT INTO marketplace_vendedor (codigo, razon_social, documento_fiscal, email, telefono, \
         creado_en, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(d.razon_social)
    .bind(d.documento_fiscal)
    .bind(d.email)
    .bind(d.telefono)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let codigo = format!("VEN-{id:06}");
    sqlx::query("UPDATE marketplace_vendedor SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo))
}

/// Indica si ya hay un vendedor con ese CIF.
pub async fn existe_documento_fiscal(conexion: &mut MySqlConnection, cif: &str) -> Resultado<bool> {
    let (n,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM marketplace_vendedor WHERE documento_fiscal = ?")
            .bind(cif)
            .fetch_one(conexion)
            .await?;
    Ok(n > 0)
}

pub async fn vendedor_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaVendedor>> {
    let mut q = QueryBuilder::new(SELECT_VENDEDOR);
    q.push(" WHERE id = ").push_bind(id);
    if bloquear {
        q.push(" FOR UPDATE");
    }
    Ok(q.build_query_as::<FilaVendedor>()
        .fetch_optional(conexion)
        .await?)
}

pub async fn vendedor_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<FilaVendedor>> {
    let mut q = QueryBuilder::new(SELECT_VENDEDOR);
    q.push(" WHERE usuario_id = ").push_bind(usuario_id);
    Ok(q.build_query_as::<FilaVendedor>()
        .fetch_optional(conexion)
        .await?)
}

/// Vendedores, del más reciente al más antiguo, con filtro opcional por estado.
pub async fn listar_vendedores(
    conexion: &mut MySqlConnection,
    estado: Option<&str>,
    limite: u32,
    desplazamiento: u64,
) -> Resultado<(Vec<FilaVendedor>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM marketplace_vendedor WHERE 1 = 1");
    let mut q = QueryBuilder::new(SELECT_VENDEDOR);
    q.push(" WHERE 1 = 1");
    if let Some(e) = estado {
        cuenta.push(" AND estado = ").push_bind(e.to_string());
        q.push(" AND estado = ").push_bind(e.to_string());
    }
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    q.push(" ORDER BY creado_en DESC, id DESC LIMIT ")
        .push_bind(limite)
        .push(" OFFSET ")
        .push_bind(desplazamiento);
    let filas = q
        .build_query_as::<FilaVendedor>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Cambia el estado de un vendedor (y, al aprobarlo, su cuenta y su comisión).
pub async fn resolver_vendedor(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    usuario_id: Option<u64>,
    comision_centesimas: Option<u32>,
    motivo: Option<&str>,
    resuelto_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE marketplace_vendedor SET estado = ?, usuario_id = COALESCE(?, usuario_id), \
         comision_centesimas = COALESCE(?, comision_centesimas), motivo = ?, resuelto_por = ?, \
         resuelto_en = UTC_TIMESTAMP(3), actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ?",
    )
    .bind(estado)
    .bind(usuario_id)
    .bind(comision_centesimas)
    .bind(motivo)
    .bind(resuelto_por)
    .bind(resuelto_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Ofertas
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaOferta {
    pub id: u64,
    pub vendedor_id: u64,
    pub vendedor_codigo: String,
    pub vendedor_nombre: String,
    pub vendedor_estado: String,
    pub comision_centesimas: u32,
    pub articulo_id: u64,
    pub precio_venta_cent: i64,
    pub moneda: String,
    pub existencias: u32,
    pub estado: String,
    pub valoracion_media: Option<f64>,
    pub valoraciones: i64,
}

const SELECT_OFERTA: &str = "SELECT o.id, o.vendedor_id, v.codigo AS vendedor_codigo, \
     v.razon_social AS vendedor_nombre, CAST(v.estado AS CHAR) AS vendedor_estado, \
     v.comision_centesimas, o.articulo_id, o.precio_venta_cent, o.moneda, o.existencias, \
     CAST(o.estado AS CHAR) AS estado, \
     (SELECT CAST(AVG(va.puntuacion) AS DOUBLE) FROM marketplace_valoracion va \
        JOIN marketplace_venta ve ON ve.id = va.venta_id WHERE ve.vendedor_id = v.id) AS valoracion_media, \
     (SELECT COUNT(*) FROM marketplace_valoracion va JOIN marketplace_venta ve ON ve.id = va.venta_id \
        WHERE ve.vendedor_id = v.id) AS valoraciones \
     FROM marketplace_oferta o JOIN marketplace_vendedor v ON v.id = o.vendedor_id";

/// Crea la oferta del vendedor sobre el artículo, o la actualiza si ya la tenía (y la da de alta).
pub async fn guardar_oferta(
    conexion: &mut MySqlConnection,
    vendedor_id: u64,
    articulo_id: u64,
    precio_venta_cent: i64,
    moneda: &str,
    existencias: u32,
    usuario: u64,
) -> Resultado<u64> {
    sqlx::query(
        "INSERT INTO marketplace_oferta (vendedor_id, articulo_id, precio_venta_cent, moneda, \
         existencias, estado, creado_en, creado_por) VALUES (?, ?, ?, ?, ?, 'alta', UTC_TIMESTAMP(3), ?) \
         ON DUPLICATE KEY UPDATE precio_venta_cent = VALUES(precio_venta_cent), \
         moneda = VALUES(moneda), existencias = VALUES(existencias), estado = 'alta', \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = VALUES(creado_por)",
    )
    .bind(vendedor_id)
    .bind(articulo_id)
    .bind(precio_venta_cent)
    .bind(moneda)
    .bind(existencias)
    .bind(usuario)
    .execute(&mut *conexion)
    .await?;
    let (id,): (u64,) = sqlx::query_as(
        "SELECT id FROM marketplace_oferta WHERE vendedor_id = ? AND articulo_id = ?",
    )
    .bind(vendedor_id)
    .bind(articulo_id)
    .fetch_one(conexion)
    .await?;
    Ok(id)
}

pub async fn retirar_oferta(
    conexion: &mut MySqlConnection,
    id: u64,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE marketplace_oferta SET estado = 'baja', actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Ofertas por identificador; con `bloquear`, bloqueadas hasta el final de la transacción.
pub async fn ofertas_por_ids(
    conexion: &mut MySqlConnection,
    ids: &[u64],
    bloquear: bool,
) -> Resultado<Vec<FilaOferta>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut q = QueryBuilder::new(SELECT_OFERTA);
    q.push(" WHERE o.id IN (");
    let mut sep = q.separated(", ");
    for id in ids {
        sep.push_bind(*id);
    }
    q.push(")");
    if bloquear {
        q.push(" FOR UPDATE");
    }
    Ok(q.build_query_as::<FilaOferta>().fetch_all(conexion).await?)
}

/// Ofertas de un vendedor (todas) o de un artículo (solo las vendibles).
pub async fn ofertas(
    conexion: &mut MySqlConnection,
    vendedor_id: Option<u64>,
    articulo_id: Option<u64>,
) -> Resultado<Vec<FilaOferta>> {
    let mut q = QueryBuilder::new(SELECT_OFERTA);
    q.push(" WHERE 1 = 1");
    if let Some(v) = vendedor_id {
        q.push(" AND o.vendedor_id = ").push_bind(v);
    }
    if let Some(a) = articulo_id {
        q.push(" AND o.articulo_id = ")
            .push_bind(a)
            .push(" AND o.estado = 'alta' AND v.estado = 'activo' AND o.existencias > 0");
    }
    q.push(" ORDER BY o.precio_venta_cent, o.id");
    Ok(q.build_query_as::<FilaOferta>().fetch_all(conexion).await?)
}

/// Descuenta unidades vendidas de una oferta.
pub async fn descontar_existencias(
    conexion: &mut MySqlConnection,
    oferta_id: u64,
    unidades: u32,
) -> Resultado<()> {
    sqlx::query("UPDATE marketplace_oferta SET existencias = existencias - ? WHERE id = ?")
        .bind(unidades)
        .bind(oferta_id)
        .execute(conexion)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Ventas y valoraciones
// ---------------------------------------------------------------------------------------------

pub async fn crear_venta(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    vendedor_id: Option<u64>,
    comprador: u64,
    total_cent: i64,
    comision_cent: i64,
    moneda: &str,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO marketplace_venta (pedido_id, vendedor_id, comprador_usuario_id, total_cent, \
         comision_cent, moneda, creado_en) VALUES (?, ?, ?, ?, ?, ?, UTC_TIMESTAMP(3))",
    )
    .bind(pedido_id)
    .bind(vendedor_id)
    .bind(comprador)
    .bind(total_cent)
    .bind(comision_cent)
    .bind(moneda)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaVenta {
    pub id: u64,
    pub pedido_id: u64,
    pub vendedor_id: Option<u64>,
    pub comprador_usuario_id: u64,
    pub total_cent: i64,
    pub comision_cent: i64,
    pub moneda: String,
    pub liquidada: bool,
    pub creado_en: DateTime<Utc>,
    pub puntuacion: Option<u8>,
}

const SELECT_VENTA: &str = "SELECT ve.id, ve.pedido_id, ve.vendedor_id, ve.comprador_usuario_id, \
     ve.total_cent, ve.comision_cent, ve.moneda, ve.liquidada, ve.creado_en, va.puntuacion \
     FROM marketplace_venta ve LEFT JOIN marketplace_valoracion va ON va.venta_id = ve.id";

pub async fn venta_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
) -> Resultado<Option<FilaVenta>> {
    let mut q = QueryBuilder::new(SELECT_VENTA);
    q.push(" WHERE ve.pedido_id = ").push_bind(pedido_id);
    Ok(q.build_query_as::<FilaVenta>()
        .fetch_optional(conexion)
        .await?)
}

pub async fn ventas_de_vendedor(
    conexion: &mut MySqlConnection,
    vendedor_id: u64,
) -> Resultado<Vec<FilaVenta>> {
    let mut q = QueryBuilder::new(SELECT_VENTA);
    q.push(" WHERE ve.vendedor_id = ")
        .push_bind(vendedor_id)
        .push(" ORDER BY ve.creado_en DESC, ve.id DESC LIMIT 500");
    Ok(q.build_query_as::<FilaVenta>().fetch_all(conexion).await?)
}

pub async fn crear_valoracion(
    conexion: &mut MySqlConnection,
    venta_id: u64,
    usuario_id: u64,
    puntuacion: u8,
    comentario: Option<&str>,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO marketplace_valoracion (venta_id, usuario_id, puntuacion, comentario, creado_en) \
         VALUES (?, ?, ?, ?, UTC_TIMESTAMP(3))",
    )
    .bind(venta_id)
    .bind(usuario_id)
    .bind(puntuacion)
    .bind(comentario)
    .execute(conexion)
    .await?;
    Ok(())
}
