//! Subsistema SFTP: traduce las órdenes del cliente a los casos de uso de `docs`.
//!
//! No tiene reglas de negocio: quién puede ver, subir, mover o borrar lo deciden los casos de
//! uso de [`docs`], que comprueban los privilegios por carpeta y dejan la auditoría (RF-149,
//! RF-106). Equivalencias:
//!
//! | Cliente SFTP | Gestión documental |
//! |---|---|
//! | `ls /` | departamentos de las carpetas de primer nivel que se ven (RF-149) y, junto a ellos, las carpetas de primer nivel sin departamento, como «Clientes y empresas» (RF-150) |
//! | `ls`, `cd` | carpetas y documentos activos |
//! | `get` | descarga de la versión actual (auditada) |
//! | `put` de un nombre nuevo | documento nuevo |
//! | `put` de un nombre que ya existe | versión nueva del documento (PI-92) |
//! | `mkdir` | carpeta nueva (en `/<DEPTO>`, carpeta raíz de ese departamento: solo administración) |
//! | `rename` | renombrar o mover dentro de lo que permitan los casos de uso |
//! | `rm`, `rmdir` | enviar a la papelera (PI-93); no hay borrado definitivo por SFTP |
//!
//! El fichero que se sube se reúne en memoria y se guarda al cerrarlo, con el mismo límite que
//! la API ([`LIMITE_FICHERO`]).

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use docs::carpetas::{CambiosCarpeta, Carpeta, NuevaCarpeta};
use docs::documentos::{
    CambiosDocumento, FiltroListado, NuevaVersion, NuevoDocumento, ResumenDocumento,
};
use docs::servicio::ServicioDocs;
use ident::permisos::Sujeto;
use ident::servicio::ServicioIdent;
use nucleo::ErrorNucleo;
use nucleo::auditoria::{self, Accion, Apunte, ResultadoAccion};
use russh_sftp::protocol::{
    Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, SftpHandle, SftpString, Status,
    StatusCode, Version,
};
use russh_sftp::server::StatusReply;
use serde_json::json;
use sqlx::MySqlPool;

use crate::ruta;

/// Tamaño máximo de un fichero subido (100 MiB), el mismo que en la API. **[PROVISIONAL]**
/// (PI-96): el fichero se reúne en memoria antes de guardarlo.
pub const LIMITE_FICHERO: usize = 100 * 1024 * 1024;

/// Documentos que se piden por página al listar una carpeta.
const TAM_PAGINA: u32 = 200;

/// Error que se devuelve al cliente SFTP, con un mensaje en español.
#[derive(Debug)]
pub struct Fallo {
    codigo: StatusCode,
    mensaje: String,
}

impl Fallo {
    fn new(codigo: StatusCode, mensaje: impl Into<String>) -> Self {
        Self {
            codigo,
            mensaje: mensaje.into(),
        }
    }

    fn no_existe() -> Self {
        Self::new(StatusCode::NoSuchFile, "no existe")
    }

    fn prohibido(mensaje: impl Into<String>) -> Self {
        Self::new(StatusCode::PermissionDenied, mensaje)
    }

    fn general(mensaje: impl Into<String>) -> Self {
        Self::new(StatusCode::Failure, mensaje)
    }
}

impl From<Fallo> for StatusReply {
    fn from(f: Fallo) -> Self {
        StatusReply {
            status_code: f.codigo,
            error_message: Some(f.mensaje),
            language_tag: Some("es-ES".into()),
        }
    }
}

impl From<ErrorNucleo> for Fallo {
    fn from(e: ErrorNucleo) -> Self {
        match &e {
            ErrorNucleo::NoEncontrado(_) => Self::new(StatusCode::NoSuchFile, e.to_string()),
            ErrorNucleo::Prohibido { .. } | ErrorNucleo::NoAutenticado => {
                Self::prohibido(e.to_string())
            }
            ErrorNucleo::Validacion { .. } | ErrorNucleo::Conflicto(_) => {
                Self::general(e.to_string())
            }
            ErrorNucleo::NoDisponible(_) => Self::new(StatusCode::Failure, e.to_string()),
            ErrorNucleo::Interno(detalle) => {
                tracing::error!(%detalle, "error interno en SFTP");
                Self::general("error interno")
            }
        }
    }
}

type Resultado<T> = Result<T, Fallo>;

/// Lo que hay en una ruta.
#[derive(Debug, Clone)]
enum Nodo {
    /// `/`: los departamentos y las carpetas de primer nivel sin departamento.
    Raiz,
    /// `/<DEPTO>`: sus carpetas raíz.
    Departamento(String),
    Carpeta {
        id: u64,
        departamento: Option<String>,
        creado_en: DateTime<Utc>,
    },
    Documento(Box<ResumenDocumento>),
}

/// Qué hay detrás de cada identificador abierto.
enum Abierto {
    Directorio { entradas: Vec<File>, enviado: bool },
    Lectura { contenido: Vec<u8> },
    Escritura(Escritura),
}

struct Escritura {
    /// Ruta pedida, para la auditoría.
    ruta: String,
    carpeta_id: u64,
    nombre: String,
    existente: Option<u64>,
    contenido: Vec<u8>,
}

/// Quién está conectado, para la auditoría de lo que hace por SFTP.
pub struct Quien {
    pub pool: MySqlPool,
    pub usuario_id: u64,
    pub ip: Option<String>,
}

/// Sesión SFTP de un usuario ya identificado.
pub struct SesionSftp {
    docs: ServicioDocs,
    ident: ServicioIdent,
    /// Para apuntar en la auditoría lo que se hace por SFTP (hoja del cliente, bloque 4).
    pool: MySqlPool,
    usuario_id: u64,
    ip: Option<String>,
    /// Token de la sesión de `ident` abierta al entrar.
    token: String,
    abiertos: HashMap<Vec<u8>, Abierto>,
    siguiente: u64,
    iniciada: bool,
}

fn atributos_directorio(fecha: Option<DateTime<Utc>>) -> FileAttributes {
    let mut a = FileAttributes {
        size: Some(0),
        permissions: Some(0o40755),
        ..Default::default()
    };
    if let Some(f) = fecha {
        let t = segundos(f);
        a.atime = Some(t);
        a.mtime = Some(t);
    }
    a
}

/// Atributos de un documento. El propietario (hoja del cliente, bloque 3) sale como dueño del
/// fichero: `uid` es su identificador y `ls -l` (y la columna «Propietario» de WinSCP) enseña su
/// login sin el dominio. Los permisos `rw-r--r--` dicen que solo él toca el fichero; quien gestiona
/// la carpeta y la administración también pueden, y lo decide el servidor en cada operación.
fn atributos_documento(d: &ResumenDocumento) -> FileAttributes {
    let t = segundos(d.actualizado_en.unwrap_or(d.creado_en));
    let dueno = d
        .propietario_login
        .as_deref()
        .map(|l| l.split('@').next().unwrap_or(l).to_string());
    FileAttributes {
        size: Some(d.tamano_bytes),
        permissions: Some(0o100644),
        atime: Some(t),
        mtime: Some(t),
        uid: d.propietario_id.and_then(|u| u32::try_from(u).ok()),
        user: dueno.clone(),
        group: dueno.map(|_| "amason".to_string()),
        gid: d.propietario_id.map(|_| 0),
    }
}

fn segundos(f: DateTime<Utc>) -> u32 {
    u32::try_from(f.timestamp().max(0)).unwrap_or(u32::MAX)
}

fn ok(id: u32) -> Status {
    Status {
        id,
        status_code: StatusCode::Ok,
        error_message: "Ok".into(),
        language_tag: "es-ES".into(),
    }
}

fn partes_de(ruta: &str) -> Resultado<Vec<String>> {
    ruta::partes(ruta.as_bytes()).ok_or_else(|| Fallo::general("la ruta no es texto UTF-8"))
}

fn atributos(nodo: &Nodo) -> FileAttributes {
    match nodo {
        Nodo::Raiz | Nodo::Departamento(_) => atributos_directorio(None),
        Nodo::Carpeta { creado_en, .. } => atributos_directorio(Some(*creado_en)),
        Nodo::Documento(d) => atributos_documento(d),
    }
}

impl SesionSftp {
    pub fn new(docs: ServicioDocs, ident: ServicioIdent, token: String, quien: Quien) -> Self {
        Self {
            docs,
            ident,
            pool: quien.pool,
            usuario_id: quien.usuario_id,
            ip: quien.ip,
            token,
            abiertos: HashMap::new(),
            siguiente: 1,
            iniciada: false,
        }
    }

    /// Usuario de la sesión, con sus roles vigentes (P-21). Si la sesión ha caducado o se ha
    /// revocado, ya no puede hacer nada.
    async fn actor(&self) -> Resultado<Sujeto> {
        let sesion = self
            .ident
            .validar_sesion(&self.token, Utc::now())
            .await
            .map_err(|_| Fallo::prohibido("la sesión ha caducado: vuelve a conectarte"))?;
        Ok(sesion.sujeto)
    }

    fn nuevo_identificador(&mut self, abierto: Abierto) -> SftpHandle {
        let clave = format!("h{}", self.siguiente).into_bytes();
        self.siguiente += 1;
        self.abiertos.insert(clave.clone(), abierto);
        SftpHandle::from(clave)
    }

    /// Carpetas de primer nivel que el usuario ve y no tienen departamento, como la raíz de las
    /// zonas de clientes, «Clientes y empresas» (RF-150). No caben bajo ningún `/<DEPTO>`, así
    /// que se enseñan en `/`, junto a los departamentos. Si alguna se llama igual que un
    /// departamento visible, gana el departamento y la carpeta no se enseña en `/`.
    async fn sin_departamento(&self, actor: &Sujeto) -> Resultado<Vec<Carpeta>> {
        let departamentos = self.docs.departamentos_visibles(actor).await?;
        Ok(self
            .docs
            .listar_carpetas(actor, None)
            .await?
            .into_iter()
            .filter(|c| c.departamento.is_none() && !departamentos.contains(&c.nombre))
            .collect())
    }

    /// Carpetas hijas (o raíz de un departamento) con ese nombre.
    async fn subcarpeta(
        &self,
        actor: &Sujeto,
        padre: &Nodo,
        nombre: &str,
    ) -> Resultado<Option<Nodo>> {
        let (padre_id, departamento) = match padre {
            Nodo::Departamento(d) => (None, Some(d.as_str())),
            Nodo::Carpeta { id, .. } => (Some(*id), None),
            _ => return Ok(None),
        };
        let carpetas = self.docs.listar_carpetas(actor, padre_id).await?;
        Ok(carpetas
            .into_iter()
            .find(|c| {
                c.nombre == nombre
                    && departamento.is_none_or(|d| c.departamento.as_deref() == Some(d))
            })
            .map(|c| Nodo::Carpeta {
                id: c.id,
                departamento: c.departamento,
                creado_en: c.creado_en,
            }))
    }

    /// Qué hay en una ruta.
    async fn resolver(&self, actor: &Sujeto, partes: &[String]) -> Resultado<Nodo> {
        let Some((primera, resto)) = partes.split_first() else {
            return Ok(Nodo::Raiz);
        };
        let mut nodo = if self
            .docs
            .departamentos_visibles(actor)
            .await?
            .iter()
            .any(|d| d == primera)
        {
            Nodo::Departamento(primera.clone())
        } else {
            let c = self
                .sin_departamento(actor)
                .await?
                .into_iter()
                .find(|c| &c.nombre == primera)
                .ok_or_else(Fallo::no_existe)?;
            Nodo::Carpeta {
                id: c.id,
                departamento: None,
                creado_en: c.creado_en,
            }
        };
        for (i, nombre) in resto.iter().enumerate() {
            let ultima = i + 1 == resto.len();
            if let Some(c) = self.subcarpeta(actor, &nodo, nombre).await? {
                nodo = c;
                continue;
            }
            match (&nodo, ultima) {
                (Nodo::Carpeta { id, .. }, true) => {
                    let doc = self
                        .docs
                        .documento_por_nombre(actor, *id, nombre)
                        .await?
                        .ok_or_else(Fallo::no_existe)?;
                    return Ok(Nodo::Documento(Box::new(doc)));
                }
                _ => return Err(Fallo::no_existe()),
            }
        }
        Ok(nodo)
    }

    /// Carpeta que contiene una ruta y el último nombre de la ruta.
    async fn padre_y_nombre(&self, actor: &Sujeto, ruta: &str) -> Resultado<(Nodo, String)> {
        let mut partes = partes_de(ruta)?;
        let nombre = partes
            .pop()
            .ok_or_else(|| Fallo::prohibido("la raíz no se puede cambiar"))?;
        Ok((self.resolver(actor, &partes).await?, nombre))
    }

    async fn entradas(&self, actor: &Sujeto, nodo: &Nodo) -> Resultado<Vec<File>> {
        let mut entradas = Vec::new();
        match nodo {
            Nodo::Raiz => {
                for d in self.docs.departamentos_visibles(actor).await? {
                    entradas.push(File::new(d, atributos_directorio(None)));
                }
                for c in self.sin_departamento(actor).await? {
                    entradas.push(File::new(c.nombre, atributos_directorio(Some(c.creado_en))));
                }
            }
            Nodo::Departamento(d) => {
                for c in self.docs.listar_carpetas(actor, None).await? {
                    if c.departamento.as_deref() == Some(d.as_str()) {
                        entradas.push(File::new(c.nombre, atributos_directorio(Some(c.creado_en))));
                    }
                }
            }
            Nodo::Carpeta { id, .. } => {
                for c in self.docs.listar_carpetas(actor, Some(*id)).await? {
                    entradas.push(File::new(c.nombre, atributos_directorio(Some(c.creado_en))));
                }
                let mut pagina = 1;
                loop {
                    let p = self
                        .docs
                        .listar_documentos(
                            actor,
                            &FiltroListado {
                                carpeta_id: Some(*id),
                                pagina,
                                tam: TAM_PAGINA,
                                ..Default::default()
                            },
                        )
                        .await?;
                    let leidos = p.datos.len() as u64;
                    for d in p.datos {
                        let a = atributos_documento(&d);
                        entradas.push(File::new(d.nombre, a));
                    }
                    if leidos == 0 || u64::from(pagina) * u64::from(TAM_PAGINA) >= p.total {
                        break;
                    }
                    pagina += 1;
                }
            }
            Nodo::Documento(_) => return Err(Fallo::general("no es una carpeta")),
        }
        Ok(entradas)
    }

    /// Guarda lo escrito al cerrar: documento nuevo o versión nueva.
    async fn guardar(&self, e: Escritura) -> Resultado<()> {
        let actor = self.actor().await?;
        let tipo = ruta::tipo_por_extension(&e.nombre);
        match e.existente {
            Some(id) => {
                self.docs
                    .subir_version(
                        &actor,
                        id,
                        &NuevaVersion {
                            tipo_mime: tipo,
                            comentario: Some("Subida por SFTP"),
                        },
                        e.contenido,
                    )
                    .await?;
            }
            None => {
                self.docs
                    .subir_documento(
                        &actor,
                        &NuevoDocumento {
                            nombre: &e.nombre,
                            carpeta_id: e.carpeta_id,
                            tipo_mime: tipo,
                            sensible: false,
                            propiedades: None,
                            comentario: Some("Subido por SFTP"),
                        },
                        e.contenido,
                    )
                    .await?;
            }
        }
        Ok(())
    }
}

/// Las operaciones que cambian algo o descargan, sin apuntar: los métodos del protocolo las
/// llaman y apuntan el resultado (hoja del cliente, bloque 4).
impl SesionSftp {
    async fn open_sin_apunte(
        &mut self,
        id: u32,
        filename: SftpString,
        pflags: OpenFlags,
        _attrs: FileAttributes,
    ) -> Result<Handle, Fallo> {
        let actor = self.actor().await?;
        let escribir = pflags.intersects(OpenFlags::WRITE | OpenFlags::APPEND | OpenFlags::CREATE);
        if !escribir {
            let nodo = self.resolver(&actor, &partes_de(&filename)?).await?;
            let Nodo::Documento(d) = nodo else {
                return Err(Fallo::general("no es un documento"));
            };
            let descarga = self.docs.descargar_documento(&actor, d.id, None).await?;
            let handle = self.nuevo_identificador(Abierto::Lectura {
                contenido: descarga.contenido,
            });
            return Ok(Handle { id, handle });
        }
        let (padre, nombre) = self.padre_y_nombre(&actor, &filename).await?;
        let Nodo::Carpeta { id: carpeta_id, .. } = padre else {
            return Err(Fallo::prohibido(
                "los documentos se guardan dentro de una carpeta de un departamento",
            ));
        };
        if self.subcarpeta(&actor, &padre, &nombre).await?.is_some() {
            return Err(Fallo::general("ya hay una carpeta con ese nombre"));
        }
        let existente = self
            .docs
            .documento_por_nombre(&actor, carpeta_id, &nombre)
            .await?
            .map(|d| d.id);
        if existente.is_some() && pflags.contains(OpenFlags::EXCLUDE) {
            return Err(Fallo::general("ya existe un documento con ese nombre"));
        }
        if existente.is_none() && !pflags.contains(OpenFlags::CREATE) {
            return Err(Fallo::no_existe());
        }
        let handle = self.nuevo_identificador(Abierto::Escritura(Escritura {
            ruta: filename.to_string(),
            carpeta_id,
            nombre,
            existente,
            contenido: Vec::new(),
        }));
        Ok(Handle { id, handle })
    }

    async fn close_sin_apunte(&mut self, id: u32, handle: SftpHandle) -> Result<Status, Fallo> {
        match self.abiertos.remove(handle.as_bytes()) {
            Some(Abierto::Escritura(e)) => {
                self.guardar(e).await?;
                Ok(ok(id))
            }
            Some(_) => Ok(ok(id)),
            None => Err(Fallo::general("identificador no válido")),
        }
    }

    async fn mkdir_sin_apunte(
        &mut self,
        id: u32,
        path: SftpString,
        _attrs: FileAttributes,
    ) -> Result<Status, Fallo> {
        let actor = self.actor().await?;
        // Carpeta raíz de un departamento: la decide el servicio aunque el departamento no se
        // vea, para que el intento sin permiso quede en la auditoría (RF-106).
        // Si la primera parte es una carpeta sin departamento («Clientes y empresas»), es una
        // subcarpeta de esa carpeta y se resuelve como las demás.
        if let [departamento, nombre] = partes_de(&path)?.as_slice()
            && !self
                .sin_departamento(&actor)
                .await?
                .iter()
                .any(|c| &c.nombre == departamento)
        {
            let nueva = NuevaCarpeta {
                nombre,
                carpeta_padre_id: None,
                departamento: Some(departamento.as_str()),
            };
            self.docs.crear_carpeta(&actor, &nueva).await?;
            return Ok(ok(id));
        }
        let (padre, nombre) = self.padre_y_nombre(&actor, &path).await?;
        let nueva = match &padre {
            Nodo::Departamento(d) => NuevaCarpeta {
                nombre: &nombre,
                carpeta_padre_id: None,
                departamento: Some(d.as_str()),
            },
            Nodo::Carpeta { id, .. } => NuevaCarpeta {
                nombre: &nombre,
                carpeta_padre_id: Some(*id),
                departamento: None,
            },
            _ => {
                return Err(Fallo::prohibido(
                    "las carpetas se crean dentro de un departamento",
                ));
            }
        };
        self.docs.crear_carpeta(&actor, &nueva).await?;
        Ok(ok(id))
    }

    async fn remove_sin_apunte(&mut self, id: u32, filename: SftpString) -> Result<Status, Fallo> {
        let actor = self.actor().await?;
        match self.resolver(&actor, &partes_de(&filename)?).await? {
            Nodo::Documento(d) => {
                self.docs.enviar_documento_a_papelera(&actor, d.id).await?;
                Ok(ok(id))
            }
            _ => Err(Fallo::general("no es un documento")),
        }
    }

    async fn rmdir_sin_apunte(&mut self, id: u32, path: SftpString) -> Result<Status, Fallo> {
        let actor = self.actor().await?;
        match self.resolver(&actor, &partes_de(&path)?).await? {
            Nodo::Carpeta { id: carpeta, .. } => {
                self.docs.enviar_carpeta_a_papelera(&actor, carpeta).await?;
                Ok(ok(id))
            }
            _ => Err(Fallo::prohibido("solo se pueden borrar carpetas")),
        }
    }

    async fn rename_sin_apunte(
        &mut self,
        id: u32,
        oldpath: SftpString,
        newpath: SftpString,
    ) -> Result<Status, Fallo> {
        let actor = self.actor().await?;
        let origen = self.resolver(&actor, &partes_de(&oldpath)?).await?;
        let (destino, nombre) = self.padre_y_nombre(&actor, &newpath).await?;
        match (origen, &destino) {
            (Nodo::Documento(d), Nodo::Carpeta { id: carpeta, .. }) => {
                self.docs
                    .modificar_documento(
                        &actor,
                        d.id,
                        &CambiosDocumento {
                            nombre: Some(&nombre),
                            carpeta_id: Some(*carpeta),
                            ..Default::default()
                        },
                    )
                    .await?;
            }
            (Nodo::Carpeta { id: carpeta, .. }, Nodo::Carpeta { id: padre, .. }) => {
                self.docs
                    .modificar_carpeta(
                        &actor,
                        carpeta,
                        &CambiosCarpeta {
                            nombre: Some(&nombre),
                            carpeta_padre_id: Some(Some(*padre)),
                        },
                    )
                    .await?;
            }
            (
                Nodo::Carpeta {
                    id: carpeta,
                    departamento,
                    ..
                },
                Nodo::Departamento(d),
            ) => {
                if departamento.as_deref() != Some(d.as_str()) {
                    return Err(Fallo::general(
                        "una carpeta no se puede mover a otro departamento",
                    ));
                }
                self.docs
                    .modificar_carpeta(
                        &actor,
                        carpeta,
                        &CambiosCarpeta {
                            nombre: Some(&nombre),
                            carpeta_padre_id: Some(None),
                        },
                    )
                    .await?;
            }
            (Nodo::Documento(_), _) => {
                return Err(Fallo::prohibido(
                    "los documentos se guardan dentro de una carpeta de un departamento",
                ));
            }
            _ => return Err(Fallo::prohibido("eso no se puede renombrar")),
        }
        Ok(ok(id))
    }

    /// Apunta en la auditoría una operación hecha por SFTP (módulo `sftp`), con su resultado:
    /// `denegado` si no tenía permiso, `error` si falló por otra cosa. Si no se puede apuntar, se
    /// avisa en el registro del servidor y la operación sigue (ya está hecha o rechazada).
    async fn apuntar<T>(
        &self,
        operacion: &str,
        accion: Accion,
        ruta: &str,
        destino: Option<&str>,
        resultado: &Result<T, Fallo>,
    ) {
        let (estado, error) = match resultado {
            Ok(_) => (ResultadoAccion::Ok, None),
            Err(f) if f.codigo == StatusCode::PermissionDenied => {
                (ResultadoAccion::Denegado, Some(f.mensaje.clone()))
            }
            Err(f) => (ResultadoAccion::Error, Some(f.mensaje.clone())),
        };
        let mut despues = json!({ "operacion": operacion, "ruta": ruta });
        if let Some(d) = destino {
            despues["destino"] = json!(d);
        }
        if let Some(e) = error {
            despues["error"] = json!(e);
        }
        let apunte = Apunte::new(crate::CODIGO_AUDITORIA, accion, "sftp")
            .con_usuario(self.usuario_id)
            .con_ip(self.ip.as_deref())
            .con_despues(despues)
            .con_resultado(estado);
        let hecho = match self.pool.acquire().await {
            Ok(mut c) => auditoria::registrar(&mut c, &apunte).await,
            Err(e) => Err(e.into()),
        };
        if let Err(e) = hecho {
            tracing::warn!(error = %e, "no se pudo apuntar la operación SFTP en la auditoría");
        }
    }
}

impl russh_sftp::server::Handler for SesionSftp {
    type Error = Fallo;

    fn unimplemented(&self) -> Self::Error {
        Fallo::new(StatusCode::OpUnsupported, "operación no disponible")
    }

    async fn init(
        &mut self,
        _version: u32,
        _extensions: HashMap<String, String>,
    ) -> Result<Version, Self::Error> {
        if self.iniciada {
            return Err(Fallo::new(StatusCode::ConnectionLost, "sesión ya iniciada"));
        }
        self.iniciada = true;
        Ok(Version::new())
    }

    async fn realpath(&mut self, id: u32, path: SftpString) -> Result<Name, Self::Error> {
        let partes = partes_de(&path)?;
        Ok(Name {
            id,
            files: vec![File::dummy(ruta::absoluta(&partes))],
        })
    }

    async fn stat(&mut self, id: u32, path: SftpString) -> Result<Attrs, Self::Error> {
        let actor = self.actor().await?;
        let nodo = self.resolver(&actor, &partes_de(&path)?).await?;
        Ok(Attrs {
            id,
            attrs: atributos(&nodo),
        })
    }

    async fn lstat(&mut self, id: u32, path: SftpString) -> Result<Attrs, Self::Error> {
        self.stat(id, path).await
    }

    async fn fstat(&mut self, id: u32, handle: SftpHandle) -> Result<Attrs, Self::Error> {
        let attrs = match self.abiertos.get(handle.as_bytes()) {
            Some(Abierto::Lectura { contenido }) => FileAttributes {
                size: Some(contenido.len() as u64),
                permissions: Some(0o100644),
                ..Default::default()
            },
            Some(Abierto::Escritura(e)) => FileAttributes {
                size: Some(e.contenido.len() as u64),
                permissions: Some(0o100644),
                ..Default::default()
            },
            Some(Abierto::Directorio { .. }) => atributos_directorio(None),
            None => return Err(Fallo::general("identificador no válido")),
        };
        Ok(Attrs { id, attrs })
    }

    async fn setstat(
        &mut self,
        id: u32,
        _path: SftpString,
        _attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        // Fechas y permisos los decide la gestión documental: se acepta y no se cambia nada.
        Ok(ok(id))
    }

    async fn fsetstat(
        &mut self,
        id: u32,
        _handle: SftpHandle,
        _attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        Ok(ok(id))
    }

    async fn opendir(&mut self, id: u32, path: SftpString) -> Result<Handle, Self::Error> {
        let actor = self.actor().await?;
        let nodo = self.resolver(&actor, &partes_de(&path)?).await?;
        let entradas = self.entradas(&actor, &nodo).await?;
        let handle = self.nuevo_identificador(Abierto::Directorio {
            entradas,
            enviado: false,
        });
        Ok(Handle { id, handle })
    }

    async fn readdir(&mut self, id: u32, handle: SftpHandle) -> Result<Name, Self::Error> {
        match self.abiertos.get_mut(handle.as_bytes()) {
            Some(Abierto::Directorio { entradas, enviado }) if !*enviado => {
                *enviado = true;
                Ok(Name {
                    id,
                    files: std::mem::take(entradas),
                })
            }
            Some(Abierto::Directorio { .. }) => Err(Fallo::new(StatusCode::Eof, "fin")),
            _ => Err(Fallo::general("identificador no válido")),
        }
    }

    async fn read(
        &mut self,
        id: u32,
        handle: SftpHandle,
        offset: u64,
        len: u32,
    ) -> Result<Data, Self::Error> {
        let Some(Abierto::Lectura { contenido }) = self.abiertos.get(handle.as_bytes()) else {
            return Err(Fallo::general("identificador no válido"));
        };
        let inicio = usize::try_from(offset).unwrap_or(usize::MAX);
        if inicio >= contenido.len() {
            return Err(Fallo::new(StatusCode::Eof, "fin del fichero"));
        }
        let fin = inicio.saturating_add(len as usize).min(contenido.len());
        Ok(Data {
            id,
            data: contenido[inicio..fin].to_vec(),
        })
    }

    async fn write(
        &mut self,
        id: u32,
        handle: SftpHandle,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<Status, Self::Error> {
        let Some(Abierto::Escritura(e)) = self.abiertos.get_mut(handle.as_bytes()) else {
            return Err(Fallo::general("identificador no válido"));
        };
        let inicio = usize::try_from(offset).unwrap_or(usize::MAX);
        let fin = inicio.saturating_add(data.len());
        if fin > LIMITE_FICHERO {
            return Err(Fallo::general(format!(
                "el fichero supera el tamaño máximo de {} MiB",
                LIMITE_FICHERO / (1024 * 1024)
            )));
        }
        if e.contenido.len() < fin {
            e.contenido.resize(fin, 0);
        }
        e.contenido[inicio..fin].copy_from_slice(&data);
        Ok(ok(id))
    }

    async fn open(
        &mut self,
        id: u32,
        filename: SftpString,
        pflags: OpenFlags,
        attrs: FileAttributes,
    ) -> Result<Handle, Self::Error> {
        let escribir = pflags.intersects(OpenFlags::WRITE | OpenFlags::APPEND | OpenFlags::CREATE);
        let r = self
            .open_sin_apunte(id, filename.clone(), pflags, attrs)
            .await;
        // Bajar se apunta al abrir; subir, al cerrar (o aquí si ya no se deja).
        if !escribir {
            self.apuntar("descargar", Accion::Descarga, &filename, None, &r)
                .await;
        } else if r.is_err() {
            self.apuntar("subir", Accion::Alta, &filename, None, &r)
                .await;
        }
        r
    }

    async fn close(&mut self, id: u32, handle: SftpHandle) -> Result<Status, Self::Error> {
        let ruta = match self.abiertos.get(handle.as_bytes()) {
            Some(Abierto::Escritura(e)) => Some(e.ruta.clone()),
            _ => None,
        };
        let r = self.close_sin_apunte(id, handle).await;
        if let Some(ruta) = ruta {
            self.apuntar("subir", Accion::Alta, &ruta, None, &r).await;
        }
        r
    }

    async fn mkdir(
        &mut self,
        id: u32,
        path: SftpString,
        attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        let r = self.mkdir_sin_apunte(id, path.clone(), attrs).await;
        self.apuntar("crear_carpeta", Accion::Alta, &path, None, &r)
            .await;
        r
    }

    async fn remove(&mut self, id: u32, filename: SftpString) -> Result<Status, Self::Error> {
        let r = self.remove_sin_apunte(id, filename.clone()).await;
        self.apuntar("borrar", Accion::Baja, &filename, None, &r)
            .await;
        r
    }

    async fn rmdir(&mut self, id: u32, path: SftpString) -> Result<Status, Self::Error> {
        let r = self.rmdir_sin_apunte(id, path.clone()).await;
        self.apuntar("borrar_carpeta", Accion::Baja, &path, None, &r)
            .await;
        r
    }

    async fn rename(
        &mut self,
        id: u32,
        oldpath: SftpString,
        newpath: SftpString,
    ) -> Result<Status, Self::Error> {
        let r = self
            .rename_sin_apunte(id, oldpath.clone(), newpath.clone())
            .await;
        self.apuntar(
            "renombrar",
            Accion::Modificacion,
            &oldpath,
            Some(&newpath),
            &r,
        )
        .await;
        r
    }
}
