//! Acceso a datos de «Gestión documental».
//!
//! Solo este fichero contiene SQL del módulo. Reglas:
//! - Las tablas llevan el prefijo `docs_` y solo este módulo escribe en ellas.
//! - Consultas siempre con parámetros (`.bind(...)`), nunca texto concatenado.
//! - No se leen tablas de otros módulos: se usa su interfaz pública.
//!
//! Todas las funciones reciben la conexión del llamante para ejecutarse dentro de su transacción.

use chrono::{DateTime, Utc};
use nucleo::Resultado;
use nucleo::orden::{CampoOrden, Orden};
use sqlx::{MySqlConnection, QueryBuilder};

pub(crate) const ORDEN_DOCUMENTOS: &[CampoOrden] = &[
    CampoOrden {
        nombre: "nombre",
        columna: "d.nombre",
    },
    CampoOrden {
        nombre: "creado_en",
        columna: "d.creado_en",
    },
    CampoOrden {
        nombre: "actualizado_en",
        columna: "d.actualizado_en",
    },
    CampoOrden {
        nombre: "tamano_bytes",
        columna: "v.tamano_bytes",
    },
    CampoOrden {
        nombre: "tipo_mime",
        columna: "d.tipo_mime",
    },
    CampoOrden {
        nombre: "estado",
        columna: "estado",
    },
];

// ---------------------------------------------------------------------------------------------
// Carpetas
// ---------------------------------------------------------------------------------------------

/// Carpeta tal como está guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaCarpeta {
    pub id: u64,
    pub nombre: String,
    pub carpeta_padre_id: Option<u64>,
    pub departamento_id: Option<u64>,
    /// Carpeta de las zonas de clientes (RF-150): `clientes`, `cliente`, `privada` o `publica`.
    pub zona: Option<String>,
    /// Ficha de cliente de la zona.
    pub cliente_id: Option<u64>,
    pub estado: String,
    pub en_papelera_desde: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
    pub creado_por: Option<u64>,
}

const SELECT_CARPETA: &str = "SELECT id, nombre, carpeta_padre_id, departamento_id, \
     CAST(zona AS CHAR) AS zona, cliente_id, CAST(estado AS CHAR) AS estado, en_papelera_desde, \
     creado_en, creado_por FROM docs_carpeta";

/// Una carpeta por su identificador; con `bloquear`, la fila queda bloqueada hasta el final de
/// la transacción.
pub async fn carpeta_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaCarpeta>> {
    let mut consulta = QueryBuilder::new(SELECT_CARPETA);
    consulta.push(" WHERE id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaCarpeta>()
        .fetch_optional(conexion)
        .await?)
}

/// Bloquea la fila de un documento hasta el final de la transacción. Va antes de cualquier otra
/// lectura: con `innodb_snapshot_isolation` (MariaDB 11.6 y posteriores), bloquear una fila que
/// otra transacción cambió después de la primera lectura da el error 1020 en vez de esperar, y
/// dos subidas a la vez tienen que guardarse las dos (RNF-08).
pub async fn bloquear_documento(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("SELECT id FROM docs_documento WHERE id = ? FOR UPDATE")
        .bind(id)
        .fetch_optional(conexion)
        .await?;
    Ok(())
}

/// Filtro del listado de carpetas.
#[derive(Debug, Clone)]
pub struct FiltroCarpetas<'a> {
    /// `Some(None)`: las carpetas raíz; `Some(Some(id))`: las hijas de esa carpeta; `None`: de
    /// cualquier sitio.
    pub padre: Option<Option<u64>>,
    pub estado: &'a str,
    /// `None`: cualquier carpeta; `Some(ids)`: solo esas (las que el actor puede ver, RF-149).
    pub ids: Option<&'a [u64]>,
}

/// Subcarpetas de una carpeta (o raíces), ordenadas por nombre.
pub async fn listar_carpetas(
    conexion: &mut MySqlConnection,
    filtro: &FiltroCarpetas<'_>,
) -> Resultado<Vec<FilaCarpeta>> {
    let mut consulta = QueryBuilder::new(SELECT_CARPETA);
    consulta.push(" WHERE estado = ").push_bind(filtro.estado);
    match filtro.padre {
        Some(Some(p)) => {
            consulta.push(" AND carpeta_padre_id = ").push_bind(p);
        }
        Some(None) => {
            consulta.push(" AND carpeta_padre_id IS NULL");
        }
        None => {}
    }
    if let Some(ids) = filtro.ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        consulta.push(" AND id IN (");
        let mut separados = consulta.separated(", ");
        for id in ids {
            separados.push_bind(*id);
        }
        consulta.push(")");
    }
    consulta.push(" ORDER BY nombre, id");
    Ok(consulta
        .build_query_as::<FilaCarpeta>()
        .fetch_all(conexion)
        .await?)
}

/// Carpetas en la papelera, de entre las indicadas (`None`: todas).
pub async fn carpetas_en_papelera(
    conexion: &mut MySqlConnection,
    ids: Option<&[u64]>,
) -> Resultado<Vec<FilaCarpeta>> {
    let mut consulta = QueryBuilder::new(SELECT_CARPETA);
    consulta.push(" WHERE estado = 'papelera'");
    if let Some(ids) = ids {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        consulta.push(" AND id IN (");
        let mut separados = consulta.separated(", ");
        for id in ids {
            separados.push_bind(*id);
        }
        consulta.push(")");
    }
    consulta.push(" ORDER BY en_papelera_desde, id");
    Ok(consulta
        .build_query_as::<FilaCarpeta>()
        .fetch_all(conexion)
        .await?)
}

/// Indica si ya hay otra carpeta (en cualquier estado) con ese nombre en el mismo sitio.
pub async fn nombre_de_carpeta_ocupado(
    conexion: &mut MySqlConnection,
    padre: Option<u64>,
    nombre: &str,
    salvo: Option<u64>,
) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT id FROM docs_carpeta WHERE padre_clave = ? AND nombre = ? AND id <> ? LIMIT 1",
    )
    .bind(padre.unwrap_or(0))
    .bind(nombre)
    .bind(salvo.unwrap_or(0))
    .fetch_optional(conexion)
    .await?;
    Ok(fila.is_some())
}

/// Crea una carpeta y devuelve su identificador.
pub async fn crear_carpeta(
    conexion: &mut MySqlConnection,
    nombre: &str,
    padre: Option<u64>,
    departamento_id: Option<u64>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO docs_carpeta (nombre, carpeta_padre_id, departamento_id, creado_por) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(nombre)
    .bind(padre)
    .bind(departamento_id)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Cambia el nombre y el sitio de una carpeta.
pub async fn modificar_carpeta(
    conexion: &mut MySqlConnection,
    id: u64,
    nombre: &str,
    padre: Option<u64>,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE docs_carpeta SET nombre = ?, carpeta_padre_id = ?, \
         actualizado_en = CURRENT_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(nombre)
    .bind(padre)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Envía una carpeta a la papelera o la saca de ella.
pub async fn cambiar_estado_carpeta(
    conexion: &mut MySqlConnection,
    id: u64,
    a_papelera: bool,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE docs_carpeta SET estado = IF(?, 'papelera', 'activa'), \
         en_papelera_desde = IF(?, CURRENT_TIMESTAMP(3), NULL), \
         actualizado_en = CURRENT_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(a_papelera)
    .bind(a_papelera)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Cuántas subcarpetas y cuántos documentos tiene una carpeta; con `solo_activos`, solo los que
/// no están en la papelera.
pub async fn contenido_de_carpeta(
    conexion: &mut MySqlConnection,
    id: u64,
    solo_activos: bool,
) -> Resultado<(u64, u64)> {
    let (carpetas,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM docs_carpeta WHERE carpeta_padre_id = ? \
         AND (? = FALSE OR estado = 'activa')",
    )
    .bind(id)
    .bind(solo_activos)
    .fetch_one(&mut *conexion)
    .await?;
    let (documentos,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM docs_documento WHERE carpeta_id = ? \
         AND (? = FALSE OR estado = 'activo')",
    )
    .bind(id)
    .bind(solo_activos)
    .fetch_one(conexion)
    .await?;
    Ok((carpetas.max(0) as u64, documentos.max(0) as u64))
}

/// Borra una carpeta vacía.
pub async fn eliminar_carpeta(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM docs_carpeta WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Documentos
// ---------------------------------------------------------------------------------------------

/// Documento tal como está guardado, con el tamaño de su versión actual.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaDocumento {
    pub id: u64,
    pub nombre: String,
    pub carpeta_id: Option<u64>,
    pub departamento_id: Option<u64>,
    pub tipo_mime: String,
    pub sensible: bool,
    pub propiedades: Option<String>,
    pub version_actual: u32,
    pub estado: String,
    pub en_papelera_desde: Option<DateTime<Utc>>,
    pub eliminado_por: Option<u64>,
    pub creado_en: DateTime<Utc>,
    pub creado_por: Option<u64>,
    /// Quien renombra, mueve y borra el documento (además de quien gestiona la carpeta).
    pub propietario_id: Option<u64>,
    pub actualizado_en: Option<DateTime<Utc>>,
    pub actualizado_por: Option<u64>,
    pub tamano_bytes: Option<u64>,
}

const SELECT_DOCUMENTO: &str = "SELECT d.id, d.nombre, d.carpeta_id, d.departamento_id, \
     d.tipo_mime, d.sensible, d.propiedades, d.version_actual, CAST(d.estado AS CHAR) AS estado, \
     d.en_papelera_desde, d.eliminado_por, d.creado_en, d.creado_por, d.propietario_id, \
     d.actualizado_en, d.actualizado_por, v.tamano_bytes \
     FROM docs_documento d \
     LEFT JOIN docs_version v ON v.documento_id = d.id AND v.numero = d.version_actual";

/// Un documento por su identificador; con `bloquear`, la fila queda bloqueada hasta el final
/// de la transacción.
pub async fn documento_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
    bloquear: bool,
) -> Resultado<Option<FilaDocumento>> {
    let mut consulta = QueryBuilder::new(SELECT_DOCUMENTO);
    consulta.push(" WHERE d.id = ").push_bind(id);
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaDocumento>()
        .fetch_optional(conexion)
        .await?)
}

/// Filtro del listado y la búsqueda de documentos (RF-103).
#[derive(Debug, Clone, Default)]
pub struct FiltroDocumentos<'a> {
    pub orden: Orden,
    /// Solo los de esta carpeta (sin contar subcarpetas).
    pub carpeta: Option<u64>,
    /// `activo` o `papelera`.
    pub estado: &'a str,
    /// `None`: de cualquier carpeta; `Some(ids)`: solo de esas (las que el actor puede ver,
    /// RF-149). Siempre se excluyen los documentos sin carpeta, que son de otros módulos.
    pub carpetas: Option<&'a [u64]>,
    /// Solo los de estos departamentos.
    pub departamentos: Option<&'a [u64]>,
    /// Documentos sensibles que puede ver: `None`, todos; `Some(ids)`, solo los de esos
    /// departamentos.
    pub sensibles_de: Option<&'a [u64]>,
    /// Texto contenido en el nombre.
    pub buscar: Option<&'a str>,
    /// Tipo de contenido que empieza así (`application/pdf`, `image/`…).
    pub tipo_mime: Option<&'a str>,
    /// Vinculados a este registro de negocio.
    pub vinculo: Option<(&'a str, u64)>,
    /// Con esta propiedad (ruta JSON `$."clave"`) y, si se da, este valor.
    pub propiedad: Option<(&'a str, Option<&'a str>)>,
    pub limite: u32,
    pub desplazamiento: u64,
}

fn filtrar_documentos(consulta: &mut QueryBuilder<sqlx::MySql>, f: &FiltroDocumentos<'_>) {
    consulta
        .push(" WHERE d.carpeta_id IS NOT NULL AND d.estado = ")
        .push_bind(f.estado);
    if let Some(c) = f.carpeta {
        consulta.push(" AND d.carpeta_id = ").push_bind(c);
    }
    if let Some(ids) = f.carpetas {
        if ids.is_empty() {
            consulta.push(" AND FALSE");
        } else {
            consulta.push(" AND d.carpeta_id IN (");
            let mut separados = consulta.separated(", ");
            for id in ids {
                separados.push_bind(*id);
            }
            consulta.push(")");
        }
    }
    if let Some(ids) = f.departamentos {
        if ids.is_empty() {
            consulta.push(" AND FALSE");
        } else {
            consulta.push(" AND d.departamento_id IN (");
            let mut separados = consulta.separated(", ");
            for id in ids {
                separados.push_bind(*id);
            }
            consulta.push(")");
        }
    }
    if let Some(ids) = f.sensibles_de {
        consulta.push(" AND (d.sensible = FALSE");
        if !ids.is_empty() {
            consulta.push(" OR d.departamento_id IN (");
            let mut separados = consulta.separated(", ");
            for id in ids {
                separados.push_bind(*id);
            }
            consulta.push(")");
        }
        consulta.push(")");
    }
    if let Some(t) = f.buscar {
        consulta
            .push(" AND d.nombre LIKE CONCAT('%', ")
            .push_bind(t)
            .push(", '%')");
    }
    if let Some(t) = f.tipo_mime {
        consulta
            .push(" AND d.tipo_mime LIKE CONCAT(")
            .push_bind(t)
            .push(", '%')");
    }
    if let Some((entidad, id)) = f.vinculo {
        consulta
            .push(" AND EXISTS (SELECT 1 FROM docs_vinculo x WHERE x.documento_id = d.id AND x.entidad = ")
            .push_bind(entidad)
            .push(" AND x.entidad_id = ")
            .push_bind(id)
            .push(")");
    }
    if let Some((ruta, valor)) = f.propiedad {
        match valor {
            Some(v) => {
                consulta
                    .push(" AND JSON_UNQUOTE(JSON_EXTRACT(d.propiedades, ")
                    .push_bind(ruta)
                    .push(")) = ")
                    .push_bind(v);
            }
            None => {
                consulta
                    .push(" AND JSON_CONTAINS_PATH(d.propiedades, 'one', ")
                    .push_bind(ruta)
                    .push(")");
            }
        }
    }
}

/// Página de documentos que cumplen el filtro, por nombre, y el total.
pub async fn listar_documentos(
    conexion: &mut MySqlConnection,
    filtro: &FiltroDocumentos<'_>,
) -> Resultado<(Vec<FilaDocumento>, u64)> {
    let mut contar = QueryBuilder::new("SELECT COUNT(*) FROM docs_documento d");
    filtrar_documentos(&mut contar, filtro);
    let (total,): (i64,) = contar.build_query_as().fetch_one(&mut *conexion).await?;

    let mut consulta = QueryBuilder::new(SELECT_DOCUMENTO);
    filtrar_documentos(&mut consulta, filtro);
    consulta
        .push(" ORDER BY ")
        .push(filtro.orden.sql("d.nombre, d.id"))
        .push(" LIMIT ")
        .push_bind(filtro.limite)
        .push(" OFFSET ")
        .push_bind(filtro.desplazamiento);
    let filas = consulta
        .build_query_as::<FilaDocumento>()
        .fetch_all(conexion)
        .await?;
    Ok((filas, total.max(0) as u64))
}

/// Indica si ya hay otro documento activo con ese nombre en la carpeta.
pub async fn nombre_de_documento_ocupado(
    conexion: &mut MySqlConnection,
    carpeta: u64,
    nombre: &str,
    salvo: Option<u64>,
) -> Resultado<bool> {
    let fila: Option<(u64,)> = sqlx::query_as(
        "SELECT id FROM docs_documento WHERE carpeta_id = ? AND nombre = ? \
         AND estado = 'activo' AND id <> ? LIMIT 1",
    )
    .bind(carpeta)
    .bind(nombre)
    .bind(salvo.unwrap_or(0))
    .fetch_optional(conexion)
    .await?;
    Ok(fila.is_some())
}

/// El documento activo con ese nombre en la carpeta, si lo hay.
pub async fn documento_activo_por_nombre(
    conexion: &mut MySqlConnection,
    carpeta: u64,
    nombre: &str,
) -> Resultado<Option<FilaDocumento>> {
    let mut consulta = QueryBuilder::new(SELECT_DOCUMENTO);
    consulta
        .push(" WHERE d.carpeta_id = ")
        .push_bind(carpeta)
        .push(" AND d.nombre = ")
        .push_bind(nombre)
        .push(" AND d.estado = 'activo' LIMIT 1");
    Ok(consulta
        .build_query_as::<FilaDocumento>()
        .fetch_optional(conexion)
        .await?)
}

/// Datos de un documento nuevo.
#[derive(Debug, Clone)]
pub struct DatosDocumento<'a> {
    pub nombre: &'a str,
    pub carpeta_id: Option<u64>,
    pub departamento_id: Option<u64>,
    pub tipo_mime: &'a str,
    pub sensible: bool,
    pub propiedades: Option<&'a str>,
}

/// Crea la ficha de un documento con versión actual 1 y devuelve su identificador.
pub async fn crear_documento(
    conexion: &mut MySqlConnection,
    d: &DatosDocumento<'_>,
    usuario: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO docs_documento (nombre, carpeta_id, departamento_id, tipo_mime, sensible, \
         propiedades, version_actual, creado_por, propietario_id) \
         VALUES (?, ?, ?, ?, ?, ?, 1, ?, ?)",
    )
    .bind(d.nombre)
    .bind(d.carpeta_id)
    .bind(d.departamento_id)
    .bind(d.tipo_mime)
    .bind(d.sensible)
    .bind(d.propiedades)
    .bind(usuario)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Sustituye los datos editables de la ficha de un documento.
pub async fn modificar_documento(
    conexion: &mut MySqlConnection,
    id: u64,
    d: &DatosDocumento<'_>,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE docs_documento SET nombre = ?, carpeta_id = ?, departamento_id = ?, \
         tipo_mime = ?, sensible = ?, propiedades = ?, actualizado_en = CURRENT_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(d.nombre)
    .bind(d.carpeta_id)
    .bind(d.departamento_id)
    .bind(d.tipo_mime)
    .bind(d.sensible)
    .bind(d.propiedades)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Cambia el propietario de un documento (hoja del cliente, bloque 3).
pub async fn cambiar_propietario(
    conexion: &mut MySqlConnection,
    id: u64,
    propietario: u64,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE docs_documento SET propietario_id = ?, actualizado_en = CURRENT_TIMESTAMP(3), \
         actualizado_por = ? WHERE id = ?",
    )
    .bind(propietario)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Apunta la nueva versión actual y su tipo de contenido.
pub async fn fijar_version_actual(
    conexion: &mut MySqlConnection,
    id: u64,
    numero: u32,
    tipo_mime: &str,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE docs_documento SET version_actual = ?, tipo_mime = ?, \
         actualizado_en = CURRENT_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(numero)
    .bind(tipo_mime)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Envía un documento a la papelera o lo saca de ella.
pub async fn cambiar_estado_documento(
    conexion: &mut MySqlConnection,
    id: u64,
    a_papelera: bool,
    usuario: u64,
) -> Resultado<()> {
    sqlx::query(
        "UPDATE docs_documento SET estado = IF(?, 'papelera', 'activo'), \
         en_papelera_desde = IF(?, CURRENT_TIMESTAMP(3), NULL), \
         eliminado_por = IF(?, ?, NULL), \
         actualizado_en = CURRENT_TIMESTAMP(3), actualizado_por = ? WHERE id = ?",
    )
    .bind(a_papelera)
    .bind(a_papelera)
    .bind(a_papelera)
    .bind(usuario)
    .bind(usuario)
    .bind(id)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Documentos en la papelera que viven en esas carpetas (`None`: en cualquiera).
pub async fn documentos_en_papelera(
    conexion: &mut MySqlConnection,
    carpetas: Option<&[u64]>,
) -> Resultado<Vec<FilaDocumento>> {
    let mut consulta = QueryBuilder::new(SELECT_DOCUMENTO);
    filtrar_documentos(
        &mut consulta,
        &FiltroDocumentos {
            estado: "papelera",
            carpetas,
            ..Default::default()
        },
    );
    consulta.push(" ORDER BY d.en_papelera_desde, d.id");
    Ok(consulta
        .build_query_as::<FilaDocumento>()
        .fetch_all(conexion)
        .await?)
}

/// Borra un documento con sus versiones y vínculos (en cascada). Devuelve las claves de sus
/// ficheros, para borrarlos del almacén después de confirmar.
pub async fn eliminar_documento(conexion: &mut MySqlConnection, id: u64) -> Resultado<Vec<String>> {
    let claves: Vec<(String,)> =
        sqlx::query_as("SELECT clave_objeto FROM docs_version WHERE documento_id = ?")
            .bind(id)
            .fetch_all(&mut *conexion)
            .await?;
    sqlx::query("DELETE FROM docs_documento WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(claves.into_iter().map(|(c,)| c).collect())
}

// ---------------------------------------------------------------------------------------------
// Versiones
// ---------------------------------------------------------------------------------------------

/// Versión de un documento.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaVersion {
    pub numero: u32,
    pub clave_objeto: String,
    pub hash_sha256: String,
    pub tamano_bytes: u64,
    pub subido_por: Option<u64>,
    pub comentario: Option<String>,
    pub creado_en: DateTime<Utc>,
}

const SELECT_VERSION: &str = "SELECT numero, clave_objeto, hash_sha256, tamano_bytes, \
     subido_por, comentario, creado_en FROM docs_version";

/// Datos de una versión nueva.
#[derive(Debug, Clone)]
pub struct DatosVersion<'a> {
    pub documento_id: u64,
    pub numero: u32,
    pub clave_objeto: &'a str,
    pub hash_sha256: &'a str,
    pub tamano_bytes: u64,
    pub comentario: Option<&'a str>,
}

/// Guarda la ficha de una versión.
pub async fn crear_version(
    conexion: &mut MySqlConnection,
    v: &DatosVersion<'_>,
    usuario: Option<u64>,
) -> Resultado<()> {
    sqlx::query(
        "INSERT INTO docs_version (documento_id, numero, clave_objeto, hash_sha256, \
         tamano_bytes, subido_por, comentario, creado_por) VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(v.documento_id)
    .bind(v.numero)
    .bind(v.clave_objeto)
    .bind(v.hash_sha256)
    .bind(v.tamano_bytes)
    .bind(usuario)
    .bind(v.comentario)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(())
}

/// Versiones de un documento, de la más reciente a la más antigua.
pub async fn versiones(
    conexion: &mut MySqlConnection,
    documento_id: u64,
) -> Resultado<Vec<FilaVersion>> {
    let mut consulta = QueryBuilder::new(SELECT_VERSION);
    consulta
        .push(" WHERE documento_id = ")
        .push_bind(documento_id)
        .push(" ORDER BY numero DESC");
    Ok(consulta
        .build_query_as::<FilaVersion>()
        .fetch_all(conexion)
        .await?)
}

/// Una versión concreta de un documento.
pub async fn version(
    conexion: &mut MySqlConnection,
    documento_id: u64,
    numero: u32,
) -> Resultado<Option<FilaVersion>> {
    let mut consulta = QueryBuilder::new(SELECT_VERSION);
    consulta
        .push(" WHERE documento_id = ")
        .push_bind(documento_id)
        .push(" AND numero = ")
        .push_bind(numero);
    Ok(consulta
        .build_query_as::<FilaVersion>()
        .fetch_optional(conexion)
        .await?)
}

// ---------------------------------------------------------------------------------------------
// Vínculos
// ---------------------------------------------------------------------------------------------

/// Vínculo de un documento con un registro de negocio.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaVinculo {
    pub id: u64,
    pub documento_id: u64,
    pub entidad: String,
    pub entidad_id: u64,
    pub creado_en: DateTime<Utc>,
    pub creado_por: Option<u64>,
}

const SELECT_VINCULO: &str =
    "SELECT id, documento_id, entidad, entidad_id, creado_en, creado_por FROM docs_vinculo";

/// Vínculos de un documento, del más antiguo al más reciente.
pub async fn vinculos(
    conexion: &mut MySqlConnection,
    documento_id: u64,
) -> Resultado<Vec<FilaVinculo>> {
    let mut consulta = QueryBuilder::new(SELECT_VINCULO);
    consulta
        .push(" WHERE documento_id = ")
        .push_bind(documento_id)
        .push(" ORDER BY id");
    Ok(consulta
        .build_query_as::<FilaVinculo>()
        .fetch_all(conexion)
        .await?)
}

/// Un vínculo por su identificador.
pub async fn vinculo_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaVinculo>> {
    let mut consulta = QueryBuilder::new(SELECT_VINCULO);
    consulta.push(" WHERE id = ").push_bind(id);
    Ok(consulta
        .build_query_as::<FilaVinculo>()
        .fetch_optional(conexion)
        .await?)
}

/// Vincula un documento con un registro. Devuelve `None` si ya estaba vinculado.
pub async fn crear_vinculo(
    conexion: &mut MySqlConnection,
    documento_id: u64,
    entidad: &str,
    entidad_id: u64,
    usuario: u64,
) -> Resultado<Option<u64>> {
    let r = sqlx::query(
        "INSERT IGNORE INTO docs_vinculo (documento_id, entidad, entidad_id, creado_por) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(documento_id)
    .bind(entidad)
    .bind(entidad_id)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok((r.rows_affected() > 0).then(|| r.last_insert_id()))
}

/// Borra un vínculo.
pub async fn eliminar_vinculo(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM docs_vinculo WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Privilegios por carpeta (RF-149)
// ---------------------------------------------------------------------------------------------

/// Todas las carpetas, en cualquier estado, con su carpeta padre: el árbol de los privilegios.
pub async fn arbol_de_carpetas(
    conexion: &mut MySqlConnection,
) -> Resultado<Vec<(u64, Option<u64>)>> {
    Ok(
        sqlx::query_as("SELECT id, carpeta_padre_id FROM docs_carpeta")
            .fetch_all(conexion)
            .await?,
    )
}

/// Carpeta activa para dibujar rutas: id, nombre, carpeta padre y departamento.
pub type CarpetaConNombre = (u64, String, Option<u64>, Option<u64>);

/// Carpetas activas con su nombre, su padre y su departamento: para escribir la ruta de cada
/// una en el panel de administración (hoja del cliente, bloque 3).
pub async fn carpetas_con_nombre(
    conexion: &mut MySqlConnection,
) -> Resultado<Vec<CarpetaConNombre>> {
    Ok(sqlx::query_as(
        "SELECT id, nombre, carpeta_padre_id, departamento_id FROM docs_carpeta \
         WHERE estado = 'activa'",
    )
    .fetch_all(conexion)
    .await?)
}

/// Asignación de privilegio tal como está guardada.
#[derive(Debug, Clone, sqlx::FromRow)]
pub struct FilaPrivilegio {
    pub id: u64,
    pub carpeta_id: u64,
    pub usuario_id: Option<u64>,
    pub rol_id: Option<u64>,
    pub departamento_id: Option<u64>,
    pub nivel: String,
    pub creado_en: DateTime<Utc>,
}

const SELECT_PRIVILEGIO: &str = "SELECT id, carpeta_id, usuario_id, rol_id, departamento_id, \
     CAST(nivel AS CHAR) AS nivel, creado_en FROM docs_privilegio";

/// Todas las asignaciones de privilegio.
pub async fn privilegios(conexion: &mut MySqlConnection) -> Resultado<Vec<FilaPrivilegio>> {
    Ok(
        sqlx::query_as::<_, FilaPrivilegio>(sqlx::AssertSqlSafe(format!(
            "{SELECT_PRIVILEGIO} ORDER BY carpeta_id, id"
        )))
        .fetch_all(conexion)
        .await?,
    )
}

/// Una asignación por su identificador, bloqueada hasta el final de la transacción.
pub async fn privilegio_por_id(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FilaPrivilegio>> {
    Ok(
        sqlx::query_as::<_, FilaPrivilegio>(sqlx::AssertSqlSafe(format!(
            "{SELECT_PRIVILEGIO} WHERE id = ? FOR UPDATE"
        )))
        .bind(id)
        .fetch_optional(conexion)
        .await?,
    )
}

/// Destinatario de una asignación nueva: un usuario o un rol (con departamento opcional).
#[derive(Debug, Clone, Copy)]
pub struct DestinatarioFila {
    pub usuario_id: Option<u64>,
    pub rol_id: Option<u64>,
    pub departamento_id: Option<u64>,
}

/// Crea o cambia la asignación de ese destinatario en la carpeta. Devuelve su identificador y
/// el nivel que tenía, si ya existía.
pub async fn asignar_privilegio(
    conexion: &mut MySqlConnection,
    carpeta_id: u64,
    destinatario: DestinatarioFila,
    nivel: &str,
    actor: u64,
) -> Resultado<(u64, Option<String>)> {
    let anterior: Option<(u64, String)> = sqlx::query_as(
        "SELECT id, CAST(nivel AS CHAR) FROM docs_privilegio WHERE carpeta_id = ? \
         AND usuario_id <=> ? AND rol_id <=> ? AND departamento_id <=> ? FOR UPDATE",
    )
    .bind(carpeta_id)
    .bind(destinatario.usuario_id)
    .bind(destinatario.rol_id)
    .bind(destinatario.departamento_id)
    .fetch_optional(&mut *conexion)
    .await?;
    if let Some((id, antes)) = anterior {
        sqlx::query(
            "UPDATE docs_privilegio SET nivel = ?, actualizado_en = UTC_TIMESTAMP(3), \
             actualizado_por = ? WHERE id = ?",
        )
        .bind(nivel)
        .bind(actor)
        .bind(id)
        .execute(conexion)
        .await?;
        return Ok((id, Some(antes)));
    }
    let r = sqlx::query(
        "INSERT INTO docs_privilegio (carpeta_id, usuario_id, rol_id, departamento_id, nivel, \
         creado_por) VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(carpeta_id)
    .bind(destinatario.usuario_id)
    .bind(destinatario.rol_id)
    .bind(destinatario.departamento_id)
    .bind(nivel)
    .bind(actor)
    .execute(conexion)
    .await?;
    Ok((r.last_insert_id(), None))
}

/// Borra una asignación.
pub async fn retirar_privilegio(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("DELETE FROM docs_privilegio WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Zonas de documentos de clientes (RF-150)
// ---------------------------------------------------------------------------------------------

/// Carpeta de una zona: la raíz `clientes` (sin cliente) o la `cliente`, `privada` o `publica`
/// de un cliente.
pub async fn carpeta_de_zona(
    conexion: &mut MySqlConnection,
    zona: &str,
    cliente_id: Option<u64>,
    bloquear: bool,
) -> Resultado<Option<FilaCarpeta>> {
    let mut consulta = QueryBuilder::new(SELECT_CARPETA);
    consulta.push(" WHERE zona = ").push_bind(zona);
    match cliente_id {
        Some(c) => consulta.push(" AND cliente_id = ").push_bind(c),
        None => consulta.push(" AND cliente_id IS NULL"),
    };
    consulta.push(" ORDER BY id LIMIT 1");
    if bloquear {
        consulta.push(" FOR UPDATE");
    }
    Ok(consulta
        .build_query_as::<FilaCarpeta>()
        .fetch_optional(conexion)
        .await?)
}

/// Carpeta raíz con ese nombre, si la hay.
pub async fn carpeta_raiz_por_nombre(
    conexion: &mut MySqlConnection,
    nombre: &str,
) -> Resultado<Option<FilaCarpeta>> {
    let mut consulta = QueryBuilder::new(SELECT_CARPETA);
    consulta
        .push(" WHERE carpeta_padre_id IS NULL AND nombre = ")
        .push_bind(nombre)
        .push(" FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaCarpeta>()
        .fetch_optional(conexion)
        .await?)
}

/// Crea una carpeta de una zona y devuelve su identificador.
pub async fn crear_carpeta_de_zona(
    conexion: &mut MySqlConnection,
    nombre: &str,
    padre: Option<u64>,
    zona: &str,
    cliente_id: Option<u64>,
    usuario: u64,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO docs_carpeta (nombre, carpeta_padre_id, zona, cliente_id, creado_por) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(nombre)
    .bind(padre)
    .bind(zona)
    .bind(cliente_id)
    .bind(usuario)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Marca una carpeta que ya existía como raíz de las zonas de clientes.
pub async fn marcar_raiz_de_zonas(conexion: &mut MySqlConnection, id: u64) -> Resultado<()> {
    sqlx::query("UPDATE docs_carpeta SET zona = 'clientes' WHERE id = ?")
        .bind(id)
        .execute(conexion)
        .await?;
    Ok(())
}

/// Documentos activos que subió el usuario a alguna de esas carpetas, del más reciente al más
/// antiguo.
pub async fn documentos_subidos_por(
    conexion: &mut MySqlConnection,
    carpetas: &[u64],
    usuario: u64,
) -> Resultado<Vec<FilaDocumento>> {
    if carpetas.is_empty() {
        return Ok(Vec::new());
    }
    let mut consulta = QueryBuilder::new(SELECT_DOCUMENTO);
    consulta
        .push(" WHERE d.estado = 'activo' AND d.creado_por = ")
        .push_bind(usuario)
        .push(" AND d.carpeta_id IN (");
    let mut separados = consulta.separated(", ");
    for id in carpetas {
        separados.push_bind(*id);
    }
    consulta.push(") ORDER BY d.creado_en DESC, d.id DESC");
    Ok(consulta
        .build_query_as::<FilaDocumento>()
        .fetch_all(conexion)
        .await?)
}

/// Documentos activos de una carpeta, del más reciente al más antiguo (la de facturas de una
/// zona de cliente, RF-150).
pub async fn documentos_activos_de_carpeta(
    conexion: &mut MySqlConnection,
    carpeta: u64,
) -> Resultado<Vec<FilaDocumento>> {
    let mut consulta = QueryBuilder::new(SELECT_DOCUMENTO);
    consulta
        .push(" WHERE d.estado = 'activo' AND d.carpeta_id = ")
        .push_bind(carpeta)
        .push(" ORDER BY d.creado_en DESC, d.id DESC");
    Ok(consulta
        .build_query_as::<FilaDocumento>()
        .fetch_all(conexion)
        .await?)
}

// ---------------------------------------------------------------------------------------------
// Archivo documental de otros módulos (facturas, albaranes…)
// ---------------------------------------------------------------------------------------------

/// Subcarpeta activa o no con ese nombre dentro de `padre`, si la hay (bloqueada).
pub async fn subcarpeta_por_nombre(
    conexion: &mut MySqlConnection,
    padre: u64,
    nombre: &str,
) -> Resultado<Option<FilaCarpeta>> {
    let mut consulta = QueryBuilder::new(SELECT_CARPETA);
    consulta
        .push(" WHERE carpeta_padre_id = ")
        .push_bind(padre)
        .push(" AND nombre = ")
        .push_bind(nombre)
        .push(" FOR UPDATE");
    Ok(consulta
        .build_query_as::<FilaCarpeta>()
        .fetch_optional(conexion)
        .await?)
}

/// Crea una carpeta sin usuario (la crea el servidor) y devuelve su identificador.
pub async fn crear_carpeta_del_sistema(
    conexion: &mut MySqlConnection,
    nombre: &str,
    padre: Option<u64>,
    departamento_id: Option<u64>,
) -> Resultado<u64> {
    let r = sqlx::query(
        "INSERT INTO docs_carpeta (nombre, carpeta_padre_id, departamento_id) VALUES (?, ?, ?)",
    )
    .bind(nombre)
    .bind(padre)
    .bind(departamento_id)
    .execute(conexion)
    .await?;
    Ok(r.last_insert_id())
}

/// Asignación de privilegio que da el servidor (sin usuario) en una carpeta recién creada.
pub async fn asignar_privilegio_del_sistema(
    conexion: &mut MySqlConnection,
    carpeta_id: u64,
    destinatario: DestinatarioFila,
    nivel: &str,
) -> Resultado<()> {
    sqlx::query(
        "INSERT IGNORE INTO docs_privilegio (carpeta_id, usuario_id, rol_id, departamento_id, \
         nivel) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(carpeta_id)
    .bind(destinatario.usuario_id)
    .bind(destinatario.rol_id)
    .bind(destinatario.departamento_id)
    .bind(nivel)
    .execute(conexion)
    .await?;
    Ok(())
}
