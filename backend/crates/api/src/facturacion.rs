//! Rutas HTTP de `facturacion` (propuesta, ADR-0010): facturas, albaranes, cobros, reembolsos,
//! condiciones de cobro, reclamaciones y «Mis facturas» (PI-66, PI-102, PI-103, PI-104).
//!
//! Las reglas (quién puede, cuándo se factura, numeración, saldos, auditoría) están en el módulo
//! [`facturacion`]; aquí solo se valida el formato y se traduce el resultado. Los
//! identificadores van como texto; las fechas, como `AAAA-MM-DD`; los importes, en céntimos con
//! su moneda.

use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use facturacion::albaranes::{
    Albaran, AlbaranDetalle, FiltroListado as FiltroAlbaranes, LineaServida, NuevoAlbaran,
};
use facturacion::condiciones::CambioCondiciones;
use facturacion::emision::FacturaEmitida;
use facturacion::facturas::{
    EmisionManual, Factura, FacturaDetalle, FiltroListado as FiltroFacturas, ResumenIva,
};
use facturacion::pagos::{CobroDeFacturaNuevo, FiltroListado as FiltroPagos, NuevoCobro, Pago};
use facturacion::reclamaciones::{
    FiltroListado as FiltroReclamaciones, NuevaReclamacion, Reclamacion,
};
use facturacion::servicio::{Pagina, ServicioFacturacion};
use nucleo::ErrorNucleo;
use serde::{Deserialize, Serialize};
use terceros::interfaz::CondicionesCobro;
use utoipa::{IntoParams, ToSchema};

use crate::catalogo::{ImporteApi, anulable};
use crate::docs::{Creado, Fichero, disposicion};
use crate::error::ErrorApi;
use crate::estado::EstadoApp;
use crate::ident::{Consulta, Cuerpo, SesionActual};

/// Rutas del módulo, relativas a `/api/v1/facturacion`.
pub fn rutas() -> Router<EstadoApp> {
    Router::new()
        .route("/facturas", get(listar_facturas).post(emitir_factura))
        .route("/facturas/cierre", post(cerrar_periodos))
        .route("/facturas/{id}", get(consultar_factura))
        .route("/facturas/{id}/pdf", get(pdf_factura))
        .route("/facturas/{id}/rectificar", post(rectificar_factura))
        .route("/facturas/{id}/cobros", post(cobrar_factura))
        .route("/iva", get(resumen_iva))
        .route("/albaranes", get(listar_albaranes).post(crear_albaran))
        .route("/albaranes/{id}", get(consultar_albaran))
        .route("/albaranes/{id}/entregar", post(entregar_albaran))
        .route("/albaranes/{id}/anular", post(anular_albaran))
        .route("/pedidos/{id}/cobro", post(cobrar_pedido))
        .route("/pagos", get(listar_pagos))
        .route("/pagos/{id}/reembolsos", post(reembolsar))
        .route(
            "/clientes/{id}/condiciones",
            get(condiciones).patch(cambiar_condiciones),
        )
        .route(
            "/reclamaciones",
            get(listar_reclamaciones).post(crear_reclamacion),
        )
        .route("/reclamaciones/{id}/estado", post(estado_reclamacion))
        .route("/mis-facturas", get(mis_facturas))
        .route("/mis-facturas/{id}", get(mi_factura))
        .route("/mis-facturas/{id}/pdf", get(pdf_mi_factura))
        .route("/mis-facturas/{id}/pagar", post(pagar_mi_factura))
}

fn servicio(estado: &EstadoApp) -> ServicioFacturacion {
    ServicioFacturacion::new(estado.pool.clone())
}

/// Un identificador que no es un número no puede existir: 404, no 400.
fn id_de(texto: &str, que: &str) -> Result<u64, ErrorApi> {
    texto
        .parse()
        .map_err(|_| ErrorApi(ErrorNucleo::NoEncontrado(que.into())))
}

/// Identificador enviado en el cuerpo o en la consulta: si no es un número, es un dato no válido.
fn id_campo(campo: &str, texto: &str) -> Result<u64, ErrorApi> {
    texto.trim().parse().map_err(|_| {
        ErrorApi(ErrorNucleo::validacion(
            campo,
            "debe ser un identificador numérico",
        ))
    })
}

fn id_opcional(campo: &str, texto: Option<&str>) -> Result<Option<u64>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| id_campo(campo, t))
        .transpose()
}

fn fecha_opcional(campo: &str, texto: Option<&str>) -> Result<Option<NaiveDate>, ErrorApi> {
    texto
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| {
            NaiveDate::parse_from_str(t, "%Y-%m-%d").map_err(|_| {
                ErrorApi(ErrorNucleo::validacion(
                    campo,
                    "debe ser una fecha AAAA-MM-DD",
                ))
            })
        })
        .transpose()
}

fn importe(centimos: i64, moneda: &str) -> ImporteApi {
    ImporteApi {
        centimos,
        moneda: moneda.to_string(),
    }
}

/// Respuesta con un PDF para descargar.
fn pdf(nombre: &str, datos: Vec<u8>) -> Response {
    let mut r = (StatusCode::OK, datos).into_response();
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/pdf"),
    );
    h.insert(header::CONTENT_DISPOSITION, disposicion(nombre));
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    r
}

// ---------------------------------------------------------------------------------------------
// Tipos del contrato
// ---------------------------------------------------------------------------------------------

/// Factura con su saldo (PI-104).
#[derive(Debug, Serialize, ToSchema)]
pub struct FacturaApi {
    pub id: String,
    /// Serie por tipo y año y número correlativo (PI-66).
    #[schema(example = "A2026-000123")]
    pub codigo: String,
    #[schema(example = "A2026")]
    pub serie: String,
    pub numero: u32,
    /// `ordinaria` o `rectificativa`.
    pub tipo: String,
    pub cliente_id: String,
    #[schema(example = "CLI-000123")]
    pub cliente_codigo: String,
    pub cliente_nombre: String,
    /// Pedido pagado que factura, si se emitió al pagar (PI-66).
    pub pedido_id: Option<String>,
    pub fecha_emision: String,
    pub periodo_desde: Option<String>,
    pub periodo_hasta: Option<String>,
    pub fecha_vencimiento: String,
    pub base: ImporteApi,
    pub impuestos: ImporteApi,
    pub total: ImporteApi,
    pub cobrado: ImporteApi,
    pub pendiente: ImporteApi,
    /// Lo devuelto al cliente de los cobros. En el detalle requiere permiso de consulta de pagos.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reembolsado: Option<ImporteApi>,
    /// `pendiente`, `parcial`, `pagada`, `vencida`, `reembolsada` o `anulada`.
    pub estado_pago: String,
    /// `automatica`, `manual` o `solicitud_cliente`.
    pub origen: String,
    pub rectifica_id: Option<String>,
}

impl From<Factura> for FacturaApi {
    fn from(f: Factura) -> Self {
        let m = f.moneda.as_str();
        Self {
            id: f.id.to_string(),
            base: importe(f.base_cent, m),
            impuestos: importe(f.impuestos_cent, m),
            total: importe(f.total_cent, m),
            cobrado: importe(f.cobrado_cent, m),
            pendiente: importe(f.pendiente_cent, m),
            reembolsado: f.reembolsado_cent.map(|cent| importe(cent, m)),
            codigo: f.codigo,
            serie: f.serie,
            numero: f.numero,
            tipo: f.tipo,
            cliente_id: f.cliente_id.to_string(),
            cliente_codigo: f.cliente_codigo,
            cliente_nombre: f.cliente_nombre,
            pedido_id: f.pedido_id.map(|p| p.to_string()),
            fecha_emision: f.fecha_emision.to_string(),
            periodo_desde: f.periodo_desde.map(|d| d.to_string()),
            periodo_hasta: f.periodo_hasta.map(|d| d.to_string()),
            fecha_vencimiento: f.fecha_vencimiento.to_string(),
            estado_pago: f.estado_pago,
            origen: f.origen,
            rectifica_id: f.rectifica_id.map(|r| r.to_string()),
        }
    }
}

/// Página de facturas.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaFacturas {
    pub datos: Vec<FacturaApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

impl From<Pagina<Factura>> for PaginaFacturas {
    fn from(p: Pagina<Factura>) -> Self {
        Self {
            datos: p.datos.into_iter().map(Into::into).collect(),
            pagina: p.pagina,
            tam: p.tam,
            total: p.total,
        }
    }
}

/// Línea de una factura (copia fija, IVA por línea, PI-104).
#[derive(Debug, Serialize, ToSchema)]
pub struct LineaFacturaApi {
    pub linea: u16,
    pub concepto: String,
    pub cantidad: u32,
    pub precio_unitario: ImporteApi,
    /// Porcentaje del impuesto (21.0).
    pub porcentaje_impuesto: f64,
    pub base: ImporteApi,
    pub cuota: ImporteApi,
}

/// Cobro o reembolso aplicado a una factura.
#[derive(Debug, Serialize, ToSchema)]
pub struct CobroFacturaApi {
    pub pago_id: String,
    pub momento: String,
    pub tipo: String,
    pub importe: ImporteApi,
    pub modalidad: String,
}

/// Documento relacionado: identificador y código.
#[derive(Debug, Serialize, ToSchema)]
pub struct ReferenciaApi {
    pub id: String,
    pub codigo: String,
}

fn referencia((id, codigo): (u64, String)) -> ReferenciaApi {
    ReferenciaApi {
        id: id.to_string(),
        codigo,
    }
}

/// Rectificativa de un reembolso parcial (total negativo).
#[derive(Debug, Serialize, ToSchema)]
pub struct RectificativaApi {
    pub id: String,
    #[schema(example = "R2026-000004")]
    pub codigo: String,
    pub total: ImporteApi,
}

/// Factura con sus líneas, sus albaranes, sus cobros y su rectificativa.
#[derive(Debug, Serialize, ToSchema)]
pub struct FacturaDetalleApi {
    pub factura: FacturaApi,
    pub pedido_codigo: Option<String>,
    pub lineas: Vec<LineaFacturaApi>,
    pub albaranes: Vec<ReferenciaApi>,
    pub cobros: Vec<CobroFacturaApi>,
    /// Rectificativa que la anula entera, si la tiene.
    pub rectificada_por: Option<ReferenciaApi>,
    /// Rectificativas de sus reembolsos parciales, por orden de emisión.
    pub rectificativas_parciales: Vec<RectificativaApi>,
    /// Factura que rectifica, si es rectificativa.
    pub rectifica: Option<ReferenciaApi>,
}

impl From<FacturaDetalle> for FacturaDetalleApi {
    fn from(d: FacturaDetalle) -> Self {
        let moneda = d.factura.moneda.clone();
        let m = moneda.as_str();
        Self {
            factura: d.factura.into(),
            pedido_codigo: d.pedido_codigo,
            lineas: d
                .lineas
                .into_iter()
                .map(|l| LineaFacturaApi {
                    linea: l.linea,
                    concepto: l.concepto,
                    cantidad: l.cantidad,
                    precio_unitario: importe(l.precio_unitario_cent, m),
                    porcentaje_impuesto: l.porcentaje_centesimas as f64 / 100.0,
                    base: importe(l.base_cent, m),
                    cuota: importe(l.cuota_cent, m),
                })
                .collect(),
            albaranes: d.albaranes.into_iter().map(referencia).collect(),
            cobros: d
                .cobros
                .into_iter()
                .map(|c| CobroFacturaApi {
                    pago_id: c.pago_id.to_string(),
                    momento: c.momento.to_rfc3339(),
                    tipo: c.tipo,
                    importe: importe(c.importe_cent, m),
                    modalidad: c.modalidad,
                })
                .collect(),
            rectificada_por: d.rectificada_por.map(referencia),
            rectificativas_parciales: d
                .rectificativas_parciales
                .into_iter()
                .map(|(id, codigo, total)| RectificativaApi {
                    id: id.to_string(),
                    codigo,
                    total: importe(total, m),
                })
                .collect(),
            rectifica: d.rectifica.map(referencia),
        }
    }
}

/// Factura recién emitida.
#[derive(Debug, Serialize, ToSchema)]
pub struct FacturaEmitidaApi {
    pub id: String,
    #[schema(example = "A2026-000123")]
    pub codigo: String,
    pub cliente_id: String,
    pub total: ImporteApi,
}

impl From<FacturaEmitida> for FacturaEmitidaApi {
    fn from(f: FacturaEmitida) -> Self {
        Self {
            id: f.id.to_string(),
            total: importe(f.total_cent, &f.moneda),
            codigo: f.codigo,
            cliente_id: f.cliente_id.to_string(),
        }
    }
}

/// Filtros combinables y página del listado de facturas.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaFacturas {
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    pub cliente_id: Option<String>,
    pub pedido_id: Option<String>,
    /// `ordinaria` o `rectificativa`.
    pub tipo: Option<String>,
    /// `pendiente`, `parcial`, `pagada`, `vencida`, `reembolsada` o `anulada`.
    pub estado_pago: Option<String>,
    /// Emitidas desde esta fecha (AAAA-MM-DD).
    pub desde: Option<String>,
    /// Emitidas hasta esta fecha (AAAA-MM-DD).
    pub hasta: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `numero`, `fecha_emision`, `fecha_vencimiento`, `total`, `estado_pago`.
    /// Sin él, de la más reciente a la más antigua.
    pub orden: Option<String>,
}

/// Albaranes que se facturan a mano.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionEmision {
    pub albaranes: Vec<String>,
    /// La pide el cliente (RF-123).
    #[serde(default)]
    pub a_peticion_del_cliente: bool,
}

/// Rectificativa que anula una factura (PI-104).
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionRectificar {
    pub motivo: String,
}

/// Facturas emitidas al cerrar el periodo.
#[derive(Debug, Serialize, ToSchema)]
pub struct ResultadoCierreApi {
    pub emitidas: Vec<FacturaEmitidaApi>,
    /// Clientes que no se han podido facturar, con el motivo.
    pub errores: Vec<ErrorCierreApi>,
}

/// Cliente que no se ha podido facturar al cerrar el periodo.
#[derive(Debug, Serialize, ToSchema)]
pub struct ErrorCierreApi {
    pub cliente_id: String,
    pub motivo: String,
}

/// IVA repercutido de un trimestre y tipo (PI-101).
#[derive(Debug, Serialize, ToSchema)]
pub struct ResumenIvaApi {
    pub trimestre: u8,
    pub porcentaje_impuesto: f64,
    pub base: ImporteApi,
    pub cuota: ImporteApi,
}

impl From<ResumenIva> for ResumenIvaApi {
    fn from(r: ResumenIva) -> Self {
        Self {
            trimestre: r.trimestre,
            porcentaje_impuesto: r.porcentaje_centesimas as f64 / 100.0,
            base: importe(r.base_cent, &r.moneda),
            cuota: importe(r.cuota_cent, &r.moneda),
        }
    }
}

/// Año del resumen de IVA.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaIva {
    /// Año; el actual si no se indica.
    #[param(example = 2026)]
    pub anio: Option<i32>,
}

/// Albarán.
#[derive(Debug, Serialize, ToSchema)]
pub struct AlbaranApi {
    pub id: String,
    #[schema(example = "ALB-2026-000123")]
    pub codigo: String,
    pub pedido_id: String,
    #[schema(example = "PED-2026-000123")]
    pub pedido_codigo: String,
    pub fecha: String,
    /// `emitido`, `entregado` o `anulado`.
    pub estado: String,
    pub factura_id: Option<String>,
}

impl From<Albaran> for AlbaranApi {
    fn from(a: Albaran) -> Self {
        Self {
            id: a.id.to_string(),
            codigo: a.codigo,
            pedido_id: a.pedido_id.to_string(),
            pedido_codigo: a.pedido_codigo,
            fecha: a.fecha.to_string(),
            estado: a.estado,
            factura_id: a.factura_id.map(|f| f.to_string()),
        }
    }
}

/// Página de albaranes.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaAlbaranes {
    pub datos: Vec<AlbaranApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Línea de un albarán.
#[derive(Debug, Serialize, ToSchema)]
pub struct LineaAlbaranApi {
    /// Número de línea del pedido, desde 1.
    pub linea: u16,
    pub articulo_id: String,
    pub articulo_nombre: String,
    pub cantidad: u32,
}

/// Albarán con sus líneas.
#[derive(Debug, Serialize, ToSchema)]
pub struct AlbaranDetalleApi {
    pub albaran: AlbaranApi,
    pub lineas: Vec<LineaAlbaranApi>,
}

impl From<AlbaranDetalle> for AlbaranDetalleApi {
    fn from(d: AlbaranDetalle) -> Self {
        Self {
            albaran: d.albaran.into(),
            lineas: d
                .lineas
                .into_iter()
                .map(|l| LineaAlbaranApi {
                    linea: l.linea,
                    articulo_id: l.articulo_id.to_string(),
                    articulo_nombre: l.articulo_nombre,
                    cantidad: l.cantidad,
                })
                .collect(),
        }
    }
}

/// Filtros del listado de albaranes.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaAlbaranes {
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    pub pedido_id: Option<String>,
    pub factura_id: Option<String>,
    /// `true`: solo facturados; `false`: solo pendientes de facturar.
    pub facturado: Option<bool>,
    /// `emitido`, `entregado` o `anulado`.
    pub estado: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `fecha`, `estado`.
    /// Sin él, por fecha, del más reciente al más antiguo.
    pub orden: Option<String>,
}

/// Línea que sale en un albarán.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionLineaAlbaran {
    /// Número de línea del pedido, desde 1 (como sale en la ficha del pedido).
    pub linea: u16,
    pub cantidad: u32,
}

/// Albarán nuevo. Sin líneas, sale todo lo que queda por servir del pedido.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionAlbaran {
    pub pedido_id: String,
    /// Fecha de salida (AAAA-MM-DD); hoy si no se indica.
    pub fecha: Option<String>,
    #[serde(default)]
    pub lineas: Vec<PeticionLineaAlbaran>,
}

/// Albarán recién creado.
#[derive(Debug, Serialize, ToSchema)]
pub struct AlbaranCreadoApi {
    pub id: String,
    #[schema(example = "ALB-2026-000123")]
    pub codigo: String,
}

/// Cobro de un pedido entero.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCobro {
    /// `efectivo` o `tarjeta`.
    pub modalidad: String,
    /// Referencia del cobro; con tarjeta y sin referencia, la pone la aplicación (cobro ficticio,
    /// PI-112).
    pub referencia: Option<String>,
}

/// Pedido cobrado, con factura si se emite en el acto.
#[derive(Debug, Serialize, ToSchema)]
pub struct PedidoCobradoApi {
    #[schema(required = true)]
    pub factura: Option<FacturaEmitidaApi>,
    pub pago_id: String,
}

/// Cobro de una factura. Sin importe, se cobra todo lo pendiente.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCobroFactura {
    pub importe_cent: Option<i64>,
    /// `efectivo` o `tarjeta`.
    pub modalidad: String,
    pub referencia: Option<String>,
}

/// Cobro o reembolso.
#[derive(Debug, Serialize, ToSchema)]
pub struct PagoApi {
    pub id: String,
    pub cliente_id: Option<String>,
    /// `cobro` o `reembolso`.
    pub tipo: String,
    pub momento: String,
    pub importe: ImporteApi,
    pub modalidad: String,
    pub estado: String,
    pub referencia: Option<String>,
    pub pago_original_id: Option<String>,
}

impl From<Pago> for PagoApi {
    fn from(p: Pago) -> Self {
        Self {
            id: p.id.to_string(),
            cliente_id: p.cliente_id.map(|c| c.to_string()),
            momento: p.momento.to_rfc3339(),
            importe: importe(p.importe_cent, &p.moneda),
            tipo: p.tipo,
            modalidad: p.modalidad,
            estado: p.estado,
            referencia: p.referencia,
            pago_original_id: p.pago_original_id.map(|o| o.to_string()),
        }
    }
}

/// Página de pagos.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaPagos {
    pub datos: Vec<PagoApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Filtros del listado de pagos.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaPagos {
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    pub cliente_id: Option<String>,
    /// `cobro` o `reembolso`.
    pub tipo: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `momento`, `importe`, `tipo`, `estado`.
    /// Sin él, del más reciente al más antiguo.
    pub orden: Option<String>,
}

/// Reembolso de un cobro. Sin importe, todo lo que queda por reembolsar.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionReembolso {
    pub importe_cent: Option<i64>,
    pub motivo: String,
}

/// Reembolso registrado y su efecto en la factura del cobro (decisión del 18 dic 2026, PI-104).
#[derive(Debug, Serialize, ToSchema)]
pub struct ReembolsoApi {
    /// Identificador del reembolso.
    pub id: String,
    /// Factura del cobro, si el cobro está aplicado a una sola factura ordinaria.
    pub factura: Option<ReferenciaApi>,
    /// Con este reembolso la factura queda devuelta entera: su estado pasa a `reembolsada`.
    pub factura_reembolsada: bool,
    /// Rectificativa emitida por un reembolso parcial.
    pub rectificativa: Option<FacturaEmitidaApi>,
}

/// Condiciones de cobro de un cliente (RF-124; RN-12, RN-23; PI-63, PI-103).
#[derive(Debug, Serialize, ToSchema)]
pub struct CondicionesApi {
    pub cliente_id: String,
    /// `efectivo`, `tarjeta`, `plazos` o `acumulado`.
    pub modalidad_pago: String,
    /// `por_envio`, `mensual`, `bimestral` o `trimestral`. Con pagos aplazados, `por_envio` se
    /// factura al mes (el periodo por defecto, PI-66).
    pub periodo_facturacion: String,
    pub vencimiento_dias: u16,
    pub dia_cobro: Option<u8>,
    pub acumulado_autorizado_por: Option<String>,
}

impl From<CondicionesCobro> for CondicionesApi {
    fn from(c: CondicionesCobro) -> Self {
        Self {
            cliente_id: c.cliente_id.to_string(),
            modalidad_pago: c.modalidad_pago,
            periodo_facturacion: c.periodo_facturacion,
            vencimiento_dias: c.vencimiento_dias,
            dia_cobro: c.dia_cobro,
            acumulado_autorizado_por: c.acumulado_autorizado_por.map(|u| u.to_string()),
        }
    }
}

/// Cambio de las condiciones de cobro: lo que no se envía no cambia; `dia_cobro: null` lo borra.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionCondiciones {
    pub modalidad_pago: Option<String>,
    pub periodo_facturacion: Option<String>,
    pub vencimiento_dias: Option<u16>,
    #[serde(default, deserialize_with = "anulable")]
    #[schema(value_type = Option<u8>, nullable)]
    pub dia_cobro: Option<Option<u8>>,
}

/// Reclamación (RF-127).
#[derive(Debug, Serialize, ToSchema)]
pub struct ReclamacionApi {
    pub id: String,
    #[schema(example = "REC-2026-000123")]
    pub codigo: String,
    pub cliente_id: String,
    /// `reclamacion`, `reembolso`, `cancelacion` o `pago_pendiente`.
    pub tipo: String,
    pub pedido_id: Option<String>,
    pub factura_id: Option<String>,
    pub descripcion: String,
    /// `abierta`, `en_revision`, `resuelta` o `rechazada`.
    pub estado: String,
    pub resolucion: Option<String>,
    pub resuelta_en: Option<String>,
    pub creada_en: String,
}

impl From<Reclamacion> for ReclamacionApi {
    fn from(r: Reclamacion) -> Self {
        Self {
            id: r.id.to_string(),
            codigo: r.codigo,
            cliente_id: r.cliente_id.to_string(),
            tipo: r.tipo,
            pedido_id: r.pedido_id.map(|p| p.to_string()),
            factura_id: r.factura_id.map(|f| f.to_string()),
            descripcion: r.descripcion,
            estado: r.estado,
            resolucion: r.resolucion,
            resuelta_en: r.resuelta_en.map(|m| m.to_rfc3339()),
            creada_en: r.creada_en.to_rfc3339(),
        }
    }
}

/// Página de reclamaciones.
#[derive(Debug, Serialize, ToSchema)]
pub struct PaginaReclamaciones {
    pub datos: Vec<ReclamacionApi>,
    pub pagina: u32,
    pub tam: u32,
    pub total: u64,
}

/// Filtros del listado de reclamaciones.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaReclamaciones {
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    pub cliente_id: Option<String>,
    pub estado: Option<String>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `codigo`, `creada_en`, `estado`, `tipo`.
    /// Sin él, de la más reciente a la más antigua.
    pub orden: Option<String>,
}

/// Reclamación nueva.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionReclamacion {
    pub cliente_id: String,
    pub tipo: String,
    pub pedido_id: Option<String>,
    pub factura_id: Option<String>,
    pub descripcion: String,
}

/// Cambio de estado de una reclamación; al cerrarla hay que dar la resolución.
#[derive(Debug, Deserialize, ToSchema)]
pub struct PeticionEstadoReclamacion {
    pub estado: String,
    pub resolucion: Option<String>,
}

/// Página de «Mis facturas».
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ConsultaPagina {
    pub pagina: Option<u32>,
    pub tam: Option<u32>,
    /// Orden: campos separados por comas, con `-` delante para descendente (ADR-0010).
    /// Admite: `numero`, `fecha_emision`, `fecha_vencimiento`, `total`, `estado_pago`.
    /// Sin él, de la más reciente a la más antigua.
    pub orden: Option<String>,
}

// ---------------------------------------------------------------------------------------------
// Facturas
// ---------------------------------------------------------------------------------------------

/// Lista las facturas con su saldo (permiso `facturacion.facturas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/facturas",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaFacturas),
    responses(
        (status = 200, description = "Página de facturas, por defecto de la más reciente a la más antigua", body = PaginaFacturas),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Filtro u orden no válidos", body = crate::error::Problema)
    )
)]
pub async fn listar_facturas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaFacturas>,
) -> Result<Json<PaginaFacturas>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let filtro = FiltroFacturas {
        orden: c.orden.as_deref(),
        cliente_id: id_opcional("cliente_id", c.cliente_id.as_deref())?,
        pedido_id: id_opcional("pedido_id", c.pedido_id.as_deref())?,
        tipo: c.tipo.as_deref(),
        estado_pago: c.estado_pago.as_deref(),
        desde: fecha_opcional("desde", c.desde.as_deref())?,
        hasta: fecha_opcional("hasta", c.hasta.as_deref())?,
    };
    let pagina = servicio(&estado)
        .listar_facturas(
            &actual.sesion.sujeto,
            &filtro,
            c.pagina.unwrap_or(1),
            c.tam.unwrap_or(50),
        )
        .await?;
    Ok(Json(pagina.into()))
}

/// Factura a mano unos albaranes pendientes del mismo cliente (permiso
/// `facturacion.facturas_emitir`). Sale emitida, sin validación (PI-66).
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/facturas",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionEmision,
    responses(
        (status = 201, description = "Factura emitida", body = FacturaEmitidaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "Algún albarán no existe", body = crate::error::Problema),
        (status = 409, description = "Algún albarán ya está facturado o anulado", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido", body = crate::error::Problema)
    )
)]
pub async fn emitir_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionEmision>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let albaranes = p
        .albaranes
        .iter()
        .map(|a| id_campo("albaranes", a))
        .collect::<Result<Vec<_>, _>>()?;
    let emitida = servicio(&estado)
        .emitir_factura(
            &actual.sesion.sujeto,
            &EmisionManual {
                albaranes: &albaranes,
                a_peticion_del_cliente: p.a_peticion_del_cliente,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(FacturaEmitidaApi::from(emitida))).into_response())
}

/// Cierra ya el periodo de los clientes con pagos acumulados o a plazos y emite sus facturas a
/// periodo vencido (permiso `facturacion.facturas_emitir`, PI-66). El servidor lo hace solo cada
/// hora; lanzarlo otra vez no duplica nada.
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/facturas/cierre",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    responses(
        (status = 200, description = "Facturas emitidas y clientes que fallaron", body = ResultadoCierreApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema)
    )
)]
pub async fn cerrar_periodos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
) -> Result<Json<ResultadoCierreApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let r = servicio(&estado)
        .cerrar_periodos_a_mano(&actual.sesion.sujeto)
        .await?;
    Ok(Json(ResultadoCierreApi {
        emitidas: r.emitidas.into_iter().map(Into::into).collect(),
        errores: r
            .errores
            .into_iter()
            .map(|(c, motivo)| ErrorCierreApi {
                cliente_id: c.to_string(),
                motivo,
            })
            .collect(),
    }))
}

/// Una factura con su saldo, líneas, albaranes y rectificativa
/// (permiso `facturacion.facturas_ver`).
///
/// Los cobros, los reembolsos y sus rectificativas parciales requieren `facturacion.pagos_ver`.
/// La consulta de esos datos queda auditada.
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/facturas/{id}",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura")),
    responses(
        (status = 200, description = "Factura", body = FacturaDetalleApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FacturaDetalleApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let d = servicio(&estado)
        .consultar_factura(&actual.sesion.sujeto, id_de(&id, "factura")?)
        .await?;
    Ok(Json(d.into()))
}

/// PDF de una factura (permiso `facturacion.facturas_ver`) [PROVISIONAL · PI-112].
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/facturas/{id}/pdf",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura")),
    responses(
        (status = 200, description = "PDF de la factura", content_type = "application/pdf", body = Fichero),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn pdf_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (nombre, datos) = servicio(&estado)
        .pdf_factura(&actual.sesion.sujeto, id_de(&id, "factura")?)
        .await?;
    Ok(pdf(&nombre, datos))
}

/// Anula por completo una factura con una rectificativa de serie propia (permiso
/// `facturacion.facturas_rectificar`, PI-104).
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/facturas/{id}/rectificar",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura")),
    request_body = PeticionRectificar,
    responses(
        (status = 201, description = "Rectificativa emitida", body = FacturaEmitidaApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya está rectificada o es una rectificativa", body = crate::error::Problema),
        (status = 422, description = "Falta el motivo", body = crate::error::Problema)
    )
)]
pub async fn rectificar_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionRectificar>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let emitida = servicio(&estado)
        .rectificar_factura(&actual.sesion.sujeto, id_de(&id, "factura")?, &p.motivo)
        .await?;
    Ok((StatusCode::CREATED, Json(FacturaEmitidaApi::from(emitida))).into_response())
}

/// Registra un cobro, total o parcial, de una factura (permiso `facturacion.pagos_registrar`).
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/facturas/{id}/cobros",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura")),
    request_body = PeticionCobroFactura,
    responses(
        (status = 201, description = "Cobro registrado", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya está pagada o no tiene nada que cobrar", body = crate::error::Problema),
        (status = 422, description = "Importe o modalidad no válidos", body = crate::error::Problema)
    )
)]
pub async fn cobrar_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionCobroFactura>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pago = servicio(&estado)
        .cobrar_factura(
            &actual.sesion.sujeto,
            id_de(&id, "factura")?,
            &CobroDeFacturaNuevo {
                importe_cent: p.importe_cent,
                modalidad: &p.modalidad,
                referencia: p.referencia.as_deref(),
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(Creado {
            id: pago.to_string(),
        }),
    )
        .into_response())
}

/// IVA repercutido de un año por trimestre y tipo (PI-101; permiso `facturacion.facturas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/iva",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaIva),
    responses(
        (status = 200, description = "Base y cuota por trimestre y tipo", body = [ResumenIvaApi]),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Año no válido", body = crate::error::Problema)
    )
)]
pub async fn resumen_iva(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaIva>,
) -> Result<Json<Vec<ResumenIvaApi>>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let r = servicio(&estado)
        .resumen_iva(
            &actual.sesion.sujeto,
            c.anio
                .unwrap_or_else(|| chrono::Datelike::year(&chrono::Utc::now().date_naive())),
        )
        .await?;
    Ok(Json(r.into_iter().map(Into::into).collect()))
}

// ---------------------------------------------------------------------------------------------
// Albaranes
// ---------------------------------------------------------------------------------------------

/// Lista los albaranes (permiso `facturacion.albaranes_ver`; Ventas, los de sus pedidos).
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/albaranes",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaAlbaranes),
    responses(
        (status = 200, description = "Página de albaranes", body = PaginaAlbaranes),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Filtro u orden no válidos", body = crate::error::Problema)
    )
)]
pub async fn listar_albaranes(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaAlbaranes>,
) -> Result<Json<PaginaAlbaranes>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let filtro = FiltroAlbaranes {
        orden: c.orden.as_deref(),
        pedido_id: id_opcional("pedido_id", c.pedido_id.as_deref())?,
        factura_id: id_opcional("factura_id", c.factura_id.as_deref())?,
        facturado: c.facturado,
        estado: c.estado.as_deref(),
    };
    let p = servicio(&estado)
        .listar_albaranes(
            &actual.sesion.sujeto,
            &filtro,
            c.pagina.unwrap_or(1),
            c.tam.unwrap_or(50),
        )
        .await?;
    Ok(Json(PaginaAlbaranes {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }))
}

/// Crea el albarán de una salida de un pedido (permiso `facturacion.albaranes_gestionar`).
/// Si el pedido ya está pagado, apunta a su factura (PI-66) [PROVISIONAL · PI-102: a mano hasta
/// que exista la preparación en el almacén].
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/albaranes",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionAlbaran,
    responses(
        (status = 201, description = "Albarán creado", body = AlbaranCreadoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 409, description = "Pedido cancelado, ya servido o se serviría de más", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido", body = crate::error::Problema)
    )
)]
pub async fn crear_albaran(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionAlbaran>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let lineas = p
        .lineas
        .iter()
        .map(|l| LineaServida {
            linea: l.linea,
            cantidad: l.cantidad,
        })
        .collect::<Vec<_>>();
    let (id, codigo) = servicio(&estado)
        .crear_albaran(
            &actual.sesion.sujeto,
            &NuevoAlbaran {
                pedido_id: id_campo("pedido_id", &p.pedido_id)?,
                fecha: fecha_opcional("fecha", p.fecha.as_deref())?,
                lineas: &lineas,
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(AlbaranCreadoApi {
            id: id.to_string(),
            codigo,
        }),
    )
        .into_response())
}

/// Un albarán con sus líneas (permiso `facturacion.albaranes_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/albaranes/{id}",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del albarán")),
    responses(
        (status = 200, description = "Albarán", body = AlbaranDetalleApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn consultar_albaran(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<AlbaranDetalleApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let d = servicio(&estado)
        .consultar_albaran(&actual.sesion.sujeto, id_de(&id, "albarán")?)
        .await?;
    Ok(Json(d.into()))
}

/// Marca un albarán como entregado (permiso `facturacion.albaranes_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/albaranes/{id}/entregar",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del albarán")),
    responses(
        (status = 204, description = "Albarán entregado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Está anulado", body = crate::error::Problema)
    )
)]
pub async fn entregar_albaran(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .entregar_albaran(&actual.sesion.sujeto, id_de(&id, "albarán")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Anula un albarán que no esté facturado (permiso `facturacion.albaranes_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/albaranes/{id}/anular",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del albarán")),
    responses(
        (status = 204, description = "Albarán anulado"),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya está facturado o anulado", body = crate::error::Problema)
    )
)]
pub async fn anular_albaran(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<StatusCode, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    servicio(&estado)
        .anular_albaran(&actual.sesion.sujeto, id_de(&id, "albarán")?)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------------------------
// Cobros y reembolsos
// ---------------------------------------------------------------------------------------------

/// Cobra un pedido entero, a cuenta si el cliente tiene cobro periódico (permiso
/// `facturacion.pagos_registrar`, PI-66).
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/pedidos/{id}/cobro",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del pedido")),
    request_body = PeticionCobro,
    responses(
        (
            status = 201,
            description = "Pedido cobrado. Si el cobro es a cuenta, factura es null y se emite \
                           al cierre del periodo.",
            body = PedidoCobradoApi
        ),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe el pedido", body = crate::error::Problema),
        (
            status = 409,
            description = "El pedido ya está cobrado, está cancelado o carece de importe que \
                           cobrar a cuenta",
            body = crate::error::Problema
        ),
        (status = 422, description = "Modalidad no válida", body = crate::error::Problema)
    )
)]
pub async fn cobrar_pedido(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionCobro>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let cobrado = servicio(&estado)
        .cobrar_pedido(
            &actual.sesion.sujeto,
            id_de(&id, "pedido")?,
            &NuevoCobro {
                modalidad: &p.modalidad,
                referencia: p.referencia.as_deref(),
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(PedidoCobradoApi {
            factura: cobrado.factura.map(Into::into),
            pago_id: cobrado.pago_id.to_string(),
        }),
    )
        .into_response())
}

/// Lista los cobros y reembolsos (permiso `facturacion.pagos_ver`, sensible: la consulta queda
/// en la auditoría).
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/pagos",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaPagos),
    responses(
        (status = 200, description = "Página de pagos", body = PaginaPagos),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Filtro u orden no válidos", body = crate::error::Problema)
    )
)]
pub async fn listar_pagos(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaPagos>,
) -> Result<Json<PaginaPagos>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .listar_pagos(
            &actual.sesion.sujeto,
            &FiltroPagos {
                orden: c.orden.as_deref(),
                cliente_id: id_opcional("cliente_id", c.cliente_id.as_deref())?,
                tipo: c.tipo.as_deref(),
            },
            c.pagina.unwrap_or(1),
            c.tam.unwrap_or(50),
        )
        .await?;
    Ok(Json(PaginaPagos {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }))
}

/// Reembolsa todo o parte de un cobro (permiso `facturacion.pagos_registrar`). Si con él la
/// factura del cobro queda devuelta entera, pasa a `reembolsada`; si no, se emite una
/// rectificativa por lo reembolsado (PI-104, [PROVISIONAL · PI-112]).
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/pagos/{id}/reembolsos",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del cobro")),
    request_body = PeticionReembolso,
    responses(
        (status = 201, description = "Reembolso registrado", body = ReembolsoApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "No es un cobro o ya está reembolsado", body = crate::error::Problema),
        (status = 422, description = "Importe o motivo no válidos", body = crate::error::Problema)
    )
)]
pub async fn reembolsar(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionReembolso>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let r = servicio(&estado)
        .reembolsar(
            &actual.sesion.sujeto,
            id_de(&id, "pago")?,
            p.importe_cent,
            &p.motivo,
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(ReembolsoApi {
            id: r.id.to_string(),
            factura: r.factura.map(referencia),
            factura_reembolsada: r.factura_reembolsada,
            rectificativa: r.rectificativa.map(Into::into),
        }),
    )
        .into_response())
}

// ---------------------------------------------------------------------------------------------
// Condiciones de cobro
// ---------------------------------------------------------------------------------------------

/// Condiciones de cobro de un cliente (permiso `facturacion.pagos_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/clientes/{id}/condiciones",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del cliente")),
    responses(
        (status = 200, description = "Condiciones de cobro", body = CondicionesApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema)
    )
)]
pub async fn condiciones(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<CondicionesApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let c = servicio(&estado)
        .condiciones_de_cliente(&actual.sesion.sujeto, id_de(&id, "cliente")?)
        .await?;
    Ok(Json(c.into()))
}

/// Cambia las condiciones de cobro de un cliente (permiso `terceros.clientes_condiciones_modificar`).
#[utoipa::path(
    patch,
    path = "/api/v1/facturacion/clientes/{id}/condiciones",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador del cliente")),
    request_body = PeticionCondiciones,
    responses(
        (status = 200, description = "Condiciones guardadas", body = CondicionesApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido", body = crate::error::Problema)
    )
)]
pub async fn cambiar_condiciones(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionCondiciones>,
) -> Result<Json<CondicionesApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let c = servicio(&estado)
        .cambiar_condiciones(
            &actual.sesion.sujeto,
            id_de(&id, "cliente")?,
            &CambioCondiciones {
                modalidad_pago: p.modalidad_pago.as_deref(),
                periodo_facturacion: p.periodo_facturacion.as_deref(),
                vencimiento_dias: p.vencimiento_dias,
                dia_cobro: p.dia_cobro,
            },
        )
        .await?;
    Ok(Json(c.into()))
}

// ---------------------------------------------------------------------------------------------
// Reclamaciones
// ---------------------------------------------------------------------------------------------

/// Lista las reclamaciones (permiso `facturacion.reclamaciones_gestionar`).
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/reclamaciones",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaReclamaciones),
    responses(
        (status = 200, description = "Página de reclamaciones", body = PaginaReclamaciones),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Filtro u orden no válidos", body = crate::error::Problema)
    )
)]
pub async fn listar_reclamaciones(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaReclamaciones>,
) -> Result<Json<PaginaReclamaciones>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .listar_reclamaciones(
            &actual.sesion.sujeto,
            &FiltroReclamaciones {
                orden: c.orden.as_deref(),
                cliente_id: id_opcional("cliente_id", c.cliente_id.as_deref())?,
                estado: c.estado.as_deref(),
            },
            c.pagina.unwrap_or(1),
            c.tam.unwrap_or(50),
        )
        .await?;
    Ok(Json(PaginaReclamaciones {
        datos: p.datos.into_iter().map(Into::into).collect(),
        pagina: p.pagina,
        tam: p.tam,
        total: p.total,
    }))
}

/// Registra una reclamación (permiso `facturacion.reclamaciones_gestionar`, RF-127).
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/reclamaciones",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    request_body = PeticionReclamacion,
    responses(
        (status = 201, description = "Reclamación registrada", body = ReclamacionApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Algún dato no es válido", body = crate::error::Problema)
    )
)]
pub async fn crear_reclamacion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Cuerpo(p): Cuerpo<PeticionReclamacion>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let r = servicio(&estado)
        .crear_reclamacion(
            &actual.sesion.sujeto,
            &NuevaReclamacion {
                cliente_id: id_campo("cliente_id", &p.cliente_id)?,
                tipo: &p.tipo,
                pedido_id: id_opcional("pedido_id", p.pedido_id.as_deref())?,
                factura_id: id_opcional("factura_id", p.factura_id.as_deref())?,
                descripcion: &p.descripcion,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(ReclamacionApi::from(r))).into_response())
}

/// Cambia el estado de una reclamación; al cerrarla hay que dar la resolución (permiso
/// `facturacion.reclamaciones_gestionar`).
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/reclamaciones/{id}/estado",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la reclamación")),
    request_body = PeticionEstadoReclamacion,
    responses(
        (status = 200, description = "Reclamación actualizada", body = ReclamacionApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe", body = crate::error::Problema),
        (status = 409, description = "Ya está cerrada", body = crate::error::Problema),
        (status = 422, description = "Estado no válido o falta la resolución", body = crate::error::Problema)
    )
)]
pub async fn estado_reclamacion(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
    Cuerpo(p): Cuerpo<PeticionEstadoReclamacion>,
) -> Result<Json<ReclamacionApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let r = servicio(&estado)
        .cambiar_estado_reclamacion(
            &actual.sesion.sujeto,
            id_de(&id, "reclamación")?,
            &p.estado,
            p.resolucion.as_deref(),
        )
        .await?;
    Ok(Json(r.into()))
}

// ---------------------------------------------------------------------------------------------
// Mis facturas
// ---------------------------------------------------------------------------------------------

/// Facturas del cliente que ha iniciado sesión (permiso `facturacion.mis_facturas_ver`, RF-71).
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/mis-facturas",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(ConsultaPagina),
    responses(
        (status = 200, description = "Página de sus facturas", body = PaginaFacturas),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 422, description = "Orden no válido", body = crate::error::Problema)
    )
)]
pub async fn mis_facturas(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Consulta(c): Consulta<ConsultaPagina>,
) -> Result<Json<PaginaFacturas>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let p = servicio(&estado)
        .mis_facturas(
            &actual.sesion.sujeto,
            c.pagina.unwrap_or(1),
            c.tam.unwrap_or(50),
            c.orden.as_deref(),
        )
        .await?;
    Ok(Json(p.into()))
}

/// Una factura del cliente que ha iniciado sesión (permiso `facturacion.mis_facturas_ver`).
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/mis-facturas/{id}",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura")),
    responses(
        (status = 200, description = "Factura", body = FacturaDetalleApi),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es suya", body = crate::error::Problema)
    )
)]
pub async fn mi_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Json<FacturaDetalleApi>, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let d = servicio(&estado)
        .mi_factura(&actual.sesion.sujeto, id_de(&id, "factura")?)
        .await?;
    Ok(Json(d.into()))
}

/// PDF de una factura del cliente (permiso `facturacion.mis_facturas_ver`) [PROVISIONAL ·
/// PI-112].
#[utoipa::path(
    get,
    path = "/api/v1/facturacion/mis-facturas/{id}/pdf",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura")),
    responses(
        (status = 200, description = "PDF de la factura", content_type = "application/pdf", body = Fichero),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es suya", body = crate::error::Problema)
    )
)]
pub async fn pdf_mi_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let (nombre, datos) = servicio(&estado)
        .pdf_mi_factura(&actual.sesion.sujeto, id_de(&id, "factura")?)
        .await?;
    Ok(pdf(&nombre, datos))
}

/// Paga con tarjeta lo pendiente de una factura suya (permiso `facturacion.mis_pagos_realizar`).
/// Sin pasarela, el pago es ficticio [PROVISIONAL · PI-112].
#[utoipa::path(
    post,
    path = "/api/v1/facturacion/mis-facturas/{id}/pagar",
    tag = "facturacion",
    security(("sesion_cookie" = []), ("token_bearer" = [])),
    params(("id" = String, Path, description = "Identificador de la factura")),
    responses(
        (status = 201, description = "Pago registrado", body = Creado),
        (status = 401, description = "Sin sesión", body = crate::error::Problema),
        (status = 403, description = "Sin permiso", body = crate::error::Problema),
        (status = 404, description = "No existe o no es suya", body = crate::error::Problema),
        (status = 409, description = "Ya está pagada", body = crate::error::Problema)
    )
)]
pub async fn pagar_mi_factura(
    State(estado): State<EstadoApp>,
    actual: SesionActual,
    Path(id): Path<String>,
) -> Result<Response, ErrorApi> {
    actual.exigir_contrasena_cambiada()?;
    let pago = servicio(&estado)
        .pagar_mi_factura(&actual.sesion.sujeto, id_de(&id, "factura")?)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(Creado {
            id: pago.to_string(),
        }),
    )
        .into_response())
}
