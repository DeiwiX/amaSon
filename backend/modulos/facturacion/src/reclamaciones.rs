//! Reclamaciones, solicitudes de reembolso, cancelaciones y pagos pendientes (RF-127; PI-57,
//! PI-62, PI-65).
//!
//! - Las registran, consultan y resuelven quienes tienen `facturacion.reclamaciones_gestionar`.
//! - Estados: abierta → en revisión → resuelta o rechazada. Una vez cerrada no cambia.
//! - El reembolso que resulte se registra aparte, contra el cobro ([`crate::pagos`]).

use chrono::{DateTime, Datelike, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio;
use crate::permiso;
use crate::repositorio::{self as repo, DatosReclamacion, FiltroReclamaciones};
use crate::servicio::{
    Contexto, Pagina, ServicioFacturacion, denegar, desplazamiento, sin_permiso, validar_paginacion,
};

const ENTIDAD: &str = "facturacion_reclamacion";

/// Reclamación tal como se muestra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reclamacion {
    pub id: u64,
    /// `REC-2026-000123`.
    pub codigo: String,
    pub cliente_id: u64,
    pub tipo: String,
    pub pedido_id: Option<u64>,
    pub factura_id: Option<u64>,
    pub descripcion: String,
    pub estado: String,
    pub resolucion: Option<String>,
    pub resuelta_en: Option<DateTime<Utc>>,
    pub creada_en: DateTime<Utc>,
}

impl From<repo::FilaReclamacion> for Reclamacion {
    fn from(f: repo::FilaReclamacion) -> Self {
        Self {
            id: f.id,
            codigo: f.codigo,
            cliente_id: f.cliente_id,
            tipo: f.tipo,
            pedido_id: f.pedido_id,
            factura_id: f.factura_id,
            descripcion: f.descripcion,
            estado: f.estado,
            resolucion: f.resolucion,
            resuelta_en: f.resuelta_en,
            creada_en: f.creado_en,
        }
    }
}

/// Reclamación nueva.
#[derive(Debug, Clone)]
pub struct NuevaReclamacion<'a> {
    pub cliente_id: u64,
    pub tipo: &'a str,
    pub pedido_id: Option<u64>,
    pub factura_id: Option<u64>,
    pub descripcion: &'a str,
}

/// Filtro del listado.
#[derive(Debug, Clone, Default)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub cliente_id: Option<u64>,
    pub estado: Option<&'a str>,
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("reclamación".into())
}

impl ServicioFacturacion {
    /// Página de reclamaciones (`facturacion.reclamaciones_gestionar`).
    pub async fn listar_reclamaciones(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
        pagina: u32,
        tam: u32,
    ) -> Resultado<Pagina<Reclamacion>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_RECLAMACIONES)?;
        validar_paginacion(pagina, tam)?;
        let estado = filtro
            .estado
            .map(dominio::estado_reclamacion)
            .transpose()?
            .map(str::to_string);
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::RECLAMACIONES_GESTIONAR) {
            if ctx.tiene(actor, permiso::RECLAMACIONES_GESTIONAR) {
                return Ok(Pagina::vacia(pagina, tam));
            }
            return Err(sin_permiso(permiso::RECLAMACIONES_GESTIONAR));
        }
        let (filas, total) = repo::listar_reclamaciones(
            &mut conexion,
            &FiltroReclamaciones {
                orden,
                cliente_id: filtro.cliente_id,
                estado,
                limite: tam,
                desplazamiento: desplazamiento(pagina, tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: filas.into_iter().map(Into::into).collect(),
            pagina,
            tam,
            total,
        })
    }

    /// Registra una reclamación (`facturacion.reclamaciones_gestionar`).
    pub async fn crear_reclamacion(
        &self,
        actor: &Sujeto,
        datos: &NuevaReclamacion<'_>,
    ) -> Resultado<Reclamacion> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RECLAMACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "cliente_id": datos.cliente_id }),
                permiso::RECLAMACIONES_GESTIONAR,
            )
            .await);
        }
        let tipo = dominio::tipo_reclamacion(datos.tipo)?;
        let descripcion = dominio::texto("descripcion", datos.descripcion, 4000)?;
        if terceros::interfaz::cliente(&mut tx, datos.cliente_id)
            .await?
            .is_none()
        {
            return Err(ErrorNucleo::validacion(
                "cliente_id",
                "no existe ese cliente",
            ));
        }
        if let Some(p) = datos.pedido_id {
            let pedido = pedidos::interfaz::pedido(&mut tx, p)
                .await?
                .ok_or_else(|| ErrorNucleo::validacion("pedido_id", "no existe ese pedido"))?;
            if pedido.cliente_id != datos.cliente_id {
                return Err(ErrorNucleo::validacion(
                    "pedido_id",
                    "el pedido es de otro cliente",
                ));
            }
        }
        if let Some(f) = datos.factura_id {
            let factura = repo::factura_por_id(&mut tx, f, false)
                .await?
                .ok_or_else(|| ErrorNucleo::validacion("factura_id", "no existe esa factura"))?;
            if factura.cliente_id != datos.cliente_id {
                return Err(ErrorNucleo::validacion(
                    "factura_id",
                    "la factura es de otro cliente",
                ));
            }
        }
        let (id, codigo) = repo::crear_reclamacion(
            &mut tx,
            &DatosReclamacion {
                cliente_id: datos.cliente_id,
                tipo,
                pedido_id: datos.pedido_id,
                factura_id: datos.factura_id,
                descripcion: &descripcion,
            },
            actor.usuario_id,
            Utc::now().year(),
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Alta, ENTIDAD, id)
                .con_despues(json!({
                    "codigo": codigo,
                    "cliente_id": datos.cliente_id,
                    "tipo": tipo,
                    "pedido_id": datos.pedido_id,
                    "factura_id": datos.factura_id,
                })),
        )
        .await?;
        let fila = repo::reclamacion_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        tx.commit().await?;
        Ok(fila.into())
    }

    /// Cambia el estado de una reclamación; al cerrarla se guarda la resolución
    /// (`facturacion.reclamaciones_gestionar`).
    pub async fn cambiar_estado_reclamacion(
        &self,
        actor: &Sujeto,
        id: u64,
        estado: &str,
        resolucion: Option<&str>,
    ) -> Resultado<Reclamacion> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let fila = repo::reclamacion_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        if !ctx.puede(actor, permiso::RECLAMACIONES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(id),
                json!({ "estado": estado }),
                permiso::RECLAMACIONES_GESTIONAR,
            )
            .await);
        }
        let estado = dominio::estado_reclamacion(estado)?;
        if dominio::reclamacion_cerrada(&fila.estado) {
            return Err(ErrorNucleo::Conflicto(
                "la reclamación ya está cerrada".into(),
            ));
        }
        let cerrada = dominio::reclamacion_cerrada(estado);
        let resolucion = match resolucion.map(str::trim).filter(|r| !r.is_empty()) {
            Some(r) => Some(dominio::texto("resolucion", r, 4000)?),
            None if cerrada => {
                return Err(ErrorNucleo::validacion(
                    "resolucion",
                    "al cerrar una reclamación hay que indicar la resolución",
                ));
            }
            None => None,
        };
        repo::cambiar_estado_reclamacion(
            &mut tx,
            id,
            estado,
            resolucion.as_deref(),
            cerrada,
            actor.usuario_id,
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Modificacion, ENTIDAD, id)
                .con_antes(json!({ "estado": fila.estado }))
                .con_despues(json!({ "estado": estado, "resolucion": resolucion })),
        )
        .await?;
        let fila = repo::reclamacion_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        tx.commit().await?;
        Ok(fila.into())
    }
}
