//! Acceso a datos de «Puntos de recogida».
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `puntos_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública (la dirección del punto, por
//!   ejemplo, se pide a `terceros::interfaz`).

use chrono::{NaiveDate, NaiveTime};
use nucleo::importe::Importe;
use nucleo::orden::{CampoOrden, Orden};
use nucleo::{ErrorNucleo, Resultado};
use sqlx::mysql::MySqlDatabaseError;
use sqlx::{MySqlConnection, QueryBuilder};

use crate::dominio::Turno;

pub(crate) const ORDEN_PUNTOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
    CampoOrden {
        nombre: "nombre_comercio",
        columna: "nombre_comercio",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
    CampoOrden {
        nombre: "capacidad_maxima",
        columna: "capacidad_maxima",
    },
];

pub(crate) const ORDEN_DISPONIBLES: &[CampoOrden] = &[
    CampoOrden {
        nombre: "nombre_comercio",
        columna: "nombre_comercio",
    },
    CampoOrden {
        nombre: "codigo",
        columna: "codigo",
    },
];

/// Punto de recogida guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPunto {
    pub id: u64,
    pub codigo: String,
    pub nombre_comercio: String,
    pub documento_fiscal: String,
    pub persona_contacto: Option<String>,
    pub email: String,
    pub telefono: Option<String>,
    pub direccion_id: u64,
    pub solicitud_id: u64,
    pub usuario_id: Option<u64>,
    pub capacidad_maxima: u32,
    pub dias_custodia: u8,
    pub comision_cent: i64,
    pub moneda: String,
    pub activo: bool,
    pub estado: String,
    pub fecha_alta: NaiveDate,
    pub fecha_baja: Option<NaiveDate>,
    pub motivo_baja: Option<String>,
    pub contador_servicios: u32,
    pub contador_entregados: u32,
    pub contador_recogidos: u32,
}

const SELECT_PUNTO: &str = "SELECT id, codigo, nombre_comercio, documento_fiscal, \
     persona_contacto, email, telefono, direccion_id, solicitud_id, usuario_id, capacidad_maxima, \
     dias_custodia, comision_cent, moneda, activo, CAST(estado AS CHAR) AS estado, fecha_alta, \
     fecha_baja, motivo_baja, contador_servicios, contador_entregados, contador_recogidos \
     FROM puntos_punto";

/// Un punto por su identificador. Con `bloquear`, la fila queda bloqueada hasta el final de la
/// transacción.
pub async fn punto_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaPunto>> {
    let mut consulta = QueryBuilder::new(SELECT_PUNTO);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaPunto>()
        .fetch_optional(conexion)
        .await?)
}

/// Un punto por su código público (`PUN-000001`).
pub async fn punto_por_codigo(
    conexion: &mut MySqlConnection,
    codigo: &str,
) -> Resultado<Option<FilaPunto>> {
    let mut consulta = QueryBuilder::new(SELECT_PUNTO);
    consulta.push(" WHERE codigo = ").push_bind(codigo);
    Ok(consulta
        .build_query_as::<FilaPunto>()
        .fetch_optional(conexion)
        .await?)
}

/// El punto vinculado a una cuenta de comercio, si lo hay (solo puede haber uno).
pub async fn punto_de_usuario(
    conexion: &mut MySqlConnection,
    usuario_id: u64,
) -> Resultado<Option<FilaPunto>> {
    let mut consulta = QueryBuilder::new(SELECT_PUNTO);
    consulta.push(" WHERE usuario_id = ").push_bind(usuario_id);
    Ok(consulta
        .build_query_as::<FilaPunto>()
        .fetch_optional(conexion)
        .await?)
}

/// Primer dato único que ya usa otro punto: `documento_fiscal`, `solicitud_id` o `usuario_id`.
pub async fn duplicado(
    conexion: &mut MySqlConnection,
    documento_fiscal: &str,
    solicitud_id: Option<u64>,
    usuario_id: Option<u64>,
    excepto: Option<u64>,
) -> Resultado<Option<&'static str>> {
    let fila: Option<(i64, i64, i64)> = sqlx::query_as(
        "SELECT CAST(COALESCE(MAX(documento_fiscal = ?), 0) AS SIGNED), \
                CAST(COALESCE(MAX(solicitud_id = ?), 0) AS SIGNED), \
                CAST(COALESCE(MAX(usuario_id = ?), 0) AS SIGNED) \
         FROM puntos_punto WHERE (documento_fiscal = ? OR solicitud_id = ? OR usuario_id = ?) \
           AND id <> ?",
    )
    .bind(documento_fiscal)
    .bind(solicitud_id)
    .bind(usuario_id)
    .bind(documento_fiscal)
    .bind(solicitud_id)
    .bind(usuario_id)
    .bind(excepto.unwrap_or(0))
    .fetch_optional(conexion)
    .await?;
    Ok(match fila {
        Some((d, _, _)) if d != 0 => Some("documento_fiscal"),
        Some((_, s, _)) if s != 0 => Some("solicitud_id"),
        Some((_, _, u)) if u != 0 => Some("usuario_id"),
        _ => None,
    })
}

/// Fallo al guardar un punto. El servicio traduce los duplicados al conflicto de cada campo.
pub enum ErrorEscrituraPunto {
    Duplicado(&'static str),
    Otro(ErrorNucleo),
}

fn error_mysql(e: &sqlx::Error) -> Option<&MySqlDatabaseError> {
    e.as_database_error()?
        .try_downcast_ref::<MySqlDatabaseError>()
}

fn campo_de_duplicado(numero: u16, mensaje: &str) -> Option<&'static str> {
    if numero != 1062 {
        return None;
    }
    // El índice va entre comillas al final del mensaje y puede llevar el nombre de la tabla.
    let (_, indice) = mensaje.strip_suffix('\'')?.rsplit_once('\'')?;
    let indice = indice.rsplit('.').next()?;
    match indice {
        "uk_puntos_punto_documento_fiscal" => Some("documento_fiscal"),
        "uk_puntos_punto_solicitud_id" => Some("solicitud_id"),
        "uk_puntos_punto_usuario_id" => Some("usuario_id"),
        _ => None,
    }
}

fn error_al_escribir_punto(e: sqlx::Error) -> ErrorEscrituraPunto {
    if let Some(campo) = error_mysql(&e).and_then(|e| campo_de_duplicado(e.number(), e.message())) {
        ErrorEscrituraPunto::Duplicado(campo)
    } else {
        ErrorEscrituraPunto::Otro(e.into())
    }
}

/// Datos de la ficha de un punto, ya comprobados.
#[derive(Debug, Clone)]
pub struct DatosPunto<'a> {
    pub nombre_comercio: &'a str,
    pub documento_fiscal: &'a str,
    pub persona_contacto: Option<&'a str>,
    pub email: &'a str,
    pub telefono: Option<&'a str>,
    pub capacidad_maxima: u32,
    pub dias_custodia: u8,
    pub comision: Importe,
}

/// Da de alta un punto y devuelve su identificador y su código (`PUN-000123`).
pub async fn crear_punto(
    conexion: &mut MySqlConnection,
    datos: &DatosPunto<'_>,
    direccion_id: u64,
    solicitud_id: u64,
    usuario_id: Option<u64>,
    creado_por: u64,
) -> Result<(u64, String), ErrorEscrituraPunto> {
    // El código sale del id, que no se conoce hasta insertar: se inserta con uno provisional
    // único y se fija en la misma transacción.
    let r = sqlx::query(
        "INSERT INTO puntos_punto \
         (codigo, nombre_comercio, documento_fiscal, persona_contacto, email, telefono, \
          direccion_id, solicitud_id, usuario_id, capacidad_maxima, dias_custodia, \
          comision_cent, moneda, creado_por) \
         VALUES (CONCAT('~', LEFT(REPLACE(UUID(), '-', ''), 19)), ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, \
                 ?, ?, ?)",
    )
    .bind(datos.nombre_comercio)
    .bind(datos.documento_fiscal)
    .bind(datos.persona_contacto)
    .bind(datos.email)
    .bind(datos.telefono)
    .bind(direccion_id)
    .bind(solicitud_id)
    .bind(usuario_id)
    .bind(datos.capacidad_maxima)
    .bind(datos.dias_custodia)
    .bind(datos.comision.centimos)
    .bind(datos.comision.moneda.codigo())
    .bind(creado_por)
    .execute(&mut *conexion)
    .await
    .map_err(error_al_escribir_punto)?;
    let id = r.last_insert_id();
    let codigo = format!("PUN-{id:06}");
    sqlx::query("UPDATE puntos_punto SET codigo = ? WHERE id = ?")
        .bind(&codigo)
        .bind(id)
        .execute(conexion)
        .await
        .map_err(|e| ErrorEscrituraPunto::Otro(e.into()))?;
    Ok((id, codigo))
}

/// Guarda los datos de la ficha de un punto.
pub async fn modificar_punto(
    conexion: &mut MySqlConnection,
    id: u64,
    datos: &DatosPunto<'_>,
    actualizado_por: u64,
) -> Result<(), ErrorEscrituraPunto> {
    sqlx::query(
        "UPDATE puntos_punto SET nombre_comercio = ?, documento_fiscal = ?, persona_contacto = ?, \
         email = ?, telefono = ?, capacidad_maxima = ?, dias_custodia = ?, comision_cent = ?, \
         moneda = ?, actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(datos.nombre_comercio)
    .bind(datos.documento_fiscal)
    .bind(datos.persona_contacto)
    .bind(datos.email)
    .bind(datos.telefono)
    .bind(datos.capacidad_maxima)
    .bind(datos.dias_custodia)
    .bind(datos.comision.centimos)
    .bind(datos.comision.moneda.codigo())
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await
    .map_err(error_al_escribir_punto)?;
    Ok(())
}

/// Activa o desactiva un punto (RF-58).
pub async fn cambiar_activo(
    conexion: &mut MySqlConnection,
    id: u64,
    activo: bool,
    actualizado_por: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE puntos_punto SET activo = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(activo)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Da de baja (con fecha y motivo) o reactiva un punto (PI-98).
pub async fn cambiar_estado(
    conexion: &mut MySqlConnection,
    id: u64,
    baja: bool,
    motivo: Option<&str>,
    actualizado_por: u64,
) -> Resultado<()> {
    let sql = if baja {
        "UPDATE puntos_punto SET estado = 'baja', fecha_baja = UTC_DATE(), motivo_baja = ?, \
         actualizado_en = UTC_TIMESTAMP(3), actualizado_por = ? WHERE id = ?"
    } else {
        "UPDATE puntos_punto SET estado = 'alta', fecha_baja = NULL, motivo_baja = ?, \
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

/// Vincula (o desvincula, con `None`) la cuenta del comercio.
pub async fn vincular_cuenta(
    conexion: &mut MySqlConnection,
    id: u64,
    usuario_id: Option<u64>,
    actualizado_por: u64,
) -> Result<(), ErrorEscrituraPunto> {
    sqlx::query(
        "UPDATE puntos_punto SET usuario_id = ?, actualizado_en = UTC_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(usuario_id)
    .bind(actualizado_por)
    .bind(id)
    .execute(conexion)
    .await
    .map_err(error_al_escribir_punto)?;
    Ok(())
}

/// Elimina definitivamente un punto y sus horarios (P-08).
pub async fn eliminar_punto(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM puntos_punto WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await
        .map_err(|e| {
            if error_mysql(&e).is_some_and(|e| e.number() == 1451) {
                ErrorNucleo::Conflicto(
                    "el punto figura en pedidos, paquetes, rutas fijas o servicios: no se puede \
                     eliminar, déjalo de baja"
                        .into(),
                )
            } else {
                e.into()
            }
        })?;
    Ok(())
}

/// Turno guardado.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaTurno {
    pub punto_id: u64,
    pub dia_semana: u8,
    pub apertura: NaiveTime,
    pub cierre: NaiveTime,
}

/// Horarios de varios puntos, ordenados por punto, día y hora.
pub async fn horarios_de(
    conexion: &mut MySqlConnection,
    puntos: &[u64],
) -> Resultado<Vec<FilaTurno>> {
    if puntos.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(
        "SELECT punto_id, dia_semana, apertura, cierre FROM puntos_horario WHERE punto_id IN (",
    );
    let mut lista = consulta.separated(", ");
    for id in puntos {
        lista.push_bind(*id);
    }
    consulta.push(") ORDER BY punto_id, dia_semana, apertura");
    Ok(consulta
        .build_query_as::<FilaTurno>()
        .fetch_all(conexion)
        .await?)
}

/// Sustituye el horario completo de un punto.
pub async fn sustituir_horarios(
    conexion: &mut MySqlConnection,
    punto_id: u64,
    turnos: &[Turno],
) -> Resultado<()> {
    sqlx::query("DELETE FROM puntos_horario WHERE punto_id = ?")
        .bind(punto_id)
        .execute(&mut *conexion)
        .await?;
    if turnos.is_empty() {
        return Ok(());
    }
    let mut consulta =
        QueryBuilder::new("INSERT INTO puntos_horario (punto_id, dia_semana, apertura, cierre) ");
    consulta.push_values(turnos, |mut fila, t| {
        fila.push_bind(punto_id)
            .push_bind(t.dia_semana)
            .push_bind(t.apertura)
            .push_bind(t.cierre);
    });
    consulta.build().execute(conexion).await?;
    Ok(())
}

/// Filtros y página del listado de puntos, ya comprobados.
#[derive(Debug, Clone)]
pub struct FiltroPuntos<'a> {
    pub orden: Orden,
    pub estado: Option<&'a str>,
    pub activo: Option<bool>,
    /// Texto contenido en el código, el nombre, el correo o el documento fiscal.
    pub buscar: Option<&'a str>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar(consulta: &mut QueryBuilder<sqlx::MySql>, filtro: &FiltroPuntos<'_>) {
    consulta.push(" WHERE 1 = 1");
    if let Some(estado) = filtro.estado {
        consulta.push(" AND estado = ").push_bind(estado);
    }
    if let Some(activo) = filtro.activo {
        consulta.push(" AND activo = ").push_bind(activo);
    }
    if let Some(texto) = filtro.buscar {
        let patron = format!("%{}%", escapar_like(texto));
        consulta
            .push(" AND (codigo LIKE ")
            .push_bind(patron.clone())
            .push(" OR nombre_comercio LIKE ")
            .push_bind(patron.clone())
            .push(" OR email LIKE ")
            .push_bind(patron.clone())
            .push(" OR documento_fiscal LIKE ")
            .push_bind(patron)
            .push(")");
    }
}

/// Escapa los comodines de `LIKE` para buscar el texto tal cual.
fn escapar_like(texto: &str) -> String {
    texto
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// Página de puntos, ordenada por nombre, y total de los que cumplen el filtro.
pub async fn listar_puntos(
    conexion: &mut MySqlConnection,
    filtro: &FiltroPuntos<'_>,
) -> Resultado<(Vec<FilaPunto>, u64)> {
    let mut contar = QueryBuilder::new("SELECT COUNT(*) FROM puntos_punto");
    filtrar(&mut contar, filtro);
    let (total,): (i64,) = contar.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_PUNTO);
    filtrar(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("nombre_comercio, id"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaPunto>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, u64::try_from(total).unwrap_or(0)))
}

/// Puntos de alta y activos, ordenados por nombre: los que puede elegir un cliente (RF-63).
pub async fn puntos_disponibles(conexion: &mut MySqlConnection) -> Resultado<Vec<FilaPunto>> {
    let mut consulta = QueryBuilder::new(SELECT_PUNTO);
    consulta.push(" WHERE estado = 'alta' AND activo = TRUE ORDER BY nombre_comercio, id");
    Ok(consulta
        .build_query_as::<FilaPunto>()
        .fetch_all(conexion)
        .await?)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rn13_reconoce_los_indices_unicos_del_punto() {
        for (mensaje, campo) in [
            (
                "Duplicate entry 'B77000024' for key 'uk_puntos_punto_documento_fiscal'",
                "documento_fiscal",
            ),
            (
                "Duplicate entry '42' for key 'uk_puntos_punto_solicitud_id'",
                "solicitud_id",
            ),
            (
                "Duplicate entry '13' for key 'puntos_punto.uk_puntos_punto_usuario_id'",
                "usuario_id",
            ),
        ] {
            assert_eq!(campo_de_duplicado(1062, mensaje), Some(campo));
        }
    }

    #[test]
    fn rn13_descarta_otros_indices_y_otros_errores() {
        assert_eq!(
            campo_de_duplicado(
                1062,
                "Duplicate entry 'uk_puntos_punto_usuario_id' for key 'uk_puntos_punto_codigo'",
            ),
            None
        );
        assert_eq!(
            campo_de_duplicado(1451, "for key 'uk_puntos_punto_usuario_id'"),
            None
        );
        assert_eq!(campo_de_duplicado(1062, "Duplicate entry '13'"), None);
    }

    #[test]
    fn los_comodines_se_escapan() {
        assert_eq!(escapar_like("50%_a\\b"), "50\\%\\_a\\\\b");
    }
}
