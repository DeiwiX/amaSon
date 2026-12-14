//! Tipos de impuesto (PI-104).
//!
//! - Los consulta quien puede consultar artículos (`catalogo.articulos_ver`), porque los necesita
//!   para darlos de alta y para ver sus precios con impuestos.
//! - Los crea y los modifica quien tiene `catalogo.impuestos_gestionar` sobre contabilidad.
//! - El porcentaje de un tipo no cambia nunca: los pedidos y las facturas copian el porcentaje al
//!   hacerse, y un tipo nuevo (por ejemplo, un IVA que sube) se da de alta como otro tipo y se cierra
//!   la vigencia del anterior.

use chrono::NaiveDate;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, porcentaje_como_numero};
use crate::repositorio::{self as repo, FilaTipoImpuesto};
use crate::servicio::{
    DEPARTAMENTO_ARTICULOS, DEPARTAMENTO_IMPUESTOS, ServicioCatalogo, denegar, permitido, prohibido,
};
use crate::{CODIGO, permiso};

const ENTIDAD: &str = "catalogo_tipo_impuesto";

/// Tipo de impuesto.
#[derive(Debug, Clone, PartialEq)]
pub struct TipoImpuesto {
    pub id: u64,
    /// `IVA21`.
    pub codigo: String,
    pub nombre: String,
    /// Porcentaje (21.0).
    pub porcentaje: f64,
    pub vigente_desde: NaiveDate,
    pub vigente_hasta: Option<NaiveDate>,
    /// Vigente hoy: se puede poner en artículos nuevos.
    pub vigente: bool,
}

impl From<FilaTipoImpuesto> for TipoImpuesto {
    fn from(f: FilaTipoImpuesto) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            nombre: f.nombre,
            porcentaje: porcentaje_como_numero(f.porcentaje_centesimas),
            vigente_desde: f.vigente_desde,
            vigente_hasta: f.vigente_hasta,
            vigente: f.vigente,
        }
    }
}

/// Datos de un tipo de impuesto nuevo.
#[derive(Debug, Clone)]
pub struct NuevoTipoImpuesto<'a> {
    pub codigo: &'a str,
    pub nombre: &'a str,
    /// Entre 0 y 100, con dos decimales como mucho.
    pub porcentaje: f64,
    pub vigente_desde: NaiveDate,
    pub vigente_hasta: Option<NaiveDate>,
}

/// Cambios en un tipo de impuesto. Lo que va a `None` no se toca.
#[derive(Debug, Clone, Default)]
pub struct CambiosTipoImpuesto<'a> {
    pub nombre: Option<&'a str>,
    /// `Some(None)` quita el final de la vigencia.
    pub vigente_hasta: Option<Option<NaiveDate>>,
}

fn comprobar_vigencia(desde: NaiveDate, hasta: Option<NaiveDate>) -> Resultado<()> {
    if hasta.is_some_and(|h| h < desde) {
        return Err(ErrorNucleo::validacion(
            "vigente_hasta",
            "no puede ser anterior a vigente_desde",
        ));
    }
    Ok(())
}

impl ServicioCatalogo {
    /// Lista los tipos de impuesto, todos o solo los vigentes hoy (permiso
    /// `catalogo.articulos_ver`).
    pub async fn listar_impuestos(
        &self,
        actor: &Sujeto,
        solo_vigentes: bool,
    ) -> Resultado<Vec<TipoImpuesto>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ARTICULOS_VER,
            DEPARTAMENTO_ARTICULOS,
        ) {
            return Err(prohibido(permiso::ARTICULOS_VER));
        }
        Ok(repo::listar_impuestos(&mut conexion, solo_vigentes)
            .await?
            .into_iter()
            .map(Into::into)
            .collect())
    }

    /// Da de alta un tipo de impuesto (permiso `catalogo.impuestos_gestionar`). Devuelve su id.
    pub async fn crear_impuesto(
        &self,
        actor: &Sujeto,
        datos: &NuevoTipoImpuesto<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::IMPUESTOS_GESTIONAR,
            DEPARTAMENTO_IMPUESTOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "cambio": "alta" }),
                permiso::IMPUESTOS_GESTIONAR,
            )
            .await);
        }
        let codigo = dominio::codigo_impuesto(datos.codigo)?;
        let nombre = dominio::texto("nombre", datos.nombre, 60)?;
        let porcentaje = dominio::porcentaje("porcentaje", datos.porcentaje)?;
        comprobar_vigencia(datos.vigente_desde, datos.vigente_hasta)?;
        if repo::impuesto_por_codigo(&mut tx, &codigo).await?.is_some() {
            return Err(ErrorNucleo::Conflicto(
                "ya existe un tipo de impuesto con ese código".into(),
            ));
        }
        let id = repo::crear_impuesto(
            &mut tx,
            &codigo,
            &nombre,
            porcentaje,
            datos.vigente_desde,
            datos.vigente_hasta,
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_IMPUESTOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "codigo": codigo,
                    "nombre": nombre,
                    "porcentaje": porcentaje_como_numero(i64::from(porcentaje)),
                    "vigente_desde": datos.vigente_desde.to_string(),
                    "vigente_hasta": datos.vigente_hasta.map(|f| f.to_string()),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Cambia el nombre o el final de la vigencia de un tipo de impuesto (permiso
    /// `catalogo.impuestos_gestionar`). El código y el porcentaje no cambian.
    pub async fn modificar_impuesto(
        &self,
        actor: &Sujeto,
        impuesto_id: u64,
        cambios: &CambiosTipoImpuesto<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::IMPUESTOS_GESTIONAR,
            DEPARTAMENTO_IMPUESTOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(impuesto_id),
                json!({ "cambio": "modificar" }),
                permiso::IMPUESTOS_GESTIONAR,
            )
            .await);
        }
        if cambios.nombre.is_none() && cambios.vigente_hasta.is_none() {
            return Err(ErrorNucleo::validacion(
                "nombre",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::impuesto_por_id(&mut tx, impuesto_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("tipo de impuesto".into()))?;
        let nombre = match cambios.nombre {
            Some(n) => dominio::texto("nombre", n, 60)?,
            None => actual.nombre.clone(),
        };
        let vigente_hasta = cambios.vigente_hasta.unwrap_or(actual.vigente_hasta);
        comprobar_vigencia(actual.vigente_desde, vigente_hasta)?;
        repo::modificar_impuesto(
            &mut tx,
            impuesto_id,
            &nombre,
            vigente_hasta,
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_IMPUESTOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(impuesto_id)
                .con_departamento(departamento)
                .con_antes(json!({
                    "nombre": actual.nombre,
                    "vigente_hasta": actual.vigente_hasta.map(|f| f.to_string()),
                }))
                .con_despues(json!({
                    "nombre": nombre,
                    "vigente_hasta": vigente_hasta.map(|f| f.to_string()),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
