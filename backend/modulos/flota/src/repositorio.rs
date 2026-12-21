//! Acceso a datos de «Flota».
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `flota_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: los empleados se piden a `rrhh::interfaz`, los
//!   departamentos y las cuentas a `ident::interfaz` y los ficheros a `docs::interfaz`.
//!
//! Las cantidades `DECIMAL` (carga y volumen) se leen como `DOUBLE`. Las fechas y horas de las
//! asignaciones se guardan en UTC.

use chrono::{NaiveDate, NaiveDateTime};
use nucleo::Resultado;
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

pub(crate) const ORDEN_VEHICULOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "matricula",
        columna: "v.matricula",
    },
    CampoOrden {
        nombre: "marca",
        columna: "v.marca",
    },
    CampoOrden {
        nombre: "modelo",
        columna: "v.modelo",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
    CampoOrden {
        nombre: "situacion",
        columna: "situacion",
    },
    CampoOrden {
        nombre: "kilometros",
        columna: "v.kilometros",
    },
    CampoOrden {
        nombre: "proxima_itv",
        columna: "v.proxima_itv",
    },
    CampoOrden {
        nombre: "proxima_revision",
        columna: "v.proxima_revision",
    },
    CampoOrden {
        nombre: "fecha_alta",
        columna: "v.fecha_alta",
    },
];

pub(crate) const ORDEN_MANTENIMIENTOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "entrada",
        columna: "m.entrada",
    },
    CampoOrden {
        nombre: "salida",
        columna: "m.salida",
    },
    CampoOrden {
        nombre: "tipo",
        columna: "tipo",
    },
    CampoOrden {
        nombre: "matricula",
        columna: "v.matricula",
    },
    CampoOrden {
        nombre: "kilometros",
        columna: "m.kilometros",
    },
];

pub(crate) const ORDEN_ASIGNACIONES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "desde",
        columna: "a.desde",
    },
    CampoOrden {
        nombre: "hasta",
        columna: "a.hasta",
    },
    CampoOrden {
        nombre: "matricula",
        columna: "v.matricula",
    },
];

// ---------------------------------------------------------------------------------------------
// Vehículos
// ---------------------------------------------------------------------------------------------

/// Vehículo guardado, con su taller y el repartidor que lo lleva ahora.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaVehiculo {
    pub id: u64,
    pub matricula: String,
    pub marca: Option<String>,
    pub modelo: Option<String>,
    pub carga_max_kg: f64,
    pub volumen_max_m3: Option<f64>,
    pub caracteristicas: Option<String>,
    pub tipo: String,
    pub base: String,
    /// Ruta fija que cubre (hoja del cliente; ADR-0027).
    pub ruta_fija_id: Option<u64>,
    pub ruta_fija_codigo: Option<String>,
    pub situacion: String,
    pub kilometros: u32,
    pub taller_id: Option<u64>,
    pub taller_nombre: Option<String>,
    pub proxima_revision: Option<NaiveDate>,
    pub proxima_itv: Option<NaiveDate>,
    pub aviso_revision_para: Option<NaiveDate>,
    pub aviso_itv_para: Option<NaiveDate>,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
    /// Empleado con una asignación vigente ahora mismo.
    pub empleado_actual: Option<u64>,
}

const SELECT_VEHICULO: &str = "SELECT v.id, v.matricula, v.marca, v.modelo, \
     CAST(v.carga_max_kg AS DOUBLE) AS carga_max_kg, \
     CAST(v.volumen_max_m3 AS DOUBLE) AS volumen_max_m3, \
     CAST(v.caracteristicas AS CHAR) AS caracteristicas, CAST(v.tipo AS CHAR) AS tipo, v.base, \
     v.ruta_fija_id, rf.codigo AS ruta_fija_codigo, CAST(v.situacion AS CHAR) AS situacion, \
     v.kilometros, v.taller_id, t.nombre AS taller_nombre, v.proxima_revision, v.proxima_itv, \
     v.aviso_revision_para, v.aviso_itv_para, CAST(v.estado AS CHAR) AS estado, v.fecha_alta, \
     v.fecha_baja, v.motivo_baja, \
     (SELECT a.empleado_id FROM flota_asignacion a WHERE a.vehiculo_id = v.id \
        AND a.desde <= UTC_TIMESTAMP(3) AND (a.hasta IS NULL OR a.hasta > UTC_TIMESTAMP(3)) \
        ORDER BY a.desde DESC LIMIT 1) AS empleado_actual \
     FROM flota_vehiculo v LEFT JOIN flota_taller t ON t.id = v.taller_id \
     LEFT JOIN flota_ruta_fija rf ON rf.id = v.ruta_fija_id";

/// Datos de un vehículo, ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosVehiculo<'a> {
    pub matricula: &'a str,
    pub marca: Option<&'a str>,
    pub modelo: Option<&'a str>,
    pub carga_max_kg: f64,
    pub volumen_max_m3: Option<f64>,
    pub caracteristicas: Option<&'a str>,
    pub tipo: &'a str,
    pub base: &'a str,
    pub ruta_fija_id: Option<u64>,
    pub situacion: &'a str,
    pub kilometros: u32,
    pub taller_id: Option<u64>,
    pub proxima_revision: Option<NaiveDate>,
    pub proxima_itv: Option<NaiveDate>,
}

/// Filtros del listado de vehículos.
#[derive(Debug, Clone, Default)]
pub struct FiltroVehiculos<'a> {
    pub orden: Orden,
    pub estado: Option<&'a str>,
    pub situacion: Option<&'a str>,
    pub buscar: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

pub async fn vehiculo_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaVehiculo>> {
    if bloquear {
        sqlx::query("SELECT id FROM flota_vehiculo WHERE id = ? FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *conexion)
            .await?;
    }
    let mut consulta = QueryBuilder::new(SELECT_VEHICULO);
    consulta.push(" WHERE v.id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaVehiculo>()
        .fetch_optional(conexion)
        .await?)
}

/// Estado de la base con ese código (`alta` o `baja`), o `None` si no existe.
pub async fn estado_base(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<String>> {
    Ok(sqlx::query_scalar::<_, String>(
        "SELECT CAST(estado AS CHAR) FROM flota_base WHERE codigo = ?",
    )
    .bind(codigo)
    .fetch_optional(conexion)
    .await?)
}

/// Indica si otra fila ya usa esa matrícula.
pub async fn matricula_usada(
    conexion: &mut MySqlConnection,
    matricula: &str,
    excluir: Option<u64>,
) -> Resultado<bool> {
    Ok(sqlx::query_scalar::<_, u64>(
        "SELECT id FROM flota_vehiculo WHERE matricula = ? AND id <> ? LIMIT 1",
    )
    .bind(matricula)
    .bind(excluir.unwrap_or(0))
    .fetch_optional(conexion)
    .await?
    .is_some())
}

fn filtrar_vehiculos(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroVehiculos<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(estado) = f.estado {
        consulta.push(" AND v.estado = ").push_bind(estado);
    }
    if let Some(situacion) = f.situacion {
        consulta.push(" AND v.situacion = ").push_bind(situacion);
    }
    if let Some(texto) = f.buscar {
        let patron = format!("%{}%", escapar_like(texto));
        consulta
            .push(" AND (v.matricula LIKE ")
            .push_bind(patron.clone())
            .push(" OR v.marca LIKE ")
            .push_bind(patron.clone())
            .push(" OR v.modelo LIKE ")
            .push_bind(patron)
            .push(")");
    }
}

fn escapar_like(texto: &str) -> String {
    texto
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

pub async fn listar_vehiculos(
    conexion: &mut MySqlConnection,
    f: &FiltroVehiculos<'_>,
) -> Resultado<(Vec<FilaVehiculo>, u64)> {
    let mut contar = QueryBuilder::new("SELECT COUNT(*) FROM flota_vehiculo v");
    filtrar_vehiculos(&mut contar, f);
    let total: i64 = contar
        .build_query_scalar()
        .fetch_one(&mut *conexion)
        .await?;
    let mut consulta = QueryBuilder::new(SELECT_VEHICULO);
    filtrar_vehiculos(&mut consulta, f);
    consulta
        .push(" ORDER BY ")
        .push(f.orden.sql("v.matricula, v.id"))
        .push(" LIMIT ")
        .push_bind(f.limite)
        .push(" OFFSET ")
        .push_bind(f.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaVehiculo>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

pub async fn crear_vehiculo(
    conexion: &mut MySqlConnection,
    d: &DatosVehiculo<'_>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO flota_vehiculo (matricula, marca, modelo, carga_max_kg, volumen_max_m3, \
         caracteristicas, tipo, base, ruta_fija_id, situacion, kilometros, taller_id, \
         proxima_revision, proxima_itv, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(d.matricula)
    .bind(d.marca)
    .bind(d.modelo)
    .bind(d.carga_max_kg)
    .bind(d.volumen_max_m3)
    .bind(d.caracteristicas)
    .bind(d.tipo)
    .bind(d.base)
    .bind(d.ruta_fija_id)
    .bind(d.situacion)
    .bind(d.kilometros)
    .bind(d.taller_id)
    .bind(d.proxima_revision)
    .bind(d.proxima_itv)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

pub async fn modificar_vehiculo(
    conexion: &mut MySqlConnection,
    id: u64,
    d: &DatosVehiculo<'_>,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_vehiculo SET matricula = ?, marca = ?, modelo = ?, carga_max_kg = ?, \
         volumen_max_m3 = ?, caracteristicas = ?, tipo = ?, base = ?, ruta_fija_id = ?, \
         situacion = ?, kilometros = ?, taller_id = ?, \
         proxima_revision = ?, proxima_itv = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(d.matricula)
    .bind(d.marca)
    .bind(d.modelo)
    .bind(d.carga_max_kg)
    .bind(d.volumen_max_m3)
    .bind(d.caracteristicas)
    .bind(d.tipo)
    .bind(d.base)
    .bind(d.ruta_fija_id)
    .bind(d.situacion)
    .bind(d.kilometros)
    .bind(d.taller_id)
    .bind(d.proxima_revision)
    .bind(d.proxima_itv)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

pub async fn cambiar_estado_vehiculo(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    usuario: u64,
) -> Resultado<()> {
    let sql = if baja {
        "UPDATE flota_vehiculo SET estado = 'baja', fecha_baja = UTC_DATE(), motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    } else {
        "UPDATE flota_vehiculo SET estado = 'alta', fecha_baja = NULL, motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    };
    sqlx::query(sql)
        .bind(motivo)
        .bind(usuario)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Borra un vehículo sin historial. Devuelve `false` si tiene mantenimientos o asignaciones.
pub async fn eliminar_vehiculo(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    let usado: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM flota_mantenimiento WHERE vehiculo_id = ? \
         UNION ALL SELECT 1 FROM flota_asignacion WHERE vehiculo_id = ? LIMIT 1",
    )
    .bind(id)
    .bind(id)
    .fetch_optional(&mut *conexion)
    .await?;
    if usado.is_some() {
        return Ok(false);
    }
    sqlx::query("DELETE FROM flota_vehiculo WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(true)
}

/// Cambia la situación de un vehículo (al entrar o salir del taller).
pub async fn cambiar_situacion(
    conexion: &mut MySqlConnection,
    id: u64,
    situacion: &str,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_vehiculo SET situacion = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(situacion)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Tras un paso por el taller: kilómetros (solo si suben) y próximas fechas (si se indican).
pub async fn actualizar_tras_taller(
    conexion: &mut MySqlConnection,
    id: u64,
    kilometros: Option<u32>,
    proxima_revision: Option<NaiveDate>,
    proxima_itv: Option<NaiveDate>,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_vehiculo SET kilometros = GREATEST(kilometros, COALESCE(?, 0)), \
         proxima_revision = COALESCE(?, proxima_revision), proxima_itv = COALESCE(?, proxima_itv), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(kilometros)
    .bind(proxima_revision)
    .bind(proxima_itv)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Vehículos de alta con próxima revisión o ITV dentro del plazo (o ya pasada).
pub async fn vehiculos_con_fechas_hasta(
    conexion: &mut MySqlConnection,
    limite: NaiveDate,
) -> Resultado<Vec<FilaVehiculo>> {
    let mut consulta = QueryBuilder::new(SELECT_VEHICULO);
    consulta
        .push(" WHERE v.estado = 'alta' AND (v.proxima_revision <= ")
        .push_bind(limite)
        .push(" OR v.proxima_itv <= ")
        .push_bind(limite)
        .push(") ORDER BY v.matricula FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaVehiculo>()
        .fetch_all(conexion)
        .await?)
}

/// Apunta de qué fecha de revisión y de ITV ya se ha avisado.
pub async fn marcar_avisado(
    conexion: &mut MySqlConnection,
    id: u64,
    revision: Option<NaiveDate>,
    itv: Option<NaiveDate>,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_vehiculo SET aviso_revision_para = COALESCE(?, aviso_revision_para), \
         aviso_itv_para = COALESCE(?, aviso_itv_para) WHERE id = ?",
    )
    .bind(revision)
    .bind(itv)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Talleres
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaTaller {
    pub id: u64,
    pub nombre: String,
    pub documento_fiscal: Option<String>,
    pub telefono: Option<String>,
    pub email: Option<String>,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
}

const SELECT_TALLER: &str = "SELECT id, nombre, documento_fiscal, telefono, email, \
     CAST(estado AS CHAR) AS estado, fecha_alta, fecha_baja, motivo_baja FROM flota_taller";

/// Datos de un taller, ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosTaller<'a> {
    pub nombre: &'a str,
    pub documento_fiscal: Option<&'a str>,
    pub telefono: Option<&'a str>,
    pub email: Option<&'a str>,
}

pub async fn taller_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaTaller>> {
    let mut consulta = QueryBuilder::new(SELECT_TALLER);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaTaller>()
        .fetch_optional(conexion)
        .await?)
}

pub async fn listar_talleres(
    conexion: &mut MySqlConnection,
    estado: Option<&str>,
) -> Resultado<Vec<FilaTaller>> {
    let mut consulta = QueryBuilder::new(SELECT_TALLER);
    if let Some(e) = estado {
        consulta.push(" WHERE estado = ").push_bind(e);
    }
    consulta.push(" ORDER BY nombre, id");
    Ok(consulta
        .build_query_as::<FilaTaller>()
        .fetch_all(conexion)
        .await?)
}

pub async fn documento_taller_usado(
    conexion: &mut MySqlConnection,
    documento: &str,
    excluir: Option<u64>,
) -> Resultado<bool> {
    Ok(sqlx::query_scalar::<_, u64>(
        "SELECT id FROM flota_taller WHERE documento_fiscal = ? AND id <> ? LIMIT 1",
    )
    .bind(documento)
    .bind(excluir.unwrap_or(0))
    .fetch_optional(conexion)
    .await?
    .is_some())
}

pub async fn crear_taller(
    conexion: &mut MySqlConnection,
    d: &DatosTaller<'_>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO flota_taller (nombre, documento_fiscal, telefono, email, creado_por) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(d.nombre)
    .bind(d.documento_fiscal)
    .bind(d.telefono)
    .bind(d.email)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

pub async fn modificar_taller(
    conexion: &mut MySqlConnection,
    id: u64,
    d: &DatosTaller<'_>,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_taller SET nombre = ?, documento_fiscal = ?, telefono = ?, email = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(d.nombre)
    .bind(d.documento_fiscal)
    .bind(d.telefono)
    .bind(d.email)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

pub async fn cambiar_estado_taller(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    usuario: u64,
) -> Resultado<()> {
    let sql = if baja {
        "UPDATE flota_taller SET estado = 'baja', fecha_baja = UTC_DATE(), motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    } else {
        "UPDATE flota_taller SET estado = 'alta', fecha_baja = NULL, motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    };
    sqlx::query(sql)
        .bind(motivo)
        .bind(usuario)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Borra un taller que nadie usa. Devuelve `false` si algún vehículo o mantenimiento lo cita.
pub async fn eliminar_taller(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    let usado: Option<i64> = sqlx::query_scalar(
        "SELECT 1 FROM flota_vehiculo WHERE taller_id = ? \
         UNION ALL SELECT 1 FROM flota_mantenimiento WHERE taller_id = ? LIMIT 1",
    )
    .bind(id)
    .bind(id)
    .fetch_optional(&mut *conexion)
    .await?;
    if usado.is_some() {
        return Ok(false);
    }
    sqlx::query("DELETE FROM flota_taller WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(true)
}

// ---------------------------------------------------------------------------------------------
// Mantenimientos
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaMantenimiento {
    pub id: u64,
    pub vehiculo_id: u64,
    pub matricula: String,
    pub taller_id: Option<u64>,
    pub taller_nombre: Option<String>,
    pub tipo: String,
    pub entrada: NaiveDate,
    pub salida: Option<NaiveDate>,
    pub kilometros: Option<u32>,
    pub coste_cent: Option<i64>,
    pub moneda: String,
    pub descripcion: Option<String>,
    pub documento_id: Option<u64>,
}

const SELECT_MANTENIMIENTO: &str = "SELECT m.id, m.vehiculo_id, v.matricula, m.taller_id, \
     t.nombre AS taller_nombre, CAST(m.tipo AS CHAR) AS tipo, m.entrada, m.salida, m.kilometros, \
     m.coste_cent, m.moneda, m.descripcion, m.documento_id \
     FROM flota_mantenimiento m JOIN flota_vehiculo v ON v.id = m.vehiculo_id \
     LEFT JOIN flota_taller t ON t.id = m.taller_id";

/// Datos de un mantenimiento, ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosMantenimiento<'a> {
    pub taller_id: Option<u64>,
    pub tipo: &'a str,
    pub entrada: NaiveDate,
    pub salida: Option<NaiveDate>,
    pub kilometros: Option<u32>,
    pub coste_cent: Option<i64>,
    pub moneda: &'a str,
    pub descripcion: Option<&'a str>,
}

/// Filtros del listado de mantenimientos.
#[derive(Debug, Clone, Default)]
pub struct FiltroMantenimientos {
    pub orden: Orden,
    pub vehiculo_id: Option<u64>,
    /// Solo los que siguen en el taller (sin salida).
    pub abiertos: bool,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar_mantenimientos(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroMantenimientos) {
    consulta.push(" WHERE 1 = 1");
    if let Some(v) = f.vehiculo_id {
        consulta.push(" AND m.vehiculo_id = ").push_bind(v);
    }
    if f.abiertos {
        consulta.push(" AND m.salida IS NULL");
    }
}

pub async fn listar_mantenimientos(
    conexion: &mut MySqlConnection,
    f: &FiltroMantenimientos,
) -> Resultado<(Vec<FilaMantenimiento>, u64)> {
    let mut contar = QueryBuilder::new("SELECT COUNT(*) FROM flota_mantenimiento m");
    filtrar_mantenimientos(&mut contar, f);
    let total: i64 = contar
        .build_query_scalar()
        .fetch_one(&mut *conexion)
        .await?;
    let mut consulta = QueryBuilder::new(SELECT_MANTENIMIENTO);
    filtrar_mantenimientos(&mut consulta, f);
    consulta
        .push(" ORDER BY ")
        .push(f.orden.sql("m.entrada DESC, m.id DESC"))
        .push(" LIMIT ")
        .push_bind(f.limite)
        .push(" OFFSET ")
        .push_bind(f.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaMantenimiento>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

pub async fn mantenimiento_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaMantenimiento>> {
    if bloquear {
        sqlx::query("SELECT id FROM flota_mantenimiento WHERE id = ? FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *conexion)
            .await?;
    }
    let mut consulta = QueryBuilder::new(SELECT_MANTENIMIENTO);
    consulta.push(" WHERE m.id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaMantenimiento>()
        .fetch_optional(conexion)
        .await?)
}

/// Mantenimientos sin salida de un vehículo, sin contar `excluir`.
pub async fn abiertos_de(
    conexion: &mut MySqlConnection,
    vehiculo_id: u64,
    excluir: Option<u64>,
) -> Resultado<u64> {
    let n: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM flota_mantenimiento WHERE vehiculo_id = ? AND salida IS NULL \
         AND id <> ?",
    )
    .bind(vehiculo_id)
    .bind(excluir.unwrap_or(0))
    .fetch_one(conexion)
    .await?;
    Ok(u64::try_from(n).unwrap_or(0))
}

pub async fn crear_mantenimiento(
    conexion: &mut MySqlConnection,
    vehiculo_id: u64,
    d: &DatosMantenimiento<'_>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO flota_mantenimiento (vehiculo_id, taller_id, tipo, entrada, salida, \
         kilometros, coste_cent, moneda, descripcion, creado_por) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(vehiculo_id)
    .bind(d.taller_id)
    .bind(d.tipo)
    .bind(d.entrada)
    .bind(d.salida)
    .bind(d.kilometros)
    .bind(d.coste_cent)
    .bind(d.moneda)
    .bind(d.descripcion)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

pub async fn modificar_mantenimiento(
    conexion: &mut MySqlConnection,
    id: u64,
    d: &DatosMantenimiento<'_>,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_mantenimiento SET taller_id = ?, tipo = ?, entrada = ?, salida = ?, \
         kilometros = ?, coste_cent = ?, moneda = ?, descripcion = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(d.taller_id)
    .bind(d.tipo)
    .bind(d.entrada)
    .bind(d.salida)
    .bind(d.kilometros)
    .bind(d.coste_cent)
    .bind(d.moneda)
    .bind(d.descripcion)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

pub async fn poner_factura(
    conexion: &mut MySqlConnection,
    id: u64,
    documento_id: u64,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_mantenimiento SET documento_id = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(documento_id)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Asignaciones
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaAsignacion {
    pub id: u64,
    pub vehiculo_id: u64,
    pub matricula: String,
    pub empleado_id: u64,
    pub desde: NaiveDateTime,
    pub hasta: Option<NaiveDateTime>,
    pub asignado_por: Option<u64>,
}

const SELECT_ASIGNACION: &str = "SELECT a.id, a.vehiculo_id, v.matricula, a.empleado_id, \
     a.desde, a.hasta, a.asignado_por FROM flota_asignacion a \
     JOIN flota_vehiculo v ON v.id = a.vehiculo_id";

/// Filtros del listado de asignaciones.
#[derive(Debug, Clone, Default)]
pub struct FiltroAsignaciones {
    pub orden: Orden,
    pub vehiculo_id: Option<u64>,
    pub empleado_id: Option<u64>,
    /// Solo las que no han terminado en `ahora` (vigentes o futuras).
    pub sin_terminar_en: Option<NaiveDateTime>,
    /// Solo las que ya han empezado en `ahora` (con `sin_terminar_en`, la vigente; QA-43).
    pub empezadas_en: Option<NaiveDateTime>,
    /// De la más antigua a la más reciente, para que la vigente vaya antes que las futuras.
    pub ascendente: bool,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar_asignaciones(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroAsignaciones) {
    consulta.push(" WHERE 1 = 1");
    if let Some(v) = f.vehiculo_id {
        consulta.push(" AND a.vehiculo_id = ").push_bind(v);
    }
    if let Some(e) = f.empleado_id {
        consulta.push(" AND a.empleado_id = ").push_bind(e);
    }
    if let Some(ahora) = f.sin_terminar_en {
        consulta
            .push(" AND (a.hasta IS NULL OR a.hasta > ")
            .push_bind(ahora)
            .push(")");
    }
    if let Some(ahora) = f.empezadas_en {
        consulta.push(" AND a.desde <= ").push_bind(ahora);
    }
}

pub async fn listar_asignaciones(
    conexion: &mut MySqlConnection,
    f: &FiltroAsignaciones,
) -> Resultado<(Vec<FilaAsignacion>, u64)> {
    let mut contar = QueryBuilder::new("SELECT COUNT(*) FROM flota_asignacion a");
    filtrar_asignaciones(&mut contar, f);
    let total: i64 = contar
        .build_query_scalar()
        .fetch_one(&mut *conexion)
        .await?;
    let mut consulta = QueryBuilder::new(SELECT_ASIGNACION);
    filtrar_asignaciones(&mut consulta, f);
    consulta
        .push(" ORDER BY ")
        .push(f.orden.sql(if f.ascendente {
            "a.desde, a.id"
        } else {
            "a.desde DESC, a.id DESC"
        }))
        .push(" LIMIT ")
        .push_bind(f.limite)
        .push(" OFFSET ")
        .push_bind(f.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaAsignacion>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

pub async fn asignacion_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaAsignacion>> {
    if bloquear {
        sqlx::query("SELECT id FROM flota_asignacion WHERE id = ? FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *conexion)
            .await?;
    }
    let mut consulta = QueryBuilder::new(SELECT_ASIGNACION);
    consulta.push(" WHERE a.id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaAsignacion>()
        .fetch_optional(conexion)
        .await?)
}

/// Asignación que se solapa con el periodo, del vehículo o del empleado, sin contar `excluir`.
/// Devuelve `"vehiculo"` o `"empleado"` según con qué choque.
pub async fn solape(
    conexion: &mut MySqlConnection,
    vehiculo_id: u64,
    empleado_id: u64,
    desde: NaiveDateTime,
    hasta: Option<NaiveDateTime>,
    excluir: Option<u64>,
) -> Resultado<Option<&'static str>> {
    let fila: Option<(u64, u64)> = sqlx::query_as(
        "SELECT vehiculo_id, empleado_id FROM flota_asignacion \
         WHERE (vehiculo_id = ? OR empleado_id = ?) AND id <> ? \
         AND desde < COALESCE(?, '9999-12-31') AND ? < COALESCE(hasta, '9999-12-31') \
         ORDER BY (vehiculo_id = ?) DESC LIMIT 1 FOR UPDATE",
    )
    .bind(vehiculo_id)
    .bind(empleado_id)
    .bind(excluir.unwrap_or(0))
    .bind(hasta)
    .bind(desde)
    .bind(vehiculo_id)
    .fetch_optional(conexion)
    .await?;
    Ok(fila.map(|(v, _)| {
        if v == vehiculo_id {
            "vehiculo"
        } else {
            "empleado"
        }
    }))
}

pub async fn crear_asignacion(
    conexion: &mut MySqlConnection,
    vehiculo_id: u64,
    empleado_id: u64,
    desde: NaiveDateTime,
    hasta: Option<NaiveDateTime>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO flota_asignacion (vehiculo_id, empleado_id, desde, hasta, asignado_por, \
         creado_por) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(vehiculo_id)
    .bind(empleado_id)
    .bind(desde)
    .bind(hasta)
    .bind(usuario)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

pub async fn terminar_asignacion(
    conexion: &mut MySqlConnection,
    id: u64,
    hasta: NaiveDateTime,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_asignacion SET hasta = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(hasta)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Borra una asignación que aún no ha empezado.
pub async fn borrar_asignacion(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM flota_asignacion WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Vehículos de alta fuera del taller con un repartidor asignado en ese instante (UTC):
/// `(vehículo, empleado)`. Para el reparto del día (ADR-0023).
pub async fn vehiculos_con_repartidor(
    conexion: &mut MySqlConnection,
    instante: chrono::NaiveDateTime,
) -> Resultado<Vec<(FilaVehiculo, u64)>> {
    let pares: Vec<(u64, u64)> = sqlx::query_as(
        "SELECT v.id, a.empleado_id FROM flota_vehiculo v \
         JOIN flota_asignacion a ON a.vehiculo_id = v.id \
           AND a.desde <= ? AND (a.hasta IS NULL OR a.hasta > ?) \
         WHERE v.estado = 'alta' AND v.situacion <> 'en_taller' ORDER BY v.id",
    )
    .bind(instante)
    .bind(instante)
    .fetch_all(&mut *conexion)
    .await?;
    let mut filas = Vec::with_capacity(pares.len());
    for (vehiculo_id, empleado_id) in pares {
        if let Some(v) = vehiculo_por_id(conexion, vehiculo_id, false).await? {
            filas.push((v, empleado_id));
        }
    }
    Ok(filas)
}

// ---------------------------------------------------------------------------------------------
// Bases y rutas fijas (hoja del cliente, 21 dic 2026; ADR-0027)
// ---------------------------------------------------------------------------------------------

/// Base guardada, con cuántos vehículos y rutas fijas de alta salen de ella.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaBase {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub direccion_id: Option<u64>,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
    pub vehiculos: i64,
    pub rutas: i64,
}

const SELECT_BASE: &str = "SELECT b.id, b.codigo, b.nombre, b.direccion_id, \
     CAST(b.estado AS CHAR) AS estado, b.fecha_alta, b.fecha_baja, b.motivo_baja, \
     (SELECT COUNT(*) FROM flota_vehiculo v WHERE v.base = b.codigo AND v.estado = 'alta') \
        AS vehiculos, \
     (SELECT COUNT(*) FROM flota_ruta_fija r WHERE r.base = b.codigo AND r.estado = 'alta') \
        AS rutas \
     FROM flota_base b";

pub async fn base_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaBase>> {
    if bloquear {
        sqlx::query("SELECT id FROM flota_base WHERE id = ? FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *conexion)
            .await?;
    }
    let mut consulta = QueryBuilder::new(SELECT_BASE);
    consulta.push(" WHERE b.id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaBase>()
        .fetch_optional(conexion)
        .await?)
}

pub async fn listar_bases(
    conexion: &mut MySqlConnection,
    estado: Option<&str>,
) -> Resultado<Vec<FilaBase>> {
    let mut consulta = QueryBuilder::new(SELECT_BASE);
    if let Some(e) = estado {
        consulta.push(" WHERE b.estado = ").push_bind(e);
    }
    consulta.push(" ORDER BY b.codigo");
    Ok(consulta
        .build_query_as::<FilaBase>()
        .fetch_all(conexion)
        .await?)
}

pub async fn codigo_base_usado(conexion: &mut MySqlConnection, codigo: &str) -> Resultado<bool> {
    Ok(
        sqlx::query_scalar::<_, u64>("SELECT id FROM flota_base WHERE codigo = ? LIMIT 1")
            .bind(codigo)
            .fetch_optional(conexion)
            .await?
            .is_some(),
    )
}

pub async fn crear_base(
    conexion: &mut MySqlConnection,
    codigo: &str,
    nombre: &str,
    direccion_id: Option<u64>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO flota_base (codigo, nombre, direccion_id, creado_por) VALUES (?, ?, ?, ?)",
    )
    .bind(codigo)
    .bind(nombre)
    .bind(direccion_id)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

pub async fn modificar_base(
    conexion: &mut MySqlConnection,
    id: u64,
    nombre: &str,
    direccion_id: Option<u64>,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_base SET nombre = ?, direccion_id = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(nombre)
    .bind(direccion_id)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

pub async fn cambiar_estado_base(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    usuario: u64,
) -> Resultado<()> {
    let sql = if baja {
        "UPDATE flota_base SET estado = 'baja', fecha_baja = UTC_DATE(), motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    } else {
        "UPDATE flota_base SET estado = 'alta', fecha_baja = NULL, motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    };
    sqlx::query(sql)
        .bind(motivo)
        .bind(usuario)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Cuántos vehículos y rutas fijas (de alta o de baja) apuntan a la base.
pub async fn usos_de_base(conexion: &mut MySqlConnection, codigo: &str) -> Resultado<(u64, u64)> {
    let (vehiculos, rutas): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM flota_vehiculo WHERE base = ?), \
                (SELECT COUNT(*) FROM flota_ruta_fija WHERE base = ?)",
    )
    .bind(codigo)
    .bind(codigo)
    .fetch_one(conexion)
    .await?;
    Ok((
        u64::try_from(vehiculos).unwrap_or(0),
        u64::try_from(rutas).unwrap_or(0),
    ))
}

/// Borra una base que nadie usa. Devuelve `false` si la base de datos lo impide (algún vehículo
/// o ruta la cita).
pub async fn eliminar_base(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    match sqlx::query("DELETE FROM flota_base WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await
    {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Ruta fija guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaRutaFija {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub base: String,
    pub descripcion: Option<String>,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
}

const SELECT_RUTA_FIJA: &str = "SELECT r.id, r.codigo, r.nombre, r.base, r.descripcion, \
     CAST(r.estado AS CHAR) AS estado, r.fecha_alta, r.fecha_baja, r.motivo_baja \
     FROM flota_ruta_fija r";

/// Datos de una ruta fija, ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosRutaFija<'a> {
    pub codigo: &'a str,
    pub nombre: &'a str,
    pub base: &'a str,
    pub descripcion: Option<&'a str>,
}

pub async fn ruta_fija_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaRutaFija>> {
    let mut consulta = QueryBuilder::new(SELECT_RUTA_FIJA);
    consulta.push(" WHERE r.id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaRutaFija>()
        .fetch_optional(conexion)
        .await?)
}

pub async fn bloquear_ruta_fija(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("SELECT id FROM flota_ruta_fija WHERE id = ? FOR UPDATE")
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(())
}

pub async fn listar_rutas_fijas(
    conexion: &mut MySqlConnection,
    estado: Option<&str>,
    base: Option<&str>,
    punto_id: Option<u64>,
) -> Resultado<Vec<FilaRutaFija>> {
    let mut consulta = QueryBuilder::new(SELECT_RUTA_FIJA);
    consulta.push(" WHERE 1 = 1");
    if let Some(e) = estado {
        consulta.push(" AND r.estado = ").push_bind(e);
    }
    if let Some(b) = base {
        consulta.push(" AND r.base = ").push_bind(b);
    }
    if let Some(p) = punto_id {
        consulta
            .push(" AND EXISTS (SELECT 1 FROM flota_ruta_fija_punto rp WHERE rp.ruta_fija_id = r.id AND rp.punto_id = ")
            .push_bind(p)
            .push(")");
    }
    consulta.push(" ORDER BY r.codigo");
    Ok(consulta
        .build_query_as::<FilaRutaFija>()
        .fetch_all(conexion)
        .await?)
}

/// Indica si otra ruta fija ya usa ese código.
pub async fn codigo_ruta_fija_usado(
    conexion: &mut MySqlConnection,
    codigo: &str,
    excluir: Option<u64>,
) -> Resultado<bool> {
    Ok(sqlx::query_scalar::<_, u64>(
        "SELECT id FROM flota_ruta_fija WHERE codigo = ? AND id <> ? LIMIT 1",
    )
    .bind(codigo)
    .bind(excluir.unwrap_or(0))
    .fetch_optional(conexion)
    .await?
    .is_some())
}

/// Puntos de una ruta fija, en orden: `(punto_id, orden)`.
pub async fn puntos_de_ruta_fija(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Vec<(u64, u16)>> {
    Ok(sqlx::query_as::<_, (u64, u16)>(
        "SELECT punto_id, orden FROM flota_ruta_fija_punto WHERE ruta_fija_id = ? ORDER BY orden",
    )
    .bind(id)
    .fetch_all(conexion)
    .await?)
}

/// Vehículos que cubren la ruta fija: `(id, matrícula, estado)`.
pub async fn vehiculos_de_ruta_fija(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Vec<(u64, String, String)>> {
    Ok(sqlx::query_as::<_, (u64, String, String)>(
        "SELECT id, matricula, CAST(estado AS CHAR) FROM flota_vehiculo WHERE ruta_fija_id = ? \
         ORDER BY matricula",
    )
    .bind(id)
    .fetch_all(conexion)
    .await?)
}

pub async fn crear_ruta_fija(
    conexion: &mut MySqlConnection,
    d: &DatosRutaFija<'_>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO flota_ruta_fija (codigo, nombre, base, descripcion, creado_por) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(d.codigo)
    .bind(d.nombre)
    .bind(d.base)
    .bind(d.descripcion)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

pub async fn modificar_ruta_fija(
    conexion: &mut MySqlConnection,
    id: u64,
    d: &DatosRutaFija<'_>,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE flota_ruta_fija SET codigo = ?, nombre = ?, base = ?, descripcion = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(d.codigo)
    .bind(d.nombre)
    .bind(d.base)
    .bind(d.descripcion)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Sustituye los puntos de la ruta por los de la lista, en ese orden (1, 2, 3...).
pub async fn fijar_puntos_de_ruta_fija(
    conexion: &mut MySqlConnection,
    id: u64,
    puntos: &[u64],
) -> Resultado<()> {
    sqlx::query("DELETE FROM flota_ruta_fija_punto WHERE ruta_fija_id = ?")
        .bind(id)
        .execute(&mut *conexion)
        .await?;
    for (i, punto) in puntos.iter().enumerate() {
        sqlx::query(
            "INSERT INTO flota_ruta_fija_punto (ruta_fija_id, punto_id, orden) VALUES (?, ?, ?)",
        )
        .bind(id)
        .bind(punto)
        .bind(u16::try_from(i + 1).unwrap_or(u16::MAX))
        .execute(&mut *conexion)
        .await?;
    }
    Ok(())
}

pub async fn cambiar_estado_ruta_fija(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    usuario: u64,
) -> Resultado<()> {
    let sql = if baja {
        "UPDATE flota_ruta_fija SET estado = 'baja', fecha_baja = UTC_DATE(), motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    } else {
        "UPDATE flota_ruta_fija SET estado = 'alta', fecha_baja = NULL, motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    };
    sqlx::query(sql)
        .bind(motivo)
        .bind(usuario)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Borra una ruta fija y sus puntos. Devuelve `false` si la base de datos lo impide (algún
/// vehículo la cubre o hay servicios que la citan).
pub async fn eliminar_ruta_fija(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    match sqlx::query("DELETE FROM flota_ruta_fija WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await
    {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}
