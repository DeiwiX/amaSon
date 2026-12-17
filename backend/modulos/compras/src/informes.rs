//! Margen venta − compra y exportación para la gestoría (PI-99, PI-101).
//!
//! - **Margen** (PI-99): por cada pedido de venta con compras no canceladas, la base sin IVA de
//!   la venta (líneas del pedido con su descuento, por `pedidos::interfaz`) menos la base de lo
//!   comprado para él (cantidad pedida × precio de compra). Lo consultan quienes tienen a la vez
//!   `compras.pedidos_ver` y `compras.facturas_ver`. **[PROVISIONAL · PI-99]:** se valora lo
//!   pedido, no lo recibido, y no entran portes ni otros gastos; las compras de existencias sin
//!   pedido de venta no se reparten.
//! - **Exportación** (PI-101) de facturas recibidas, pagos e IVA soportado en CSV que abre Excel
//!   **[PROVISIONAL · D-06]**. Los pagos son sensibles: exportarlos pide `compras.pagos_ver` y
//!   queda en la auditoría.
//! - **[PROVISIONAL · PI-113]:** solo en euros.

use chrono::{Datelike, NaiveDate};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, Celda, EstadoPago};
use crate::facturas::{ENTIDAD_PAGO, hoy, resumenes};
use crate::repositorio as repo;
use crate::servicio::{
    DEPARTAMENTO_COMPRAS, DEPARTAMENTO_CONTABILIDAD, ServicioCompras, permitido, prohibido,
};
use crate::{CODIGO, permiso};

/// Margen de un pedido de venta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MargenPedido {
    pub pedido_venta_id: u64,
    /// `PED-2026-000123`; vacío si el pedido ya no existe.
    pub pedido_codigo: String,
    /// Estado del pedido de venta.
    pub estado_venta: String,
    /// Compras no canceladas para este pedido.
    pub compras: u32,
    /// Fecha de la primera de esas compras.
    pub fecha: NaiveDate,
    pub moneda: String,
    pub venta_base_cent: i64,
    pub compra_base_cent: i64,
    pub margen_cent: i64,
}

/// Margen de un periodo, por pedido de venta y en total.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Margen {
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub pedidos: Vec<MargenPedido>,
    pub venta_base_cent: i64,
    pub compra_base_cent: i64,
    pub margen_cent: i64,
}

/// Qué se exporta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conjunto {
    Facturas,
    Pagos,
    Iva,
}

impl Conjunto {
    pub fn desde_texto(texto: &str) -> Option<Self> {
        match texto {
            "facturas" => Some(Self::Facturas),
            "pagos" => Some(Self::Pagos),
            "iva" => Some(Self::Iva),
            _ => None,
        }
    }
}

/// Fichero exportado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exportacion {
    /// Nombre propuesto, p. ej. `compras-facturas-2026-10-01-2026-12-31.csv`.
    pub nombre: String,
    pub datos: Vec<u8>,
}

/// Filtro de la exportación: fechas para facturas y pagos; año para el IVA (por defecto, el
/// actual).
#[derive(Debug, Clone, Copy, Default)]
pub struct FiltroExportacion {
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub anio: Option<i32>,
}

fn validar_fechas(desde: Option<NaiveDate>, hasta: Option<NaiveDate>) -> Resultado<()> {
    if let (Some(d), Some(h)) = (desde, hasta)
        && d > h
    {
        return Err(ErrorNucleo::validacion(
            "hasta",
            "no puede ser anterior a desde",
        ));
    }
    Ok(())
}

fn periodo(desde: Option<NaiveDate>, hasta: Option<NaiveDate>) -> String {
    match (desde, hasta) {
        (None, None) => "todo".into(),
        (d, h) => format!(
            "{}-{}",
            d.map_or_else(|| "inicio".into(), |d| d.to_string()),
            h.map_or_else(|| "hoy".into(), |h| h.to_string())
        ),
    }
}

fn porcentaje(centesimas: i64) -> String {
    dominio::importe_csv(centesimas)
}

fn estado_pago_csv(estado: EstadoPago) -> &'static str {
    match estado {
        EstadoPago::Pendiente => "Pendiente",
        EstadoPago::Parcial => "Pagada en parte",
        EstadoPago::Pagada => "Pagada",
        EstadoPago::Vencida => "Vencida",
    }
}

impl ServicioCompras {
    /// Margen venta − compra por pedido de venta, con las compras de fecha entre `desde` y
    /// `hasta` (permisos `compras.pedidos_ver` y `compras.facturas_ver`; PI-99)
    /// [PROVISIONAL · PI-99].
    pub async fn margen(
        &self,
        actor: &Sujeto,
        desde: Option<NaiveDate>,
        hasta: Option<NaiveDate>,
    ) -> Resultado<Margen> {
        validar_fechas(desde, hasta)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::PEDIDOS_VER, DEPARTAMENTO_COMPRAS) {
            return Err(prohibido(permiso::PEDIDOS_VER));
        }
        if !permitido(
            &matriz,
            actor,
            permiso::FACTURAS_VER,
            DEPARTAMENTO_CONTABILIDAD,
        ) {
            return Err(prohibido(permiso::FACTURAS_VER));
        }
        let filas = repo::compras_por_venta(&mut conexion, desde, hasta).await?;
        let mut pedidos = Vec::with_capacity(filas.len());
        for f in filas {
            let venta =
                pedidos::interfaz::pedido_para_facturar(&mut conexion, f.pedido_venta_id, false)
                    .await?;
            let (codigo, estado, venta_base) = venta.map_or_else(
                || (String::new(), String::new(), 0),
                |v| {
                    let base = v.lineas.iter().map(|l| l.base_cent()).sum::<i64>();
                    (v.codigo, v.estado, base)
                },
            );
            pedidos.push(MargenPedido {
                pedido_venta_id: f.pedido_venta_id,
                pedido_codigo: codigo,
                estado_venta: estado,
                compras: u32::try_from(f.compras).unwrap_or(u32::MAX),
                fecha: f.primera,
                moneda: f.moneda,
                venta_base_cent: venta_base,
                compra_base_cent: f.base_cent,
                margen_cent: venta_base - f.base_cent,
            });
        }
        let venta_base_cent = pedidos.iter().map(|p| p.venta_base_cent).sum();
        let compra_base_cent = pedidos.iter().map(|p| p.compra_base_cent).sum();
        Ok(Margen {
            desde,
            hasta,
            pedidos,
            venta_base_cent,
            compra_base_cent,
            margen_cent: venta_base_cent - compra_base_cent,
        })
    }

    /// Exporta facturas recibidas (`compras.facturas_ver`), pagos (`compras.pagos_ver`, queda
    /// en la auditoría) o el IVA soportado de un año (`compras.facturas_ver`) en CSV para la
    /// gestoría (PI-101) [PROVISIONAL · D-06].
    pub async fn exportar(
        &self,
        actor: &Sujeto,
        conjunto: Conjunto,
        filtro: FiltroExportacion,
    ) -> Resultado<Exportacion> {
        validar_fechas(filtro.desde, filtro.hasta)?;
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        let necesario = match conjunto {
            Conjunto::Pagos => permiso::PAGOS_VER,
            Conjunto::Facturas | Conjunto::Iva => permiso::FACTURAS_VER,
        };
        if !permitido(&matriz, actor, necesario, DEPARTAMENTO_CONTABILIDAD) {
            return Err(prohibido(necesario));
        }
        let exportacion = match conjunto {
            Conjunto::Facturas => {
                let (filas, _) = repo::listar_facturas(
                    &mut tx,
                    &repo::FiltroFacturas {
                        desde: filtro.desde,
                        hasta: filtro.hasta,
                        limite: u32::MAX,
                        ..Default::default()
                    },
                )
                .await?;
                let ids: Vec<u64> = filas.iter().map(|f| f.id).collect();
                let impuestos = repo::impuestos_de(&mut tx, &ids).await?;
                let facturas = resumenes(&mut tx, filas).await?;
                let mut celdas = Vec::with_capacity(facturas.len());
                for f in facturas {
                    let de_esta = impuestos.iter().filter(|i| i.factura_id == f.id);
                    let base: i64 = de_esta.clone().map(|i| i.base_cent).sum();
                    let cuota: i64 = de_esta.map(|i| i.cuota_cent).sum();
                    celdas.push(vec![
                        Celda::fecha(f.fecha),
                        f.vencimiento.map_or_else(|| Celda::texto(""), Celda::fecha),
                        Celda::texto(f.proveedor_codigo),
                        Celda::texto(f.proveedor_nombre),
                        Celda::texto(f.numero_proveedor),
                        Celda::texto(f.pedido_codigo.unwrap_or_default()),
                        Celda::importe(base),
                        Celda::importe(cuota),
                        Celda::importe(f.total_cent),
                        Celda::importe(f.pagado_cent),
                        Celda::importe(f.total_cent - f.pagado_cent),
                        Celda::texto(estado_pago_csv(f.estado_pago)),
                        Celda::texto(f.moneda),
                    ]);
                }
                Exportacion {
                    nombre: format!(
                        "compras-facturas-{}.csv",
                        periodo(filtro.desde, filtro.hasta)
                    ),
                    datos: dominio::csv(
                        &[
                            "Fecha",
                            "Vencimiento",
                            "Código del proveedor",
                            "Proveedor",
                            "Número de factura",
                            "Pedido de compra",
                            "Base",
                            "IVA",
                            "Total",
                            "Pagado",
                            "Pendiente",
                            "Estado del pago",
                            "Moneda",
                        ],
                        &celdas,
                    ),
                }
            }
            Conjunto::Pagos => {
                let pagos = repo::pagos_entre(&mut tx, filtro.desde, filtro.hasta).await?;
                let mut ids: Vec<u64> = pagos.iter().map(|p| p.proveedor_id).collect();
                ids.sort_unstable();
                ids.dedup();
                let proveedores = terceros::interfaz::proveedores(&mut tx, &ids).await?;
                let celdas: Vec<Vec<Celda>> = pagos
                    .iter()
                    .map(|p| {
                        let proveedor = proveedores.iter().find(|x| x.id == p.proveedor_id);
                        vec![
                            Celda::fecha(p.fecha),
                            Celda::texto(proveedor.map(|x| x.codigo.clone()).unwrap_or_default()),
                            Celda::texto(
                                proveedor
                                    .map(|x| x.razon_social.clone())
                                    .unwrap_or_default(),
                            ),
                            Celda::texto(p.numero_proveedor.clone()),
                            Celda::importe(p.importe_cent),
                            Celda::texto(p.metodo.clone()),
                            Celda::texto(p.referencia.clone().unwrap_or_default()),
                            Celda::texto(p.moneda.clone()),
                        ]
                    })
                    .collect();
                let departamento =
                    interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_CONTABILIDAD).await?;
                auditoria::registrar(
                    &mut tx,
                    &Apunte::new(CODIGO, Accion::Consulta, ENTIDAD_PAGO)
                        .con_usuario(actor.usuario_id)
                        .con_departamento(departamento)
                        .con_despues(json!({
                            "exportacion": "csv",
                            "desde": filtro.desde,
                            "hasta": filtro.hasta,
                            "resultados": celdas.len(),
                        })),
                )
                .await?;
                Exportacion {
                    nombre: format!("compras-pagos-{}.csv", periodo(filtro.desde, filtro.hasta)),
                    datos: dominio::csv(
                        &[
                            "Fecha",
                            "Código del proveedor",
                            "Proveedor",
                            "Número de factura",
                            "Importe",
                            "Método",
                            "Referencia",
                            "Moneda",
                        ],
                        &celdas,
                    ),
                }
            }
            Conjunto::Iva => {
                let anio = filtro.anio.unwrap_or_else(|| hoy().year());
                if !(2000..=2100).contains(&anio) {
                    return Err(ErrorNucleo::validacion(
                        "anio",
                        "debe estar entre 2000 y 2100",
                    ));
                }
                let celdas: Vec<Vec<Celda>> = repo::iva_anio(&mut tx, anio)
                    .await?
                    .into_iter()
                    .map(|f| {
                        vec![
                            Celda::Numero(anio.to_string()),
                            Celda::Numero(f.trimestre.to_string()),
                            Celda::Numero(porcentaje(f.porcentaje_centesimas)),
                            Celda::importe(f.base_cent),
                            Celda::importe(f.cuota_cent),
                            Celda::texto(f.moneda),
                        ]
                    })
                    .collect();
                Exportacion {
                    nombre: format!("compras-iva-soportado-{anio}.csv"),
                    datos: dominio::csv(
                        &["Año", "Trimestre", "IVA %", "Base", "Cuota", "Moneda"],
                        &celdas,
                    ),
                }
            }
        };
        tx.commit().await?;
        Ok(exportacion)
    }
}
