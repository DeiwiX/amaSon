//! Zonas de reparto: grupos de códigos postales (PI-28). Se consultan con `reparto.rutas_ver` y se
//! mantienen con `reparto.zonas_gestionar`. La baja conserva la zona y admite reactivarla
//! (PI-98); una zona de baja no cuenta al planificar.

use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio;
use crate::permiso;
use crate::repositorio::{self as repo, FilaZona};
use crate::servicio::{Contexto, ENTIDAD_ZONA, ServicioReparto, denegar};

/// Zona de reparto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zona {
    pub id: u64,
    pub codigo: String,
    pub nombre: String,
    pub codigos_postales: Vec<String>,
    pub de_alta: bool,
}

impl From<FilaZona> for Zona {
    fn from(f: FilaZona) -> Self {
        Self {
            codigos_postales: serde_json::from_str(&f.codigos_postales).unwrap_or_default(),
            id: f.id,
            codigo: f.codigo,
            nombre: f.nombre,
            de_alta: f.estado == "alta",
        }
    }
}

/// Datos de una zona nueva o cambiada.
#[derive(Debug, Clone)]
pub struct DatosZona<'a> {
    pub codigo: &'a str,
    pub nombre: &'a str,
    pub codigos_postales: &'a [String],
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("zona de reparto".into())
}

impl ServicioReparto {
    /// Zonas de reparto, de alta primero (permiso `reparto.rutas_ver`).
    pub async fn listar_zonas(&self, actor: &Sujeto) -> Resultado<Vec<Zona>> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::RUTAS_VER)? {
            return Ok(Vec::new());
        }
        Ok(repo::listar_zonas(&mut conexion)
            .await?
            .into_iter()
            .map(Zona::from)
            .collect())
    }

    /// Crea una zona (permiso `reparto.zonas_gestionar`). 409 si el código ya existe.
    pub async fn crear_zona(&self, actor: &Sujeto, datos: &DatosZona<'_>) -> Resultado<Zona> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::ZONAS_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_ZONA,
                None,
                json!({ "codigo": datos.codigo }),
                permiso::ZONAS_GESTIONAR,
            )
            .await);
        }
        let codigo = dominio::validar_codigo_zona(datos.codigo)?;
        let nombre = dominio::validar_nombre_zona(datos.nombre)?;
        let codigos = dominio::validar_codigos_postales(datos.codigos_postales)?;
        if repo::codigo_zona_usado(&mut tx, &codigo, None).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "ya hay una zona con el código {codigo}"
            )));
        }
        exigir_codigos_libres(&mut tx, &codigos, None).await?;
        let lista = json!(codigos).to_string();
        let id = repo::crear_zona(&mut tx, &codigo, &nombre, &lista, actor.usuario_id).await?;
        repo::asignar_codigos_a_zona(&mut tx, id, &codigos).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(Some(actor.usuario_id), Accion::Alta, ENTIDAD_ZONA, id)
                .con_despues(
                    json!({ "codigo": codigo, "nombre": nombre, "codigos_postales": codigos }),
                ),
        )
        .await?;
        let zona = repo::zona_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        tx.commit().await?;
        Ok(zona.into())
    }

    /// Cambia el nombre y los códigos postales de una zona (permiso `reparto.zonas_gestionar`).
    /// El código no cambia.
    pub async fn modificar_zona(
        &self,
        actor: &Sujeto,
        id: u64,
        datos: &DatosZona<'_>,
    ) -> Resultado<Zona> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::ZONAS_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_ZONA,
                Some(id),
                json!({}),
                permiso::ZONAS_GESTIONAR,
            )
            .await);
        }
        let antes = repo::zona_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let nombre = dominio::validar_nombre_zona(datos.nombre)?;
        let codigos = dominio::validar_codigos_postales(datos.codigos_postales)?;
        if antes.estado == "alta" {
            exigir_codigos_libres(&mut tx, &codigos, Some(id)).await?;
        }
        let lista = json!(codigos).to_string();
        repo::modificar_zona(&mut tx, id, &nombre, &lista, actor.usuario_id).await?;
        repo::asignar_codigos_a_zona(&mut tx, id, &codigos).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Modificacion,
                ENTIDAD_ZONA,
                id,
            )
            .con_antes(
                json!({ "nombre": antes.nombre, "codigos_postales": antes.codigos_postales }),
            )
            .con_despues(json!({ "nombre": nombre, "codigos_postales": codigos })),
        )
        .await?;
        let zona = repo::zona_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        tx.commit().await?;
        Ok(zona.into())
    }

    /// Da de baja (con motivo) o reactiva una zona (permiso `reparto.zonas_gestionar`, PI-98).
    /// 409 si ya estaba así.
    pub async fn cambiar_alta_zona(
        &self,
        actor: &Sujeto,
        id: u64,
        alta: bool,
        motivo: Option<&str>,
    ) -> Resultado<Zona> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let accion = if alta {
            Accion::Modificacion
        } else {
            Accion::Baja
        };
        if !ctx.puede(actor, permiso::ZONAS_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD_ZONA,
                Some(id),
                json!({ "alta": alta }),
                permiso::ZONAS_GESTIONAR,
            )
            .await);
        }
        let zona = repo::zona_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        if (zona.estado == "alta") == alta {
            return Err(ErrorNucleo::Conflicto(if alta {
                "la zona ya está de alta".into()
            } else {
                "la zona ya está de baja".into()
            }));
        }
        if alta {
            let suyos: Vec<String> =
                serde_json::from_str(&zona.codigos_postales).unwrap_or_default();
            exigir_codigos_libres(&mut tx, &suyos, Some(id)).await?;
        }
        let motivo = motivo.map(str::trim).filter(|m| !m.is_empty());
        if !alta && motivo.is_none() {
            return Err(ErrorNucleo::validacion(
                "motivo",
                "di por qué se da de baja",
            ));
        }
        repo::cambiar_estado_zona(&mut tx, id, alta, motivo, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(Some(actor.usuario_id), accion, ENTIDAD_ZONA, id)
                .con_despues(json!({ "alta": alta, "motivo": motivo })),
        )
        .await?;
        let zona = repo::zona_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        tx.commit().await?;
        Ok(zona.into())
    }
}

/// 409 si alguno de los códigos postales ya es de otra zona de alta (QA-39): un código postal,
/// una zona. [PROPUESTA · PI-28] (las zonas son simuladas; la regla la propone QA).
async fn exigir_codigos_libres(
    conexion: &mut sqlx::MySqlConnection,
    codigos: &[String],
    salvo: Option<u64>,
) -> Resultado<()> {
    if let Some((cp, zona)) = repo::zona_de_alta_con_codigo_postal(conexion, codigos, salvo).await?
    {
        return Err(ErrorNucleo::Conflicto(format!(
            "el código postal {cp} ya es de la zona {zona}: quítalo de allí antes"
        )));
    }
    Ok(())
}
