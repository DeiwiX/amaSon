//! Documentos: subir, consultar, descargar, versionar, buscar, vincular y eliminar
//! (RF-02, RF-102, RF-103, RF-106, RF-16; PI-91, PI-92, PI-93, PI-94, PI-96, RN-18, RN-24).
//!
//! - Todo documento de la gestión documental vive en una carpeta y es del departamento de esa
//!   carpeta (P-16). Los documentos sin carpeta los crean otros módulos por
//!   [`crate::interfaz`] (adjuntos del correo…) y no aparecen aquí.
//! - Cada subida guarda una versión nueva; las anteriores se conservan mientras exista el
//!   documento (PI-92, RNF-08). Al descargar se comprueba la huella del fichero.
//! - Eliminar es enviar a la papelera, de la que se restaura durante el plazo del parámetro
//!   `docs.papelera_dias` (7 días, PI-93). Nada se borra solo (RN-18): el borrado definitivo lo
//!   hace a mano quien tiene `docs.documentos_eliminar` (P-08), documento a documento o
//!   vaciando la papelera.
//! - Se auditan los cambios y también las consultas y descargas de cada documento (PI-94).

use chrono::{DateTime, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};

use crate::carpetas::{self, Carpeta};
use crate::dominio::{self, Estado};
use crate::privilegios::Nivel;
use crate::repositorio::{
    self as repo, DatosDocumento, DatosVersion, FilaDocumento, FilaVersion, FilaVinculo,
    FiltroDocumentos,
};
use crate::servicio::{
    Pagina, Permisos, ServicioDocs, borrar_ficheros, denegar, dias_de_papelera, validar_paginacion,
};
use crate::{CODIGO, permiso};

pub(crate) const ENTIDAD: &str = "docs_documento";
const ENTIDAD_VINCULO: &str = "docs_vinculo";

/// Documento tal como se muestra en los listados.
#[derive(Debug, Clone)]
pub struct ResumenDocumento {
    pub id: u64,
    pub nombre: String,
    pub carpeta_id: Option<u64>,
    /// Código del departamento propietario.
    pub departamento: Option<String>,
    pub tipo_mime: String,
    pub sensible: bool,
    /// Propiedades libres (PI-91): objeto JSON, o `None`.
    pub propiedades: Option<Value>,
    pub version_actual: u32,
    /// Tamaño de la versión actual.
    pub tamano_bytes: u64,
    /// `activo` o `papelera`.
    pub estado: String,
    pub en_papelera_desde: Option<DateTime<Utc>>,
    /// Hasta cuándo se puede restaurar, si está en la papelera (PI-93).
    pub recuperable_hasta: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
    pub creado_por: Option<u64>,
    /// Propietario: renombra, mueve y borra el documento, además de quien gestiona la carpeta y
    /// la administración (hoja del cliente, bloque 3). Al principio, quien lo creó.
    pub propietario_id: Option<u64>,
    /// Nombre visible del propietario.
    pub propietario_nombre: Option<String>,
    /// Login del propietario (lo enseña el SFTP en `ls -l`).
    pub propietario_login: Option<String>,
    pub actualizado_en: Option<DateTime<Utc>>,
    /// Nivel de privilegio de quien consulta en la carpeta del documento (RF-149).
    pub nivel: Nivel,
    /// Si quien consulta puede renombrar, mover y mandar a la papelera este documento.
    pub puede_tocar: bool,
}

/// Versión de un documento.
#[derive(Debug, Clone)]
pub struct Version {
    pub numero: u32,
    pub tamano_bytes: u64,
    pub hash_sha256: String,
    pub subido_por: Option<u64>,
    pub comentario: Option<String>,
    pub creado_en: DateTime<Utc>,
}

/// Vínculo de un documento con un registro de negocio (RF-102).
#[derive(Debug, Clone)]
pub struct Vinculo {
    pub id: u64,
    pub entidad: String,
    pub entidad_id: u64,
    pub creado_en: DateTime<Utc>,
    pub creado_por: Option<u64>,
}

/// Ficha completa de un documento.
#[derive(Debug, Clone)]
pub struct Documento {
    pub resumen: ResumenDocumento,
    /// De la más reciente a la más antigua.
    pub versiones: Vec<Version>,
    pub vinculos: Vec<Vinculo>,
}

/// Contenido de una versión, listo para descargar.
#[derive(Debug, Clone)]
pub struct Descarga {
    pub nombre: String,
    pub tipo_mime: String,
    pub numero: u32,
    pub hash_sha256: String,
    pub contenido: Vec<u8>,
}

/// Datos de un documento nuevo; el contenido va aparte.
#[derive(Debug, Clone)]
pub struct NuevoDocumento<'a> {
    pub nombre: &'a str,
    pub carpeta_id: u64,
    /// Tipo de contenido; sin él, `application/octet-stream`.
    pub tipo_mime: Option<&'a str>,
    pub sensible: bool,
    pub propiedades: Option<&'a Value>,
    /// Nota de la versión 1.
    pub comentario: Option<&'a str>,
}

/// Versión nueva de un documento; el contenido va aparte.
#[derive(Debug, Clone, Default)]
pub struct NuevaVersion<'a> {
    /// Tipo de contenido; sin él, el que ya tenía el documento.
    pub tipo_mime: Option<&'a str>,
    pub comentario: Option<&'a str>,
}

/// Cambios en la ficha de un documento. Lo que va a `None` no se toca.
#[derive(Debug, Clone, Default)]
pub struct CambiosDocumento<'a> {
    pub nombre: Option<&'a str>,
    /// Mover a otra carpeta; si es de otro departamento, el documento pasa a ser de él.
    pub carpeta_id: Option<u64>,
    /// Sustituye todas las propiedades; `null` o `{}` las quita.
    pub propiedades: Option<&'a Value>,
    pub sensible: Option<bool>,
    /// Nuevo propietario (solo quien gestiona la carpeta o la administración).
    pub propietario_id: Option<u64>,
}

/// Filtros y página de la búsqueda de documentos (RF-103).
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub carpeta_id: Option<u64>,
    /// Por defecto, los activos.
    pub estado: Option<Estado>,
    /// Código de un departamento.
    pub departamento: Option<&'a str>,
    /// Texto contenido en el nombre.
    pub buscar: Option<&'a str>,
    /// Tipo de contenido que empieza así (`application/pdf`, `image/`…).
    pub tipo_mime: Option<&'a str>,
    /// Vinculados a este registro de negocio: tabla e identificador.
    pub vinculo: Option<(&'a str, u64)>,
    /// Con esta propiedad y, si se da, este valor.
    pub propiedad: Option<(&'a str, Option<&'a str>)>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListado<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            carpeta_id: None,
            estado: None,
            departamento: None,
            buscar: None,
            tipo_mime: None,
            vinculo: None,
            propiedad: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Contenido de la papelera que el actor puede ver.
#[derive(Debug, Clone)]
pub struct Papelera {
    pub carpetas: Vec<Carpeta>,
    pub documentos: Vec<ResumenDocumento>,
    /// Días que se conserva lo que entra en la papelera.
    pub dias: i64,
}

/// Lo que se ha eliminado al vaciar la papelera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vaciado {
    pub documentos: u64,
    pub carpetas: u64,
}

pub(crate) fn resumen(
    p: &Permisos,
    actor: &Sujeto,
    f: FilaDocumento,
    dias: i64,
) -> ResumenDocumento {
    ResumenDocumento {
        nivel: f.carpeta_id.map_or(Nivel::Oculto, |c| p.nivel(actor, c)),
        puede_tocar: puede_tocar_ajeno(p, actor, f.carpeta_id, f.propietario_id),
        propietario_id: f.propietario_id,
        propietario_nombre: None,
        propietario_login: None,
        id: f.id,
        departamento: p.codigo(f.departamento_id).map(str::to_string),
        propiedades: f
            .propiedades
            .as_deref()
            .and_then(|t| serde_json::from_str(t).ok()),
        recuperable_hasta: f.en_papelera_desde.map(|d| dominio::fin_del_plazo(d, dias)),
        nombre: f.nombre,
        carpeta_id: f.carpeta_id,
        tipo_mime: f.tipo_mime,
        sensible: f.sensible,
        version_actual: f.version_actual,
        tamano_bytes: f.tamano_bytes.unwrap_or(0),
        estado: f.estado,
        en_papelera_desde: f.en_papelera_desde,
        creado_en: f.creado_en,
        creado_por: f.creado_por,
        actualizado_en: f.actualizado_en,
    }
}

fn version(v: FilaVersion) -> Version {
    Version {
        numero: v.numero,
        tamano_bytes: v.tamano_bytes,
        hash_sha256: v.hash_sha256,
        subido_por: v.subido_por,
        comentario: v.comentario,
        creado_en: v.creado_en,
    }
}

fn vinculo(v: FilaVinculo) -> Vinculo {
    Vinculo {
        id: v.id,
        entidad: v.entidad,
        entidad_id: v.entidad_id,
        creado_en: v.creado_en,
        creado_por: v.creado_por,
    }
}

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("documento".into())
}

/// Un documento de la gestión documental: los que no tienen carpeta son de otros módulos y aquí
/// no existen.
async fn documento_propio(
    conexion: &mut sqlx::MySqlConnection,
    p: &Permisos,
    actor: &Sujeto,
    id: u64,
    bloquear: bool,
) -> Resultado<FilaDocumento> {
    repo::documento_por_id(conexion, id, bloquear)
        .await?
        .filter(|d| {
            d.carpeta_id
                .is_some_and(|c| p.nivel(actor, c) >= Nivel::Leer)
        })
        .ok_or_else(no_encontrado)
}

/// Indica si el actor puede renombrar, mover o mandar a la papelera un documento: el
/// propietario, quien gestiona la carpeta y la administración. Con «escribir» se crean carpetas y
/// se suben documentos, pero lo ajeno no se toca (hoja del cliente, 21 dic 2026; RF-149, RNF-05).
/// Vale igual por SFTP, que llama a estos mismos casos de uso.
pub(crate) fn puede_tocar_ajeno(
    p: &Permisos,
    actor: &Sujeto,
    carpeta_id: Option<u64>,
    propietario: Option<u64>,
) -> bool {
    propietario == Some(actor.usuario_id)
        || crate::privilegios::es_administracion(actor)
        || carpeta_id.is_some_and(|c| p.nivel(actor, c) >= Nivel::Gestionar)
}

/// Pone el nombre y el login del propietario a cada documento.
pub(crate) async fn poner_propietarios(
    conexion: &mut sqlx::MySqlConnection,
    documentos: &mut [ResumenDocumento],
) -> Resultado<()> {
    let ids: Vec<u64> = documentos.iter().filter_map(|d| d.propietario_id).collect();
    if ids.is_empty() {
        return Ok(());
    }
    let nombres = ident::interfaz::nombres_de_usuarios(conexion, &ids).await?;
    for d in documentos {
        if let Some(t) = d.propietario_id.and_then(|id| nombres.get(&id)) {
            d.propietario_nombre = Some(t.nombre.clone());
            d.propietario_login = Some(t.correo.clone());
        }
    }
    Ok(())
}

fn propiedades_en_texto(valor: Option<&Value>) -> Resultado<Option<String>> {
    match valor {
        None => Ok(None),
        Some(v) => Ok(dominio::propiedades(v)?.map(|p| p.to_string())),
    }
}

pub(crate) fn contenido_no_vacio(contenido: &[u8]) -> Resultado<()> {
    if contenido.is_empty() {
        Err(ErrorNucleo::validacion(
            "contenido",
            "el fichero está vacío",
        ))
    } else {
        Ok(())
    }
}

/// Guarda el fichero en el almacén y, si algo falla después antes de confirmar, lo borra.
pub(crate) async fn con_fichero<T>(
    servicio: &ServicioDocs,
    clave: &str,
    contenido: Vec<u8>,
    resto: impl std::future::Future<Output = Resultado<T>>,
) -> Resultado<T> {
    servicio.almacen.guardar(clave, contenido).await?;
    match resto.await {
        Ok(v) => Ok(v),
        Err(e) => {
            borrar_ficheros(&servicio.almacen, &[clave.to_string()]).await;
            Err(e)
        }
    }
}

impl ServicioDocs {
    /// Busca documentos por carpeta, nombre, tipo, propiedades y vínculos (RF-103; permiso
    /// `docs.documentos_ver`). Solo devuelve los de departamentos que el actor puede consultar,
    /// y los sensibles solo a quien puede verlos.
    pub async fn listar_documentos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<ResumenDocumento>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_DOCUMENTOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = filtro.buscar.map(str::trim).filter(|t| !t.is_empty());
        if buscar.is_some_and(|t| t.chars().count() > 100) {
            return Err(ErrorNucleo::validacion(
                "buscar",
                "admite hasta 100 caracteres",
            ));
        }
        let tipo_mime = filtro
            .tipo_mime
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_ascii_lowercase);
        if tipo_mime.as_ref().is_some_and(|t| t.len() > 127) {
            return Err(ErrorNucleo::validacion(
                "tipo_mime",
                "admite hasta 127 caracteres",
            ));
        }
        let vinculo = match filtro.vinculo {
            Some((entidad, id)) => Some((dominio::entidad(entidad)?, id)),
            None => None,
        };
        let propiedad = match filtro.propiedad {
            Some((clave, valor)) => {
                Some((format!("$.\"{}\"", dominio::clave_propiedad(clave)?), valor))
            }
            None => None,
        };
        let mut conexion = self.pool.acquire().await?;
        let p = Permisos::leer(&mut conexion).await?;
        p.exigir_uso(actor)?;
        let visibles = p.visibles(actor);
        let departamentos = match filtro.departamento {
            Some(codigo) => Some(vec![
                p.de_alta(codigo)
                    .ok_or_else(|| {
                        ErrorNucleo::validacion("departamento", "el departamento no existe")
                    })?
                    .id,
            ]),
            None => None,
        };
        if let Some(carpeta_id) = filtro.carpeta_id {
            repo::carpeta_por_id(&mut conexion, carpeta_id, false)
                .await?
                .filter(|c| p.nivel(actor, c.id) >= Nivel::Leer)
                .ok_or_else(|| ErrorNucleo::NoEncontrado("carpeta".into()))?;
        }
        let sensibles = p.sensibles_de(actor);
        let estado = match filtro.estado.unwrap_or(Estado::Activo) {
            Estado::Activo => "activo",
            Estado::Papelera => "papelera",
        };
        let (filas, total) = repo::listar_documentos(
            &mut conexion,
            &FiltroDocumentos {
                orden,
                carpeta: filtro.carpeta_id,
                estado,
                carpetas: visibles.as_deref(),
                departamentos: departamentos.as_deref(),
                sensibles_de: sensibles.as_deref(),
                buscar,
                tipo_mime: tipo_mime.as_deref(),
                vinculo: vinculo.as_ref().map(|(e, i)| (e.as_str(), *i)),
                propiedad: propiedad.as_ref().map(|(r, v)| (r.as_str(), *v)),
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let dias = dias_de_papelera(&mut conexion).await?;
        let mut datos: Vec<ResumenDocumento> = filas
            .into_iter()
            .map(|f| resumen(&p, actor, f, dias))
            .collect();
        poner_propietarios(&mut conexion, &mut datos).await?;
        Ok(Pagina {
            datos,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Ficha de un documento con sus versiones y vínculos (permiso `docs.documentos_ver`). La
    /// consulta queda en la auditoría (PI-94).
    pub async fn consultar_documento(&self, actor: &Sujeto, id: u64) -> Resultado<Documento> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let fila = documento_propio(&mut tx, &p, actor, id, false).await?;
        if !p.permite(
            actor,
            fila.carpeta_id,
            permiso::DOCUMENTOS_VER,
            fila.departamento_id,
            fila.sensible,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Consulta,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "consultar" }),
                permiso::DOCUMENTOS_VER,
            )
            .await);
        }
        let versiones = repo::versiones(&mut tx, id).await?;
        let vinculos = repo::vinculos(&mut tx, id).await?;
        let dias = dias_de_papelera(&mut tx).await?;
        let ficha_departamento = fila.departamento_id;
        let mut ficha = [resumen(&p, actor, fila, dias)];
        poner_propietarios(&mut tx, &mut ficha).await?;
        let [ficha] = ficha;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Consulta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(ficha_departamento),
        )
        .await?;
        tx.commit().await?;
        Ok(Documento {
            resumen: ficha,
            versiones: versiones.into_iter().map(version).collect(),
            vinculos: vinculos.into_iter().map(vinculo).collect(),
        })
    }

    /// Descarga la versión actual de un documento, o la indicada (permiso
    /// `docs.documentos_ver`). Comprueba la huella del fichero (RNF-08) y deja la descarga en la
    /// auditoría (PI-94).
    pub async fn descargar_documento(
        &self,
        actor: &Sujeto,
        id: u64,
        numero: Option<u32>,
    ) -> Resultado<Descarga> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let fila = documento_propio(&mut tx, &p, actor, id, false).await?;
        if !p.permite(
            actor,
            fila.carpeta_id,
            permiso::DOCUMENTOS_VER,
            fila.departamento_id,
            fila.sensible,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Descarga,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "descargar", "version": numero }),
                permiso::DOCUMENTOS_VER,
            )
            .await);
        }
        let numero = numero.unwrap_or(fila.version_actual);
        let v = repo::version(&mut tx, id, numero)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("versión".into()))?;
        let contenido = leer_comprobando(&self.almacen, &v).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Descarga, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(fila.departamento_id)
                .con_despues(json!({ "version": numero })),
        )
        .await?;
        tx.commit().await?;
        Ok(Descarga {
            nombre: fila.nombre,
            tipo_mime: fila.tipo_mime,
            numero,
            hash_sha256: v.hash_sha256,
            contenido,
        })
    }

    /// Sube un documento nuevo a una carpeta (permiso `docs.documentos_crear` sobre su
    /// departamento). Devuelve su identificador.
    pub async fn subir_documento(
        &self,
        actor: &Sujeto,
        nuevo: &NuevoDocumento<'_>,
        contenido: Vec<u8>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let carpeta = repo::carpeta_por_id(&mut tx, nuevo.carpeta_id, true)
            .await?
            .filter(|c| p.nivel(actor, c.id) >= Nivel::Leer)
            .ok_or_else(|| ErrorNucleo::validacion("carpeta_id", "la carpeta no existe"))?;
        if !p.permite(
            actor,
            Some(carpeta.id),
            permiso::DOCUMENTOS_CREAR,
            carpeta.departamento_id,
            nuevo.sensible,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "nombre": nuevo.nombre, "carpeta_id": nuevo.carpeta_id }),
                permiso::DOCUMENTOS_CREAR,
            )
            .await);
        }
        let nombre = dominio::nombre_documento(nuevo.nombre)?;
        let tipo_mime = dominio::tipo_mime(nuevo.tipo_mime)?;
        let propiedades = propiedades_en_texto(nuevo.propiedades)?;
        let comentario = dominio::comentario(nuevo.comentario)?;
        contenido_no_vacio(&contenido)?;
        if carpeta.estado != "activa" {
            return Err(ErrorNucleo::Conflicto(
                "la carpeta está en la papelera".into(),
            ));
        }
        if repo::nombre_de_documento_ocupado(&mut tx, carpeta.id, &nombre, None).await? {
            return Err(ErrorNucleo::Conflicto(
                "ya hay un documento con ese nombre en la carpeta: sube una versión nueva o cambia el nombre"
                    .into(),
            ));
        }
        let datos = DatosDocumento {
            nombre: &nombre,
            carpeta_id: Some(carpeta.id),
            departamento_id: carpeta.departamento_id,
            tipo_mime: &tipo_mime,
            sensible: nuevo.sensible,
            propiedades: propiedades.as_deref(),
        };
        let id = repo::crear_documento(&mut tx, &datos, Some(actor.usuario_id)).await?;
        let huella = dominio::huella(&contenido);
        let tamano = contenido.len() as u64;
        let clave = dominio::clave_objeto(id, 1, &huella);
        con_fichero(self, &clave, contenido, async {
            repo::crear_version(
                &mut tx,
                &DatosVersion {
                    documento_id: id,
                    numero: 1,
                    clave_objeto: &clave,
                    hash_sha256: &huella,
                    tamano_bytes: tamano,
                    comentario: comentario.as_deref(),
                },
                Some(actor.usuario_id),
            )
            .await?;
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                    .con_usuario(actor.usuario_id)
                    .con_entidad_id(id)
                    .con_departamento(carpeta.departamento_id)
                    .con_despues(json!({
                        "nombre": nombre,
                        "carpeta_id": carpeta.id,
                        "tipo_mime": tipo_mime,
                        "sensible": nuevo.sensible,
                        "propiedades": propiedades.as_deref().and_then(|t| serde_json::from_str::<Value>(t).ok()),
                        "version": 1,
                        "tamano_bytes": tamano,
                        "hash_sha256": huella,
                    })),
            )
            .await?;
            tx.commit().await?;
            Ok(id)
        })
        .await
    }

    /// Sube una versión nueva de un documento (permiso `docs.documentos_modificar`; PI-92).
    /// Devuelve su número. Las versiones anteriores se conservan.
    pub async fn subir_version(
        &self,
        actor: &Sujeto,
        id: u64,
        nueva: &NuevaVersion<'_>,
        contenido: Vec<u8>,
    ) -> Resultado<u32> {
        let mut tx = self.pool.begin().await?;
        // Primero el bloqueo, antes de leer nada: la segunda de dos subidas a la vez espera a la
        // primera y guarda la versión siguiente (RNF-08).
        repo::bloquear_documento(&mut tx, id).await?;
        let p = Permisos::leer(&mut tx).await?;
        let actual = documento_propio(&mut tx, &p, actor, id, true).await?;
        if !p.permite(
            actor,
            actual.carpeta_id,
            permiso::DOCUMENTOS_MODIFICAR,
            actual.departamento_id,
            actual.sensible,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "version" }),
                permiso::DOCUMENTOS_MODIFICAR,
            )
            .await);
        }
        let tipo_mime = match nueva.tipo_mime.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => dominio::tipo_mime(Some(t))?,
            None => actual.tipo_mime.clone(),
        };
        let comentario = dominio::comentario(nueva.comentario)?;
        contenido_no_vacio(&contenido)?;
        if actual.estado != "activo" {
            return Err(ErrorNucleo::Conflicto(
                "el documento está en la papelera: restáuralo antes".into(),
            ));
        }
        let numero = actual.version_actual + 1;
        let huella = dominio::huella(&contenido);
        let tamano = contenido.len() as u64;
        let clave = dominio::clave_objeto(id, numero, &huella);
        con_fichero(self, &clave, contenido, async {
            repo::crear_version(
                &mut tx,
                &DatosVersion {
                    documento_id: id,
                    numero,
                    clave_objeto: &clave,
                    hash_sha256: &huella,
                    tamano_bytes: tamano,
                    comentario: comentario.as_deref(),
                },
                Some(actor.usuario_id),
            )
            .await?;
            repo::fijar_version_actual(&mut tx, id, numero, &tipo_mime, actor.usuario_id).await?;
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                    .con_usuario(actor.usuario_id)
                    .con_entidad_id(id)
                    .con_departamento(actual.departamento_id)
                    .con_antes(
                        json!({ "version": actual.version_actual, "tipo_mime": actual.tipo_mime }),
                    )
                    .con_despues(json!({
                        "version": numero,
                        "tipo_mime": tipo_mime,
                        "tamano_bytes": tamano,
                        "hash_sha256": huella,
                        "comentario": comentario,
                    })),
            )
            .await?;
            tx.commit().await?;
            Ok(numero)
        })
        .await
    }

    /// Cambia el nombre, la carpeta, las propiedades o la marca de sensible de un documento
    /// (permiso `docs.documentos_modificar`). Llevarlo a una carpeta de otro departamento exige
    /// además `docs.documentos_crear` en el de destino, y el documento pasa a ser de él (P-16).
    pub async fn modificar_documento(
        &self,
        actor: &Sujeto,
        id: u64,
        cambios: &CambiosDocumento<'_>,
    ) -> Resultado<()> {
        if cambios.nombre.is_none()
            && cambios.carpeta_id.is_none()
            && cambios.propiedades.is_none()
            && cambios.sensible.is_none()
            && cambios.propietario_id.is_none()
        {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica al menos un dato que cambiar",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let actual = documento_propio(&mut tx, &p, actor, id, true).await?;
        let sensible = cambios.sensible.unwrap_or(actual.sensible);
        if !p.permite(
            actor,
            actual.carpeta_id,
            permiso::DOCUMENTOS_MODIFICAR,
            actual.departamento_id,
            actual.sensible || sensible,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "modificar" }),
                permiso::DOCUMENTOS_MODIFICAR,
            )
            .await);
        }
        let nombre = match cambios.nombre {
            Some(n) => dominio::nombre_documento(n)?,
            None => actual.nombre.clone(),
        };
        let propiedades = match cambios.propiedades {
            Some(v) => propiedades_en_texto(Some(v))?,
            None => actual.propiedades.clone(),
        };
        if actual.estado != "activo" {
            return Err(ErrorNucleo::Conflicto(
                "el documento está en la papelera: restáuralo antes".into(),
            ));
        }
        // Renombrar o mover un documento ajeno: propietario, quien gestiona la carpeta o la
        // administración (hoja del cliente, bloque 3). Vale igual por SFTP.
        let mueve = cambios
            .carpeta_id
            .is_some_and(|c| Some(c) != actual.carpeta_id);
        if (nombre != actual.nombre || mueve)
            && !puede_tocar_ajeno(&p, actor, actual.carpeta_id, actual.propietario_id)
        {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({
                    "cambio": if mueve { "mover" } else { "renombrar" },
                    "motivo": "documento de otra persona",
                }),
                Nivel::Gestionar.como_permiso(),
            )
            .await);
        }
        // Cambiar el propietario: solo quien gestiona la carpeta o la administración, y a una
        // cuenta activa.
        let propietario = match cambios.propietario_id {
            Some(nuevo) if Some(nuevo) != actual.propietario_id => {
                let gestiona = crate::privilegios::es_administracion(actor)
                    || actual
                        .carpeta_id
                        .is_some_and(|c| p.nivel(actor, c) >= Nivel::Gestionar);
                if !gestiona {
                    return Err(denegar(
                        tx,
                        actor,
                        Accion::Modificacion,
                        ENTIDAD,
                        Some(id),
                        json!({ "cambio": "propietario", "propietario_id": nuevo }),
                        Nivel::Gestionar.como_permiso(),
                    )
                    .await);
                }
                if !ident::interfaz::usuario_activo(&mut tx, nuevo).await? {
                    return Err(ErrorNucleo::validacion(
                        "propietario_id",
                        "la cuenta no existe o no está activa",
                    ));
                }
                Some(nuevo)
            }
            _ => None,
        };
        let (carpeta_id, departamento_id) = match cambios.carpeta_id {
            Some(destino_id) if Some(destino_id) != actual.carpeta_id => {
                let destino = repo::carpeta_por_id(&mut tx, destino_id, true)
                    .await?
                    .filter(|c| p.nivel(actor, c.id) >= Nivel::Leer)
                    .ok_or_else(|| ErrorNucleo::validacion("carpeta_id", "la carpeta no existe"))?;
                if !p.permite(
                    actor,
                    Some(destino.id),
                    permiso::DOCUMENTOS_CREAR,
                    destino.departamento_id,
                    sensible,
                ) {
                    return Err(denegar(
                        tx,
                        actor,
                        Accion::Modificacion,
                        ENTIDAD,
                        Some(id),
                        json!({ "cambio": "mover", "carpeta_id": destino_id }),
                        permiso::DOCUMENTOS_CREAR,
                    )
                    .await);
                }
                if destino.estado != "activa" {
                    return Err(ErrorNucleo::Conflicto(
                        "la carpeta de destino está en la papelera".into(),
                    ));
                }
                (Some(destino.id), destino.departamento_id)
            }
            _ => (actual.carpeta_id, actual.departamento_id),
        };
        if (nombre != actual.nombre || carpeta_id != actual.carpeta_id)
            && let Some(c) = carpeta_id
            && repo::nombre_de_documento_ocupado(&mut tx, c, &nombre, Some(id)).await?
        {
            return Err(ErrorNucleo::Conflicto(
                "ya hay un documento con ese nombre en la carpeta".into(),
            ));
        }
        repo::modificar_documento(
            &mut tx,
            id,
            &DatosDocumento {
                nombre: &nombre,
                carpeta_id,
                departamento_id,
                tipo_mime: &actual.tipo_mime,
                sensible,
                propiedades: propiedades.as_deref(),
            },
            actor.usuario_id,
        )
        .await?;
        if let Some(nuevo) = propietario {
            repo::cambiar_propietario(&mut tx, id, nuevo, actor.usuario_id).await?;
        }
        let como_json = |t: Option<&str>| t.and_then(|t| serde_json::from_str::<Value>(t).ok());
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento_id)
                .con_antes(json!({
                    "nombre": actual.nombre,
                    "propietario_id": actual.propietario_id,
                    "carpeta_id": actual.carpeta_id,
                    "departamento": p.codigo(actual.departamento_id),
                    "sensible": actual.sensible,
                    "propiedades": como_json(actual.propiedades.as_deref()),
                }))
                .con_despues(json!({
                    "nombre": nombre,
                    "propietario_id": propietario.or(actual.propietario_id),
                    "carpeta_id": carpeta_id,
                    "departamento": p.codigo(departamento_id),
                    "sensible": sensible,
                    "propiedades": como_json(propiedades.as_deref()),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Envía un documento a la papelera (permiso `docs.documentos_dar_baja`; PI-93).
    pub async fn enviar_documento_a_papelera(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        self.cambiar_estado_documento(actor, id, Estado::Papelera)
            .await
    }

    /// Saca un documento de la papelera dentro del plazo (permiso `docs.documentos_dar_baja`).
    pub async fn restaurar_documento(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        self.cambiar_estado_documento(actor, id, Estado::Activo)
            .await
    }

    async fn cambiar_estado_documento(
        &self,
        actor: &Sujeto,
        id: u64,
        nuevo: Estado,
    ) -> Resultado<()> {
        let a_papelera = nuevo == Estado::Papelera;
        let accion = if a_papelera {
            Accion::Baja
        } else {
            Accion::Alta
        };
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let actual = documento_propio(&mut tx, &p, actor, id, true).await?;
        if !p.permite(
            actor,
            actual.carpeta_id,
            permiso::DOCUMENTOS_DAR_BAJA,
            actual.departamento_id,
            actual.sensible,
        ) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": if a_papelera { "papelera" } else { "restaurar" } }),
                permiso::DOCUMENTOS_DAR_BAJA,
            )
            .await);
        }
        // Con «escribir» solo se borran los documentos propios; los de otros piden ser el
        // propietario, gestionar la carpeta o ser administración (hoja del cliente, 21 dic 2026;
        // RF-149, RNF-05). Vale igual por SFTP.
        if a_papelera && !puede_tocar_ajeno(&p, actor, actual.carpeta_id, actual.propietario_id) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "papelera", "motivo": "documento de otra persona" }),
                Nivel::Gestionar.como_permiso(),
            )
            .await);
        }
        let en_papelera = actual.estado == "papelera";
        if a_papelera == en_papelera {
            return Err(ErrorNucleo::Conflicto(if a_papelera {
                "el documento ya está en la papelera".into()
            } else {
                "el documento no está en la papelera".into()
            }));
        }
        if !a_papelera {
            let dias = dias_de_papelera(&mut tx).await?;
            if let Some(desde) = actual.en_papelera_desde
                && dominio::plazo_vencido(desde, dias, Utc::now())
            {
                return Err(ErrorNucleo::Conflicto(
                    "ha vencido el plazo para restaurar el documento".into(),
                ));
            }
            if let Some(c) = actual.carpeta_id {
                if repo::carpeta_por_id(&mut tx, c, false)
                    .await?
                    .is_some_and(|c| c.estado != "activa")
                {
                    return Err(ErrorNucleo::Conflicto(
                        "su carpeta está en la papelera: restáurala antes".into(),
                    ));
                }
                if repo::nombre_de_documento_ocupado(&mut tx, c, &actual.nombre, Some(id)).await? {
                    return Err(ErrorNucleo::Conflicto(
                        "ya hay otro documento con ese nombre en la carpeta: cámbiale antes el nombre"
                            .into(),
                    ));
                }
            }
        }
        repo::cambiar_estado_documento(&mut tx, id, a_papelera, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(actual.departamento_id)
                .con_antes(json!({ "estado": actual.estado }))
                .con_despues(json!({ "estado": if a_papelera { "papelera" } else { "activo" } })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Elimina definitivamente un documento que está en la papelera, con todas sus versiones
    /// (permiso `docs.documentos_eliminar`; P-08, PI-98).
    pub async fn eliminar_documento(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let actual = documento_propio(&mut tx, &p, actor, id, true).await?;
        if !p.permite(
            actor,
            actual.carpeta_id,
            permiso::DOCUMENTOS_ELIMINAR,
            actual.departamento_id,
            actual.sensible,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "eliminar" }),
                permiso::DOCUMENTOS_ELIMINAR,
            )
            .await);
        }
        if actual.estado != "papelera" {
            return Err(ErrorNucleo::Conflicto(
                "envía antes el documento a la papelera".into(),
            ));
        }
        let claves = eliminar_auditando(&mut tx, actor, &p, actual).await?;
        tx.commit().await?;
        borrar_ficheros(&self.almacen, &claves).await;
        Ok(())
    }

    /// El documento activo con ese nombre en una carpeta, si el actor puede verlo (permiso
    /// `docs.documentos_ver`). Sirve para recorrer las carpetas por ruta, como hace el acceso por
    /// SFTP; no deja apunte de consulta: lo deja la descarga.
    pub async fn documento_por_nombre(
        &self,
        actor: &Sujeto,
        carpeta_id: u64,
        nombre: &str,
    ) -> Resultado<Option<ResumenDocumento>> {
        let mut conexion = self.pool.acquire().await?;
        let p = Permisos::leer(&mut conexion).await?;
        let carpeta = repo::carpeta_por_id(&mut conexion, carpeta_id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("carpeta".into()))?;
        if !p.permite(
            actor,
            Some(carpeta.id),
            permiso::DOCUMENTOS_VER,
            carpeta.departamento_id,
            false,
        ) {
            return Err(ErrorNucleo::NoEncontrado("carpeta".into()));
        }
        let Some(fila) =
            repo::documento_activo_por_nombre(&mut conexion, carpeta_id, nombre).await?
        else {
            return Ok(None);
        };
        if !p.permite(
            actor,
            fila.carpeta_id,
            permiso::DOCUMENTOS_VER,
            fila.departamento_id,
            fila.sensible,
        ) {
            return Ok(None);
        }
        let dias = dias_de_papelera(&mut conexion).await?;
        let mut uno = [resumen(&p, actor, fila, dias)];
        poner_propietarios(&mut conexion, &mut uno).await?;
        let [uno] = uno;
        Ok(Some(uno))
    }

    /// Lo que hay en la papelera de las carpetas que el actor puede ver (nivel leer, RF-149).
    pub async fn consultar_papelera(&self, actor: &Sujeto) -> Resultado<Papelera> {
        let mut conexion = self.pool.acquire().await?;
        let p = Permisos::leer(&mut conexion).await?;
        p.exigir_uso(actor)?;
        let visibles = p.visibles(actor);
        let dias = dias_de_papelera(&mut conexion).await?;
        let carpetas = repo::carpetas_en_papelera(&mut conexion, visibles.as_deref()).await?;
        let documentos = repo::documentos_en_papelera(&mut conexion, visibles.as_deref()).await?;
        Ok(Papelera {
            carpetas: carpetas
                .into_iter()
                .map(|f| carpetas::carpeta(&p, actor, f, dias))
                .collect(),
            documentos: documentos
                .into_iter()
                .filter(|d| {
                    p.permite(
                        actor,
                        d.carpeta_id,
                        permiso::DOCUMENTOS_VER,
                        d.departamento_id,
                        d.sensible,
                    )
                })
                .map(|f| resumen(&p, actor, f, dias))
                .collect(),
            dias,
        })
    }

    /// Vacía la papelera de las carpetas que el actor gestiona, en los departamentos en los que
    /// puede eliminar (nivel gestionar y permiso `docs.documentos_eliminar`; RF-149, P-08). Sin `todo`, solo elimina lo que ya ha cumplido el
    /// plazo de recuperación; con `todo`, también lo que aún está en plazo.
    ///
    /// **La papelera se vacía a mano** (decisión del Product Owner del 16 dic 2026, PI-93 y RN-18):
    /// lo eliminado se puede recuperar durante una semana, pero nada se borra solo al cumplirse
    /// el plazo; el vaciado lo hace a mano quien puede eliminar.
    pub async fn vaciar_papelera(&self, actor: &Sujeto, todo: bool) -> Resultado<Vaciado> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let departamentos = p.alcance(actor, permiso::DOCUMENTOS_ELIMINAR);
        let gestionadas = p.con_nivel(actor, Nivel::Gestionar);
        if departamentos.as_ref().is_some_and(Vec::is_empty)
            || gestionadas.as_ref().is_some_and(Vec::is_empty)
        {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                None,
                json!({ "cambio": "vaciar_papelera", "todo": todo }),
                permiso::DOCUMENTOS_ELIMINAR,
            )
            .await);
        }
        let dias = dias_de_papelera(&mut tx).await?;
        let ahora = Utc::now();
        let toca = |desde: Option<DateTime<Utc>>| {
            todo || desde.is_none_or(|d| dominio::plazo_vencido(d, dias, ahora))
        };
        let mut claves = Vec::new();
        let mut vaciado = Vaciado {
            documentos: 0,
            carpetas: 0,
        };
        for doc in repo::documentos_en_papelera(&mut tx, gestionadas.as_deref()).await? {
            if toca(doc.en_papelera_desde)
                && p.permite(
                    actor,
                    doc.carpeta_id,
                    permiso::DOCUMENTOS_ELIMINAR,
                    doc.departamento_id,
                    doc.sensible,
                )
            {
                claves.extend(eliminar_auditando(&mut tx, actor, &p, doc).await?);
                vaciado.documentos += 1;
            }
        }
        // Las carpetas vacías, de dentro afuera: se repite mientras se vacíe alguna.
        loop {
            let mut alguna = false;
            for c in repo::carpetas_en_papelera(&mut tx, gestionadas.as_deref()).await? {
                if toca(c.en_papelera_desde)
                    && p.puede(
                        actor,
                        permiso::DOCUMENTOS_ELIMINAR,
                        c.departamento_id,
                        false,
                    )
                    && repo::contenido_de_carpeta(&mut tx, c.id, false).await? == (0, 0)
                {
                    repo::eliminar_carpeta(&mut tx, c.id).await?;
                    auditoria::registrar(
                        &mut tx,
                        &Apunte::new(CODIGO, Accion::Eliminacion, carpetas::ENTIDAD)
                            .con_usuario(actor.usuario_id)
                            .con_entidad_id(c.id)
                            .con_departamento(c.departamento_id)
                            .con_antes(json!({
                                "nombre": c.nombre,
                                "carpeta_padre_id": c.carpeta_padre_id,
                                "vaciar_papelera": true,
                            })),
                    )
                    .await?;
                    vaciado.carpetas += 1;
                    alguna = true;
                }
            }
            if !alguna {
                break;
            }
        }
        tx.commit().await?;
        borrar_ficheros(&self.almacen, &claves).await;
        Ok(vaciado)
    }

    /// Vincula un documento con un registro de negocio: cliente, pedido, empleado… (RF-102;
    /// permiso `docs.documentos_modificar`). Devuelve el identificador del vínculo.
    pub async fn vincular_documento(
        &self,
        actor: &Sujeto,
        id: u64,
        entidad: &str,
        entidad_id: u64,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let actual = documento_propio(&mut tx, &p, actor, id, true).await?;
        if !p.permite(
            actor,
            actual.carpeta_id,
            permiso::DOCUMENTOS_MODIFICAR,
            actual.departamento_id,
            actual.sensible,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_VINCULO,
                None,
                json!({ "documento_id": id, "entidad": entidad, "entidad_id": entidad_id }),
                permiso::DOCUMENTOS_MODIFICAR,
            )
            .await);
        }
        let entidad = dominio::entidad(entidad)?;
        if entidad_id == 0 {
            return Err(ErrorNucleo::validacion(
                "entidad_id",
                "debe ser el identificador del registro",
            ));
        }
        let vinculo_id = repo::crear_vinculo(&mut tx, id, &entidad, entidad_id, actor.usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::Conflicto("el documento ya está vinculado a ese registro".into())
            })?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_VINCULO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(vinculo_id)
                .con_departamento(actual.departamento_id)
                .con_despues(json!({
                    "documento_id": id,
                    "entidad": entidad,
                    "entidad_id": entidad_id,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(vinculo_id)
    }

    /// Quita un vínculo de un documento (permiso `docs.documentos_modificar`).
    pub async fn desvincular_documento(
        &self,
        actor: &Sujeto,
        id: u64,
        vinculo_id: u64,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let actual = documento_propio(&mut tx, &p, actor, id, true).await?;
        if !p.permite(
            actor,
            actual.carpeta_id,
            permiso::DOCUMENTOS_MODIFICAR,
            actual.departamento_id,
            actual.sensible,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD_VINCULO,
                Some(vinculo_id),
                json!({ "documento_id": id }),
                permiso::DOCUMENTOS_MODIFICAR,
            )
            .await);
        }
        let v = repo::vinculo_por_id(&mut tx, vinculo_id)
            .await?
            .filter(|v| v.documento_id == id)
            .ok_or_else(|| ErrorNucleo::NoEncontrado("vínculo".into()))?;
        repo::eliminar_vinculo(&mut tx, vinculo_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD_VINCULO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(vinculo_id)
                .con_departamento(actual.departamento_id)
                .con_antes(json!({
                    "documento_id": id,
                    "entidad": v.entidad,
                    "entidad_id": v.entidad_id,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

/// Lee el fichero de una versión y comprueba que su huella coincide (RNF-08).
pub(crate) async fn leer_comprobando(
    almacen: &crate::almacen::Almacen,
    v: &FilaVersion,
) -> Resultado<Vec<u8>> {
    let contenido = almacen.leer(&v.clave_objeto).await?;
    if dominio::huella(&contenido) != v.hash_sha256 {
        return Err(ErrorNucleo::Interno(format!(
            "el fichero {} no coincide con su huella",
            v.clave_objeto
        )));
    }
    Ok(contenido)
}

/// Borra un documento de la base de datos y deja el apunte. Devuelve las claves de sus
/// ficheros, que se borran del almacén después de confirmar.
async fn eliminar_auditando(
    tx: &mut sqlx::MySqlConnection,
    actor: &Sujeto,
    p: &Permisos,
    doc: FilaDocumento,
) -> Resultado<Vec<String>> {
    let claves = repo::eliminar_documento(tx, doc.id).await?;
    auditoria::registrar(
        tx,
        &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
            .con_usuario(actor.usuario_id)
            .con_entidad_id(doc.id)
            .con_departamento(doc.departamento_id)
            .con_antes(json!({
                "nombre": doc.nombre,
                "carpeta_id": doc.carpeta_id,
                "departamento": p.codigo(doc.departamento_id),
                "versiones": claves.len(),
            })),
    )
    .await?;
    Ok(claves)
}
