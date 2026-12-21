//! Zona de documentos de cada cliente o empresa (RF-150, RN-28; §8.1 punto 14).
//!
//! Cada cliente tiene su carpeta dentro de «Clientes y empresas», con dos partes:
//! - **Privada**: solo para amaSón. El cliente no la ve nunca.
//! - **Pública**: el cliente sube ahí sus archivos (por ejemplo, una factura escaneada) y ve
//!   solo los que ha subido él. Lo que amaSón guarde en ella no lo ve el cliente. El cliente no
//!   crea carpetas: sube a la parte pública o a las subcarpetas que prepare amaSón.
//!
//! Y, desde su primera compra, una tercera:
//! - **Facturas**: la crea la aplicación y guarda en ella el PDF de cada factura que se le emite
//!   (petición del Product Owner del 21 dic 2026). El cliente la ve en «Mis documentos» y
//!   descarga sus facturas, pero no las cambia ni las borra: no son archivos suyos y RN-28 no se
//!   les aplica. Las guarda el módulo de facturación ([`asegurar_carpeta_de_facturas`]).
//!
//! El cliente puede cambiar o borrar un archivo suyo durante [`MINUTOS_PARA_CAMBIAR`] minutos
//! desde que lo subió; después solo puede hacerlo un responsable de amaSón, desde la gestión
//! documental, a petición del cliente (RN-28). Borrar es enviar a la papelera (PI-93, RNF-08).
//!
//! Dentro de amaSón, las carpetas de las zonas son carpetas normales: las ve y las usa quien
//! tenga privilegio en ellas (RF-149). Al principio solo administración; los demás, cuando se
//! les dé privilegio en «Clientes y empresas» o en la carpeta de un cliente. Las carpetas de
//! las zonas las mantiene la aplicación: no se renombran, ni se mueven, ni van a la papelera.
//!
//! El cliente es una ficha del módulo terceros, que depende de este. Por eso estos casos de
//! uso no la buscan: la reciben ya resuelta de quien los llama (el crate `api`).
//!
//! [PROPUESTA · RF-150] La zona se crea sola la primera vez que el cliente entra en «Mis
//! documentos» o que alguien de amaSón la abre desde la ficha del cliente. De momento solo hay
//! zonas para las fichas de cliente (también las empresas que venden en el Marketplace); las de
//! proveedores y colaboradores quedan para más adelante.

use std::collections::HashSet;

use chrono::{DateTime, Duration, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::documentos::{
    Descarga, ENTIDAD as ENTIDAD_DOCUMENTO, con_fichero, contenido_no_vacio, leer_comprobando,
};
use crate::dominio;
use crate::privilegios::{self, Nivel};
use crate::repositorio::{self as repo, DatosDocumento, DatosVersion, FilaDocumento};
use crate::servicio::{Permisos, ServicioDocs, denegar, prohibido};
use crate::{CODIGO, permiso};

const ENTIDAD_CARPETA: &str = crate::carpetas::ENTIDAD;

/// Minutos que tiene el cliente para cambiar o borrar lo que ha subido (RN-28).
pub const MINUTOS_PARA_CAMBIAR: i64 = 30;

/// Nombre de la carpeta raíz de las zonas.
pub const NOMBRE_RAIZ: &str = "Clientes y empresas";
const NOMBRE_PRIVADA: &str = "Privada";
const NOMBRE_PUBLICA: &str = "Pública";
/// Nombre de la carpeta de las facturas del cliente, dentro de la suya.
pub const NOMBRE_FACTURAS: &str = "Facturas";

/// Datos de la ficha del cliente, ya resueltos por quien llama.
#[derive(Debug, Clone, Copy)]
pub struct ClienteDeZona<'a> {
    pub id: u64,
    /// `CLI-000123`.
    pub codigo: &'a str,
    /// Nombre y apellidos, o razón social.
    pub nombre: &'a str,
}

/// Carpetas de la zona de un cliente.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Zona {
    /// La del cliente, que contiene las dos partes.
    pub carpeta_id: u64,
    pub privada_id: u64,
    pub publica_id: u64,
}

/// Carpeta de la parte pública a la que el cliente puede subir.
#[derive(Debug, Clone)]
pub struct CarpetaDeZona {
    pub id: u64,
    pub nombre: String,
    /// `None` en la propia parte pública.
    pub carpeta_padre_id: Option<u64>,
}

/// Archivo que el cliente ha subido a su zona.
#[derive(Debug, Clone)]
pub struct ArchivoDeZona {
    pub id: u64,
    pub nombre: String,
    pub carpeta_id: u64,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
    pub version_actual: u32,
    pub creado_en: DateTime<Utc>,
    pub actualizado_en: Option<DateTime<Utc>>,
    /// Hasta cuándo lo puede cambiar o borrar él mismo (RN-28).
    pub cambiable_hasta: DateTime<Utc>,
}

/// Factura del cliente guardada en su carpeta de facturas. Solo se consulta y se descarga.
#[derive(Debug, Clone)]
pub struct FacturaDeZona {
    pub id: u64,
    pub nombre: String,
    pub tipo_mime: String,
    pub tamano_bytes: u64,
    pub creado_en: DateTime<Utc>,
}

/// Lo que el cliente ve de su zona.
#[derive(Debug, Clone)]
pub struct MiZona {
    pub publica_id: u64,
    /// La parte pública y sus subcarpetas activas, ordenadas por nombre.
    pub carpetas: Vec<CarpetaDeZona>,
    /// Lo que ha subido él, del más reciente al más antiguo.
    pub archivos: Vec<ArchivoDeZona>,
    pub minutos_para_cambiar: i64,
    /// Su carpeta de facturas, si ya ha comprado alguna vez.
    pub facturas_id: Option<u64>,
    /// Sus facturas, de la más reciente a la más antigua.
    pub facturas: Vec<FacturaDeZona>,
}

fn cambiable_hasta(subido: DateTime<Utc>) -> DateTime<Utc> {
    subido + Duration::minutes(MINUTOS_PARA_CAMBIAR)
}

fn archivo(f: FilaDocumento) -> ArchivoDeZona {
    ArchivoDeZona {
        cambiable_hasta: cambiable_hasta(f.creado_en),
        id: f.id,
        nombre: f.nombre,
        carpeta_id: f.carpeta_id.unwrap_or_default(),
        tipo_mime: f.tipo_mime,
        tamano_bytes: f.tamano_bytes.unwrap_or(0),
        version_actual: f.version_actual,
        creado_en: f.creado_en,
        actualizado_en: f.actualizado_en,
    }
}

fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("documento".into())
}

/// Nombre de la carpeta del cliente: «Nombre (CLI-000123)», recortado al máximo permitido.
fn nombre_de_carpeta_de_cliente(cliente: &ClienteDeZona<'_>) -> Resultado<String> {
    let codigo = format!(" ({})", cliente.codigo.trim());
    let maximo = 150usize.saturating_sub(codigo.chars().count());
    let nombre: String = cliente.nombre.trim().chars().take(maximo).collect();
    dominio::nombre_carpeta(&format!("{}{codigo}", nombre.trim_end()))
}

/// «factura.pdf» → «factura (2).pdf», hasta encontrar un nombre libre en la carpeta. El cliente
/// no ve lo que hay de otros, así que no se le dice que el nombre estaba ocupado.
async fn nombre_libre(
    conexion: &mut MySqlConnection,
    carpeta: u64,
    nombre: &str,
) -> Resultado<String> {
    if !repo::nombre_de_documento_ocupado(conexion, carpeta, nombre, None).await? {
        return Ok(nombre.to_string());
    }
    let (base, extension) = match nombre.rfind('.') {
        Some(i) if i > 0 => (&nombre[..i], &nombre[i..]),
        _ => (nombre, ""),
    };
    for n in 2..1000 {
        let candidato = dominio::nombre_documento(&format!("{base} ({n}){extension}"))?;
        if !repo::nombre_de_documento_ocupado(conexion, carpeta, &candidato, None).await? {
            return Ok(candidato);
        }
    }
    Err(ErrorNucleo::Conflicto(
        "hay demasiados archivos con ese nombre: cámbialo".into(),
    ))
}

/// Carpeta de zona; si no existe, la crea y lo apunta en la auditoría a nombre de `usuario`.
async fn asegurar_carpeta(
    conexion: &mut MySqlConnection,
    usuario: u64,
    zona: &str,
    cliente_id: Option<u64>,
    padre: Option<u64>,
    nombre: &str,
) -> Resultado<u64> {
    if let Some(c) = repo::carpeta_de_zona(conexion, zona, cliente_id, true).await? {
        return Ok(c.id);
    }
    if zona == "clientes"
        && let Some(c) = repo::carpeta_raiz_por_nombre(conexion, nombre).await?
    {
        repo::marcar_raiz_de_zonas(conexion, c.id).await?;
        return Ok(c.id);
    }
    let id =
        repo::crear_carpeta_de_zona(conexion, nombre, padre, zona, cliente_id, usuario).await?;
    auditoria::registrar(
        conexion,
        &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_CARPETA)
            .con_usuario(usuario)
            .con_entidad_id(id)
            .con_despues(json!({
                "nombre": nombre,
                "carpeta_padre_id": padre,
                "zona": zona,
                "cliente_id": cliente_id,
            })),
    )
    .await?;
    Ok(id)
}

/// Crea, si falta, la zona del cliente con sus dos partes.
async fn asegurar_zona(
    conexion: &mut MySqlConnection,
    usuario: u64,
    cliente: &ClienteDeZona<'_>,
) -> Resultado<Zona> {
    let raiz = asegurar_carpeta(conexion, usuario, "clientes", None, None, NOMBRE_RAIZ).await?;
    let nombre = nombre_de_carpeta_de_cliente(cliente)?;
    let carpeta_id = asegurar_carpeta(
        conexion,
        usuario,
        "cliente",
        Some(cliente.id),
        Some(raiz),
        &nombre,
    )
    .await?;
    let privada_id = asegurar_carpeta(
        conexion,
        usuario,
        "privada",
        Some(cliente.id),
        Some(carpeta_id),
        NOMBRE_PRIVADA,
    )
    .await?;
    let publica_id = asegurar_carpeta(
        conexion,
        usuario,
        "publica",
        Some(cliente.id),
        Some(carpeta_id),
        NOMBRE_PUBLICA,
    )
    .await?;
    Ok(Zona {
        carpeta_id,
        privada_id,
        publica_id,
    })
}

/// Crea, si falta, la carpeta «Facturas» de la zona del cliente (y la zona, si tampoco
/// existe) y devuelve su identificador. La usa facturación al comprar el cliente (RF-150,
/// petición del 21 dic 2026); `usuario` es quien la provoca, normalmente el propio cliente.
/// No comprueba permisos.
pub async fn asegurar_carpeta_de_facturas(
    conexion: &mut MySqlConnection,
    usuario: u64,
    cliente: &ClienteDeZona<'_>,
) -> Resultado<u64> {
    let zona = asegurar_zona(conexion, usuario, cliente).await?;
    asegurar_carpeta(
        conexion,
        usuario,
        "facturas",
        Some(cliente.id),
        Some(zona.carpeta_id),
        NOMBRE_FACTURAS,
    )
    .await
}

/// Nombres de los documentos activos de la carpeta de facturas del cliente (vacío si aún no la
/// tiene), para no volver a guardar una factura que ya está.
pub async fn nombres_en_facturas(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<HashSet<String>> {
    let Some(c) = repo::carpeta_de_zona(conexion, "facturas", Some(cliente_id), false).await?
    else {
        return Ok(HashSet::new());
    };
    Ok(repo::documentos_activos_de_carpeta(conexion, c.id)
        .await?
        .into_iter()
        .map(|d| d.nombre)
        .collect())
}

/// La parte pública y sus subcarpetas activas.
async fn carpetas_publicas(
    conexion: &mut MySqlConnection,
    publica_id: u64,
) -> Resultado<Vec<CarpetaDeZona>> {
    let arbol = repo::arbol_de_carpetas(conexion).await?;
    let mut ids = vec![publica_id];
    let mut vistos: HashSet<u64> = HashSet::from([publica_id]);
    let mut i = 0;
    while i < ids.len() {
        let padre = ids[i];
        for (id, p) in &arbol {
            if *p == Some(padre) && vistos.insert(*id) {
                ids.push(*id);
            }
        }
        i += 1;
    }
    let filas = repo::listar_carpetas(
        conexion,
        &repo::FiltroCarpetas {
            padre: None,
            estado: "activa",
            ids: Some(&ids),
        },
    )
    .await?;
    // Una subcarpeta dentro de otra que está en la papelera tampoco vale.
    let activas: HashSet<u64> = filas.iter().map(|f| f.id).collect();
    let mut carpetas: Vec<CarpetaDeZona> = filas
        .into_iter()
        .filter(|f| f.id == publica_id || f.carpeta_padre_id.is_some_and(|p| activas.contains(&p)))
        .map(|f| CarpetaDeZona {
            carpeta_padre_id: if f.id == publica_id {
                None
            } else {
                f.carpeta_padre_id
            },
            id: f.id,
            nombre: f.nombre,
        })
        .collect();
    // Hasta que no se quite lo que cuelga de una carpeta descartada, puede quedar algo suelto.
    loop {
        let presentes: HashSet<u64> = carpetas.iter().map(|c| c.id).collect();
        let antes = carpetas.len();
        carpetas.retain(|c| c.carpeta_padre_id.is_none_or(|p| presentes.contains(&p)));
        if carpetas.len() == antes {
            break;
        }
    }
    Ok(carpetas)
}

impl ServicioDocs {
    /// Abre (y crea si falta) la zona de documentos de un cliente, para la gente de amaSón.
    /// Crearla pide ser administración o poder escribir en «Clientes y empresas»; si ya existe,
    /// basta con verla (RF-149). Devuelve sus carpetas.
    pub async fn zona_de_cliente(
        &self,
        actor: &Sujeto,
        cliente: &ClienteDeZona<'_>,
    ) -> Resultado<Zona> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        p.exigir_uso(actor)?;
        if let Some(c) = repo::carpeta_de_zona(&mut tx, "cliente", Some(cliente.id), false).await? {
            if p.nivel(actor, c.id) < Nivel::Leer {
                return Err(ErrorNucleo::NoEncontrado("zona de documentos".into()));
            }
        } else {
            let raiz = repo::carpeta_de_zona(&mut tx, "clientes", None, false).await?;
            let puede = privilegios::es_administracion(actor)
                || raiz.is_some_and(|r| p.nivel(actor, r.id) >= Nivel::Escribir);
            if !puede {
                return Err(denegar(
                    tx,
                    actor,
                    Accion::Alta,
                    ENTIDAD_CARPETA,
                    None,
                    json!({ "zona": "cliente", "cliente_id": cliente.id }),
                    Nivel::Escribir.como_permiso(),
                )
                .await);
            }
        }
        let zona = asegurar_zona(&mut tx, actor.usuario_id, cliente).await?;
        tx.commit().await?;
        Ok(zona)
    }

    /// Exige al cliente el permiso de su zona (`docs.mi_zona_usar`).
    async fn exigir_mi_zona(
        &self,
        conexion: &mut MySqlConnection,
        actor: &Sujeto,
    ) -> Resultado<()> {
        let p = Permisos::leer(conexion).await?;
        if p.tiene(actor, permiso::MI_ZONA_USAR) {
            Ok(())
        } else {
            Err(prohibido(permiso::MI_ZONA_USAR))
        }
    }

    /// Comprueba el permiso de la zona antes de buscar la ficha del cliente, para que a quien no
    /// lo tiene le llegue 403 y no 404 (RNF-05).
    pub async fn puede_usar_mi_zona(&self, actor: &Sujeto) -> Resultado<()> {
        let mut conexion = self.pool.acquire().await?;
        self.exigir_mi_zona(&mut conexion, actor).await
    }

    /// Lo que el cliente ve de su zona: la parte pública, sus subcarpetas, los archivos que ha
    /// subido él y sus facturas (RF-150). La zona se crea si falta; la carpeta de facturas, no:
    /// la crea la primera compra.
    pub async fn mi_zona(&self, actor: &Sujeto, cliente: &ClienteDeZona<'_>) -> Resultado<MiZona> {
        let mut tx = self.pool.begin().await?;
        self.exigir_mi_zona(&mut tx, actor).await?;
        let zona = asegurar_zona(&mut tx, actor.usuario_id, cliente).await?;
        let carpetas = carpetas_publicas(&mut tx, zona.publica_id).await?;
        let ids: Vec<u64> = carpetas.iter().map(|c| c.id).collect();
        let archivos = repo::documentos_subidos_por(&mut tx, &ids, actor.usuario_id)
            .await?
            .into_iter()
            .map(archivo)
            .collect();
        let carpeta_facturas =
            repo::carpeta_de_zona(&mut tx, "facturas", Some(cliente.id), false).await?;
        let facturas = match &carpeta_facturas {
            Some(c) => repo::documentos_activos_de_carpeta(&mut tx, c.id)
                .await?
                .into_iter()
                .map(|f| FacturaDeZona {
                    id: f.id,
                    nombre: f.nombre,
                    tipo_mime: f.tipo_mime,
                    tamano_bytes: f.tamano_bytes.unwrap_or(0),
                    creado_en: f.creado_en,
                })
                .collect(),
            None => Vec::new(),
        };
        tx.commit().await?;
        Ok(MiZona {
            publica_id: zona.publica_id,
            carpetas,
            archivos,
            minutos_para_cambiar: MINUTOS_PARA_CAMBIAR,
            facturas_id: carpeta_facturas.map(|c| c.id),
            facturas,
        })
    }

    /// Sube un archivo del cliente a la parte pública de su zona o a una de sus subcarpetas
    /// (RF-150). Si el nombre está ocupado, se le añade un número. Devuelve su identificador.
    pub async fn subir_a_mi_zona(
        &self,
        actor: &Sujeto,
        cliente: &ClienteDeZona<'_>,
        carpeta_id: Option<u64>,
        nombre: &str,
        tipo_mime: Option<&str>,
        contenido: Vec<u8>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        self.exigir_mi_zona(&mut tx, actor).await?;
        let zona = asegurar_zona(&mut tx, actor.usuario_id, cliente).await?;
        let carpetas = carpetas_publicas(&mut tx, zona.publica_id).await?;
        let destino = carpeta_id.unwrap_or(zona.publica_id);
        if !carpetas.iter().any(|c| c.id == destino) {
            return Err(ErrorNucleo::validacion(
                "carpeta_id",
                "la carpeta no existe",
            ));
        }
        let nombre = dominio::nombre_documento(nombre)?;
        let tipo_mime = dominio::tipo_mime(tipo_mime)?;
        contenido_no_vacio(&contenido)?;
        let nombre = nombre_libre(&mut tx, destino, &nombre).await?;
        let id = repo::crear_documento(
            &mut tx,
            &DatosDocumento {
                nombre: &nombre,
                carpeta_id: Some(destino),
                departamento_id: None,
                tipo_mime: &tipo_mime,
                sensible: false,
                propiedades: None,
            },
            Some(actor.usuario_id),
        )
        .await?;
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
                    comentario: Some("Subido por el cliente"),
                },
                Some(actor.usuario_id),
            )
            .await?;
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_DOCUMENTO)
                    .con_usuario(actor.usuario_id)
                    .con_entidad_id(id)
                    .con_despues(json!({
                        "nombre": nombre,
                        "carpeta_id": destino,
                        "tipo_mime": tipo_mime,
                        "version": 1,
                        "tamano_bytes": tamano,
                        "hash_sha256": huella,
                        "zona_cliente_id": cliente.id,
                    })),
            )
            .await?;
            tx.commit().await?;
            Ok(id)
        })
        .await
    }

    /// Un archivo que el cliente subió a la parte pública de su zona; si no, para él no existe.
    /// Sus facturas también las puede abrir (`para_leer`), pero no cambiarlas ni borrarlas.
    async fn archivo_propio(
        &self,
        conexion: &mut MySqlConnection,
        actor: &Sujeto,
        cliente: &ClienteDeZona<'_>,
        id: u64,
        para_leer: bool,
    ) -> Resultado<FilaDocumento> {
        self.exigir_mi_zona(conexion, actor).await?;
        if let Some(facturas) =
            repo::carpeta_de_zona(conexion, "facturas", Some(cliente.id), false).await?
            && let Some(d) = repo::documento_por_id(conexion, id, true)
                .await?
                .filter(|d| d.estado == "activo" && d.carpeta_id == Some(facturas.id))
        {
            if para_leer {
                return Ok(d);
            }
            return Err(ErrorNucleo::Conflicto(
                "las facturas las guarda amaSón: no se pueden cambiar ni borrar".into(),
            ));
        }
        let Some(publica) =
            repo::carpeta_de_zona(conexion, "publica", Some(cliente.id), false).await?
        else {
            return Err(no_encontrado());
        };
        let carpetas = carpetas_publicas(conexion, publica.id).await?;
        repo::documento_por_id(conexion, id, true)
            .await?
            .filter(|d| {
                d.estado == "activo"
                    && d.creado_por == Some(actor.usuario_id)
                    && d.carpeta_id
                        .is_some_and(|c| carpetas.iter().any(|x| x.id == c))
            })
            .ok_or_else(no_encontrado)
    }

    /// Exige que no haya pasado el plazo de RN-28; si ha pasado, lo apunta y responde 403.
    async fn exigir_plazo<'t>(
        &self,
        tx: sqlx::Transaction<'t, sqlx::MySql>,
        actor: &Sujeto,
        fila: &FilaDocumento,
        cambio: &str,
    ) -> Resultado<sqlx::Transaction<'t, sqlx::MySql>> {
        if Utc::now() <= cambiable_hasta(fila.creado_en) {
            return Ok(tx);
        }
        let error = denegar(
            tx,
            actor,
            Accion::Modificacion,
            ENTIDAD_DOCUMENTO,
            Some(fila.id),
            json!({ "cambio": cambio, "motivo": "plazo de RN-28 vencido" }),
            permiso::MI_ZONA_USAR,
        )
        .await;
        Err(match error {
            ErrorNucleo::Prohibido { .. } => ErrorNucleo::Conflicto(format!(
                "han pasado más de {MINUTOS_PARA_CAMBIAR} minutos desde que lo subiste: \
                 pide el cambio a un responsable de amaSón"
            )),
            otro => otro,
        })
    }

    /// Descarga un archivo que el cliente subió a su zona, o una de sus facturas.
    pub async fn descargar_de_mi_zona(
        &self,
        actor: &Sujeto,
        cliente: &ClienteDeZona<'_>,
        id: u64,
    ) -> Resultado<Descarga> {
        let mut tx = self.pool.begin().await?;
        let fila = self
            .archivo_propio(&mut tx, actor, cliente, id, true)
            .await?;
        let v = repo::version(&mut tx, id, fila.version_actual)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("versión".into()))?;
        let contenido = leer_comprobando(&self.almacen, &v).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Descarga, ENTIDAD_DOCUMENTO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_despues(json!({ "version": fila.version_actual })),
        )
        .await?;
        tx.commit().await?;
        Ok(Descarga {
            nombre: fila.nombre,
            tipo_mime: fila.tipo_mime,
            numero: fila.version_actual,
            hash_sha256: v.hash_sha256,
            contenido,
        })
    }

    /// Cambia el nombre de un archivo del cliente dentro del plazo (RN-28).
    pub async fn renombrar_en_mi_zona(
        &self,
        actor: &Sujeto,
        cliente: &ClienteDeZona<'_>,
        id: u64,
        nombre: &str,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let fila = self
            .archivo_propio(&mut tx, actor, cliente, id, false)
            .await?;
        let mut tx = self.exigir_plazo(tx, actor, &fila, "nombre").await?;
        let nombre = dominio::nombre_documento(nombre)?;
        let carpeta = fila.carpeta_id.unwrap_or_default();
        if nombre != fila.nombre
            && repo::nombre_de_documento_ocupado(&mut tx, carpeta, &nombre, Some(id)).await?
        {
            return Err(ErrorNucleo::Conflicto(
                "ese nombre ya está en uso en la carpeta: elige otro".into(),
            ));
        }
        repo::modificar_documento(
            &mut tx,
            id,
            &DatosDocumento {
                nombre: &nombre,
                carpeta_id: fila.carpeta_id,
                departamento_id: fila.departamento_id,
                tipo_mime: &fila.tipo_mime,
                sensible: fila.sensible,
                propiedades: fila.propiedades.as_deref(),
            },
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_DOCUMENTO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_antes(json!({ "nombre": fila.nombre }))
                .con_despues(json!({ "nombre": nombre })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Sustituye el fichero de un archivo del cliente dentro del plazo (RN-28). Se guarda como
    /// versión nueva: la anterior se conserva (RNF-08). Devuelve el número de versión.
    pub async fn sustituir_en_mi_zona(
        &self,
        actor: &Sujeto,
        cliente: &ClienteDeZona<'_>,
        id: u64,
        tipo_mime: Option<&str>,
        contenido: Vec<u8>,
    ) -> Resultado<u32> {
        let mut tx = self.pool.begin().await?;
        let fila = self
            .archivo_propio(&mut tx, actor, cliente, id, false)
            .await?;
        let mut tx = self.exigir_plazo(tx, actor, &fila, "version").await?;
        let tipo_mime = match tipo_mime.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => dominio::tipo_mime(Some(t))?,
            None => fila.tipo_mime.clone(),
        };
        contenido_no_vacio(&contenido)?;
        let numero = fila.version_actual + 1;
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
                    comentario: Some("Sustituido por el cliente"),
                },
                Some(actor.usuario_id),
            )
            .await?;
            repo::fijar_version_actual(&mut tx, id, numero, &tipo_mime, actor.usuario_id).await?;
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_DOCUMENTO)
                    .con_usuario(actor.usuario_id)
                    .con_entidad_id(id)
                    .con_antes(json!({ "version": fila.version_actual }))
                    .con_despues(json!({
                        "version": numero,
                        "tipo_mime": tipo_mime,
                        "tamano_bytes": tamano,
                        "hash_sha256": huella,
                    })),
            )
            .await?;
            tx.commit().await?;
            Ok(numero)
        })
        .await
    }

    /// Envía a la papelera un archivo del cliente dentro del plazo (RN-28). Desde ahí lo puede
    /// recuperar un responsable de amaSón durante el plazo de la papelera (PI-93).
    pub async fn borrar_de_mi_zona(
        &self,
        actor: &Sujeto,
        cliente: &ClienteDeZona<'_>,
        id: u64,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let fila = self
            .archivo_propio(&mut tx, actor, cliente, id, false)
            .await?;
        let mut tx = self.exigir_plazo(tx, actor, &fila, "papelera").await?;
        repo::cambiar_estado_documento(&mut tx, id, true, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Baja, ENTIDAD_DOCUMENTO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_antes(json!({ "estado": "activo" }))
                .con_despues(json!({ "estado": "papelera" })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nombre_de_la_carpeta_lleva_el_codigo_y_cabe() {
        let largo = "x".repeat(400);
        let c = ClienteDeZona {
            id: 1,
            codigo: "CLI-000123",
            nombre: &largo,
        };
        let n = nombre_de_carpeta_de_cliente(&c).expect("válido");
        assert!(n.ends_with(" (CLI-000123)"));
        assert!(n.chars().count() <= 150);
        let c = ClienteDeZona {
            id: 1,
            codigo: "CLI-000007",
            nombre: " Ana Ruiz ",
        };
        assert_eq!(
            nombre_de_carpeta_de_cliente(&c).expect("válido"),
            "Ana Ruiz (CLI-000007)"
        );
    }

    #[test]
    fn el_plazo_es_de_media_hora() {
        let t = Utc::now();
        assert_eq!(cambiable_hasta(t) - t, Duration::minutes(30));
    }
}
