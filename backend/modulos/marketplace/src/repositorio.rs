//! Acceso a datos de «Marketplace».
//!
//! El pedido de cada compra lo guarda `pedidos` ([`pedidos::interfaz`]), la orden de envío la
//! guarda `envios` ([`envios::interfaz`]) y los artículos del escaparate salen de `catalogo` y
//! `almacen` por sus interfaces (ADR-0004, RL2 §4 y §5). La única tabla propia es
//! `marketplace_aviso_logistica`: los avisos de Logística ya atendidos (PI-122).
//!
//! Consultas siempre con parámetros; no se leen tablas de otros módulos.

use nucleo::Resultado;
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySql, MySqlConnection, QueryBuilder};

use crate::logistica::AvisoLogistica;

pub(crate) const ORDEN_PRODUCTOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "nombre",
        columna: "nombre",
    },
    CampoOrden {
        nombre: "creado_en",
        columna: "creado_en",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
    CampoOrden {
        nombre: "precio_venta",
        columna: "precio_venta_cent",
    },
];

/// Apunta un aviso de Logística. Devuelve `false` si ya estaba apuntado.
pub async fn apuntar_aviso_logistica(
    conexion: &mut MySqlConnection,
    aviso: &AvisoLogistica,
) -> Resultado<bool> {
    let r = sqlx::query(
        "INSERT IGNORE INTO marketplace_aviso_logistica \
         (aviso_id, tipo, orden_codigo, pedido_codigo, estado, recibido_en) \
         VALUES (?, ?, ?, ?, ?, UTC_TIMESTAMP(3))",
    )
    .bind(aviso.id)
    .bind(&aviso.tipo)
    .bind(&aviso.orden_codigo)
    .bind(&aviso.pedido_codigo)
    .bind(&aviso.estado)
    .execute(conexion)
    .await?;
    Ok(r.rows_affected() == 1)
}

// ---------------------------------------------------------------------------------------------
// Productos que proponen los clientes (RF-146) [PROPUESTA]
// ---------------------------------------------------------------------------------------------

/// Pago en el entorno de pruebas de Redsys (PI-59).
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPago {
    pub id: u64,
    pub referencia: String,
    pub usuario_id: u64,
    /// `pendiente`, `pagado`, `denegado` o `sin_pedido`.
    pub estado: String,
    pub importe_cent: i64,
    pub peticion: String,
    pub motivo: Option<String>,
    pub resultado: Option<String>,
}

/// Un pago por su referencia; con `bloquear`, hasta el final de la transacción.
pub async fn pago(
    conexion: &mut MySqlConnection,
    referencia: &str,
    bloquear: bool,
) -> Resultado<Option<FilaPago>> {
    let mut q = QueryBuilder::<MySql>::new(
        "SELECT id, referencia, usuario_id, CAST(estado AS CHAR) AS estado, importe_cent, \
         peticion, motivo, resultado FROM marketplace_pago WHERE referencia = ",
    );
    q.push_bind(referencia);
    if bloquear {
        q.push(" FOR UPDATE");
    }
    Ok(q.build_query_as().fetch_optional(conexion).await?)
}

/// Guarda un pago pendiente.
pub async fn crear_pago(
    conexion: &mut MySqlConnection,
    referencia: &str,
    usuario_id: u64,
    importe_cent: i64,
    moneda: &str,
    peticion: &str,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO marketplace_pago (referencia, usuario_id, importe_cent, moneda, peticion) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(referencia)
    .bind(usuario_id)
    .bind(importe_cent)
    .bind(moneda)
    .bind(peticion)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Anota cómo ha terminado un pago; `compra` es el pedido creado y su resumen en JSON.
pub async fn cerrar_pago(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    respuesta: &str,
    motivo: Option<&str>,
    compra: Option<(u64, &str)>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE marketplace_pago SET estado = ?, respuesta = LEFT(?, 10), motivo = ?, \
         pedido_id = ?, resultado = ?, actualizado_en = UTC_TIMESTAMP(3) WHERE id = ?",
    )
    .bind(estado)
    .bind(respuesta)
    .bind(motivo)
    .bind(compra.map(|c| c.0))
    .bind(compra.map(|c| c.1))
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Producto propuesto tal como está guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaProducto {
    pub id: u64,
    pub codigo: String,
    pub cliente_id: u64,
    pub nombre: String,
    pub descripcion: String,
    pub fabricante: Option<String>,
    pub ean: Option<String>,
    pub precio_venta_cent: i64,
    pub moneda: String,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    pub estado: String,
    pub motivo: Option<String>,
    pub articulo_id: Option<u64>,
    pub revisado_en: Option<chrono::DateTime<chrono::Utc>>,
    pub creado_en: chrono::DateTime<chrono::Utc>,
    pub actualizado_en: Option<chrono::DateTime<chrono::Utc>>,
}

const SELECT_PRODUCTO: &str = "SELECT id, codigo, cliente_id, nombre, descripcion, fabricante, \
     ean, precio_venta_cent, moneda, peso_g, largo_mm, ancho_mm, alto_mm, \
     CAST(estado AS CHAR) AS estado, motivo, articulo_id, revisado_en, creado_en, \
     actualizado_en FROM marketplace_producto";

/// Datos de la ficha de un producto ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosProducto<'a> {
    pub nombre: &'a str,
    pub descripcion: &'a str,
    pub fabricante: Option<&'a str>,
    pub ean: Option<&'a str>,
    pub precio_venta_cent: i64,
    pub moneda: &'a str,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
}

/// Inserta un producto `pendiente` y le pone su código `PRP-000123`. Devuelve su id.
pub async fn crear_producto(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    datos: &DatosProducto<'_>,
    creado_por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO marketplace_producto \
         (codigo, cliente_id, nombre, descripcion, fabricante, ean, precio_venta_cent, moneda, \
          peso_g, largo_mm, ancho_mm, alto_mm, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(cliente_id)
    .bind(datos.nombre)
    .bind(datos.descripcion)
    .bind(datos.fabricante)
    .bind(datos.ean)
    .bind(datos.precio_venta_cent)
    .bind(datos.moneda)
    .bind(datos.peso_g)
    .bind(datos.largo_mm)
    .bind(datos.ancho_mm)
    .bind(datos.alto_mm)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    sqlx::query("UPDATE marketplace_producto SET codigo = ? WHERE id = ?")
        .bind(format!("PRP-{id:06}"))
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(id)
}

/// Guarda la ficha de un producto y lo deja otra vez `pendiente` de revisión.
pub async fn modificar_producto(
    conexion: &mut MySqlConnection,
    id: u64,
    datos: &DatosProducto<'_>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE marketplace_producto SET nombre = ?, descripcion = ?, fabricante = ?, ean = ?, \
         precio_venta_cent = ?, moneda = ?, peso_g = ?, largo_mm = ?, ancho_mm = ?, alto_mm = ?, \
         estado = 'pendiente', motivo = NULL, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(datos.nombre)
    .bind(datos.descripcion)
    .bind(datos.fabricante)
    .bind(datos.ean)
    .bind(datos.precio_venta_cent)
    .bind(datos.moneda)
    .bind(datos.peso_g)
    .bind(datos.largo_mm)
    .bind(datos.ancho_mm)
    .bind(datos.alto_mm)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Un producto por su id; con `bloquear`, la fila queda bloqueada hasta el final de la
/// transacción.
pub async fn producto_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaProducto>> {
    let mut consulta = QueryBuilder::new(SELECT_PRODUCTO);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaProducto>()
        .fetch_optional(conexion)
        .await?)
}

/// Cambia el estado de un producto con su motivo y, si se da, el artículo publicado. Apunta
/// quién lo ha revisado si `revision` es verdadero.
pub async fn cambiar_estado_producto(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    motivo: Option<&str>,
    articulo_id: Option<u64>,
    revision: bool,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE marketplace_producto SET estado = ?, motivo = ?, \
         articulo_id = COALESCE(?, articulo_id), \
         revisado_por = IF(?, ?, revisado_por), revisado_en = IF(?, UTC_TIMESTAMP(3), revisado_en), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(motivo)
    .bind(articulo_id)
    .bind(revision)
    .bind(usuario)
    .bind(revision)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Página de productos, del más reciente al más antiguo, de un cliente o de todos, y en un
/// estado o en todos; con el total que cumple el filtro.
pub async fn listar_productos(
    conexion: &mut MySqlConnection,
    cliente_id: Option<u64>,
    estado: Option<&str>,
    limite: u32,
    desplazamiento: u64,
    orden: &Orden,
) -> Resultado<(Vec<FilaProducto>, u64)> {
    fn filtrar(consulta: &mut QueryBuilder<MySql>, cliente_id: Option<u64>, estado: Option<&str>) {
        consulta.push(" WHERE 1 = 1");
        if let Some(c) = cliente_id {
            consulta.push(" AND cliente_id = ").push_bind(c);
        }
        if let Some(e) = estado {
            consulta.push(" AND estado = ").push_bind(e.to_string());
        }
    }
    let mut consulta = QueryBuilder::new(SELECT_PRODUCTO);
    filtrar(&mut consulta, cliente_id, estado);
    consulta
        .push(" ORDER BY ")
        .push(orden.sql("creado_en DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(limite)
        .push(" OFFSET ")
        .push_bind(desplazamiento);
    let filas = consulta
        .build_query_as::<FilaProducto>()
        .fetch_all(&mut *conexion)
        .await?;
    let mut total = QueryBuilder::new("SELECT COUNT(*) FROM marketplace_producto");
    filtrar(&mut total, cliente_id, estado);
    let (total,): (i64,) = total.build_query_as().fetch_one(conexion).await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}
