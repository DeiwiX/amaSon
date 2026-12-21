//! Lo que los demás módulos usan de la gestión documental sin leer sus tablas (ADR-0004).
//!
//! Sirve para los ficheros que pertenecen a otro módulo, como los adjuntos del correo: se
//! guardan como documentos sin carpeta, con sus versiones y su huella (RNF-08), pero no
//! aparecen en las rutas de gestión documental. Estas funciones **no comprueban permisos de
//! `docs`**: quién puede ver o descargar el fichero lo decide el módulo que lo usa (por ejemplo,
//! quien ve un mensaje ve sus adjuntos). Trabajan dentro de la transacción del llamante.

use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::almacen::Almacen;
use crate::documentos::{ENTIDAD, leer_comprobando};
use crate::dominio;
use crate::repositorio::{self as repo, DatosDocumento, DatosVersion};

/// Fichero que otro módulo guarda en la gestión documental.
#[derive(Debug, Clone)]
pub struct FicheroAjeno<'a> {
    /// Código del módulo que lo guarda (`correo`…); queda en sus propiedades y en la auditoría.
    pub modulo: &'a str,
    /// Nombre del fichero, con su extensión.
    pub nombre: &'a str,
    /// Tipo de contenido; sin él, `application/octet-stream`.
    pub tipo_mime: Option<&'a str>,
    pub contenido: &'a [u8],
    /// Usuario que lo sube; `None` si llega de fuera sin titular, como un adjunto del correo
    /// recibido en un buzón de departamento.
    pub subido_por: Option<u64>,
    /// Departamento al que pertenece, si lo hay.
    pub departamento_id: Option<u64>,
}

/// Datos de un documento, sin su contenido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FichaDocumento {
    pub id: u64,
    pub nombre: String,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
    pub version_actual: u32,
    pub hash_sha256: String,
}

/// Guarda un fichero de otro módulo como documento con su versión 1 y devuelve su
/// identificador.
///
/// El fichero se escribe en el almacén antes de que el llamante confirme su transacción: si la
/// deshace queda un fichero huérfano en el almacén, nunca una ficha sin fichero (RNF-08).
pub async fn guardar_documento(
    conexion: &mut MySqlConnection,
    almacen: &Almacen,
    fichero: &FicheroAjeno<'_>,
) -> Resultado<u64> {
    // Lo que llega de otros módulos no se rechaza por llamarse como un dispositivo de Windows:
    // se renombra (QA-54).
    let nombre = dominio::nombre_documento(&dominio::nombre_sin_reservar(fichero.nombre.trim()))?;
    let tipo_mime = dominio::tipo_mime(fichero.tipo_mime)?;
    if fichero.contenido.is_empty() {
        return Err(ErrorNucleo::validacion(
            "contenido",
            "el fichero está vacío",
        ));
    }
    let propiedades = json!({ "modulo": fichero.modulo }).to_string();
    let id = repo::crear_documento(
        conexion,
        &DatosDocumento {
            nombre: &nombre,
            carpeta_id: None,
            departamento_id: fichero.departamento_id,
            tipo_mime: &tipo_mime,
            sensible: false,
            propiedades: Some(&propiedades),
        },
        fichero.subido_por,
    )
    .await?;
    let huella = dominio::huella(fichero.contenido);
    let tamano = fichero.contenido.len() as u64;
    let clave = dominio::clave_objeto(id, 1, &huella);
    almacen.guardar(&clave, fichero.contenido.to_vec()).await?;
    let resto = async {
        repo::crear_version(
            conexion,
            &DatosVersion {
                documento_id: id,
                numero: 1,
                clave_objeto: &clave,
                hash_sha256: &huella,
                tamano_bytes: tamano,
                comentario: None,
            },
            fichero.subido_por,
        )
        .await?;
        auditoria::registrar(
            conexion,
            &Apunte {
                usuario_id: fichero.subido_por,
                ..Apunte::new(crate::CODIGO, Accion::Alta, ENTIDAD)
            }
            .con_entidad_id(id)
            .con_departamento(fichero.departamento_id)
            .con_despues(json!({
                "nombre": nombre,
                "modulo": fichero.modulo,
                "tipo_mime": tipo_mime,
                "tamano_bytes": tamano,
                "hash_sha256": huella,
            })),
        )
        .await
    };
    if let Err(e) = resto.await {
        let _ = almacen.borrar(&clave).await;
        return Err(e);
    }
    Ok(id)
}

/// Datos de un documento y de su versión actual, sin su contenido.
pub async fn ficha_documento(
    conexion: &mut MySqlConnection,
    id: u64,
) -> Resultado<Option<FichaDocumento>> {
    let Some(doc) = repo::documento_por_id(conexion, id, false).await? else {
        return Ok(None);
    };
    let Some(v) = repo::version(conexion, id, doc.version_actual).await? else {
        return Ok(None);
    };
    Ok(Some(FichaDocumento {
        id,
        nombre: doc.nombre,
        tipo_mime: doc.tipo_mime,
        tamano_bytes: v.tamano_bytes,
        version_actual: v.numero,
        hash_sha256: v.hash_sha256,
    }))
}

/// Datos y contenido de la versión actual de un documento. Comprueba la huella del fichero.
pub async fn contenido_documento(
    conexion: &mut MySqlConnection,
    almacen: &Almacen,
    id: u64,
) -> Resultado<(FichaDocumento, Vec<u8>)> {
    let doc = repo::documento_por_id(conexion, id, false)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("documento".into()))?;
    let v = repo::version(conexion, id, doc.version_actual)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("documento".into()))?;
    let contenido = leer_comprobando(almacen, &v).await?;
    Ok((
        FichaDocumento {
            id,
            nombre: doc.nombre,
            tipo_mime: doc.tipo_mime,
            tamano_bytes: v.tamano_bytes,
            version_actual: v.numero,
            hash_sha256: v.hash_sha256,
        },
        contenido,
    ))
}
