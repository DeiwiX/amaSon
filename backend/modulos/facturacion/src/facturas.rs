//! Facturas (RF-07, RF-85, RF-122, RF-123; RN-22, RN-23; PI-66, PI-101, PI-102, PI-104).
//!
//! - Consultan quienes tienen `facturacion.facturas_ver`, con el saldo de cada factura: lo
//!   cobrado, lo pendiente y su estado de cobro (pendiente, parcial, pagada, vencida o
//!   reembolsada, PI-104).
//! - La factura se emite sola al pagar (ver [`crate::emision`]) o, a los clientes con pagos
//!   acumulados, al cerrar su periodo ([`crate::cierre`]). Quien tiene
//!   `facturacion.facturas_emitir` puede además facturar a mano unos albaranes pendientes, por
//!   ejemplo cuando el cliente la pide (RF-123), o lanzar el cierre del periodo.
//! - Una factura emitida no se edita ni se borra: se corrige con una **rectificativa** de serie
//!   propia que la anula por completo (`facturacion.facturas_rectificar`, PI-104). El motivo queda
//!   en la auditoría **[PROVISIONAL · PI-112]**: el modelo aún no tiene columna para él.
//! - El PDF se genera al pedirlo a partir de los datos guardados, que no cambian
//!   **[PROVISIONAL · PI-112, PI-116]**: todavía no se guarda en la gestión documental.

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, TipoFactura};
use crate::emision::{self, ENTIDAD_FACTURA, ENTIDAD_PAGO, FacturaEmitida, NuevaFactura};
use crate::permiso;
use crate::repositorio::{self as repo, DatosLineaFactura, FilaFacturaSaldo, FiltroFacturas};
use crate::servicio::{
    Contexto, Pagina, ServicioFacturacion, denegar, desplazamiento, exigir, sin_permiso,
    validar_paginacion,
};

/// Factura tal como se muestra en los listados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Factura {
    pub id: u64,
    /// `A2026-000123`.
    pub codigo: String,
    pub serie: String,
    pub numero: u32,
    /// `ordinaria` o `rectificativa`.
    pub tipo: String,
    pub cliente_id: u64,
    pub cliente_codigo: String,
    pub cliente_nombre: String,
    pub pedido_id: Option<u64>,
    pub fecha_emision: NaiveDate,
    pub periodo_desde: Option<NaiveDate>,
    pub periodo_hasta: Option<NaiveDate>,
    pub fecha_vencimiento: NaiveDate,
    pub moneda: String,
    pub base_cent: i64,
    pub impuestos_cent: i64,
    pub total_cent: i64,
    pub cobrado_cent: i64,
    pub pendiente_cent: i64,
    /// Lo devuelto al cliente. En el detalle requiere permiso de consulta de pagos.
    pub reembolsado_cent: Option<i64>,
    /// `pendiente`, `parcial`, `pagada`, `vencida`, `reembolsada` o `anulada`.
    pub estado_pago: String,
    /// `manual`, `automatica` o `solicitud_cliente`.
    pub origen: String,
    pub rectifica_id: Option<u64>,
    pub creada_en: DateTime<Utc>,
}

/// Línea de una factura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineaFactura {
    pub linea: u16,
    pub concepto: String,
    pub cantidad: u32,
    pub precio_unitario_cent: i64,
    /// Porcentaje del impuesto en centésimas (21 % → 2100).
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// Cobro aplicado a una factura.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CobroDeFactura {
    pub pago_id: u64,
    pub momento: DateTime<Utc>,
    pub tipo: String,
    pub importe_cent: i64,
    pub modalidad: String,
}

/// Factura con sus líneas, sus albaranes, sus cobros y su rectificativa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacturaDetalle {
    pub factura: Factura,
    pub pedido_codigo: Option<String>,
    pub lineas: Vec<LineaFactura>,
    /// Códigos de los albaranes que apuntan a ella.
    pub albaranes: Vec<(u64, String)>,
    pub cobros: Vec<CobroDeFactura>,
    /// Rectificativa que la anula entera, si la tiene: (id, código).
    pub rectificada_por: Option<(u64, String)>,
    /// Rectificativas de sus reembolsos parciales (decisión del 18 dic 2026): (id, código,
    /// total en céntimos, negativo).
    pub rectificativas_parciales: Vec<(u64, String, i64)>,
    /// Factura que rectifica, si es rectificativa: (id, código).
    pub rectifica: Option<(u64, String)>,
}

/// Filtro del listado de facturas.
#[derive(Debug, Clone, Default)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub cliente_id: Option<u64>,
    pub pedido_id: Option<u64>,
    /// `ordinaria` o `rectificativa`.
    pub tipo: Option<&'a str>,
    pub estado_pago: Option<&'a str>,
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
}

/// Resumen de IVA repercutido de un trimestre (PI-101).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumenIva {
    pub trimestre: u8,
    pub moneda: String,
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// Albaranes que se facturan a mano.
#[derive(Debug, Clone)]
pub struct EmisionManual<'a> {
    pub albaranes: &'a [u64],
    /// La pide el cliente (RF-123): origen `solicitud_cliente`; si no, `manual`.
    pub a_peticion_del_cliente: bool,
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("factura".into())
}

fn tipo_a_letra(tipo: &str) -> Resultado<&'static str> {
    match tipo.trim() {
        "ordinaria" => Ok(dominio::LETRA_ORDINARIA),
        "rectificativa" => Ok(dominio::LETRA_RECTIFICATIVA),
        _ => Err(ErrorNucleo::validacion(
            "tipo",
            "debe ser «ordinaria» o «rectificativa»",
        )),
    }
}

fn estado_pago(t: &str) -> Resultado<&str> {
    match t.trim() {
        e @ ("pendiente" | "parcial" | "pagada" | "vencida" | "reembolsada" | "anulada") => Ok(e),
        _ => Err(ErrorNucleo::validacion(
            "estado_pago",
            "debe ser pendiente, parcial, pagada, vencida, reembolsada o anulada",
        )),
    }
}

/// Convierte filas en facturas con el código y el nombre de su cliente.
pub(crate) async fn con_clientes(
    conexion: &mut MySqlConnection,
    filas: Vec<FilaFacturaSaldo>,
) -> Resultado<Vec<Factura>> {
    let ids: Vec<u64> = filas.iter().map(|f| f.factura.cliente_id).collect();
    let clientes: BTreeMap<u64, (String, String)> = terceros::interfaz::clientes(conexion, &ids)
        .await?
        .into_iter()
        .map(|c| (c.id, (c.codigo, c.nombre)))
        .collect();
    Ok(filas
        .into_iter()
        .map(|s| {
            let f = s.factura;
            let (cliente_codigo, cliente_nombre) =
                clientes.get(&f.cliente_id).cloned().unwrap_or_default();
            Factura {
                id: f.id,
                codigo: dominio::codigo_factura(&f.serie, f.numero),
                tipo: TipoFactura::de_serie(&f.serie).como_texto().to_string(),
                serie: f.serie,
                numero: f.numero,
                cliente_id: f.cliente_id,
                cliente_codigo,
                cliente_nombre,
                pedido_id: f.pedido_id,
                fecha_emision: f.fecha_emision,
                periodo_desde: f.periodo_desde,
                periodo_hasta: f.periodo_hasta,
                fecha_vencimiento: f.fecha_vencimiento,
                moneda: f.moneda,
                base_cent: f.base_cent,
                impuestos_cent: f.impuestos_cent,
                total_cent: f.total_cent,
                cobrado_cent: s.cobrado_cent,
                pendiente_cent: s.pendiente_cent,
                reembolsado_cent: Some(s.reembolsado_cent),
                estado_pago: s.estado_pago,
                origen: f.origen,
                rectifica_id: f.rectifica_id,
                creada_en: f.creado_en,
            }
        })
        .collect())
}

/// Página de facturas con el filtro, ya validado, y el total.
pub(crate) async fn pagina_de_facturas(
    conexion: &mut MySqlConnection,
    filtro: &FiltroListado<'_>,
    pagina: u32,
    tam: u32,
    orden: Orden,
) -> Resultado<Pagina<Factura>> {
    validar_paginacion(pagina, tam)?;
    let letra = filtro.tipo.map(tipo_a_letra).transpose()?;
    let estado = filtro.estado_pago.map(estado_pago).transpose()?;
    let (filas, total) = repo::listar_facturas(
        conexion,
        &FiltroFacturas {
            orden,
            cliente_id: filtro.cliente_id,
            pedido_id: filtro.pedido_id,
            letra,
            estado_pago: estado,
            desde: filtro.desde,
            hasta: filtro.hasta,
            limite: tam,
            desplazamiento: desplazamiento(pagina, tam),
        },
    )
    .await?;
    Ok(Pagina {
        datos: con_clientes(conexion, filas).await?,
        pagina,
        tam,
        total,
    })
}

/// Detalle de una factura ya leída.
pub(crate) async fn detalle(
    conexion: &mut MySqlConnection,
    fila: FilaFacturaSaldo,
    incluir_pagos: bool,
) -> Resultado<FacturaDetalle> {
    let id = fila.factura.id;
    let pedido_id = fila.factura.pedido_id;
    let rectifica_id = fila.factura.rectifica_id;
    let mut factura = con_clientes(conexion, vec![fila])
        .await?
        .into_iter()
        .next()
        .ok_or_else(no_encontrada)?;
    let lineas = repo::lineas_factura(conexion, id)
        .await?
        .into_iter()
        .map(|l| LineaFactura {
            linea: l.linea,
            concepto: l.concepto,
            cantidad: l.cantidad,
            precio_unitario_cent: l.precio_unitario_cent,
            porcentaje_centesimas: l.porcentaje_centesimas,
            base_cent: l.base_cent,
            cuota_cent: l.cuota_cent,
        })
        .collect();
    let (albaranes, _) = repo::listar_albaranes(
        conexion,
        &repo::FiltroAlbaranes {
            factura_id: Some(id),
            limite: 500,
            ..Default::default()
        },
    )
    .await?;
    let cobros = if incluir_pagos {
        repo::pagos_de_factura(conexion, id)
            .await?
            .into_iter()
            .map(|p| CobroDeFactura {
                pago_id: p.id,
                momento: p.momento,
                tipo: p.tipo,
                importe_cent: p.importe_cent,
                modalidad: p.modalidad,
            })
            .collect()
    } else {
        factura.reembolsado_cent = None;
        Vec::new()
    };
    // La que anula la factura entera la emite «Rectificar» (total opuesto); las demás son de
    // reembolsos parciales.
    let total_original = factura.total_cent;
    let (enteras, parciales): (Vec<_>, Vec<_>) = repo::rectificativas_de(conexion, id)
        .await?
        .into_iter()
        .partition(|r| r.total_cent == -total_original);
    let rectificada_por = enteras
        .first()
        .map(|r| (r.id, dominio::codigo_factura(&r.serie, r.numero)));
    let rectificativas_parciales = if incluir_pagos {
        parciales
            .into_iter()
            .map(|r| {
                (
                    r.id,
                    dominio::codigo_factura(&r.serie, r.numero),
                    r.total_cent,
                )
            })
            .collect()
    } else {
        Vec::new()
    };
    let rectifica = match rectifica_id {
        Some(o) => repo::factura_por_id(conexion, o, false)
            .await?
            .map(|r| (r.id, dominio::codigo_factura(&r.serie, r.numero))),
        None => None,
    };
    let pedido_codigo = match pedido_id {
        Some(p) => pedidos::interfaz::pedido(conexion, p)
            .await?
            .map(|p| p.codigo),
        None => None,
    };
    Ok(FacturaDetalle {
        factura,
        pedido_codigo,
        lineas,
        albaranes: albaranes.into_iter().map(|a| (a.id, a.codigo)).collect(),
        cobros,
        rectificada_por,
        rectificativas_parciales,
        rectifica,
    })
}

/// Construye el detalle para un actor y registra la consulta de datos de pago.
pub(crate) async fn detalle_auditado(
    conexion: &mut MySqlConnection,
    fila: FilaFacturaSaldo,
    ctx: &Contexto,
    actor: &Sujeto,
) -> Resultado<FacturaDetalle> {
    let incluir_pagos = ctx.puede(actor, permiso::PAGOS_VER);
    let detalle = detalle(conexion, fila, incluir_pagos).await?;
    if incluir_pagos {
        auditoria::registrar(
            conexion,
            &ctx.apunte(actor, Accion::Consulta, ENTIDAD_PAGO, 0)
                .con_despues(json!({
                    "factura_id": detalle.factura.id,
                    "resultados": detalle.cobros.len(),
                })),
        )
        .await?;
    }
    Ok(detalle)
}

impl ServicioFacturacion {
    /// Página de facturas con su saldo (permiso `facturacion.facturas_ver`).
    pub async fn listar_facturas(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
        pagina: u32,
        tam: u32,
    ) -> Resultado<Pagina<Factura>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_FACTURAS)?;
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::FACTURAS_VER) {
            return Err(sin_permiso(permiso::FACTURAS_VER));
        }
        pagina_de_facturas(&mut conexion, filtro, pagina, tam, orden).await
    }

    /// Una factura con su saldo, líneas, albaranes y rectificativa (`facturacion.facturas_ver`).
    /// Los datos de pago exigen `facturacion.pagos_ver` y su consulta queda auditada.
    pub async fn consultar_factura(&self, actor: &Sujeto, id: u64) -> Resultado<FacturaDetalle> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::FACTURAS_VER) {
            return Err(sin_permiso(permiso::FACTURAS_VER));
        }
        let fila = repo::factura_con_saldo(&mut tx, id)
            .await?
            .ok_or_else(no_encontrada)?;
        let detalle = detalle_auditado(&mut tx, fila, &ctx, actor).await?;
        tx.commit().await?;
        Ok(detalle)
    }

    /// IVA repercutido de un año por trimestre y tipo (PI-101; `facturacion.facturas_ver`).
    pub async fn resumen_iva(&self, actor: &Sujeto, anio: i32) -> Resultado<Vec<ResumenIva>> {
        if !(2000..=2100).contains(&anio) {
            return Err(ErrorNucleo::validacion(
                "anio",
                "debe estar entre 2000 y 2100",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::FACTURAS_VER) {
            return Err(sin_permiso(permiso::FACTURAS_VER));
        }
        Ok(repo::iva_del_anio(&mut conexion, anio)
            .await?
            .into_iter()
            .map(|f| ResumenIva {
                trimestre: f.trimestre,
                moneda: f.moneda,
                porcentaje_centesimas: f.porcentaje_centesimas,
                base_cent: f.base_cent,
                cuota_cent: f.cuota_cent,
            })
            .collect())
    }

    /// PDF de una factura (`facturacion.facturas_ver`): nombre del fichero y contenido.
    pub async fn pdf_factura(&self, actor: &Sujeto, id: u64) -> Resultado<(String, Vec<u8>)> {
        let mut conexion = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.puede(actor, permiso::FACTURAS_VER) {
            return Err(sin_permiso(permiso::FACTURAS_VER));
        }
        let fila = repo::factura_con_saldo(&mut conexion, id)
            .await?
            .ok_or_else(no_encontrada)?;
        let detalle = detalle(&mut conexion, fila, false).await?;
        let documento = crate::pdf::documento(&mut conexion, &detalle).await?;
        conexion.commit().await?;
        Ok(documento)
    }

    /// Factura a mano unos albaranes pendientes del mismo cliente (`facturacion.facturas_emitir`).
    /// Sale emitida, como todas (PI-66), con el vencimiento del cliente (PI-103).
    pub async fn emitir_factura(
        &self,
        actor: &Sujeto,
        datos: &EmisionManual<'_>,
    ) -> Resultado<FacturaEmitida> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let mut tx = exigir(
            tx,
            &ctx,
            actor,
            permiso::FACTURAS_EMITIR,
            Accion::Alta,
            ENTIDAD_FACTURA,
            None,
        )
        .await?;
        if datos.albaranes.is_empty() {
            return Err(ErrorNucleo::validacion(
                "albaranes",
                "indica al menos un albarán",
            ));
        }
        let albaranes = repo::albaranes_por_ids(&mut tx, datos.albaranes).await?;
        if albaranes.len() != datos.albaranes.len() {
            return Err(ErrorNucleo::NoEncontrado("albarán".into()));
        }
        if let Some(a) = albaranes
            .iter()
            .find(|a| a.factura_id.is_some() || a.estado == "anulado")
        {
            return Err(ErrorNucleo::Conflicto(format!(
                "el albarán {} ya está facturado o anulado",
                a.codigo
            )));
        }
        let mut grupos = emision::agrupar_por_cliente(&mut tx, albaranes).await?;
        if grupos.len() != 1 {
            return Err(ErrorNucleo::validacion(
                "albaranes",
                "deben ser del mismo cliente y de la misma moneda",
            ));
        }
        let grupo = grupos.remove(0);
        let condiciones = terceros::interfaz::condiciones_cobro(&mut tx, grupo.cliente_id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("cliente".into()))?;
        let hoy = Utc::now().date_naive();
        let origen = if datos.a_peticion_del_cliente {
            "solicitud_cliente"
        } else {
            "manual"
        };
        let primera = grupo.albaranes.iter().map(|a| a.fecha).min().unwrap_or(hoy);
        let ultima = grupo.albaranes.iter().map(|a| a.fecha).max().unwrap_or(hoy);
        let emitida = emision::facturar_albaranes(
            &mut tx,
            &grupo,
            hoy,
            Some((primera, ultima)),
            condiciones.vencimiento_dias,
            origen,
            Some(actor.usuario_id),
        )
        .await?;
        tx.commit().await?;
        Ok(emitida)
    }

    /// Anula por completo una factura ordinaria con una rectificativa de serie propia
    /// (`facturacion.facturas_rectificar`, PI-104). La original no cambia.
    pub async fn rectificar_factura(
        &self,
        actor: &Sujeto,
        id: u64,
        motivo: &str,
    ) -> Resultado<FacturaEmitida> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let original = repo::factura_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        if !ctx.puede(actor, permiso::FACTURAS_RECTIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_FACTURA,
                Some(id),
                json!({ "rectifica": id }),
                permiso::FACTURAS_RECTIFICAR,
            )
            .await);
        }
        let motivo = dominio::texto("motivo", motivo, 500)?;
        if TipoFactura::de_serie(&original.serie) == TipoFactura::Rectificativa {
            return Err(ErrorNucleo::Conflicto(
                "una rectificativa no se rectifica".into(),
            ));
        }
        if original.estado != "emitida" {
            return Err(ErrorNucleo::Conflicto("la factura no está emitida".into()));
        }
        // Tampoco se anula entera si ya tiene rectificativas de reembolsos parciales: se
        // rectificaría dos veces lo mismo.
        if let Some(r) = repo::rectificativa_de(&mut tx, id).await? {
            return Err(ErrorNucleo::Conflicto(format!(
                "la factura ya está rectificada por la {}",
                dominio::codigo_factura(&r.serie, r.numero)
            )));
        }
        let codigo_original = dominio::codigo_factura(&original.serie, original.numero);
        let lineas: Vec<DatosLineaFactura> = repo::lineas_factura(&mut tx, id)
            .await?
            .into_iter()
            .map(|l| DatosLineaFactura {
                albaran_linea_id: None,
                concepto: format!("Rectifica {codigo_original}: {}", l.concepto)
                    .chars()
                    .take(255)
                    .collect(),
                cantidad: l.cantidad,
                precio_unitario_cent: -l.precio_unitario_cent,
                porcentaje_centesimas: l.porcentaje_centesimas,
                base_cent: -l.base_cent,
                cuota_cent: -l.cuota_cent,
            })
            .collect();
        let hoy = Utc::now().date_naive();
        let emitida = emision::emitir(
            &mut tx,
            &NuevaFactura {
                tipo: TipoFactura::Rectificativa,
                cliente_id: original.cliente_id,
                pedido_id: original.pedido_id,
                fecha_emision: hoy,
                periodo: original.periodo_desde.zip(original.periodo_hasta),
                fecha_vencimiento: hoy,
                moneda: original.moneda.clone(),
                origen: "manual",
                rectifica_id: Some(id),
                emitida_por: Some(actor.usuario_id),
                lineas,
            },
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Modificacion, ENTIDAD_FACTURA, id)
                .con_despues(json!({
                    "rectificada_por": emitida.codigo,
                    "motivo": motivo,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(emitida)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rf85_valida_los_filtros_de_estado_de_cobro() {
        // T-FACT-A04
        for estado in ["pendiente", "parcial", "pagada"] {
            let filtro = format!(" {estado} ");
            assert_eq!(
                estado_pago(&filtro).expect("estado de cobro válido"),
                estado
            );
        }
        assert!(matches!(
            estado_pago("en_revision"),
            Err(ErrorNucleo::Validacion { campo, .. }) if campo == "estado_pago"
        ));
    }
}
