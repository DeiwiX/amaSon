//! Carpetas de documentos (RF-102; PI-91, PI-93, P-16).
//!
//! - Cada carpeta raíz pertenece a un departamento; sus subcarpetas heredan ese departamento,
//!   que es el que decide los permisos (P-16). Una carpeta no se mueve a otro departamento.
//! - Crear usa `docs.documentos_crear`; renombrar y mover, `docs.documentos_modificar`; enviar a
//!   la papelera y restaurar, `docs.documentos_dar_baja`; eliminar definitivamente,
//!   `docs.documentos_eliminar` (P-08).
//! - Solo va a la papelera una carpeta sin contenido activo, y solo se elimina una carpeta de la
//!   papelera sin ningún contenido: así nunca se pierde un documento por arrastre (RNF-08).

use chrono::{DateTime, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, Estado};
use crate::repositorio::{self as repo, FilaCarpeta, FiltroCarpetas};
use crate::servicio::{Permisos, ServicioDocs, denegar, dias_de_papelera, prohibido};
use crate::{CODIGO, permiso};

pub(crate) const ENTIDAD: &str = "docs_carpeta";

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

pub(crate) fn carpeta(p: &Permisos, f: FilaCarpeta, dias: i64) -> Carpeta {
    Carpeta {
        id: f.id,
        nombre: f.nombre,
        carpeta_padre_id: f.carpeta_padre_id,
        departamento: p.codigo(f.departamento_id).map(str::to_string),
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
    /// Lista las subcarpetas de una carpeta, o las carpetas raíz, que el actor puede consultar
    /// (permiso `docs.documentos_ver`).
    pub async fn listar_carpetas(
        &self,
        actor: &Sujeto,
        padre: Option<u64>,
    ) -> Resultado<Vec<Carpeta>> {
        let mut conexion = self.pool.acquire().await?;
        let p = Permisos::leer(&mut conexion).await?;
        let departamentos = p.alcance(actor, permiso::DOCUMENTOS_VER);
        if departamentos.as_ref().is_some_and(Vec::is_empty) {
            return Err(prohibido(permiso::DOCUMENTOS_VER));
        }
        if let Some(id) = padre {
            let fila = repo::carpeta_por_id(&mut conexion, id, false)
                .await?
                .ok_or_else(no_encontrada)?;
            if !p.puede(actor, permiso::DOCUMENTOS_VER, fila.departamento_id, false) {
                return Err(prohibido(permiso::DOCUMENTOS_VER));
            }
        }
        let filas = repo::listar_carpetas(
            &mut conexion,
            &FiltroCarpetas {
                padre,
                estado: "activa",
                departamentos: departamentos.as_deref(),
            },
        )
        .await?;
        let dias = dias_de_papelera(&mut conexion).await?;
        Ok(filas.into_iter().map(|f| carpeta(&p, f, dias)).collect())
    }

    /// Códigos de los departamentos de alta cuyos documentos puede consultar el actor (permiso
    /// `docs.documentos_ver`), por código. Son las carpetas de primer nivel del acceso por SFTP.
    pub async fn departamentos_visibles(&self, actor: &Sujeto) -> Resultado<Vec<String>> {
        let mut conexion = self.pool.acquire().await?;
        let p = Permisos::leer(&mut conexion).await?;
        Ok(p.departamentos_de_alta()
            .filter(|d| p.puede(actor, permiso::DOCUMENTOS_VER, Some(d.id), false))
            .map(|d| d.codigo.clone())
            .collect())
    }

    /// Ficha de una carpeta con su ruta y lo que contiene (permiso `docs.documentos_ver`).
    pub async fn consultar_carpeta(&self, actor: &Sujeto, id: u64) -> Resultado<CarpetaConRuta> {
        let mut conexion = self.pool.acquire().await?;
        let p = Permisos::leer(&mut conexion).await?;
        let fila = repo::carpeta_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        if !p.puede(actor, permiso::DOCUMENTOS_VER, fila.departamento_id, false) {
            return Err(prohibido(permiso::DOCUMENTOS_VER));
        }
        let ruta = ruta_de(&mut conexion, &fila).await?;
        let (subcarpetas, documentos) = repo::contenido_de_carpeta(&mut conexion, id, true).await?;
        let dias = dias_de_papelera(&mut conexion).await?;
        Ok(CarpetaConRuta {
            carpeta: carpeta(&p, fila, dias),
            ruta,
            subcarpetas,
            documentos,
        })
    }

    /// Crea una carpeta (permiso `docs.documentos_crear` sobre su departamento).
    pub async fn crear_carpeta(&self, actor: &Sujeto, nueva: &NuevaCarpeta<'_>) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let nombre = dominio::nombre_carpeta(nueva.nombre)?;
        let departamento_id = match nueva.carpeta_padre_id {
            Some(padre_id) => {
                let padre = repo::carpeta_por_id(&mut tx, padre_id, true)
                    .await?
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
        if !p.puede(actor, permiso::DOCUMENTOS_CREAR, departamento_id, false) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "nombre": nombre, "carpeta_padre_id": nueva.carpeta_padre_id }),
                permiso::DOCUMENTOS_CREAR,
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

    /// Renombra o mueve una carpeta dentro de su departamento (permiso
    /// `docs.documentos_modificar`).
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
        if !p.puede(
            actor,
            permiso::DOCUMENTOS_MODIFICAR,
            actual.departamento_id,
            false,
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
        if !esta_activa(&actual) {
            return Err(ErrorNucleo::Conflicto(
                "la carpeta está en la papelera: restáurala antes".into(),
            ));
        }
        let nombre = match cambios.nombre {
            Some(n) => dominio::nombre_carpeta(n)?,
            None => actual.nombre.clone(),
        };
        let padre = cambios.carpeta_padre_id.unwrap_or(actual.carpeta_padre_id);
        if let Some(destino_id) = padre
            && Some(destino_id) != actual.carpeta_padre_id
        {
            let destino = repo::carpeta_por_id(&mut tx, destino_id, false)
                .await?
                .ok_or_else(|| {
                    ErrorNucleo::validacion("carpeta_padre_id", "la carpeta no existe")
                })?;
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

    /// Envía una carpeta vacía a la papelera (permiso `docs.documentos_dar_baja`; PI-93).
    pub async fn enviar_carpeta_a_papelera(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        self.cambiar_estado_carpeta(actor, id, Estado::Papelera)
            .await
    }

    /// Saca una carpeta de la papelera dentro del plazo (permiso `docs.documentos_dar_baja`).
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
        if !p.puede(
            actor,
            permiso::DOCUMENTOS_DAR_BAJA,
            actual.departamento_id,
            false,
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
        if a_papelera == !esta_activa(&actual) {
            return Err(ErrorNucleo::Conflicto(if a_papelera {
                "la carpeta ya está en la papelera".into()
            } else {
                "la carpeta no está en la papelera".into()
            }));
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

    /// Elimina definitivamente una carpeta vacía que está en la papelera (permiso
    /// `docs.documentos_eliminar`; P-08).
    pub async fn eliminar_carpeta(&self, actor: &Sujeto, id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let p = Permisos::leer(&mut tx).await?;
        let actual = repo::carpeta_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        if !p.puede(
            actor,
            permiso::DOCUMENTOS_ELIMINAR,
            actual.departamento_id,
            false,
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
