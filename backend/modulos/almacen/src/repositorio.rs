//! Consultas SQL sobre las tablas `almacen_*`, siempre con parámetros.
//!
//! Solo toca las tablas del módulo. Lo que necesita de artículos o direcciones lo pide a las
//! interfaces públicas de `catalogo` y `terceros` (ADR-0004).

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::Resultado;
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

pub(crate) const ORDEN_MOVIMIENTOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "momento",
        columna: "momento",
    },
    CampoOrden {
        nombre: "tipo",
        columna: "tipo",
    },
    CampoOrden {
        nombre: "cantidad",
        columna: "cantidad",
    },
];

pub(crate) const ORDEN_EXISTENCIAS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "cantidad",
        columna: "e.cantidad",
    },
    CampoOrden {
        nombre: "cantidad_reservada",
        columna: "e.cantidad_reservada",
    },
];

pub(crate) const ORDEN_ALMACENES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "nombre",
        columna: "nombre",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
];

pub(crate) const ORDEN_ALERTAS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "momento",
        columna: "momento",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
    CampoOrden {
        nombre: "cantidad",
        columna: "cantidad",
    },
];

// ---------------------------------------------------------------------------------------------
// Almacenes
// ---------------------------------------------------------------------------------------------

/// Fila de `almacen_almacen`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaAlmacen {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub direccion_id: u64,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
}

const SELECT_ALMACEN: &str = "SELECT id, codigo, nombre, direccion_id, \
     CAST(estado AS CHAR) AS estado, fecha_alta, fecha_baja, motivo_baja FROM almacen_almacen";

/// Un almacén por su identificador; con `bloquear`, la fila queda bloqueada hasta el final de la
/// transacción.
pub async fn almacen_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaAlmacen>> {
    let mut consulta = QueryBuilder::new(SELECT_ALMACEN);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaAlmacen>()
        .fetch_optional(conexion)
        .await?)
}

/// Varios almacenes por sus identificadores.
pub async fn almacenes_por_ids(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<Vec<FilaAlmacen>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_ALMACEN);
    consulta.push(" WHERE id IN (");
    let mut separados = consulta.separated(", ");
    for id in ids {
        separados.push_bind(*id);
    }
    consulta.push(")");
    Ok(consulta
        .build_query_as::<FilaAlmacen>()
        .fetch_all(conexion)
        .await?)
}

/// Indica si ya hay otro almacén con ese código.
pub async fn codigo_de_almacen_usado(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as("SELECT id FROM almacen_almacen WHERE codigo = ?")
        .bind(codigo)
        .fetch_optional(conexion)
        .await?;
    Ok(fila.is_some())
}

/// Almacenes, por código, con el estado indicado o todos.
pub async fn listar_almacenes(
    conexion: &mut MySqlConnection,
    estado: Option<&str>,
    limite: u32,
    desplazamiento: u64,
    orden: &Orden,
) -> Resultado<(Vec<FilaAlmacen>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM almacen_almacen");
    let mut consulta = QueryBuilder::new(SELECT_ALMACEN);
    if let Some(e) = estado {
        cuenta.push(" WHERE estado = ").push_bind(e);
        consulta.push(" WHERE estado = ").push_bind(e);
    }
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    consulta
        .push(" ORDER BY ")
        .push(orden.sql("codigo, id"))
        .push(" LIMIT ")
        .push_bind(limite)
        .push(" OFFSET ")
        .push_bind(desplazamiento);
    let filas = consulta
        .build_query_as::<FilaAlmacen>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Da de alta un almacén y devuelve su identificador.
pub async fn crear_almacen(
    conexion: &mut MySqlConnection,
    codigo: &str,
    nombre: &str,
    direccion_id: u64,
    creado_por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO almacen_almacen (codigo, nombre, direccion_id, fecha_alta, creado_en, \
         creado_por) VALUES (?, ?, ?, UTC_DATE(), UTC_TIMESTAMP(3), ?)",
    )
    .bind(codigo)
    .bind(nombre)
    .bind(direccion_id)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Cambia el nombre de un almacén.
pub async fn renombrar_almacen(
    conexion: &mut MySqlConnection,
    id: u64,
    nombre: &str,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_almacen SET nombre = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(nombre)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Marca la última modificación de un almacén (por ejemplo, al cambiar su dirección).
pub async fn tocar_almacen(
    conexion: &mut MySqlConnection,
    id: u64,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_almacen SET actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE id = ?",
    )
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Da de baja (con motivo) o reactiva un almacén (PI-98).
pub async fn cambiar_estado_almacen(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_almacen SET estado = IF(?, 'baja', 'alta'), \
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

/// Unidades guardadas en un almacén, sumando todos los artículos.
pub async fn unidades_en_almacen(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
) -> Resultado<u64> {
    let (total,): (i64,) = sqlx::query_as(
        "SELECT CAST(COALESCE(SUM(cantidad), 0) AS SIGNED) FROM almacen_existencia \
         WHERE almacen_id = ?",
    )
    .bind(almacen_id)
    .fetch_one(conexion)
    .await?;
    Ok(u64::try_from(total).unwrap_or(0))
}

// ---------------------------------------------------------------------------------------------
// Ubicaciones
// ---------------------------------------------------------------------------------------------

/// Fila de `almacen_ubicacion`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaUbicacion {
    pub id: u64,
    pub almacen_id: u64,
    pub codigo: String,
    pub tipo: String,
    pub capacidad: Option<u32>,
}

const SELECT_UBICACION: &str = "SELECT id, almacen_id, codigo, CAST(tipo AS CHAR) AS tipo, \
     capacidad FROM almacen_ubicacion";

/// Ubicaciones de un almacén, por código.
pub async fn ubicaciones_de(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
) -> Resultado<Vec<FilaUbicacion>> {
    let mut consulta = QueryBuilder::new(SELECT_UBICACION);
    consulta
        .push(" WHERE almacen_id = ")
        .push_bind(almacen_id)
        .push(" ORDER BY codigo");
    Ok(consulta
        .build_query_as::<FilaUbicacion>()
        .fetch_all(conexion)
        .await?)
}

/// Una ubicación de un almacén.
pub async fn ubicacion(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
    id: u64,
) -> Resultado<Option<FilaUbicacion>> {
    let mut consulta = QueryBuilder::new(SELECT_UBICACION);
    consulta
        .push(" WHERE almacen_id = ")
        .push_bind(almacen_id)
        .push(" AND id = ")
        .push_bind(id);
    Ok(consulta
        .build_query_as::<FilaUbicacion>()
        .fetch_optional(conexion)
        .await?)
}

/// Indica si el almacén ya tiene una ubicación con ese código.
pub async fn codigo_de_ubicacion_usado(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
    codigo: &str,
) -> Resultado<bool> {
    let fila: Option<(u64,)> =
        sqlx::query_as("SELECT id FROM almacen_ubicacion WHERE almacen_id = ? AND codigo = ?")
            .bind(almacen_id)
            .bind(codigo)
            .fetch_optional(conexion)
            .await?;
    Ok(fila.is_some())
}

/// Crea una ubicación y devuelve su identificador.
pub async fn crear_ubicacion(
    conexion: &mut MySqlConnection,
    almacen_id: u64,
    codigo: &str,
    tipo: &str,
    capacidad: Option<u32>,
    creado_por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO almacen_ubicacion (almacen_id, codigo, tipo, capacidad, creado_en, \
         creado_por) VALUES (?, ?, ?, ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(almacen_id)
    .bind(codigo)
    .bind(tipo)
    .bind(capacidad)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Cambia el uso y la capacidad de una ubicación.
pub async fn modificar_ubicacion(
    conexion: &mut MySqlConnection,
    id: u64,
    tipo: &str,
    capacidad: Option<u32>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_ubicacion SET tipo = ?, capacidad = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(tipo)
    .bind(capacidad)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Borra una ubicación. Devuelve `false`, sin borrar nada, si algún movimiento la cita.
pub async fn eliminar_ubicacion(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    let borrado = sqlx::query("DELETE FROM almacen_ubicacion WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await;
    match borrado {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

// ---------------------------------------------------------------------------------------------
// Existencias
// ---------------------------------------------------------------------------------------------

/// Fila de `almacen_existencia`, con la alerta abierta si la hay.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaExistencia {
    pub articulo_id: u64,
    pub almacen_id: u64,
    pub cantidad: u32,
    pub cantidad_reservada: u32,
    pub alerta_id: Option<u64>,
}

const SELECT_EXISTENCIA: &str = "SELECT e.articulo_id, e.almacen_id, e.cantidad, \
     e.cantidad_reservada, al.id AS alerta_id FROM almacen_existencia e \
     LEFT JOIN almacen_alerta_stock al ON al.abierta_clave = e.articulo_id \
     AND al.almacen_id = e.almacen_id";

/// Existencias de un artículo en un almacén, bloqueadas hasta el final de la transacción. Si no
/// había fila la crea a cero, para que dos movimientos simultáneos se esperen (FOR UPDATE).
pub async fn existencia_bloqueando(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    almacen_id: u64,
) -> Resultado<FilaExistencia> {
    sqlx::query("INSERT IGNORE INTO almacen_existencia (articulo_id, almacen_id) VALUES (?, ?)")
        .bind(articulo_id)
        .bind(almacen_id)
        .execute(&mut *conexion)
        .await?;
    let mut consulta = QueryBuilder::new(SELECT_EXISTENCIA);
    consulta
        .push(" WHERE e.articulo_id = ")
        .push_bind(articulo_id)
        .push(" AND e.almacen_id = ")
        .push_bind(almacen_id)
        .push(" FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaExistencia>()
        .fetch_one(conexion)
        .await?)
}

/// Existencias de un artículo en todos los almacenes.
pub async fn existencias_de_articulo(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<Vec<FilaExistencia>> {
    let mut consulta = QueryBuilder::new(SELECT_EXISTENCIA);
    consulta
        .push(" WHERE e.articulo_id = ")
        .push_bind(articulo_id)
        .push(" ORDER BY e.almacen_id");
    Ok(consulta
        .build_query_as::<FilaExistencia>()
        .fetch_all(conexion)
        .await?)
}

/// Artículos con unidades libres en algún almacén de alta, sin repetir y por identificador.
pub async fn articulos_con_existencias(conexion: &mut MySqlConnection) -> Resultado<Vec<u64>> {
    let filas: Vec<(u64,)> = sqlx::query_as(
        "SELECT DISTINCT e.articulo_id FROM almacen_existencia e \
         JOIN almacen_almacen a ON a.id = e.almacen_id \
         WHERE a.estado = 'alta' AND e.cantidad > e.cantidad_reservada \
         ORDER BY e.articulo_id",
    )
    .fetch_all(conexion)
    .await?;
    Ok(filas.into_iter().map(|(id,)| id).collect())
}

/// Guarda la cantidad que resulta de un movimiento (caché de los movimientos).
pub async fn fijar_cantidad(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    almacen_id: u64,
    cantidad: u32,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_existencia SET cantidad = ? WHERE articulo_id = ? AND almacen_id = ?",
    )
    .bind(cantidad)
    .bind(articulo_id)
    .bind(almacen_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Filtros del listado de existencias.
#[derive(Debug, Clone, Default)]
pub struct FiltroExistencias<'a> {
    pub orden: Orden,
    pub almacen_id: Option<u64>,
    /// Solo estos artículos (`Some(&[])` no devuelve nada).
    pub articulos: Option<&'a [u64]>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar_existencias(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroExistencias<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(a) = f.almacen_id {
        consulta.push(" AND e.almacen_id = ").push_bind(a);
    }
    if let Some(ids) = f.articulos {
        if ids.is_empty() {
            consulta.push(" AND 1 = 0");
        } else {
            consulta.push(" AND e.articulo_id IN (");
            let mut separados = consulta.separated(", ");
            for id in ids {
                separados.push_bind(*id);
            }
            consulta.push(")");
        }
    }
}

/// Existencias que cumplen el filtro, por artículo y almacén, con el total.
pub async fn listar_existencias(
    conexion: &mut MySqlConnection,
    f: &FiltroExistencias<'_>,
) -> Resultado<(Vec<FilaExistencia>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM almacen_existencia e");
    filtrar_existencias(&mut cuenta, f);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    let mut consulta = QueryBuilder::new(SELECT_EXISTENCIA);
    filtrar_existencias(&mut consulta, f);
    consulta
        .push(" ORDER BY ")
        .push(f.orden.sql("e.articulo_id, e.almacen_id"))
        .push(" LIMIT ")
        .push_bind(f.limite)
        .push(" OFFSET ")
        .push_bind(f.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaExistencia>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

// ---------------------------------------------------------------------------------------------
// Movimientos
// ---------------------------------------------------------------------------------------------

/// Fila de `almacen_movimiento`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaMovimiento {
    pub id: u64,
    pub articulo_id: u64,
    pub almacen_id: u64,
    pub ubicacion_id: Option<u64>,
    pub tipo: String,
    pub cantidad: i32,
    pub momento: DateTime<Utc>,
    pub origen_tipo: String,
    pub origen_id: Option<u64>,
    pub usuario_id: Option<u64>,
    pub observaciones: Option<String>,
}

/// Datos de un movimiento nuevo.
#[derive(Debug, Clone)]
pub struct DatosMovimiento<'a> {
    pub articulo_id: u64,
    pub almacen_id: u64,
    pub ubicacion_id: Option<u64>,
    pub tipo: &'a str,
    pub cantidad: i32,
    pub origen_tipo: &'a str,
    pub origen_id: Option<u64>,
    pub usuario_id: Option<u64>,
    pub observaciones: Option<&'a str>,
}

/// Registra un movimiento (solo inserción) y devuelve su identificador y su momento.
pub async fn crear_movimiento(
    conexion: &mut MySqlConnection,
    d: &DatosMovimiento<'_>,
) -> Resultado<(u64, DateTime<Utc>)> {
    let r = sqlx::query(
        "INSERT INTO almacen_movimiento (articulo_id, almacen_id, ubicacion_id, tipo, cantidad, \
         momento, origen_tipo, origen_id, usuario_id, observaciones) \
         VALUES (?, ?, ?, ?, ?, UTC_TIMESTAMP(3), ?, ?, ?, ?)",
    )
    .bind(d.articulo_id)
    .bind(d.almacen_id)
    .bind(d.ubicacion_id)
    .bind(d.tipo)
    .bind(d.cantidad)
    .bind(d.origen_tipo)
    .bind(d.origen_id)
    .bind(d.usuario_id)
    .bind(d.observaciones)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let (momento,): (DateTime<Utc>,) =
        sqlx::query_as("SELECT momento FROM almacen_movimiento WHERE id = ?")
            .bind(id)
            .fetch_one(conexion)
            .await?;
    Ok((id, momento))
}

/// Filtros del listado de movimientos.
#[derive(Debug, Clone, Default)]
pub struct FiltroMovimientos<'a> {
    pub orden: Orden,
    pub articulo_id: Option<u64>,
    pub almacen_id: Option<u64>,
    pub tipo: Option<&'a str>,
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar_movimientos(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroMovimientos<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(a) = f.articulo_id {
        consulta.push(" AND articulo_id = ").push_bind(a);
    }
    if let Some(a) = f.almacen_id {
        consulta.push(" AND almacen_id = ").push_bind(a);
    }
    if let Some(t) = f.tipo {
        consulta.push(" AND tipo = ").push_bind(t.to_string());
    }
    if let Some(d) = f.desde {
        consulta.push(" AND momento >= ").push_bind(d);
    }
    if let Some(h) = f.hasta {
        consulta
            .push(" AND momento < DATE_ADD(")
            .push_bind(h)
            .push(", INTERVAL 1 DAY)");
    }
}

/// Movimientos que cumplen el filtro, del más reciente al más antiguo, con el total.
pub async fn listar_movimientos(
    conexion: &mut MySqlConnection,
    f: &FiltroMovimientos<'_>,
) -> Resultado<(Vec<FilaMovimiento>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM almacen_movimiento");
    filtrar_movimientos(&mut cuenta, f);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    let mut consulta = QueryBuilder::new(
        "SELECT id, articulo_id, almacen_id, ubicacion_id, CAST(tipo AS CHAR) AS tipo, cantidad, \
         momento, CAST(origen_tipo AS CHAR) AS origen_tipo, origen_id, usuario_id, observaciones \
         FROM almacen_movimiento",
    );
    filtrar_movimientos(&mut consulta, f);
    consulta
        .push(" ORDER BY ")
        .push(f.orden.sql("momento DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(f.limite)
        .push(" OFFSET ")
        .push_bind(f.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaMovimiento>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

// ---------------------------------------------------------------------------------------------
// Alertas de existencias bajas
// ---------------------------------------------------------------------------------------------

/// Fila de `almacen_alerta_stock`.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaAlerta {
    pub id: u64,
    pub articulo_id: u64,
    pub almacen_id: u64,
    pub momento: DateTime<Utc>,
    pub cantidad: i32,
    pub estado: String,
    pub atendida_por: Option<u64>,
    pub atendida_en: Option<DateTime<Utc>>,
}

const SELECT_ALERTA: &str = "SELECT id, articulo_id, almacen_id, momento, cantidad, \
     CAST(estado AS CHAR) AS estado, atendida_por, atendida_en FROM almacen_alerta_stock";

/// Abre una alerta de existencias bajas y devuelve su identificador.
pub async fn abrir_alerta(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    almacen_id: u64,
    cantidad: u32,
    creado_por: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO almacen_alerta_stock (articulo_id, almacen_id, momento, cantidad, creado_en, \
         creado_por) VALUES (?, ?, UTC_TIMESTAMP(3), ?, UTC_TIMESTAMP(3), ?)",
    )
    .bind(articulo_id)
    .bind(almacen_id)
    .bind(cantidad)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Una alerta, bloqueada hasta el final de la transacción.
pub async fn alerta_bloqueando(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaAlerta>> {
    let mut consulta = QueryBuilder::new(SELECT_ALERTA);
    consulta
        .push(" WHERE id = ")
        .push_bind(id)
        .push(" FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaAlerta>()
        .fetch_optional(conexion)
        .await?)
}

/// Marca una alerta como atendida.
pub async fn atender_alerta(
    conexion: &mut MySqlConnection,
    id: u64,
    atendida_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_alerta_stock SET estado = 'atendida', atendida_por = ?, \
         atendida_en = UTC_TIMESTAMP(3), actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(atendida_por)
    .bind(atendida_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Filtros del listado de alertas.
#[derive(Debug, Clone, Default)]
pub struct FiltroAlertas<'a> {
    pub orden: Orden,
    pub estado: Option<&'a str>,
    pub almacen_id: Option<u64>,
    pub articulo_id: Option<u64>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar_alertas(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroAlertas<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(e) = f.estado {
        consulta.push(" AND estado = ").push_bind(e.to_string());
    }
    if let Some(a) = f.almacen_id {
        consulta.push(" AND almacen_id = ").push_bind(a);
    }
    if let Some(a) = f.articulo_id {
        consulta.push(" AND articulo_id = ").push_bind(a);
    }
}

/// Alertas que cumplen el filtro, de la más reciente a la más antigua, con el total.
pub async fn listar_alertas(
    conexion: &mut MySqlConnection,
    f: &FiltroAlertas<'_>,
) -> Resultado<(Vec<FilaAlerta>, u64)> {
    let mut cuenta = QueryBuilder::new("SELECT COUNT(*) FROM almacen_alerta_stock");
    filtrar_alertas(&mut cuenta, f);
    let (total,): (i64,) = cuenta.build_query_as().fetch_one(&mut *conexion).await?;
    let mut consulta = QueryBuilder::new(SELECT_ALERTA);
    filtrar_alertas(&mut consulta, f);
    consulta
        .push(" ORDER BY ")
        .push(f.orden.sql("momento DESC, id DESC"))
        .push(" LIMIT ")
        .push_bind(f.limite)
        .push(" OFFSET ")
        .push_bind(f.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaAlerta>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

// ---------------------------------------------------------------------------------------------
// Parámetros
// ---------------------------------------------------------------------------------------------

/// Umbral general de existencias bajas (parámetro `stock.minimo_defecto`, PI-100).
pub async fn umbral_general(conexion: &mut MySqlConnection) -> Resultado<u32> {
    Ok(
        nucleo::parametros::por_clave(conexion, crate::dominio::PARAMETRO_UMBRAL)
            .await?
            .and_then(|p| p.valor.parse().ok())
            .unwrap_or(crate::dominio::UMBRAL_POR_DEFECTO),
    )
}

/// Identificadores de los almacenes de alta, por identificador.
pub async fn almacenes_de_alta(conexion: &mut MySqlConnection) -> Resultado<Vec<u64>> {
    let filas: Vec<(u64,)> =
        sqlx::query_as("SELECT id FROM almacen_almacen WHERE estado = 'alta' ORDER BY id")
            .fetch_all(conexion)
            .await?;
    Ok(filas.into_iter().map(|f| f.0).collect())
}

/// Movimientos que cita un tipo de documento de origen (por ejemplo, líneas de compra), del más
/// antiguo al más reciente.
pub async fn movimientos_de_origen(
    conexion: &mut MySqlConnection,
    origen_tipo: &str,
    origen_ids: &[u64],
) -> Resultado<Vec<FilaMovimiento>> {
    if origen_ids.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT id, articulo_id, almacen_id, ubicacion_id, CAST(tipo AS CHAR) AS tipo, cantidad, \
         momento, CAST(origen_tipo AS CHAR) AS origen_tipo, origen_id, usuario_id, observaciones \
         FROM almacen_movimiento WHERE origen_tipo = ",
    );
    consulta
        .push_bind(origen_tipo.to_string())
        .push(" AND origen_id IN (");
    let mut separados = consulta.separated(", ");
    for id in origen_ids {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY momento, id");
    Ok(consulta
        .build_query_as::<FilaMovimiento>()
        .fetch_all(conexion)
        .await?)
}

// ---------------------------------------------------------------------------------------------
// Reservas de existencias para pedidos [PROVISIONAL · PI-120, HU-19]
// ---------------------------------------------------------------------------------------------

/// Existencias de un artículo en los almacenes de alta, bloqueadas hasta el final de la
/// transacción: `(almacen_id, cantidad, cantidad_reservada)`, por almacén.
pub async fn existencias_de_alta_bloqueando(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
) -> Resultado<Vec<(u64, u32, u32)>> {
    Ok(sqlx::query_as::<_, (u64, u32, u32)>(
        "SELECT e.almacen_id, e.cantidad, e.cantidad_reservada FROM almacen_existencia e \
         JOIN almacen_almacen a ON a.id = e.almacen_id \
         WHERE e.articulo_id = ? AND a.estado = 'alta' ORDER BY e.almacen_id FOR UPDATE",
    )
    .bind(articulo_id)
    .fetch_all(conexion)
    .await?)
}

/// Suma `delta` (con signo) a las unidades reservadas de un artículo en un almacén, sin bajar
/// de cero.
pub async fn sumar_reservada(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    almacen_id: u64,
    delta: i64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_existencia SET cantidad_reservada = \
         CAST(GREATEST(CAST(cantidad_reservada AS SIGNED) + ?, 0) AS UNSIGNED) \
         WHERE articulo_id = ? AND almacen_id = ?",
    )
    .bind(delta)
    .bind(articulo_id)
    .bind(almacen_id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Apunta una reserva de un pedido.
pub async fn crear_reserva(
    conexion: &mut MySqlConnection,
    articulo_id: u64,
    almacen_id: u64,
    pedido_id: u64,
    cantidad: u32,
    usuario_id: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO almacen_reserva (articulo_id, almacen_id, pedido_id, cantidad, creado_por) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(articulo_id)
    .bind(almacen_id)
    .bind(pedido_id)
    .bind(cantidad)
    .bind(usuario_id)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Reservas todavía abiertas de un pedido, bloqueadas: `(id, articulo_id, almacen_id, cantidad)`.
pub async fn reservas_abiertas_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
) -> Resultado<Vec<(u64, u64, u64, u32)>> {
    Ok(sqlx::query_as::<_, (u64, u64, u64, u32)>(
        "SELECT id, articulo_id, almacen_id, cantidad FROM almacen_reserva \
         WHERE pedido_id = ? AND estado = 'reservada' ORDER BY id FOR UPDATE",
    )
    .bind(pedido_id)
    .fetch_all(conexion)
    .await?)
}

/// Reservas de un pedido en un estado (`reservada`, `consumida`…), bloqueadas hasta el final de
/// la transacción: `(id, articulo_id, almacen_id, cantidad)`.
pub async fn reservas_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    estado: &str,
) -> Resultado<Vec<(u64, u64, u64, u32)>> {
    Ok(sqlx::query_as::<_, (u64, u64, u64, u32)>(
        "SELECT id, articulo_id, almacen_id, cantidad FROM almacen_reserva \
         WHERE pedido_id = ? AND estado = ? ORDER BY id FOR UPDATE",
    )
    .bind(pedido_id)
    .bind(estado)
    .fetch_all(conexion)
    .await?)
}

/// Unidades de un artículo de un pedido que ya han salido del almacén alguna vez (reservas
/// consumidas o devueltas).
pub async fn salido_de_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    articulo_id: u64,
) -> Resultado<u32> {
    let (total,): (i64,) = sqlx::query_as(
        "SELECT CAST(COALESCE(SUM(cantidad), 0) AS SIGNED) FROM almacen_reserva \
         WHERE pedido_id = ? AND articulo_id = ? AND estado IN ('consumida', 'devuelta')",
    )
    .bind(pedido_id)
    .bind(articulo_id)
    .fetch_one(conexion)
    .await?;
    Ok(u32::try_from(total).unwrap_or(u32::MAX))
}

/// Resta unidades a una reserva abierta (parte de ella sale con un albarán).
pub async fn reducir_reserva(
    conexion: &mut MySqlConnection,
    id: u64,
    cantidad: u32,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_reserva SET cantidad = cantidad - ? \
         WHERE id = ? AND estado = 'reservada' AND cantidad > ?",
    )
    .bind(cantidad)
    .bind(id)
    .bind(cantidad)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Marca como `devuelta` una reserva consumida: sus unidades han vuelto al almacén.
pub async fn marcar_devuelta(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_reserva SET estado = 'devuelta', cerrado_en = CURRENT_TIMESTAMP(3) \
         WHERE id = ? AND estado = 'consumida'",
    )
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Cierra una reserva como `consumida` o `liberada`.
pub async fn cerrar_reserva(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE almacen_reserva SET estado = ?, cerrado_en = CURRENT_TIMESTAMP(3) \
         WHERE id = ? AND estado = 'reservada'",
    )
    .bind(estado)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}
