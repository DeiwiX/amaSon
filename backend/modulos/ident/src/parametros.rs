//! Consulta y cambio de los parámetros del sistema (RN-14; requisitos §8.1, regla 7).
//!
//! Los parámetros viven en `nucleo_parametro`, que es del núcleo; este módulo decide quién los
//! toca. El permiso `ident.parametros_gestionar` no se concede a ningún rol, así que solo los
//! consulta y los cambia el superadministrador (P-07). Cada cambio queda en la auditoría con el
//! valor anterior y el nuevo, y vale desde ese momento.
//!
//! Desde aquí no se crean ni se borran parámetros: los siembra cada módulo en sus migraciones.

use chrono::{DateTime, Utc};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::parametros::{self, TipoParametro};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::gestion::denegar;
use crate::permisos::{Alcance, MatrizPermisos, Sujeto};
use crate::repositorio as repo;
use crate::servicio::ServicioIdent;
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "nucleo_parametro";

/// Parámetro del sistema tal como se muestra.
#[derive(Debug, Clone)]
pub struct ParametroSistema {
    /// Clave con el prefijo del módulo, por ejemplo `auditoria.retencion_dias`.
    pub clave: String,
    pub valor: String,
    /// `entero`, `decimal`, `texto`, `booleano` o `json`.
    pub tipo: String,
    pub descripcion: Option<String>,
    /// Último cambio; `None` si conserva el valor inicial.
    pub actualizado_en: Option<DateTime<Utc>>,
}

impl From<parametros::Parametro> for ParametroSistema {
    fn from(p: parametros::Parametro) -> Self {
        Self {
            clave: p.clave,
            valor: p.valor,
            tipo: p.tipo,
            descripcion: p.descripcion,
            actualizado_en: p.actualizado_en,
        }
    }
}

fn puede_gestionar(matriz: &MatrizPermisos, actor: &Sujeto) -> bool {
    matriz.alcance(actor, permiso::PARAMETROS_GESTIONAR) == Alcance::Todos
}

impl ServicioIdent {
    /// Lista los parámetros del sistema (permiso `ident.parametros_gestionar`).
    pub async fn listar_parametros(&self, actor: &Sujeto) -> Resultado<Vec<ParametroSistema>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut conexion).await?);
        if !puede_gestionar(&matriz, actor) {
            return Err(ErrorNucleo::Prohibido {
                permiso: permiso::PARAMETROS_GESTIONAR.to_string(),
            });
        }
        Ok(parametros::listar(&mut conexion)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Cambia el valor de un parámetro (permiso `ident.parametros_gestionar`).
    ///
    /// El valor debe casar con el tipo del parámetro. Devuelve el parámetro como queda.
    pub async fn cambiar_parametro(
        &self,
        actor: &Sujeto,
        clave: &str,
        valor: &str,
    ) -> Resultado<ParametroSistema> {
        let mut tx = self.pool.begin().await?;
        let matriz = MatrizPermisos::new(repo::concesiones(&mut tx).await?);
        if !puede_gestionar(&matriz, actor) {
            // La clave viene de la URL: solo se apunta si cabe en la columna.
            let clave_apuntada = (clave.len() <= 64).then_some(clave);
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                None,
                json!({ "clave": clave_apuntada }),
                permiso::PARAMETROS_GESTIONAR,
            )
            .await);
        }
        let actual = parametros::por_clave_bloqueando(&mut tx, clave)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("parámetro".into()))?;
        let tipo = TipoParametro::desde_texto(&actual.tipo)
            .ok_or_else(|| ErrorNucleo::Interno(format!("tipo de parámetro «{}»", actual.tipo)))?;
        let nuevo = parametros::normalizar_valor(tipo, valor)?;
        if nuevo != actual.valor {
            parametros::guardar_valor(&mut tx, clave, &nuevo, actor.usuario_id).await?;
            auditoria::registrar(
                &mut tx,
                &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                    .con_usuario(actor.usuario_id)
                    .con_antes(json!({ "clave": actual.clave, "valor": actual.valor }))
                    .con_despues(json!({ "clave": actual.clave, "valor": nuevo })),
            )
            .await?;
        }
        let guardado = parametros::por_clave(&mut tx, clave)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("parámetro".into()))?;
        tx.commit().await?;
        Ok(guardado.into())
    }
}
