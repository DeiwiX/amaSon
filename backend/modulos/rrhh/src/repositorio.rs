//! Acceso a datos de «Recursos humanos».
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `rrhh_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: la dirección se pide a `terceros::interfaz`, los
//!   departamentos y las cuentas a `ident::interfaz` y los ficheros a `docs::interfaz`.

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use nucleo::Resultado;
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

use crate::dominio::Turno;

pub(crate) const ORDEN_HORARIOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "apellidos",
        columna: "apellidos",
    },
    CampoOrden {
        nombre: "nombre",
        columna: "nombre",
    },
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
];

pub(crate) const ORDEN_EMPLEADOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "nombre",
        columna: "nombre",
    },
    CampoOrden {
        nombre: "apellidos",
        columna: "apellidos",
    },
    CampoOrden {
        nombre: "puesto",
        columna: "puesto",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
];

pub(crate) const ORDEN_AUSENCIAS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "desde",
        columna: "a.desde",
    },
    CampoOrden {
        nombre: "hasta",
        columna: "a.hasta",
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
        nombre: "empleado_apellidos",
        columna: "e.apellidos",
    },
    CampoOrden {
        nombre: "registrada_en",
        columna: "a.creado_en",
    },
];

/// Ficha de empleado guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaEmpleado {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub apellidos: String,
    pub documento_identidad: String,
    pub email_corporativo: String,
    pub telefono: String,
    pub direccion_id: u64,
    pub departamento_id: u64,
    pub sector: Option<String>,
    pub puesto: Option<String>,
    pub es_repartidor: bool,
    pub permiso_conducir: Option<String>,
    pub usuario_id: Option<u64>,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
}

const SELECT_EMPLEADO: &str = "SELECT id, codigo, nombre, apellidos, documento_identidad, \
     email_corporativo, telefono, direccion_id, departamento_id, sector, puesto, es_repartidor, \
     permiso_conducir, usuario_id, CAST(estado AS CHAR) AS estado, fecha_alta, fecha_baja, \
     motivo_baja FROM rrhh_empleado";

/// Datos de una ficha, ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosEmpleado<'a> {
    pub nombre: &'a str,
    pub apellidos: &'a str,
    pub documento_identidad: &'a str,
    pub email_corporativo: &'a str,
    pub telefono: &'a str,
    pub departamento_id: u64,
    pub sector: Option<&'a str>,
    pub puesto: Option<&'a str>,
    pub es_repartidor: bool,
    pub permiso_conducir: Option<&'a str>,
    pub usuario_id: Option<u64>,
}

/// Una ficha por su identificador. Con `bloquear`, la fila queda bloqueada hasta el final de la
/// transacción.
pub async fn empleado_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaEmpleado>> {
    let mut consulta = QueryBuilder::new(SELECT_EMPLEADO);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaEmpleado>()
        .fetch_optional(conexion)
        .await?)
}

/// La ficha enlazada a una cuenta de usuario, si la hay.
pub async fn empleado_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<FilaEmpleado>> {
    let mut consulta = QueryBuilder::new(SELECT_EMPLEADO);
    consulta.push(" WHERE usuario_id = ").push_bind(usuario_id);
    Ok(consulta
        .build_query_as::<FilaEmpleado>()
        .fetch_optional(conexion)
        .await?)
}

/// Fichas de alta marcadas como repartidor, por apellidos y nombre (para `flota` y `reparto`).
pub async fn repartidores_de_alta(conexion: &mut MySqlConnection) -> Resultado<Vec<FilaEmpleado>> {
    let mut consulta = QueryBuilder::new(SELECT_EMPLEADO);
    consulta.push(" WHERE estado = 'alta' AND es_repartidor = TRUE ORDER BY apellidos, nombre, id");
    Ok(consulta
        .build_query_as::<FilaEmpleado>()
        .fetch_all(conexion)
        .await?)
}

/// Primer dato único que ya usa otra ficha: `documento_identidad`, `email_corporativo` o
/// `usuario_id`.
pub async fn duplicado(
    conexion: &mut MySqlConnection,
    documento: &str,
    email: &str,
    usuario_id: Option<u64>,
    excepto: Option<u64>,
) -> Resultado<Option<&'static str>> {
    let fila: Option<(i64, i64, i64)> = sqlx::query_as(
        "SELECT CAST(COALESCE(MAX(documento_identidad = ?), 0) AS SIGNED), \
                CAST(COALESCE(MAX(email_corporativo = ?), 0) AS SIGNED), \
                CAST(COALESCE(MAX(usuario_id <=> ?), 0) AS SIGNED) \
         FROM rrhh_empleado \
         WHERE (documento_identidad = ? OR email_corporativo = ? OR usuario_id = ?) AND id <> ?",
    )
    .bind(documento)
    .bind(email)
    .bind(usuario_id)
    .bind(documento)
    .bind(email)
    .bind(usuario_id)
    .bind(excepto.unwrap_or(0))
    .fetch_optional(conexion)
    .await?;
    Ok(match fila {
        Some((d, _, _)) if d != 0 => Some("documento_identidad"),
        Some((_, e, _)) if e != 0 => Some("email_corporativo"),
        Some((_, _, u)) if u != 0 && usuario_id.is_some() => Some("usuario_id"),
        _ => None,
    })
}

/// Da de alta una ficha y devuelve su identificador y su código (`EMP-000012`, PI-97).
pub async fn crear_empleado(
    conexion: &mut MySqlConnection,
    datos: &DatosEmpleado<'_>,
    direccion_id: u64,
    creado_por: u64,
) -> Resultado<(u64, String)> {
    // El código sale del id, que no se conoce hasta insertar: se inserta con uno provisional
    // único y se fija en la misma transacción.
    let r = sqlx::query(
        "INSERT INTO rrhh_empleado \
         (codigo, nombre, apellidos, documento_identidad, email_corporativo, telefono, \
          direccion_id, departamento_id, sector, puesto, es_repartidor, permiso_conducir, \
          usuario_id, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, \
                 ?, ?, ?)",
    )
    .bind(datos.nombre)
    .bind(datos.apellidos)
    .bind(datos.documento_identidad)
    .bind(datos.email_corporativo)
    .bind(datos.telefono)
    .bind(direccion_id)
    .bind(datos.departamento_id)
    .bind(datos.sector)
    .bind(datos.puesto)
    .bind(datos.es_repartidor)
    .bind(datos.permiso_conducir)
    .bind(datos.usuario_id)
    .bind(creado_por)
    .execute(&mut *conexion)
    .await?;
    let id = r.last_insert_id();
    let codigo = format!("EMP-{id:06}");
    sqlx::query("UPDATE rrhh_empleado SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok((id, codigo))
}

/// Guarda los datos de una ficha.
pub async fn modificar_empleado(
    conexion: &mut MySqlConnection,
    id: u64,
    datos: &DatosEmpleado<'_>,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE rrhh_empleado SET nombre = ?, apellidos = ?, documento_identidad = ?, \
         email_corporativo = ?, telefono = ?, departamento_id = ?, sector = ?, puesto = ?, \
         es_repartidor = ?, permiso_conducir = ?, usuario_id = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(datos.nombre)
    .bind(datos.apellidos)
    .bind(datos.documento_identidad)
    .bind(datos.email_corporativo)
    .bind(datos.telefono)
    .bind(datos.departamento_id)
    .bind(datos.sector)
    .bind(datos.puesto)
    .bind(datos.es_repartidor)
    .bind(datos.permiso_conducir)
    .bind(datos.usuario_id)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Da de baja (con fecha de hoy y motivo) o reactiva una ficha (PI-98).
pub async fn cambiar_estado(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    actualizado_por: u64,
) -> Resultado<()> {
    let sql = if baja {
        "UPDATE rrhh_empleado SET estado = 'baja', fecha_baja = UTC_DATE(), motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    } else {
        "UPDATE rrhh_empleado SET estado = 'alta', fecha_baja = NULL, motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    };
    sqlx::query(sql)
        .bind(motivo)
        .bind(actualizado_por)
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Borra una ficha con su horario y sus ausencias (CASCADE). Devuelve `false` si algo la sigue
/// usando (documentos archivados o asignaciones de vehículos de `flota`) y no se puede borrar.
pub async fn eliminar_empleado(conexion: &mut MySqlConnection, id: u64) -> Resultado<bool> {
    let borrado = sqlx::query("DELETE FROM rrhh_empleado WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await;
    match borrado {
        Ok(_) => Ok(true),
        Err(sqlx::Error::Database(e)) if e.is_foreign_key_violation() => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Filtros y página del listado de fichas, ya comprobados.
#[derive(Debug, Clone)]
pub struct FiltroEmpleados<'a> {
    pub orden: Orden,
    /// `None`: todos los departamentos; si no, solo estos.
    pub departamentos: Option<&'a [u64]>,
    pub estado: Option<&'a str>,
    pub es_repartidor: Option<bool>,
    /// Solo la ficha enlazada a esta cuenta.
    pub usuario_id: Option<u64>,
    /// Texto contenido en el código, el nombre, los apellidos, el correo o el puesto.
    pub buscar: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroEmpleados<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(departamentos) = filtro.departamentos {
        if departamentos.is_empty() {
            consulta.push(" AND 1 = 0");
        } else {
            consulta.push(" AND departamento_id IN (");
            let mut lista = consulta.separated(", ");
            for d in departamentos {
                lista.push_bind(*d);
            }
            consulta.push(")");
        }
    }
    if let Some(estado) = filtro.estado {
        consulta.push(" AND estado = ").push_bind(estado);
    }
    if let Some(r) = filtro.es_repartidor {
        consulta.push(" AND es_repartidor = ").push_bind(r);
    }
    if let Some(u) = filtro.usuario_id {
        consulta.push(" AND usuario_id = ").push_bind(u);
    }
    if let Some(texto) = filtro.buscar {
        let patron = format!("%{}%", escapar_like(texto));
        consulta.push(" AND (");
        let mut o = consulta.separated(" OR ");
        for columna in [
            "codigo",
            "nombre",
            "apellidos",
            "email_corporativo",
            "puesto",
        ] {
            o.push(columna).push_unseparated(" LIKE ");
            o.push_bind_unseparated(patron.clone());
        }
        consulta.push(")");
    }
}

/// Escapa los comodines de `LIKE` para buscar el texto tal cual.
fn escapar_like(texto: &str) -> String {
    texto
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// Página de fichas, ordenada por apellidos y nombre, y total de las que cumplen el filtro.
pub async fn listar_empleados(
    conexion: &mut MySqlConnection,
    filtro: &FiltroEmpleados<'_>,
) -> Resultado<(Vec<FilaEmpleado>, u64)> {
    let mut contar = QueryBuilder::new("SELECT COUNT(*) FROM rrhh_empleado");
    filtrar(&mut contar, filtro);
    let (total,): (i64,) = contar.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_EMPLEADO);
    filtrar(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("apellidos, nombre, id"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaEmpleado>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

// ---------------------------------------------------------------------------------------------
// Horarios
// ---------------------------------------------------------------------------------------------

/// Turno de un horario guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaTurno {
    pub empleado_id: u64,
    pub dia_semana: u8,
    pub hora_inicio: NaiveTime,
    pub hora_fin: NaiveTime,
    pub vigente_desde: NaiveDate,
    pub vigente_hasta: Option<NaiveDate>,
}

/// Turnos vigentes en `fecha` de varios empleados, por empleado, día y hora.
pub async fn turnos_vigentes(
    conexion: &mut MySqlConnection,
    empleados: &[u64],
    fecha: NaiveDate,
) -> Resultado<Vec<FilaTurno>> {
    if empleados.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT empleado_id, dia_semana, hora_inicio, hora_fin, vigente_desde, vigente_hasta \
         FROM rrhh_horario WHERE vigente_desde <= ",
    );
    consulta
        .push_bind(fecha)
        .push(" AND (vigente_hasta IS NULL OR vigente_hasta >= ")
        .push_bind(fecha)
        .push(") AND empleado_id IN (");
    let mut lista = consulta.separated(", ");
    for e in empleados {
        lista.push_bind(*e);
    }
    consulta.push(") ORDER BY empleado_id, dia_semana, hora_inicio");
    Ok(consulta
        .build_query_as::<FilaTurno>()
        .fetch_all(conexion)
        .await?)
}

/// Sustituye el horario de un empleado desde `desde`: cierra el día antes los turnos que
/// seguían vigentes, borra los que estaban previstos a partir de esa fecha y guarda los nuevos.
pub async fn cambiar_horario(
    conexion: &mut MySqlConnection,
    empleado_id: u64,
    desde: NaiveDate,
    turnos: &[Turno],
    usuario: u64,
) -> Resultado<()> {
    sqlx::query("DELETE FROM rrhh_horario WHERE empleado_id = ? AND vigente_desde >= ?")
        .bind(empleado_id)
        .bind(desde)
        .execute(&mut *conexion)
        .await?;
    sqlx::query(
        "UPDATE rrhh_horario SET vigente_hasta = DATE_SUB(?, INTERVAL 1 DAY), \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? \
         WHERE empleado_id = ? AND (vigente_hasta IS NULL OR vigente_hasta >= ?)",
    )
    .bind(desde)
    .bind(usuario)
    .bind(empleado_id)
    .bind(desde)
    .execute(&mut *conexion)
    .await?;
    for t in turnos {
        sqlx::query(
            "INSERT INTO rrhh_horario \
             (empleado_id, dia_semana, hora_inicio, hora_fin, vigente_desde, creado_por) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(empleado_id)
        .bind(t.dia_semana)
        .bind(t.hora_inicio)
        .bind(t.hora_fin)
        .bind(desde)
        .bind(usuario)
        .execute(&mut *conexion)
        .await?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Ausencias
// ---------------------------------------------------------------------------------------------

/// Ausencia guardada, con los datos del empleado que hacen falta para listarla.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaAusencia {
    pub id: u64,
    pub empleado_id: u64,
    pub empleado_codigo: String,
    pub empleado_nombre: String,
    pub empleado_apellidos: String,
    pub departamento_id: u64,
    pub empleado_usuario_id: Option<u64>,
    pub tipo: String,
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
    pub estado: String,
    pub aprobada_por: Option<u64>,
    pub creado_en: NaiveDateTime,
    pub creado_por: Option<u64>,
}

const SELECT_AUSENCIA: &str = "SELECT a.id, a.empleado_id, e.codigo AS empleado_codigo, \
     e.nombre AS empleado_nombre, e.apellidos AS empleado_apellidos, e.departamento_id, \
     e.usuario_id AS empleado_usuario_id, CAST(a.tipo AS CHAR) AS tipo, a.desde, a.hasta, \
     CAST(a.estado AS CHAR) AS estado, a.aprobada_por, a.creado_en, a.creado_por \
     FROM rrhh_ausencia a JOIN rrhh_empleado e ON e.id = a.empleado_id";

/// Una ausencia por su identificador. Con `bloquear`, la fila queda bloqueada.
pub async fn ausencia_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaAusencia>> {
    let mut consulta = QueryBuilder::new(SELECT_AUSENCIA);
    consulta.push(" WHERE a.id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaAusencia>()
        .fetch_optional(conexion)
        .await?)
}

/// Indica si el empleado tiene otra ausencia no rechazada que pisa el periodo. Es una lectura
/// con bloqueo: con la ficha ya bloqueada, ve lo último guardado aunque la transacción sea
/// anterior (QA-62).
pub async fn ausencia_solapada(
    conexion: &mut MySqlConnection,
    empleado_id: u64,
    desde: NaiveDate,
    hasta: NaiveDate,
    excepto: Option<u64>,
) -> Resultado<bool> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM rrhh_ausencia WHERE empleado_id = ? AND estado <> 'rechazada' \
         AND desde <= ? AND hasta >= ? AND id <> ? LOCK IN SHARE MODE",
    )
    .bind(empleado_id)
    .bind(hasta)
    .bind(desde)
    .bind(excepto.unwrap_or(0))
    .fetch_one(conexion)
    .await?;
    Ok(n > 0)
}

/// Datos de una ausencia nueva, ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosAusencia<'a> {
    pub empleado_id: u64,
    pub tipo: &'a str,
    pub desde: NaiveDate,
    pub hasta: NaiveDate,
    pub estado: &'a str,
    pub aprobada_por: Option<u64>,
}

/// Guarda una ausencia y devuelve su identificador.
pub async fn crear_ausencia(
    conexion: &mut MySqlConnection,
    datos: &DatosAusencia<'_>,
    creado_por: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO rrhh_ausencia (empleado_id, tipo, desde, hasta, estado, aprobada_por, \
         creado_por) VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(datos.empleado_id)
    .bind(datos.tipo)
    .bind(datos.desde)
    .bind(datos.hasta)
    .bind(datos.estado)
    .bind(datos.aprobada_por)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Aprueba o rechaza una ausencia.
pub async fn resolver_ausencia(
    conexion: &mut MySqlConnection,
    id: u64,
    estado: &str,
    resuelta_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE rrhh_ausencia SET estado = ?, aprobada_por = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(estado)
    .bind(resuelta_por)
    .bind(resuelta_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Borra una ausencia.
pub async fn eliminar_ausencia(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM rrhh_ausencia WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Filtros del listado de ausencias, ya comprobados.
#[derive(Debug, Clone)]
pub struct FiltroAusencias<'a> {
    pub orden: Orden,
    pub empleado_id: Option<u64>,
    /// `None`: todos los departamentos; si no, solo estos.
    pub departamentos: Option<&'a [u64]>,
    pub estado: Option<&'a str>,
    /// Ausencias que tocan el periodo `[desde, hasta]`.
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar_ausencias(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroAusencias<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(e) = filtro.empleado_id {
        consulta.push(" AND a.empleado_id = ").push_bind(e);
    }
    if let Some(departamentos) = filtro.departamentos {
        if departamentos.is_empty() {
            consulta.push(" AND 1 = 0");
        } else {
            consulta.push(" AND e.departamento_id IN (");
            let mut lista = consulta.separated(", ");
            for d in departamentos {
                lista.push_bind(*d);
            }
            consulta.push(")");
        }
    }
    if let Some(estado) = filtro.estado {
        consulta.push(" AND a.estado = ").push_bind(estado);
    }
    if let Some(desde) = filtro.desde {
        consulta.push(" AND a.hasta >= ").push_bind(desde);
    }
    if let Some(hasta) = filtro.hasta {
        consulta.push(" AND a.desde <= ").push_bind(hasta);
    }
}

/// Página de ausencias, de la más reciente a la más antigua por fecha de inicio, y su total.
pub async fn listar_ausencias(
    conexion: &mut MySqlConnection,
    filtro: &FiltroAusencias<'_>,
) -> Resultado<(Vec<FilaAusencia>, u64)> {
    let mut contar = QueryBuilder::new(
        "SELECT COUNT(*) FROM rrhh_ausencia a JOIN rrhh_empleado e ON e.id = a.empleado_id",
    );
    filtrar_ausencias(&mut contar, filtro);
    let (total,): (i64,) = contar.build_query_as().fetch_one(&mut *conexion).await?;
    let mut consulta = QueryBuilder::new(SELECT_AUSENCIA);
    filtrar_ausencias(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("a.desde DESC, a.id DESC"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaAusencia>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Ausencias aprobadas de empleados de alta que tocan el periodo, para el calendario.
pub async fn ausencias_aprobadas_en(
    conexion: &mut MySqlConnection,
    departamentos: Option<&[u64]>,
    desde: NaiveDate,
    hasta: NaiveDate,
) -> Resultado<Vec<FilaAusencia>> {
    let mut consulta = QueryBuilder::new(SELECT_AUSENCIA);
    filtrar_ausencias(
        &mut consulta,
        &FiltroAusencias {
            orden: Default::default(),
            empleado_id: None,
            departamentos,
            estado: Some("aprobada"),
            desde: Some(desde),
            hasta: Some(hasta),
            limite: 0,
            desplazamiento: 0,
        },
    );
    consulta.push(" AND e.estado = 'alta' ORDER BY e.apellidos, e.nombre, a.desde");
    Ok(consulta
        .build_query_as::<FilaAusencia>()
        .fetch_all(conexion)
        .await?)
}

/// Indica si el empleado tiene una ausencia aprobada que incluye la fecha.
pub async fn ausente_en(
    conexion: &mut MySqlConnection,
    empleado_id: u64,
    fecha: NaiveDate,
) -> Resultado<bool> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM rrhh_ausencia WHERE empleado_id = ? AND estado = 'aprobada' \
         AND desde <= ? AND hasta >= ?",
    )
    .bind(empleado_id)
    .bind(fecha)
    .bind(fecha)
    .fetch_one(conexion)
    .await?;
    Ok(n > 0)
}

// ---------------------------------------------------------------------------------------------
// Documentos archivados (contratos y nóminas, PI-101)
// ---------------------------------------------------------------------------------------------

/// Documento archivado en la ficha de un empleado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaDocumento {
    pub documento_id: u64,
    pub tipo: String,
    pub periodo: Option<String>,
    pub descripcion: Option<String>,
    pub creado_en: NaiveDateTime,
}

/// Enlaza un documento de la gestión documental con la ficha de un empleado.
pub async fn archivar_documento(
    conexion: &mut MySqlConnection,
    empleado_id: u64,
    documento_id: u64,
    tipo: &str,
    periodo: Option<&str>,
    descripcion: Option<&str>,
    creado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO rrhh_documento (empleado_id, documento_id, tipo, periodo, descripcion, \
         creado_por) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(empleado_id)
    .bind(documento_id)
    .bind(tipo)
    .bind(periodo)
    .bind(descripcion)
    .bind(creado_por)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Documentos archivados de un empleado, del más reciente al más antiguo.
pub async fn documentos_de(
    conexion: &mut MySqlConnection,
    empleado_id: u64,
) -> Resultado<Vec<FilaDocumento>> {
    Ok(sqlx::query_as::<_, FilaDocumento>(
        "SELECT documento_id, CAST(tipo AS CHAR) AS tipo, periodo, descripcion, creado_en \
         FROM rrhh_documento WHERE empleado_id = ? ORDER BY creado_en DESC, id DESC",
    )
    .bind(empleado_id)
    .fetch_all(conexion)
    .await?)
}

/// Indica si el documento está archivado en la ficha del empleado.
pub async fn documento_es_del_empleado(
    conexion: &mut MySqlConnection,
    empleado_id: u64,
    documento_id: u64,
) -> Resultado<bool> {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM rrhh_documento WHERE empleado_id = ? AND documento_id = ?",
    )
    .bind(empleado_id)
    .bind(documento_id)
    .fetch_one(conexion)
    .await?;
    Ok(n > 0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_comodines_se_escapan() {
        assert_eq!(escapar_like("50%_a\\b"), "50\\%\\_a\\\\b");
    }
}
