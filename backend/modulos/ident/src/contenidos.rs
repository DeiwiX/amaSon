//! Gestión de los textos e imágenes de la aplicación (RF-140, PI-115; ADR-0012).
//!
//! Los contenidos viven en el núcleo ([`nucleo::contenidos`]); este módulo decide quién los
//! gestiona: quien tenga `ident.contenidos_gestionar` (el administrador, por la matriz aprobada)
//! y el superadministrador. Cada cambio se publica al guardarlo, guarda la versión anterior y
//! queda en la auditoría (RF-106) con el valor de antes y el de después; de las imágenes se
//! apunta la huella, no el fichero.
//!
//! Para que dos personas no se pisen, cada cambio dice qué versión se editó: si ya no es la
//! vigente, se rechaza con un conflicto. Restaurar una versión anterior es un cambio más.
//!
//! La lectura pública de los contenidos (sin sesión) no pasa por aquí: la hace la API
//! directamente con [`nucleo::contenidos::paquete`].

use chrono::{DateTime, Utc};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::contenidos::{self as cont, CambioImagen, Imagen, TipoContenido, VersionAnterior};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::gestion::denegar;
use crate::permisos::{Alcance, MatrizPermisos, Sujeto};
use crate::repositorio as repo;
use crate::roles::{Pagina, Paginacion, paginar};
use crate::servicio::ServicioIdent;
use crate::{CODIGO, permiso};

pub use nucleo::contenidos::{ResumenPantalla, Texto};

/// Ficha de una imagen, sin el fichero.
pub type FichaImagen = Imagen;

/// Filtro de los listados de gestión.
#[derive(Debug, Clone, Default)]
pub struct FiltroContenidos {
    /// Idioma; si falta, el del parámetro `contenidos.idioma_defecto`.
    pub idioma: Option<String>,
    pub pantalla: Option<String>,
    /// Texto que debe aparecer en la clave o en el contenido.
    pub buscar: Option<String>,
}

/// Historial de un contenido.
#[derive(Debug, Clone)]
pub struct Historial {
    pub clave: String,
    pub idioma: String,
    /// Versión vigente, su fecha y quién la guardó (`None` si conserva la inicial).
    pub version_vigente: u32,
    pub actualizado_en: Option<DateTime<Utc>>,
    pub actualizado_por: Option<u64>,
    /// Versiones anteriores, de la más reciente a la más antigua.
    pub anteriores: Pagina<VersionAnterior>,
}

/// Cambio de una imagen. Sin `datos` se conserva el fichero y solo cambia el texto
/// alternativo; sin `texto_alternativo` se conserva el que tenía.
#[derive(Debug, Clone, Default)]
pub struct CambioDeImagen {
    pub datos: Option<Vec<u8>>,
    pub texto_alternativo: Option<String>,
}

fn puede_gestionar(matriz: &MatrizPermisos, actor: &Sujeto) -> bool {
    matriz.alcance(actor, permiso::CONTENIDOS_GESTIONAR) == Alcance::Todos
}

fn prohibido() -> ErrorNucleo {
    ErrorNucleo::Prohibido {
        permiso: permiso::CONTENIDOS_GESTIONAR.to_string(),
    }
}

fn no_encontrado(tipo: TipoContenido) -> ErrorNucleo {
    ErrorNucleo::NoEncontrado(
        match tipo {
            TipoContenido::Texto => "texto",
            TipoContenido::Imagen => "imagen",
        }
        .into(),
    )
}

fn conflicto_de_version(vigente: u32, editada: u32) -> ErrorNucleo {
    ErrorNucleo::Conflicto(format!(
        "alguien ha cambiado este contenido mientras lo editabas (editabas la versión {editada} \
         y la vigente es la {vigente}): recarga, revisa su cambio y vuelve a editar"
    ))
}

/// Idioma pedido o, si falta, el del parámetro; comprobado.
async fn idioma_de(conexion: &mut MySqlConnection, idioma: Option<&str>) -> Resultado<String> {
    match idioma.map(str::trim).filter(|i| !i.is_empty()) {
        Some(i) => {
            cont::validar_idioma(i)?;
            Ok(i.to_string())
        }
        None => cont::idioma_por_defecto(conexion).await,
    }
}

fn foto_texto(t: &Texto) -> Value {
    json!({ "clave": t.clave, "idioma": t.idioma, "version": t.version, "valor": t.valor })
}

fn foto_imagen(i: &Imagen) -> Value {
    json!({
        "clave": i.clave, "idioma": i.idioma, "version": i.version, "tipo_mime": i.tipo_mime,
        "tamano_bytes": i.tamano_bytes, "huella": i.huella,
        "texto_alternativo": i.texto_alternativo,
    })
}

/// Detalle que se apunta cuando se deniega un cambio: la clave solo si cabe en la columna.
fn detalle_denegado(clave: &str) -> Value {
    json!({ "clave": (clave.len() <= cont::LONGITUD_CLAVE).then_some(clave) })
}

impl ServicioIdent {
    async fn exigir_lectura(
        &self,
        conexion: &mut MySqlConnection,
        actor: &Sujeto,
    ) -> Resultado<()> {
        let matriz = MatrizPermisos::new(repo::concesiones(conexion).await?);
        if puede_gestionar(&matriz, actor) {
            Ok(())
        } else {
            Err(prohibido())
        }
    }

    /// Pantallas con contenidos y cuántos tiene cada una (permiso `ident.contenidos_gestionar`).
    pub async fn listar_pantallas_de_contenidos(
        &self,
        actor: &Sujeto,
        idioma: Option<&str>,
    ) -> Resultado<(String, Vec<ResumenPantalla>)> {
        let mut conexion = self.pool.acquire().await?;
        self.exigir_lectura(&mut conexion, actor).await?;
        let idioma = idioma_de(&mut conexion, idioma).await?;
        let pantallas = cont::pantallas(&mut conexion, &idioma).await?;
        Ok((idioma, pantallas))
    }

    /// Textos con todos sus datos, para editarlos (permiso `ident.contenidos_gestionar`).
    pub async fn listar_textos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroContenidos,
    ) -> Resultado<Vec<Texto>> {
        let mut conexion = self.pool.acquire().await?;
        self.exigir_lectura(&mut conexion, actor).await?;
        let (idioma, pantalla, buscar) = preparar_filtro(&mut conexion, filtro).await?;
        cont::buscar_textos(&mut conexion, &idioma, pantalla, buscar).await
    }

    /// Fichas de las imágenes, para editarlas (permiso `ident.contenidos_gestionar`).
    pub async fn listar_imagenes(
        &self,
        actor: &Sujeto,
        filtro: &FiltroContenidos,
    ) -> Resultado<Vec<FichaImagen>> {
        let mut conexion = self.pool.acquire().await?;
        self.exigir_lectura(&mut conexion, actor).await?;
        let (idioma, pantalla, buscar) = preparar_filtro(&mut conexion, filtro).await?;
        cont::buscar_imagenes(&mut conexion, &idioma, pantalla, buscar).await
    }

    /// Cambia un texto (permiso `ident.contenidos_gestionar`). `version` es la que se editó.
    ///
    /// Devuelve el texto como queda. Si el valor no cambia, no se crea versión.
    pub async fn modificar_texto(
        &self,
        actor: &Sujeto,
        clave: &str,
        idioma: Option<&str>,
        valor: &str,
        version: u32,
        motivo: Option<&str>,
    ) -> Resultado<Texto> {
        self.cambiar_texto(actor, clave, idioma, valor, version, motivo, None)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn cambiar_texto(
        &self,
        actor: &Sujeto,
        clave: &str,
        idioma: Option<&str>,
        valor: &str,
        version: u32,
        motivo: Option<&str>,
        restaurada: Option<u32>,
    ) -> Resultado<Texto> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        if !puede_gestionar(&matriz, actor) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                "nucleo_contenido_texto",
                None,
                detalle_denegado(clave),
                permiso::CONTENIDOS_GESTIONAR,
            )
            .await);
        }
        cont::validar_clave("clave", clave, true)?;
        let idioma = idioma_de(&mut tx, idioma).await?;
        let motivo = cont::normalizar_motivo(motivo)?;
        let actual = cont::texto_bloqueando(&mut tx, clave, &idioma)
            .await?
            .ok_or_else(|| no_encontrado(TipoContenido::Texto))?;
        if actual.version != version {
            return Err(conflicto_de_version(actual.version, version));
        }
        let nuevo = cont::validar_texto(valor, &actual)?;
        if nuevo != actual.valor {
            let nueva_version = cont::guardar_texto(
                &mut tx,
                &actual,
                &nuevo,
                actor.usuario_id,
                motivo.as_deref(),
            )
            .await?;
            let mut despues = json!({
                "clave": actual.clave, "idioma": actual.idioma, "version": nueva_version,
                "valor": nuevo, "motivo": motivo,
            });
            if let Some(n) = restaurada {
                despues["restaurada_de"] = json!(n);
            }
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Modificacion, "nucleo_contenido_texto")
                    .con_usuario(actor.usuario_id)
                    .con_entidad_id(actual.id)
                    .con_antes(foto_texto(&actual))
                    .con_despues(despues),
            )
            .await?;
        }
        let guardado = cont::texto(&mut tx, clave, &idioma)
            .await?
            .ok_or_else(|| no_encontrado(TipoContenido::Texto))?;
        tx.commit().await?;
        Ok(guardado)
    }

    /// Sustituye una imagen o cambia su texto alternativo (permiso
    /// `ident.contenidos_gestionar`). `version` es la que se editó.
    ///
    /// El fichero se reconoce por su contenido (PNG, JPG, WebP o SVG sin guiones) y no puede
    /// pasar del parámetro `contenidos.imagen_max_bytes`. Devuelve la ficha como queda.
    pub async fn modificar_imagen(
        &self,
        actor: &Sujeto,
        clave: &str,
        idioma: Option<&str>,
        cambio: CambioDeImagen,
        version: u32,
        motivo: Option<&str>,
    ) -> Resultado<FichaImagen> {
        self.cambiar_imagen(actor, clave, idioma, cambio, version, motivo, None)
            .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn cambiar_imagen(
        &self,
        actor: &Sujeto,
        clave: &str,
        idioma: Option<&str>,
        cambio: CambioDeImagen,
        version: u32,
        motivo: Option<&str>,
        restaurada: Option<u32>,
    ) -> Resultado<FichaImagen> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        if !puede_gestionar(&matriz, actor) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                "nucleo_contenido_imagen",
                None,
                detalle_denegado(clave),
                permiso::CONTENIDOS_GESTIONAR,
            )
            .await);
        }
        cont::validar_clave("clave", clave, true)?;
        let idioma = idioma_de(&mut tx, idioma).await?;
        let motivo = cont::normalizar_motivo(motivo)?;
        if cambio.datos.is_none() && cambio.texto_alternativo.is_none() {
            return Err(ErrorNucleo::validacion(
                "fichero",
                "envía una imagen nueva o un texto alternativo",
            ));
        }
        let actual = cont::imagen_bloqueando(&mut tx, clave, &idioma)
            .await?
            .ok_or_else(|| no_encontrado(TipoContenido::Imagen))?;
        if actual.version != version {
            return Err(conflicto_de_version(actual.version, version));
        }
        let texto_alternativo = match &cambio.texto_alternativo {
            Some(t) => cont::normalizar_texto_alternativo(t)?,
            None => actual.texto_alternativo.clone(),
        };
        let analisis = match &cambio.datos {
            Some(d) => {
                let max = cont::imagen_max_bytes(&mut tx).await?;
                Some(cont::analizar_imagen(d, max)?)
            }
            None => None,
        };
        let mismo_fichero = analisis.as_ref().is_none_or(|a| a.huella == actual.huella);
        if mismo_fichero && texto_alternativo == actual.texto_alternativo {
            // Nada que cambiar: no se crea versión.
            tx.commit().await?;
            return Ok(actual);
        }
        let datos = match (&cambio.datos, &analisis) {
            (Some(d), Some(a)) if !mismo_fichero => Some((d.as_slice(), a)),
            _ => None,
        };
        let nueva_version = cont::guardar_imagen(
            &mut tx,
            &actual,
            &CambioImagen {
                datos,
                texto_alternativo: &texto_alternativo,
            },
            actor.usuario_id,
            motivo.as_deref(),
        )
        .await?;
        let guardada = cont::imagen(&mut tx, clave, &idioma)
            .await?
            .ok_or_else(|| no_encontrado(TipoContenido::Imagen))?;
        let mut despues = foto_imagen(&guardada);
        despues["motivo"] = json!(motivo);
        if let Some(n) = restaurada {
            despues["restaurada_de"] = json!(n);
        }
        debug_assert_eq!(guardada.version, nueva_version);
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, "nucleo_contenido_imagen")
                .con_usuario(actor.usuario_id)
                .con_entidad_id(actual.id)
                .con_antes(foto_imagen(&actual))
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok(guardada)
    }

    /// Historial de un texto o una imagen (permiso `ident.contenidos_gestionar`).
    pub async fn historial_de_contenido(
        &self,
        actor: &Sujeto,
        tipo: TipoContenido,
        clave: &str,
        idioma: Option<&str>,
        paginacion: Paginacion,
    ) -> Resultado<Historial> {
        let mut conexion = self.pool.acquire().await?;
        self.exigir_lectura(&mut conexion, actor).await?;
        cont::validar_clave("clave", clave, true)?;
        let idioma = idioma_de(&mut conexion, idioma).await?;
        let (version_vigente, actualizado_en, actualizado_por) = match tipo {
            TipoContenido::Texto => cont::texto(&mut conexion, clave, &idioma)
                .await?
                .map(|t| (t.version, t.actualizado_en, t.actualizado_por)),
            TipoContenido::Imagen => cont::imagen(&mut conexion, clave, &idioma)
                .await?
                .map(|i| (i.version, i.actualizado_en, i.actualizado_por)),
        }
        .ok_or_else(|| no_encontrado(tipo))?;
        let anteriores = cont::versiones_anteriores(&mut conexion, tipo, clave, &idioma).await?;
        Ok(Historial {
            clave: clave.to_string(),
            idioma,
            version_vigente,
            actualizado_en,
            actualizado_por,
            anteriores: paginar(anteriores, paginacion)?,
        })
    }

    /// Imagen de una versión anterior, para verla antes de restaurarla (permiso
    /// `ident.contenidos_gestionar`).
    pub async fn imagen_de_version(
        &self,
        actor: &Sujeto,
        clave: &str,
        idioma: Option<&str>,
        version: u32,
    ) -> Resultado<cont::DatosImagen> {
        let mut conexion = self.pool.acquire().await?;
        self.exigir_lectura(&mut conexion, actor).await?;
        cont::validar_clave("clave", clave, true)?;
        let idioma = idioma_de(&mut conexion, idioma).await?;
        let anterior = cont::imagen_anterior(&mut conexion, clave, &idioma, version)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("versión".into()))?;
        Ok(cont::DatosImagen {
            tipo_mime: anterior.tipo_mime,
            huella: anterior.huella,
            datos: anterior.datos,
        })
    }

    /// Vuelve a poner una versión anterior de un texto (permiso `ident.contenidos_gestionar`).
    ///
    /// Es un cambio más: crea una versión nueva con el valor de la antigua y pasa las mismas
    /// comprobaciones que una edición (longitud y marcadores actuales).
    pub async fn restaurar_texto(
        &self,
        actor: &Sujeto,
        clave: &str,
        idioma: Option<&str>,
        restaurar: u32,
        version: u32,
        motivo: Option<&str>,
    ) -> Resultado<Texto> {
        let valor = {
            let mut conexion = self.pool.acquire().await?;
            let matriz = MatrizPermisos::new(repo::concesiones(&mut conexion).await?);
            if puede_gestionar(&matriz, actor) {
                cont::validar_clave("clave", clave, true)?;
                let idioma = idioma_de(&mut conexion, idioma).await?;
                cont::texto_anterior(&mut conexion, clave, &idioma, restaurar)
                    .await?
                    .ok_or_else(|| ErrorNucleo::NoEncontrado("versión".into()))?
            } else {
                // `cambiar_texto` apunta la denegación.
                String::new()
            }
        };
        let motivo = motivo_de_restauracion(motivo, restaurar);
        self.cambiar_texto(
            actor,
            clave,
            idioma,
            &valor,
            version,
            Some(&motivo),
            Some(restaurar),
        )
        .await
    }

    /// Vuelve a poner una versión anterior de una imagen, con su texto alternativo (permiso
    /// `ident.contenidos_gestionar`). Es un cambio más, como en [`Self::restaurar_texto`].
    pub async fn restaurar_imagen(
        &self,
        actor: &Sujeto,
        clave: &str,
        idioma: Option<&str>,
        restaurar: u32,
        version: u32,
        motivo: Option<&str>,
    ) -> Resultado<FichaImagen> {
        let cambio = {
            let mut conexion = self.pool.acquire().await?;
            let matriz = MatrizPermisos::new(repo::concesiones(&mut conexion).await?);
            if puede_gestionar(&matriz, actor) {
                cont::validar_clave("clave", clave, true)?;
                let idioma = idioma_de(&mut conexion, idioma).await?;
                let anterior = cont::imagen_anterior(&mut conexion, clave, &idioma, restaurar)
                    .await?
                    .ok_or_else(|| ErrorNucleo::NoEncontrado("versión".into()))?;
                CambioDeImagen {
                    datos: Some(anterior.datos),
                    texto_alternativo: anterior.texto_alternativo,
                }
            } else {
                // `cambiar_imagen` apunta la denegación.
                CambioDeImagen {
                    datos: None,
                    texto_alternativo: Some(String::new()),
                }
            }
        };
        let motivo = motivo_de_restauracion(motivo, restaurar);
        self.cambiar_imagen(
            actor,
            clave,
            idioma,
            cambio,
            version,
            Some(&motivo),
            Some(restaurar),
        )
        .await
    }
}

/// Motivo de una restauración: el que se escriba o, si no, «Restaurada la versión N».
fn motivo_de_restauracion(motivo: Option<&str>, version: u32) -> String {
    match motivo.map(str::trim).filter(|m| !m.is_empty()) {
        Some(m) => m.to_string(),
        None => format!("Restaurada la versión {version}"),
    }
}

async fn preparar_filtro<'a>(
    conexion: &mut MySqlConnection,
    filtro: &'a FiltroContenidos,
) -> Resultado<(String, Option<&'a str>, Option<&'a str>)> {
    let idioma = idioma_de(conexion, filtro.idioma.as_deref()).await?;
    let pantalla = filtro
        .pantalla
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty());
    if let Some(p) = pantalla {
        cont::validar_clave("pantalla", p, false)?;
    }
    let buscar = filtro
        .buscar
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty());
    if buscar.is_some_and(|b| b.chars().count() > 100) {
        return Err(ErrorNucleo::validacion(
            "buscar",
            "admite hasta 100 caracteres",
        ));
    }
    Ok((idioma, pantalla, buscar))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn motivo_de_una_restauracion() {
        assert_eq!(motivo_de_restauracion(None, 3), "Restaurada la versión 3");
        assert_eq!(
            motivo_de_restauracion(Some("  "), 3),
            "Restaurada la versión 3"
        );
        assert_eq!(
            motivo_de_restauracion(Some("vuelta atrás"), 3),
            "vuelta atrás"
        );
    }
}
