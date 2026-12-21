//! Alertas de existencias bajas (RF-117, PI-100).
//!
//! - Se abren solas al registrar un movimiento que deja las existencias por debajo del umbral
//!   (ver [`crate::existencias`]) o al bajar el umbral de un artículo. Hay como mucho una abierta
//!   por artículo y almacén.
//! - Las consulta quien ve las existencias (`almacen.existencias_ver`); las atiende y cambia el
//!   umbral quien tiene `almacen.alertas_gestionar` (matriz de permisos).
//! - El umbral es el del artículo o, si no tiene, el parámetro `stock.minimo_defecto` (50 por
//!   defecto, PI-100: «debe dejar personalizarlo»). El parámetro lo cambia el superadministrador
//!   desde los parámetros de identidad.
//! - Una alerta no se cierra sola al reponer: alguien la atiende, para que el aviso no se
//!   pierda sin que nadie lo vea (aceptado por el Product Owner el 14 dic 2026).
//! - Al abrirse, `notif` avisa una vez a quien puede atenderlas (`almacen.alertas_gestionar` sobre
//!   almacén; evento `almacen.stock_bajo`). **[PROVISIONAL · PI-100]** Los destinatarios.

use chrono::{DateTime, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::Accion;
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio;
use crate::existencias::evaluar_alerta;
use crate::permiso;
use crate::repositorio::{self as repo, FiltroAlertas};
use crate::servicio::{
    DEPARTAMENTO_ALMACEN, Pagina, ServicioAlmacen, apuntar, denegar, permitido, prohibido,
    validar_paginacion,
};

const ENTIDAD_ALERTA: &str = "almacen_alerta_stock";
const ENTIDAD_UMBRAL: &str = "catalogo_articulo";

/// Estado de una alerta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoAlerta {
    Abierta,
    Atendida,
}

impl EstadoAlerta {
    pub fn como_texto(self) -> &'static str {
        match self {
            EstadoAlerta::Abierta => "abierta",
            EstadoAlerta::Atendida => "atendida",
        }
    }
}

/// Alerta de existencias bajas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alerta {
    pub id: u64,
    pub articulo_id: u64,
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    pub almacen_id: u64,
    pub almacen_codigo: String,
    pub momento: DateTime<Utc>,
    /// Existencias cuando saltó.
    pub cantidad: i32,
    pub estado: String,
    pub atendida_por: Option<u64>,
    pub atendida_en: Option<DateTime<Utc>>,
}

/// Filtros y página del listado de alertas.
#[derive(Debug, Clone)]
pub struct FiltroListadoAlertas {
    pub orden: Option<String>,
    pub estado: Option<EstadoAlerta>,
    pub almacen_id: Option<u64>,
    pub articulo_id: Option<u64>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListadoAlertas {
    fn default() -> Self {
        Self {
            orden: None,
            estado: None,
            almacen_id: None,
            articulo_id: None,
            pagina: 1,
            tam: 50,
        }
    }
}

impl ServicioAlmacen {
    /// Lista las alertas, de la más reciente a la más antigua (permiso `almacen.existencias_ver`).
    pub async fn listar_alertas(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListadoAlertas,
    ) -> Resultado<Pagina<Alerta>> {
        let orden = Orden::analizar(filtro.orden.as_deref(), repo::ORDEN_ALERTAS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::EXISTENCIAS_VER,
            DEPARTAMENTO_ALMACEN,
        ) {
            return Err(prohibido(permiso::EXISTENCIAS_VER));
        }
        let (filas, total) = repo::listar_alertas(
            &mut conexion,
            &FiltroAlertas {
                orden,
                estado: filtro.estado.map(EstadoAlerta::como_texto),
                almacen_id: filtro.almacen_id,
                articulo_id: filtro.articulo_id,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let mut ids: Vec<u64> = filas.iter().map(|f| f.articulo_id).collect();
        ids.sort_unstable();
        ids.dedup();
        let articulos = ::catalogo::interfaz::articulos(&mut conexion, &ids).await?;
        let mut almacenes: Vec<u64> = filas.iter().map(|f| f.almacen_id).collect();
        almacenes.sort_unstable();
        almacenes.dedup();
        let almacenes = repo::almacenes_por_ids(&mut conexion, &almacenes).await?;
        let datos = filas
            .into_iter()
            .map(|f| {
                let articulo = articulos.iter().find(|a| a.id == f.articulo_id);
                Alerta {
                    id: f.id,
                    articulo_id: f.articulo_id,
                    articulo_codigo: articulo.map(|a| a.codigo.clone()).unwrap_or_default(),
                    articulo_nombre: articulo.map(|a| a.nombre.clone()).unwrap_or_default(),
                    almacen_id: f.almacen_id,
                    almacen_codigo: almacenes
                        .iter()
                        .find(|a| a.id == f.almacen_id)
                        .map(|a| a.codigo.clone())
                        .unwrap_or_default(),
                    momento: f.momento,
                    cantidad: f.cantidad,
                    estado: f.estado,
                    atendida_por: f.atendida_por,
                    atendida_en: f.atendida_en,
                }
            })
            .collect();
        Ok(Pagina {
            datos,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Marca una alerta como atendida (permiso `almacen.alertas_gestionar`; RF-117).
    pub async fn atender_alerta(&self, actor: &Sujeto, alerta_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ALERTAS_GESTIONAR,
            DEPARTAMENTO_ALMACEN,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_ALERTA,
                Some(alerta_id),
                json!({ "cambio": "atender" }),
                permiso::ALERTAS_GESTIONAR,
            )
            .await);
        }
        let alerta = repo::alerta_bloqueando(&mut tx, alerta_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("alerta".into()))?;
        if alerta.estado != EstadoAlerta::Abierta.como_texto() {
            return Err(ErrorNucleo::Conflicto("la alerta ya está atendida".into()));
        }
        repo::atender_alerta(&mut tx, alerta_id, actor.usuario_id).await?;
        apuntar(
            &mut tx,
            actor,
            Accion::Modificacion,
            ENTIDAD_ALERTA,
            alerta_id,
            Some(json!({ "estado": alerta.estado })),
            Some(json!({ "estado": EstadoAlerta::Atendida.como_texto() })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Fija el umbral de existencias bajas de un artículo, o lo quita para usar el general
    /// (permiso `almacen.alertas_gestionar`; PI-100). Devuelve las alertas que se abren con el
    /// umbral nuevo.
    pub async fn fijar_umbral(
        &self,
        actor: &Sujeto,
        articulo_id: u64,
        umbral: Option<u32>,
    ) -> Resultado<Vec<u64>> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::ALERTAS_GESTIONAR,
            DEPARTAMENTO_ALMACEN,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_UMBRAL,
                Some(articulo_id),
                json!({ "cambio": "umbral", "stock_minimo": umbral }),
                permiso::ALERTAS_GESTIONAR,
            )
            .await);
        }
        if umbral.is_some_and(|u| i64::from(u) > dominio::MAXIMO_CANTIDAD) {
            return Err(ErrorNucleo::validacion(
                "stock_minimo",
                format!("admite hasta {}", dominio::MAXIMO_CANTIDAD),
            ));
        }
        let articulo = ::catalogo::interfaz::articulo(&mut tx, articulo_id)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("artículo".into()))?;
        ::catalogo::interfaz::fijar_stock_minimo(&mut tx, articulo_id, umbral, actor.usuario_id)
            .await?;
        let general = repo::umbral_general(&mut tx).await?;
        let aplicado = dominio::umbral(umbral, general);
        let mut abiertas = Vec::new();
        for existencia in repo::existencias_de_articulo(&mut tx, articulo_id).await? {
            if let Some(id) =
                evaluar_alerta(&mut tx, &existencia, aplicado, Some(actor.usuario_id)).await?
            {
                abiertas.push(id);
            }
        }
        apuntar(
            &mut tx,
            actor,
            Accion::Modificacion,
            ENTIDAD_UMBRAL,
            articulo_id,
            Some(json!({ "stock_minimo": articulo.stock_minimo })),
            Some(json!({ "stock_minimo": umbral, "alertas_abiertas": abiertas })),
        )
        .await?;
        tx.commit().await?;
        Ok(abiertas)
    }
}
