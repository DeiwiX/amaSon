//! Acceso a datos del catálogo.
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `catalogo_` y solo este módulo escribe en ellas.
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

pub(crate) const ORDEN_ESCAPARATE: &[CampoOrden] = &[
    CampoOrden {
        nombre: "nombre",
        columna: "a.nombre",
    },
    CampoOrden {
        nombre: "codigo",
        columna: "a.codigo",
    },
    CampoOrden {
        nombre: "precio_venta",
        columna: "a.precio_venta_cent",
    },
];

pub(crate) const ORDEN_ARTICULOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "a.codigo",
    },
    CampoOrden {
        nombre: "nombre",
        columna: "a.nombre",
    },
    CampoOrden {
        nombre: "fabricante",
        columna: "a.fabricante",
    },
    CampoOrden {
        nombre: "precio_venta",
        columna: "a.precio_venta_cent",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
    CampoOrden {
        nombre: "impuesto",
        columna: "t.codigo",
    },
];

// ---------------------------------------------------------------------------------------------
// Tipos de impuesto
// ---------------------------------------------------------------------------------------------

/// Tipo de impuesto guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaTipoImpuesto {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub porcentaje_centesimas: i64,
    pub vigente_desde: NaiveDate,
    pub vigente_hasta: Option<NaiveDate>,
    /// Vigente hoy (UTC).
    pub vigente: bool,
}

const SELECT_IMPUESTO: &str = "SELECT id, codigo, nombre, \
     CAST(ROUND(porcentaje * 100) AS SIGNED) AS porcentaje_centesimas, vigente_desde, \
     vigente_hasta, (vigente_desde <= UTC_DATE() \
     AND (vigente_hasta IS NULL OR vigente_hasta >= UTC_DATE())) AS vigente \
     FROM catalogo_tipo_impuesto";

/// Todos los tipos de impuesto, o solo los vigentes hoy, ordenados por porcentaje descendente.
pub async fn listar_impuestos(
    conexion: &mut MySqlConnection,
    solo_vigentes: bool,
) -> Resultado<Vec<FilaTipoImpuesto>> {
    let mut consulta = QueryBuilder::new(SELECT_IMPUESTO);
    if solo_vigentes {
        consulta.push(
            " WHERE vigente_desde <= UTC_DATE() \
             AND (vigente_hasta IS NULL OR vigente_hasta >= UTC_DATE())",
        );
    }
    consulta.push(" ORDER BY porcentaje DESC, codigo");
    Ok(consulta
        .build_query_as::<FilaTipoImpuesto>()
        .fetch_all(conexion)
        .await?)
}

/// Un tipo de impuesto por su identificador; con `bloquear`, la fila queda bloqueada.
pub async fn impuesto_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaTipoImpuesto>> {
    let mut consulta = QueryBuilder::new(SELECT_IMPUESTO);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaTipoImpuesto>()
        .fetch_optional(conexion)
        .await?)
}

/// Un tipo de impuesto por su código.
pub async fn impuesto_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<FilaTipoImpuesto>> {
    let mut consulta = QueryBuilder::new(SELECT_IMPUESTO);
    consulta
        .push(" WHERE codigo = ")
        .push_bind(codigo.to_string());
    Ok(consulta
        .build_query_as::<FilaTipoImpuesto>()
        .fetch_optional(conexion)
        .await?)
}

/// Inserta un tipo de impuesto y devuelve su id.
pub async fn crear_impuesto(
    conexion: &mut MySqlConnection,
    codigo: &str,
    nombre: &str,
    porcentaje_centesimas: u32,
    vigente_desde: NaiveDate,
    vigente_hasta: Option<NaiveDate>,
    creado_por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO catalogo_tipo_impuesto \
         (codigo, nombre, porcentaje, vigente_desde, vigente_hasta, creado_por) \
         VALUES (?, ?, ? / 100, ?, ?, ?)",
    )
    .bind(codigo)
    .bind(nombre)
    .bind(porcentaje_centesimas)
    .bind(vigente_desde)
    .bind(vigente_hasta)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Cambia el nombre y el final de la vigencia de un tipo de impuesto.
pub async fn modificar_impuesto(
    conexion: &mut MySqlConnection,
    id: u64,
    nombre: &str,
    vigente_hasta: Option<NaiveDate>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE catalogo_tipo_impuesto SET nombre = ?, vigente_hasta = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(nombre)
    .bind(vigente_hasta)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Artículos
// ---------------------------------------------------------------------------------------------

/// Ficha de artículo tal como está guardada, con su tipo de impuesto.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaArticulo {
    pub id: u64,
    pub codigo: String,
    pub ean: Option<String>,
    pub nombre: String,
    pub descripcion: Option<String>,
    pub fabricante: Option<String>,
    pub precio_venta_cent: i64,
    pub moneda: String,
    pub tipo_impuesto_id: u64,
    pub impuesto_codigo: String,
    pub porcentaje_centesimas: i64,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    pub gestiona_stock: bool,
    pub stock_minimo: Option<u32>,
    /// `almacen_propio` o `vendedor` (HU-21) **[PROVISIONAL · PI-120]**.
    pub origen_stock: String,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
    /// Primeros 16 caracteres de la huella de su foto, si tiene (`?v=` de la URL).
    pub imagen_huella: Option<String>,
}

const SELECT_ARTICULO: &str = "SELECT a.id, a.codigo, a.ean, a.nombre, a.descripcion, \
     a.fabricante, a.precio_venta_cent, a.moneda, a.tipo_impuesto_id, \
     t.codigo AS impuesto_codigo, CAST(ROUND(t.porcentaje * 100) AS SIGNED) AS porcentaje_centesimas, \
     a.peso_g, a.largo_mm, a.ancho_mm, a.alto_mm, a.gestiona_stock, a.stock_minimo, \
     CAST(a.origen_stock AS CHAR) AS origen_stock, CAST(a.estado AS CHAR) AS estado, a.fecha_alta, a.fecha_baja, a.motivo_baja, \
     LEFT(i.huella, 16) AS imagen_huella \
     FROM catalogo_articulo a JOIN catalogo_tipo_impuesto t ON t.id = a.tipo_impuesto_id \
     LEFT JOIN catalogo_articulo_imagen i ON i.articulo_id = a.id";

/// Un artículo por su identificador; con `bloquear`, la fila queda bloqueada hasta el final de
/// la transacción.
pub async fn articulo_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaArticulo>> {
    let mut consulta = QueryBuilder::new(SELECT_ARTICULO);
    consulta.push(" WHERE a.id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaArticulo>()
        .fetch_optional(conexion)
        .await?)
}

/// Varios artículos por sus identificadores (los que no existen no aparecen).
pub async fn articulos_por_ids(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<FilaArticulo>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_ARTICULO);
    consulta.push(" WHERE a.id IN (");
    let mut separados = consulta.separated(", ");
    for id in ids {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY a.nombre, a.id");
    Ok(consulta
        .build_query_as::<FilaArticulo>()
        .fetch_all(conexion)
        .await?)
}

/// Qué dato único tiene ya otro artículo distinto de `salvo`: `codigo`, `ean` o nada.
pub async fn duplicado_de_articulo(
    conexion: &mut MySqlConnection,
    codigo: Option<&str>,
    ean: Option<&str>,
    salvo: Option<u64>,
) -> Resultado<Option<&'static str>> {
    if codigo.is_none() && ean.is_none() {
        return Ok(None);
    }
    let filas: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT codigo, ean FROM catalogo_articulo \
         WHERE (codigo = ? OR ean = ?) AND id <> ?",
    )
    .bind(codigo)
    .bind(ean)
    .bind(salvo.unwrap_or(0))
    .fetch_all(conexion)
    .await?;
    Ok(
        if codigo.is_some() && filas.iter().any(|f| Some(f.0.as_str()) == codigo) {
            Some("codigo")
        } else if filas.is_empty() {
            None
        } else {
            Some("ean")
        },
    )
}

/// Datos de una ficha de artículo ya comprobados (todo salvo el código).
#[derive(Debug, Clone)]
pub struct DatosArticulo<'a> {
    pub ean: Option<&'a str>,
    pub nombre: &'a str,
    pub descripcion: Option<&'a str>,
    pub fabricante: Option<&'a str>,
    pub precio_venta_cent: i64,
    pub moneda: &'a str,
    pub tipo_impuesto_id: u64,
    pub peso_g: Option<u32>,
    pub largo_mm: Option<u32>,
    pub ancho_mm: Option<u32>,
    pub alto_mm: Option<u32>,
    pub gestiona_stock: bool,
    pub stock_minimo: Option<u32>,
    /// `almacen_propio` o `vendedor` (HU-21) **[PROVISIONAL · PI-120]**.
    pub origen_stock: &'a str,
}

/// Inserta un artículo. Sin código propio (SKU), le pone `ART-000123` (PI-97). Devuelve su id y
/// su código.
pub async fn crear_articulo(
    conexion: &mut MySqlConnection,
    codigo: Option<&str>,
    datos: &DatosArticulo<'_>,
    creado_por: u64,
) -> Resultado<(u64, String)> {
    // Sin SKU: código provisional único y, ya con el id, el definitivo (como en terceros).
    let r = sqlx::query(
        "INSERT INTO catalogo_articulo \
         (codigo, ean, nombre, descripcion, fabricante, precio_venta_cent, moneda, \
          tipo_impuesto_id, peso_g, largo_mm, ancho_mm, alto_mm, gestiona_stock, stock_minimo, \
          origen_stock, creado_por) \
         VALUES (COALESCE(?, CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19))), \
                 ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(codigo)
    .bind(datos.ean)
    .bind(datos.nombre)
    .bind(datos.descripcion)
    .bind(datos.fabricante)
    .bind(datos.precio_venta_cent)
    .bind(datos.moneda)
    .bind(datos.tipo_impuesto_id)
    .bind(datos.peso_g)
    .bind(datos.largo_mm)
    .bind(datos.ancho_mm)
    .bind(datos.alto_mm)
    .bind(datos.gestiona_stock)
    .bind(datos.stock_minimo)
    .bind(datos.origen_stock)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let codigo = match codigo {
        Some(c) => c.to_string(),
        None => {
            let codigo = format!("{}{id:06}", crate::dominio::PREFIJO_CODIGO);
            sqlx::query("UPDATE catalogo_articulo SET codigo = ? WHERE id = ?")
                .bind(&codigo)
                .bind(id)
                .execute(conexion)
                .await?;
            codigo
        }
    };
    Ok((id, codigo))
}

/// Guarda los datos de la ficha de un artículo (el código no cambia).
pub async fn modificar_articulo(
    conexion: &mut MySqlConnection,
    id: u64,
    datos: &DatosArticulo<'_>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE catalogo_articulo SET ean = ?, nombre = ?, descripcion = ?, fabricante = ?, \
         precio_venta_cent = ?, moneda = ?, tipo_impuesto_id = ?, peso_g = ?, largo_mm = ?, \
         ancho_mm = ?, alto_mm = ?, gestiona_stock = ?, stock_minimo = ?, origen_stock = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(datos.ean)
    .bind(datos.nombre)
    .bind(datos.descripcion)
    .bind(datos.fabricante)
    .bind(datos.precio_venta_cent)
    .bind(datos.moneda)
    .bind(datos.tipo_impuesto_id)
    .bind(datos.peso_g)
    .bind(datos.largo_mm)
    .bind(datos.ancho_mm)
    .bind(datos.alto_mm)
    .bind(datos.gestiona_stock)
    .bind(datos.stock_minimo)
    .bind(datos.origen_stock)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Cambia solo el umbral de existencias bajas de un artículo (PI-100).
pub async fn fijar_stock_minimo(
    conexion: &mut MySqlConnection,
    id: u64,
    stock_minimo: Option<u32>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE catalogo_articulo SET stock_minimo = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(stock_minimo)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Da de baja a un artículo, con fecha de hoy, o lo reactiva.
pub async fn cambiar_estado_articulo(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE catalogo_articulo SET estado = IF(?, 'baja', 'alta'), \
         fecha_baja = IF(?, UTC_DATE(), NULL), motivo_baja = IF(?, ?, NULL), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(baja)
    .bind(baja)
    .bind(baja)
    .bind(motivo)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Borra definitivamente un artículo y sus proveedores (PI-98).
///
/// Devuelve `false`, sin borrar nada, si otros registros lo citan (líneas de pedido, movimientos
/// de almacén, compras…): esos registros no se pueden perder (RNF-08).
pub async fn eliminar_articulo(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    let borrado = sqlx::query("DELETE FROM catalogo_articulo WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await;
    match borrado {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Filtros del listado de artículos.
#[derive(Debug, Clone, Default)]
pub struct FiltroArticulos<'a> {
    pub orden: Orden,
    pub estado: Option<&'a str>,
    pub buscar: Option<&'a str>,
    pub proveedor_id: Option<u64>,
    pub impuesto: Option<&'a str>,
    pub fabricante: Option<&'a str>,
    pub precio_desde: Option<i64>,
    pub precio_hasta: Option<i64>,
    pub gestiona_stock: Option<bool>,
    /// `almacen_propio` o `vendedor` **[PROVISIONAL · PI-120]**.
    pub origen_stock: Option<&'a str>,
    /// Con unidades (`true`) o sin ellas (`false`), según la lista de `almacen` (RF-114).
    pub existencias: Option<(bool, &'a [u64])>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn condiciones_articulos(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroArticulos<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(estado) = filtro.estado {
        consulta
            .push(" AND a.estado = ")
            .push_bind(estado.to_string());
    }
    if let Some(impuesto) = filtro.impuesto {
        consulta
            .push(" AND t.codigo = ")
            .push_bind(impuesto.to_string());
    }
    if let Some(fabricante) = filtro.fabricante {
        consulta
            .push(" AND a.fabricante LIKE ")
            .push_bind(patron_contiene(fabricante));
    }
    if let Some(desde) = filtro.precio_desde {
        consulta
            .push(" AND a.precio_venta_cent >= ")
            .push_bind(desde);
    }
    if let Some(hasta) = filtro.precio_hasta {
        consulta
            .push(" AND a.precio_venta_cent <= ")
            .push_bind(hasta);
    }
    if let Some(gestiona) = filtro.gestiona_stock {
        consulta
            .push(" AND a.gestiona_stock = ")
            .push_bind(gestiona);
    }
    if let Some(origen) = filtro.origen_stock {
        consulta
            .push(" AND a.origen_stock = ")
            .push_bind(origen.to_string());
    }
    if let Some((con, ids)) = filtro.existencias {
        match (con, ids.is_empty()) {
            (true, true) => {
                consulta.push(" AND 1 = 0");
            }
            (false, true) => {}
            (con, false) => {
                consulta.push(if con {
                    " AND a.id IN ("
                } else {
                    " AND a.id NOT IN ("
                });
                let mut lista = consulta.separated(", ");
                for id in ids {
                    lista.push_bind(*id);
                }
                consulta.push(")");
            }
        }
    }
    if let Some(proveedor) = filtro.proveedor_id {
        consulta
            .push(
                " AND EXISTS (SELECT 1 FROM catalogo_articulo_proveedor ap \
                 WHERE ap.articulo_id = a.id AND ap.proveedor_id = ",
            )
            .push_bind(proveedor)
            .push(")");
    }
    if let Some(texto) = filtro.buscar {
        let patron = patron_contiene(texto);
        consulta.push(" AND (");
        for (i, columna) in ["a.nombre", "a.codigo", "a.ean", "a.fabricante"]
            .iter()
            .enumerate()
        {
            if i > 0 {
                consulta.push(" OR ");
            }
            consulta
                .push(*columna)
                .push(" LIKE ")
                .push_bind(patron.clone());
        }
        consulta.push(")");
    }
}

/// Página del listado de artículos, ordenada por nombre, y el total que cumple el filtro.
pub async fn listar_articulos(
    conexion: &mut MySqlConnection,
    filtro: &FiltroArticulos<'_>,
) -> Resultado<(Vec<FilaArticulo>, u64)> {
    let mut cuenta = QueryBuilder::new(
        "SELECT COUNT(*) FROM catalogo_articulo a \
         JOIN catalogo_tipo_impuesto t ON t.id = a.tipo_impuesto_id",
    );
    condiciones_articulos(&mut cuenta, filtro);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_ARTICULO);
    condiciones_articulos(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("a.nombre, a.id"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaArticulo>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Identificadores de los artículos cuyo nombre, código, EAN o fabricante contiene el texto, por
/// nombre, hasta `limite`.
pub async fn ids_de_articulos_que_contienen(
    conexion: &mut MySqlConnection,
    texto: &str,
    limite: u32,
) -> Resultado<Vec<u64>> {
    let mut consulta = QueryBuilder::new(
        "SELECT a.id FROM catalogo_articulo a \
         JOIN catalogo_tipo_impuesto t ON t.id = a.tipo_impuesto_id",
    );
    condiciones_articulos(
        &mut consulta,
        &FiltroArticulos {
            buscar: Some(texto),
            ..Default::default()
        },
    );
    consulta
        .push(" ORDER BY a.nombre, a.id LIMIT ")
        .push_bind(limite);
    let filas: Vec<(u64,)> = consulta.build_query_as().fetch_all(conexion).await?;
    Ok(filas.into_iter().map(|f| f.0).collect())
}

// ---------------------------------------------------------------------------------------------
// Proveedores de cada artículo
// ---------------------------------------------------------------------------------------------

/// Proveedor de un artículo tal como está guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaArticuloProveedor {
    pub id: u64,
    pub articulo_id: u64,
    pub proveedor_id: u64,
    pub referencia_proveedor: Option<String>,
    pub precio_compra_cent: i64,
    pub moneda: String,
    pub plazo_entrega_dias: Option<u16>,
    pub preferente: bool,
}

const SELECT_ARTICULO_PROVEEDOR: &str = "SELECT id, articulo_id, proveedor_id, \
     referencia_proveedor, precio_compra_cent, moneda, plazo_entrega_dias, preferente \
     FROM catalogo_articulo_proveedor";

/// Proveedores de un artículo: primero el preferente.
pub async fn proveedores_de_articulo(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<Vec<FilaArticuloProveedor>> {
    let mut consulta = QueryBuilder::new(SELECT_ARTICULO_PROVEEDOR);
    consulta
        .push(" WHERE articulo_id = ")
        .push_bind(articulo_id)
        .push(" ORDER BY preferente DESC, id");
    Ok(consulta
        .build_query_as::<FilaArticuloProveedor>()
        .fetch_all(conexion)
        .await?)
}

/// La relación entre un artículo y un proveedor; con `bloquear`, la fila queda bloqueada.
pub async fn articulo_proveedor(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    proveedor_id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaArticuloProveedor>> {
    let mut consulta = QueryBuilder::new(SELECT_ARTICULO_PROVEEDOR);
    consulta
        .push(" WHERE articulo_id = ")
        .push_bind(articulo_id)
        .push(" AND proveedor_id = ")
        .push_bind(proveedor_id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaArticuloProveedor>()
        .fetch_optional(conexion)
        .await?)
}

/// Datos de la relación entre un artículo y un proveedor ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosArticuloProveedor<'a> {
    pub referencia_proveedor: Option<&'a str>,
    pub precio_compra_cent: i64,
    pub moneda: &'a str,
    pub plazo_entrega_dias: Option<u16>,
    pub preferente: bool,
}

/// Quita la marca de preferente al proveedor que la tenga en un artículo.
pub async fn quitar_preferente(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE catalogo_articulo_proveedor SET preferente = FALSE, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE articulo_id = ? AND preferente",
    )
    .bind(actualizado_por)
    .bind(articulo_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Vincula un proveedor a un artículo y devuelve el id de la relación.
pub async fn crear_articulo_proveedor(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    proveedor_id: u64,
    datos: &DatosArticuloProveedor<'_>,
    creado_por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO catalogo_articulo_proveedor \
         (articulo_id, proveedor_id, referencia_proveedor, precio_compra_cent, moneda, \
          plazo_entrega_dias, preferente, creado_por) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(articulo_id)
    .bind(proveedor_id)
    .bind(datos.referencia_proveedor)
    .bind(datos.precio_compra_cent)
    .bind(datos.moneda)
    .bind(datos.plazo_entrega_dias)
    .bind(datos.preferente)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Guarda los datos de la relación entre un artículo y un proveedor.
pub async fn modificar_articulo_proveedor(
    conexion: &mut MySqlConnection,
    id: u64,
    datos: &DatosArticuloProveedor<'_>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE catalogo_articulo_proveedor SET referencia_proveedor = ?, \
         precio_compra_cent = ?, moneda = ?, plazo_entrega_dias = ?, preferente = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(datos.referencia_proveedor)
    .bind(datos.precio_compra_cent)
    .bind(datos.moneda)
    .bind(datos.plazo_entrega_dias)
    .bind(datos.preferente)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Desvincula un proveedor de un artículo.
pub async fn quitar_articulo_proveedor(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM catalogo_articulo_proveedor WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Fotos de artículos [PROPUESTA · RF-142]
// ---------------------------------------------------------------------------------------------

/// Foto de un artículo, lista para servirla.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaImagenArticulo {
    pub tipo_mime: String,
    pub huella: String,
    pub texto_alternativo: String,
    pub datos: Vec<u8>,
}

/// Foto de un artículo, si tiene.
pub async fn imagen_de_articulo(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<Option<FilaImagenArticulo>> {
    Ok(sqlx::query_as::<_, FilaImagenArticulo>(
        "SELECT CAST(tipo_mime AS CHAR) AS tipo_mime, huella, texto_alternativo, datos \
         FROM catalogo_articulo_imagen WHERE articulo_id = ?",
    )
    .bind(articulo_id)
    .fetch_optional(conexion)
    .await?)
}

/// Huella de la foto de un artículo, bloqueando la fila si existe.
pub async fn huella_de_imagen(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<Option<String>> {
    Ok(sqlx::query_scalar::<_, String>(
        "SELECT huella FROM catalogo_articulo_imagen WHERE articulo_id = ? FOR UPDATE",
    )
    .bind(articulo_id)
    .fetch_optional(conexion)
    .await?)
}

/// Foto nueva o sustituta de un artículo.
#[derive(Debug, Clone)]
pub struct DatosImagenArticulo<'a> {
    pub datos: &'a [u8],
    pub tipo_mime: &'a str,
    pub ancho: Option<u16>,
    pub alto: Option<u16>,
    pub huella: &'a str,
    pub texto_alternativo: &'a str,
}

/// Guarda la foto de un artículo, sustituyendo la que tuviera.
pub async fn guardar_imagen(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    d: &DatosImagenArticulo<'_>,
    usuario_id: u64,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO catalogo_articulo_imagen \
         (articulo_id, datos, tipo_mime, tamano_bytes, ancho, alto, huella, texto_alternativo, \
          actualizado_por) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE datos = VALUES(datos), tipo_mime = VALUES(tipo_mime), \
         tamano_bytes = VALUES(tamano_bytes), ancho = VALUES(ancho), alto = VALUES(alto), \
         huella = VALUES(huella), texto_alternativo = VALUES(texto_alternativo), \
         actualizado_por = VALUES(actualizado_por)",
    )
    .bind(articulo_id)
    .bind(d.datos)
    .bind(d.tipo_mime)
    .bind(u32::try_from(d.datos.len()).unwrap_or(u32::MAX))
    .bind(d.ancho)
    .bind(d.alto)
    .bind(d.huella)
    .bind(d.texto_alternativo)
    .bind(usuario_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Quita la foto de un artículo. Devuelve si tenía.
pub async fn quitar_imagen(conexion: &mut MySqlConnection, articulo_id: u64) -> Resultado<bool> {
    let r = sqlx::query("DELETE FROM catalogo_articulo_imagen WHERE articulo_id = ?")
        .bind(articulo_id)
        .execute(conexion)
        .await?;
    Ok(r.rows_affected() > 0)
}
