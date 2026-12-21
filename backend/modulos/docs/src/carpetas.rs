//! Carpetas de documentos (RF-102, RF-149; PI-91, PI-93).
//!
//! - Cada carpeta raíz pertenece a un departamento y sus subcarpetas lo heredan; sirve para los
//!   documentos sensibles y para la auditoría, pero ya no da acceso: lo da el privilegio de la
//!   rama (RF-149, sustituye P-16). Una carpeta no se mueve a otro departamento.
//! - Ver pide el nivel leer; crear una subcarpeta, escribir en la carpeta que la contiene;
//!   renombrar, mover, enviar a la papelera y restaurar, gestionar; eliminar definitivamente,
//!   gestionar y además el permiso `docs.documentos_eliminar` de la matriz (P-08). Las carpetas
//!   raíz solo las crea la administración.
//! - Quien no ve una carpeta recibe 404, como si no existiera (RF-149).
//! - Solo va a la papelera una carpeta sin contenido activo, y solo se elimina una carpeta de la
//!   papelera sin ningún contenido: así nunca se pierde un documento por arrastre (RNF-08).

use chrono::{DateTime, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, Estado};
use crate::privilegios::{self, Nivel};
use crate::repositorio::{self as repo, FilaCarpeta, FiltroCarpetas};
use crate::servicio::{Acceso, Permisos, ServicioDocs, denegar, dias_de_papelera};
use crate::{CODIGO, permiso};

pub(crate) const ENTIDAD: &str = "docs_carpeta";

/// Las carpetas de las zonas de clientes las mantiene la aplicación (RF-150).
const ES_DE_ZONA: &str =
    "es una carpeta de las zonas de clientes: no se renombra, ni se mueve, ni va a la papelera";

/// Profundidad máxima del árbol, para cortar ciclos si alguna vez hubiera datos corruptos.
const PROFUNDIDAD_MAXIMA: usize = 64;

/// Carpeta tal como se muestra.
#[derive(Debug, Clone)]
pub struct Carpeta {
    pub id: u64,
    pub nombre: String,
    pub carpeta_padre_id: Option<u64>,
    /// Código del departamento propietario.
    pub departamento: Option<String>,
    /// `activa` o `papelera`.
    pub estado: String,
    pub en_papelera_desde: Option<DateTime<Utc>>,
    /// Hasta cuándo se puede restaurar, si está en la papelera (PI-93).
    pub recuperable_hasta: Option<DateTime<Utc>>,
    pub creado_en: DateTime<Utc>,
    /// Nivel de privilegio de quien la consulta (RF-149).
    pub nivel: Nivel,
    /// Si es una carpeta de las zonas de clientes (RF-150): `clientes`, `cliente`, `privada` o
    /// `publica`. Esas no se renombran, ni se mueven, ni van a la papelera.
    pub zona: Option<String>,
}

/// Paso de la ruta de una carpeta, de la raíz a ella.
#[derive(Debug, Clone)]
pub struct PasoRuta {
    pub id: u64,
    pub nombre: String,
}

/// Carpeta con su ruta, para la ficha y las migas de pan.
#[derive(Debug, Clone)]
pub struct CarpetaConRuta {
    pub carpeta: Carpeta,
    /// De la raíz a la carpeta, ella incluida.
    pub ruta: Vec<PasoRuta>,
    /// Subcarpetas activas.
    pub subcarpetas: u64,
    /// Documentos activos.
    pub documentos: u64,
}

/// Datos de una carpeta nueva.
#[derive(Debug, Clone)]
pub struct NuevaCarpeta<'a> {
    pub nombre: &'a str,
    /// Carpeta que la contiene. Sin ella, la carpeta es raíz.
    pub carpeta_padre_id: Option<u64>,
    /// Código del departamento propietario: obligatorio en una carpeta raíz; en una subcarpeta,
    /// si se indica, debe ser el de la carpeta que la contiene.
    pub departamento: Option<&'a str>,
}

/// Cambios en una carpeta. Lo que va a `None` no se toca.
#[derive(Debug, Clone, Default)]
pub struct CambiosCarpeta<'a> {
    pub nombre: Option<&'a str>,
    /// `Some(None)`: llevarla a la raíz.
    pub carpeta_padre_id: Option<Option<u64>>,
}

pub(crate) fn carpeta(p: &Permisos, actor: &Sujeto, f: FilaCarpeta, dias: i64) -> Carpeta {
    Carpeta {
        nivel: p.nivel(actor, f.id),
        id: f.id,
        nombre: f.nombre,
        carpeta_padre_id: f.carpeta_padre_id,
        departamento: p.codigo(f.departamento_id).map(str::to_string),
        zona: f.zona,
        recuperable_hasta: f.en_papelera_desde.map(|d| dominio::fin_del_plazo(d, dias)),
        estado: f.estado,
        en_papelera_desde: f.en_papelera_desde,
        creado_en: f.creado_en,
    }
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("carpeta".into())
}

fn esta_activa(f: &FilaCarpeta) -> bool {
    f.estado == "activa"
}

/// Ruta desde la raíz hasta la carpeta, ella incluida.
async fn ruta_de(
    conexion: &mut sqlx::MySqlConnection,
    hoja: &FilaCarpeta,
) -> Resultado<Vec<PasoRuta>> {
    let mut ruta = vec![PasoRuta {
        id: hoja.id,
        nombre: hoja.nombre.clone(),
    }];
    let mut siguiente = hoja.carpeta_padre_id;
    while let Some(id) = siguiente {
        if ruta.len() >= PROFUNDIDAD_MAXIMA {
            return Err(ErrorNucleo::Interno(format!(
                "el árbol de carpetas es demasiado profundo o tiene un ciclo en {id}"
            )));
        }
        let Some(padre) = repo::carpeta_por_id(conexion, id, false).await? else {
            break;
        };
        siguiente = padre.carpeta_padre_id;
        ruta.push(PasoRuta {
            id: padre.id,
            nombre: padre.nombre,
        });
    }
    ruta.reverse();
    Ok(ruta)
}

impl ServicioDocs {
    /// Lista las subcarpetas de una carpeta que el actor puede ver (nivel leer). Sin carpeta,
    /// las de primer nivel que ve: las raíz para la administración; para los demás, cada carpeta
    /// visible cuya carpeta padre no lo es (RF-149).
    pub async fn listar_carpetas(
        &self,
        actor: &Sujeto,
        padre: Option<u64>,
    ) -> Resultado<Vec<Carpeta>> {
        let mut conexion = self.pool.acquire().await?;
        let p = Permisos::leer(&mut conexion).await?;
        p.exigir_uso(actor)?;
        let (padre, ids) = match padre {
            Some(id) => {
                repo::carpeta_por_id(&mut conexion, id, false)
                    .await?
                    .ok_or_else(no_encontrada)?;
                if p.acceso(actor, id, Nivel::Leer) != Acceso::Permitido {
                    return Err(no_encontrada());
                }
                (Some(Some(id)), p.visibles(actor))
            }
            None => (
                if privilegios::es_administracion(actor) {
                    Some(None)
                } else {
                    None
                },
                Some(p.cimas(actor)),
            ),
        };
        let filas = repo::listar_carpetas(
            &mut conexion,
            &FiltroCarpetas {
                padre,
                estado: "activa",
                ids: ids.as_deref(),
            },
        )
        .await?;
        let dias = dias_de_papelera(&mut conexion).await?;
        Ok(filas
            .into_iter()
            .map(|f| carpeta(&p, actor, f, dias))
            .collect())
    }

    /// Códigos de los departamentos de las carpetas de primer nivel que ve el actor. Son las
    /// carpetas de primer nivel del acceso por SFTP.
    pub async fn departamentos_visibles(&self, actor: &Sujeto) -> Resultado<Vec<String>> {
        let mut conexion = self.pool.acquire().await?;
        let p = Permisos::leer(&mut conexion).await?;
        let cimas = p.cimas(actor);
        let filas = repo::listar_carpetas(
            &mut conexion,
            &FiltroCarpetas {
                padre: None,
                estado: "activa",
                ids: Some(&cimas),
            },
        )
        .await?;
        let mut codigos: Vec<String> = filas
            .iter()
            .filter_map(|f| p.codigo(f.departamento_id).map(str::to_string))
            .collect();
        codigos.sort();
        codigos.dedup();
        Ok(codigos)
    }

    /// Ficha de una carpeta con su ruta y lo que contiene (permiso `docs.documentos_ver`).
    pub async fn consultar_carpeta(&self, actor: &Sujeto, id: u64) -> Resultado<CarpetaConRuta> {
        let mut conexion = self.pool.acquire().await?;
        let p = Permisos::leer(&mut conexion).await?;
        let fila = repo::carpeta_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        if p.acceso(actor, id, Nivel::Leer) != Acceso::Permitido {
            return Err(no_encontrada());
        }
        // La ruta empieza en la primera carpeta que ve: de las de arriba, ni el nombre.
        let mut ruta = ruta_de(&mut conexion, &fila).await?;
        let primera = ruta
            .iter()
            .position(|r| p.nivel(actor, r.id) >= Nivel::Leer)
            .unwrap_or(0);
        ruta.drain(..primera);
        let (subcarpetas, documentos) = repo::contenido_de_carpeta(&mut conexion, id, true).await?;
        let dias = dias_de_papelera(&mut conexion).await?;
        Ok(CarpetaConRuta {
            carpeta: carpeta(&p, actor, fila, dias),
            ruta,
            subcarpetas,
            documentos,
        })
    }

    /// Crea una carpeta: una subcarpeta pide escribir en la carpeta que la contiene; una carpeta
    /// raíz solo la crea la administración (RF-149).
    pub async fn crear_carpeta(&self, actor: &Sujeto, nueva: &NuevaCarpeta<'_>) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let nombre = dominio::nombre_carpeta(nueva.nombre)?;
        let departamento_id = match nueva.carpeta_padre_id {
            Some(padre_id) => {
                let padre = repo::carpeta_por_id(&mut tx, padre_id, true)
                    .await?
                    .filter(|c| p.nivel(actor, c.id) >= Nivel::Leer)
                    .ok_or_else(|| {
                        ErrorNucleo::validacion("carpeta_padre_id", "la carpeta no existe")
                    })?;
                if let Some(codigo) = nueva.departamento
                    && p.codigo(padre.departamento_id)
                        .is_none_or(|d| !d.eq_ignore_ascii_case(codigo.trim()))
                {
                    return Err(ErrorNucleo::validacion(
                        "departamento",
                        "una subcarpeta es del departamento de la carpeta que la contiene",
                    ));
                }
                if !esta_activa(&padre) {
                    return Err(ErrorNucleo::Conflicto(
                        "la carpeta que la contendría está en la papelera".into(),
                    ));
                }
                padre.departamento_id
            }
            None => {
                let codigo = nueva.departamento.ok_or_else(|| {
                    ErrorNucleo::validacion(
                        "departamento",
                        "una carpeta raíz necesita el departamento propietario",
                    )
                })?;
                Some(
                    p.de_alta(codigo)
                        .ok_or_else(|| {
                            ErrorNucleo::validacion("departamento", "el departamento no existe")
                        })?
                        .id,
                )
            }
        };
        let permitido = match nueva.carpeta_padre_id {
            Some(padre_id) => p.acceso(actor, padre_id, Nivel::Escribir) == Acceso::Permitido,
            None => privilegios::es_administracion(actor),
        };
        if !permitido {
            let falta = if nueva.carpeta_padre_id.is_some() {
                Nivel::Escribir
            } else {
                Nivel::Gestionar
            };
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "nombre": nombre, "carpeta_padre_id": nueva.carpeta_padre_id }),
                falta.como_permiso(),
            )
            .await);
        }
        if repo::nombre_de_carpeta_ocupado(&mut tx, nueva.carpeta_padre_id, &nombre, None).await? {
            return Err(ErrorNucleo::Conflicto(
                "ya hay una carpeta con ese nombre en ese sitio (puede estar en la papelera)"
                    .into(),
            ));
        }
        let id = repo::crear_carpeta(
            &mut tx,
            &nombre,
            nueva.carpeta_padre_id,
            departamento_id,
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento_id)
                .con_despues(json!({
                    "nombre": nombre,
                    "carpeta_padre_id": nueva.carpeta_padre_id,
                    "departamento": p.codigo(departamento_id),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Renombra o mueve una carpeta dentro de su departamento: pide gestionar la carpeta y, si
    /// se mueve, escribir en la de destino (RF-149).
    pub async fn modificar_carpeta(
        &self,
        actor: &Sujeto,
        id: u64,
        cambios: &CambiosCarpeta<'_>,
    ) -> Resultado<()> {
        if cambios.nombre.is_none() && cambios.carpeta_padre_id.is_none() {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica al menos un dato que cambiar",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let actual = repo::carpeta_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        match p.acceso(actor, id, Nivel::Gestionar) {
            Acceso::Oculta => return Err(no_encontrada()),
            Acceso::Insuficiente => {
                return Err(denegar(
                    tx,
                    actor,
                    Accion::Modificacion,
                    ENTIDAD,
                    Some(id),
                    json!({ "cambio": "modificar" }),
                    Nivel::Gestionar.como_permiso(),
                )
                .await);
            }
            Acceso::Permitido => {}
        }
        if !esta_activa(&actual) {
            return Err(ErrorNucleo::Conflicto(
                "la carpeta está en la papelera: restáurala antes".into(),
            ));
        }
        if actual.zona.is_some() {
            return Err(ErrorNucleo::Conflicto(ES_DE_ZONA.into()));
        }
        let nombre = match cambios.nombre {
            Some(n) => dominio::nombre_carpeta(n)?,
            None => actual.nombre.clone(),
        };
        let padre = cambios.carpeta_padre_id.unwrap_or(actual.carpeta_padre_id);
        if padre.is_none()
            && actual.carpeta_padre_id.is_some()
            && !privilegios::es_administracion(actor)
        {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "mover", "carpeta_padre_id": null }),
                Nivel::Gestionar.como_permiso(),
            )
            .await);
        }
        if let Some(destino_id) = padre
            && Some(destino_id) != actual.carpeta_padre_id
        {
            let destino = repo::carpeta_por_id(&mut tx, destino_id, false)
                .await?
                .filter(|c| p.nivel(actor, c.id) >= Nivel::Leer)
                .ok_or_else(|| {
                    ErrorNucleo::validacion("carpeta_padre_id", "la carpeta no existe")
                })?;
            if p.nivel(actor, destino_id) < Nivel::Escribir {
                return Err(denegar(
                    tx,
                    actor,
                    Accion::Modificacion,
                    ENTIDAD,
                    Some(id),
                    json!({ "cambio": "mover", "carpeta_padre_id": destino_id }),
                    Nivel::Escribir.como_permiso(),
                )
                .await);
            }
            if destino.departamento_id != actual.departamento_id {
                return Err(ErrorNucleo::validacion(
                    "carpeta_padre_id",
                    "una carpeta no se puede mover a otro departamento",
                ));
            }
            if !esta_activa(&destino) {
                return Err(ErrorNucleo::Conflicto(
                    "la carpeta de destino está en la papelera".into(),
                ));
            }
            if ruta_de(&mut tx, &destino).await?.iter().any(|r| r.id == id) {
                return Err(ErrorNucleo::validacion(
                    "carpeta_padre_id",
                    "una carpeta no se puede mover dentro de sí misma",
                ));
            }
        }
        if (nombre != actual.nombre || padre != actual.carpeta_padre_id)
            && repo::nombre_de_carpeta_ocupado(&mut tx, padre, &nombre, Some(id)).await?
        {
            return Err(ErrorNucleo::Conflicto(
                "ya hay una carpeta con ese nombre en ese sitio (puede estar en la papelera)"
                    .into(),
            ));
        }
        repo::modificar_carpeta(&mut tx, id, &nombre, padre, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(actual.departamento_id)
                .con_antes(
                    json!({ "nombre": actual.nombre, "carpeta_padre_id": actual.carpeta_padre_id }),
                )
                .con_despues(json!({ "nombre": nombre, "carpeta_padre_id": padre })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Envía una carpeta vacía a la papelera (nivel gestionar; PI-93).
    pub async fn enviar_carpeta_a_papelera(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        self.cambiar_estado_carpeta(actor, id, Estado::Papelera)
            .await
    }

    /// Saca una carpeta de la papelera dentro del plazo (nivel gestionar).
    pub async fn restaurar_carpeta(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        self.cambiar_estado_carpeta(actor, id, Estado::Activo).await
    }

    async fn cambiar_estado_carpeta(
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
        let actual = repo::carpeta_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        match p.acceso(actor, id, Nivel::Gestionar) {
            Acceso::Oculta => return Err(no_encontrada()),
            Acceso::Insuficiente => {
                return Err(denegar(
                    tx,
                    actor,
                    accion,
                    ENTIDAD,
                    Some(id),
                    json!({ "cambio": if a_papelera { "papelera" } else { "restaurar" } }),
                    Nivel::Gestionar.como_permiso(),
                )
                .await);
            }
            Acceso::Permitido => {}
        }
        if a_papelera == !esta_activa(&actual) {
            return Err(ErrorNucleo::Conflicto(if a_papelera {
                "la carpeta ya está en la papelera".into()
            } else {
                "la carpeta no está en la papelera".into()
            }));
        }
        if a_papelera && actual.zona.is_some() {
            return Err(ErrorNucleo::Conflicto(ES_DE_ZONA.into()));
        }
        if a_papelera {
            let (carpetas, documentos) = repo::contenido_de_carpeta(&mut tx, id, true).await?;
            if carpetas + documentos > 0 {
                return Err(ErrorNucleo::Conflicto(
                    "la carpeta tiene contenido: envíalo antes a la papelera o muévelo".into(),
                ));
            }
        } else {
            let dias = dias_de_papelera(&mut tx).await?;
            if let Some(desde) = actual.en_papelera_desde
                && dominio::plazo_vencido(desde, dias, chrono::Utc::now())
            {
                return Err(ErrorNucleo::Conflicto(
                    "ha vencido el plazo para restaurar la carpeta".into(),
                ));
            }
            if let Some(padre_id) = actual.carpeta_padre_id
                && repo::carpeta_por_id(&mut tx, padre_id, false)
                    .await?
                    .is_some_and(|padre| !esta_activa(&padre))
            {
                return Err(ErrorNucleo::Conflicto(
                    "la carpeta que la contiene está en la papelera: restáurala antes".into(),
                ));
            }
        }
        repo::cambiar_estado_carpeta(&mut tx, id, a_papelera, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(actual.departamento_id)
                .con_antes(json!({ "estado": actual.estado }))
                .con_despues(json!({ "estado": if a_papelera { "papelera" } else { "activa" } })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Elimina definitivamente una carpeta vacía que está en la papelera (nivel gestionar y
    /// permiso `docs.documentos_eliminar`; P-08).
    pub async fn eliminar_carpeta(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let actual = repo::carpeta_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let acceso = p.acceso(actor, id, Nivel::Gestionar);
        if acceso == Acceso::Oculta {
            return Err(no_encontrada());
        }
        let matriz = p.puede(
            actor,
            permiso::DOCUMENTOS_ELIMINAR,
            actual.departamento_id,
            false,
        );
        if acceso != Acceso::Permitido || !matriz {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(id),
                json!({ "cambio": "eliminar" }),
                if matriz {
                    Nivel::Gestionar.como_permiso()
                } else {
                    permiso::DOCUMENTOS_ELIMINAR
                },
            )
            .await);
        }
        if esta_activa(&actual) {
            return Err(ErrorNucleo::Conflicto(
                "envía antes la carpeta a la papelera".into(),
            ));
        }
        let (carpetas, documentos) = repo::contenido_de_carpeta(&mut tx, id, false).await?;
        if carpetas + documentos > 0 {
            return Err(ErrorNucleo::Conflicto(
                "la carpeta aún contiene carpetas o documentos (también en la papelera)".into(),
            ));
        }
        repo::eliminar_carpeta(&mut tx, id).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(actual.departamento_id)
                .con_antes(json!({
                    "nombre": actual.nombre,
                    "carpeta_padre_id": actual.carpeta_padre_id,
                    "departamento": p.codigo(actual.departamento_id),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
