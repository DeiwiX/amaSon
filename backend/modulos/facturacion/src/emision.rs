//! Emisión de facturas, común a todos los casos de uso (PI-66, decidido el 16 dic 2026).
//!
//! - La factura sale **emitida**, sin borrador ni validación previa de administración.
//! - Recibe el siguiente número de su serie (tipo y año) dentro de la misma transacción, que
//!   bloquea la serie: la numeración es correlativa y sin huecos.
//! - Las líneas son una copia fija de lo facturado, con el IVA por línea (PI-104).
//! - Al **pagar un pedido** al contado se factura el pedido entero y se vinculan sus albaranes.
//! - Por decisión del Product Owner (PI-66, RN-12, 17 dic 2026), si el cliente tiene **pagos
//!   acumulados o a plazos**, el cobro se registra a cuenta. Se aplica al facturar sus albaranes
//!   a periodo vencido ([`crate::cierre`]) o al emitir la factura manualmente.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Datelike, NaiveDate, Utc};
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::CODIGO;
use crate::dominio::{self, DEPARTAMENTO_CONTABILIDAD, Modalidad, TipoFactura};
use crate::repositorio::{self as repo, DatosFactura, DatosLineaFactura, DatosPago, FilaAlbaran};

/// Entidad de los apuntes de auditoría de las facturas.
pub(crate) const ENTIDAD_FACTURA: &str = "facturacion_factura";
/// Entidad de los apuntes de auditoría de los pagos.
pub(crate) const ENTIDAD_PAGO: &str = "facturacion_pago";

/// Longitud máxima del concepto de una línea.
const MAXIMO_CONCEPTO: usize = 255;

/// Factura que se va a emitir.
#[derive(Debug, Clone)]
pub(crate) struct NuevaFactura {
    pub tipo: TipoFactura,
    pub cliente_id: u64,
    pub pedido_id: Option<u64>,
    pub fecha_emision: NaiveDate,
    pub periodo: Option<(NaiveDate, NaiveDate)>,
    pub fecha_vencimiento: NaiveDate,
    pub moneda: String,
    /// `manual`, `automatica` o `solicitud_cliente`.
    pub origen: &'static str,
    pub rectifica_id: Option<u64>,
    /// `None` si la emite la aplicación sola.
    pub emitida_por: Option<u64>,
    pub lineas: Vec<DatosLineaFactura>,
}

/// Factura ya emitida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacturaEmitida {
    pub id: u64,
    /// `A2026-000123`.
    pub codigo: String,
    pub cliente_id: u64,
    pub total_cent: i64,
    pub moneda: String,
}

/// Emite una factura: número siguiente de su serie, cabecera, líneas y apunte de auditoría.
pub(crate) async fn emitir(
    conexion: &mut MySqlConnection,
    nueva: &NuevaFactura,
) -> Resultado<FacturaEmitida> {
    if nueva.lineas.is_empty() {
        return Err(ErrorNucleo::Conflicto("no hay nada que facturar".into()));
    }
    let base: i64 = nueva.lineas.iter().map(|l| l.base_cent).sum();
    let impuestos: i64 = nueva.lineas.iter().map(|l| l.cuota_cent).sum();
    let serie = dominio::serie(nueva.tipo, nueva.fecha_emision.year());
    let numero = repo::siguiente_numero(conexion, &serie).await?;
    let id = repo::crear_factura(
        conexion,
        &DatosFactura {
            serie: &serie,
            numero,
            cliente_id: nueva.cliente_id,
            pedido_id: nueva.pedido_id,
            fecha_emision: nueva.fecha_emision,
            periodo_desde: nueva.periodo.map(|p| p.0),
            periodo_hasta: nueva.periodo.map(|p| p.1),
            fecha_vencimiento: nueva.fecha_vencimiento,
            moneda: &nueva.moneda,
            base_cent: base,
            impuestos_cent: impuestos,
            total_cent: base + impuestos,
            origen: nueva.origen,
            rectifica_id: nueva.rectifica_id,
            emitida_por: nueva.emitida_por,
        },
    )
    .await?;
    repo::crear_lineas_factura(conexion, id, &nueva.lineas).await?;
    let codigo = dominio::codigo_factura(&serie, numero);
    let departamento =
        ident::interfaz::id_de_departamento(conexion, DEPARTAMENTO_CONTABILIDAD).await?;
    let mut apunte = Apunte::new(CODIGO, Accion::Alta, ENTIDAD_FACTURA)
        .con_entidad_id(id)
        .con_departamento(departamento)
        .con_despues(json!({
            "codigo": codigo,
            "tipo": nueva.tipo.como_texto(),
            "cliente_id": nueva.cliente_id,
            "pedido_id": nueva.pedido_id,
            "fecha_emision": nueva.fecha_emision,
            "periodo": nueva.periodo,
            "fecha_vencimiento": nueva.fecha_vencimiento,
            "moneda": nueva.moneda,
            "base_cent": base,
            "impuestos_cent": impuestos,
            "total_cent": base + impuestos,
            "origen": nueva.origen,
            "rectifica_id": nueva.rectifica_id,
            "lineas": nueva.lineas.len(),
        }));
    if let Some(u) = nueva.emitida_por {
        apunte = apunte.con_usuario(u);
    }
    auditoria::registrar(conexion, &apunte).await?;
    Ok(FacturaEmitida {
        id,
        codigo,
        cliente_id: nueva.cliente_id,
        total_cent: base + impuestos,
        moneda: nueva.moneda.clone(),
    })
}

/// Concepto de una línea, recortado a lo que cabe.
fn concepto(texto: String) -> String {
    if texto.chars().count() <= MAXIMO_CONCEPTO {
        texto
    } else {
        texto.chars().take(MAXIMO_CONCEPTO).collect()
    }
}

/// Nombres de los artículos, por identificador.
async fn nombres_de_articulos(
    conexion: &mut MySqlConnection,
    ids: &[u64],
) -> Resultado<BTreeMap<u64, String>> {
    Ok(::catalogo::interfaz::articulos(conexion, ids)
        .await?
        .into_iter()
        .map(|a| (a.id, a.nombre))
        .collect())
}

/// Líneas de factura de un pedido entero (se factura al pagarlo, PI-66).
pub(crate) async fn lineas_de_pedido(
    conexion: &mut MySqlConnection,
    pedido: &pedidos::interfaz::PedidoParaFacturar,
) -> Resultado<Vec<DatosLineaFactura>> {
    let articulos: Vec<u64> = pedido.lineas.iter().map(|l| l.articulo_id).collect();
    let nombres = nombres_de_articulos(conexion, &articulos).await?;
    Ok(pedido
        .lineas
        .iter()
        .map(|l| {
            let (base, cuota) = dominio::importes_linea(
                l.cantidad,
                l.precio_unitario_cent,
                l.descuento_centesimas,
                l.porcentaje_centesimas,
            );
            let nombre = nombres
                .get(&l.articulo_id)
                .cloned()
                .unwrap_or_else(|| format!("Artículo {}", l.articulo_id));
            let descuento = if l.descuento_centesimas > 0 {
                format!(
                    " (dto. {} %)",
                    dominio::formatear_porcentaje(l.descuento_centesimas)
                )
            } else {
                String::new()
            };
            DatosLineaFactura {
                albaran_linea_id: None,
                concepto: concepto(format!("{nombre}{descuento} · {}", pedido.codigo)),
                cantidad: l.cantidad,
                precio_unitario_cent: l.precio_unitario_cent,
                porcentaje_centesimas: l.porcentaje_centesimas,
                base_cent: base,
                cuota_cent: cuota,
            }
        })
        .collect())
}

/// Albaranes con su cliente y su moneda (los de los pedidos).
pub(crate) struct AlbaranesDeCliente {
    pub cliente_id: u64,
    pub moneda: String,
    pub albaranes: Vec<FilaAlbaran>,
}

/// Agrupa albaranes por cliente y moneda, preguntando a `pedidos` de quién es cada pedido.
pub(crate) async fn agrupar_por_cliente(
    conexion: &mut MySqlConnection,
    albaranes: Vec<FilaAlbaran>,
) -> Resultado<Vec<AlbaranesDeCliente>> {
    let pedidos: BTreeSet<u64> = albaranes.iter().map(|a| a.pedido_id).collect();
    let mut de_pedido: BTreeMap<u64, (u64, String)> = BTreeMap::new();
    for p in pedidos {
        if let Some(pedido) = pedidos::interfaz::pedido_para_facturar(conexion, p, false).await? {
            de_pedido.insert(p, (pedido.cliente_id, pedido.moneda));
        }
    }
    let mut grupos: BTreeMap<(u64, String), Vec<FilaAlbaran>> = BTreeMap::new();
    for a in albaranes {
        if let Some((cliente, moneda)) = de_pedido.get(&a.pedido_id) {
            grupos
                .entry((*cliente, moneda.clone()))
                .or_default()
                .push(a);
        }
    }
    Ok(grupos
        .into_iter()
        .map(|((cliente_id, moneda), albaranes)| AlbaranesDeCliente {
            cliente_id,
            moneda,
            albaranes,
        })
        .collect())
}

/// Líneas de factura de unos albaranes: lo servido, con el precio y el impuesto del pedido.
pub(crate) async fn lineas_de_albaranes(
    conexion: &mut MySqlConnection,
    albaranes: &[FilaAlbaran],
) -> Resultado<Vec<DatosLineaFactura>> {
    let ids: Vec<u64> = albaranes.iter().map(|a| a.id).collect();
    let lineas = repo::lineas_albaranes(conexion, &ids).await?;
    let de_pedido: Vec<u64> = lineas.iter().map(|l| l.pedido_linea_id).collect();
    let pedido_lineas: BTreeMap<u64, pedidos::interfaz::LineaParaFacturar> =
        pedidos::interfaz::lineas_para_facturar(conexion, &de_pedido)
            .await?
            .into_iter()
            .map(|l| (l.id, l))
            .collect();
    let articulos: Vec<u64> = pedido_lineas.values().map(|l| l.articulo_id).collect();
    let nombres = nombres_de_articulos(conexion, &articulos).await?;
    let codigos: BTreeMap<u64, &str> = albaranes
        .iter()
        .map(|a| (a.id, a.codigo.as_str()))
        .collect();
    let mut resultado = Vec::with_capacity(lineas.len());
    for l in &lineas {
        let Some(p) = pedido_lineas.get(&l.pedido_linea_id) else {
            return Err(ErrorNucleo::Conflicto(
                "una línea del albarán ya no está en su pedido".into(),
            ));
        };
        let (base, cuota) = dominio::importes_linea(
            l.cantidad,
            p.precio_unitario_cent,
            p.descuento_centesimas,
            p.porcentaje_centesimas,
        );
        let nombre = nombres
            .get(&p.articulo_id)
            .cloned()
            .unwrap_or_else(|| format!("Artículo {}", p.articulo_id));
        let albaran = codigos.get(&l.albaran_id).copied().unwrap_or_default();
        resultado.push(DatosLineaFactura {
            albaran_linea_id: Some(l.id),
            concepto: concepto(format!("{nombre} · {albaran}")),
            cantidad: l.cantidad,
            precio_unitario_cent: p.precio_unitario_cent,
            porcentaje_centesimas: p.porcentaje_centesimas,
            base_cent: base,
            cuota_cent: cuota,
        });
    }
    Ok(resultado)
}

/// Emite la factura de unos albaranes del mismo cliente y moneda: los liga primero a la factura
/// (lo exige el modelo de datos), inserta las líneas y aplica los cobros a cuenta.
pub(crate) async fn facturar_albaranes(
    conexion: &mut MySqlConnection,
    grupo: &AlbaranesDeCliente,
    fecha_emision: NaiveDate,
    periodo: Option<(NaiveDate, NaiveDate)>,
    vencimiento_dias: u16,
    origen: &'static str,
    emitida_por: Option<u64>,
) -> Resultado<FacturaEmitida> {
    let lineas = lineas_de_albaranes(conexion, &grupo.albaranes).await?;
    if lineas.is_empty() {
        return Err(ErrorNucleo::Conflicto(
            "los albaranes no tienen líneas que facturar".into(),
        ));
    }
    // Cabecera sin líneas, para poder ligar los albaranes antes de insertar las líneas (el
    // disparador del modelo lo comprueba).
    let mut nueva = NuevaFactura {
        tipo: TipoFactura::Ordinaria,
        cliente_id: grupo.cliente_id,
        pedido_id: None,
        fecha_emision,
        periodo,
        fecha_vencimiento: dominio::vencimiento(fecha_emision, vencimiento_dias),
        moneda: grupo.moneda.clone(),
        origen,
        rectifica_id: None,
        emitida_por,
        lineas: Vec::new(),
    };
    let base: i64 = lineas.iter().map(|l| l.base_cent).sum();
    let impuestos: i64 = lineas.iter().map(|l| l.cuota_cent).sum();
    let serie = dominio::serie(nueva.tipo, fecha_emision.year());
    let numero = repo::siguiente_numero(conexion, &serie).await?;
    let id = repo::crear_factura(
        conexion,
        &DatosFactura {
            serie: &serie,
            numero,
            cliente_id: nueva.cliente_id,
            pedido_id: None,
            fecha_emision,
            periodo_desde: periodo.map(|p| p.0),
            periodo_hasta: periodo.map(|p| p.1),
            fecha_vencimiento: nueva.fecha_vencimiento,
            moneda: &nueva.moneda,
            base_cent: base,
            impuestos_cent: impuestos,
            total_cent: base + impuestos,
            origen,
            rectifica_id: None,
            emitida_por,
        },
    )
    .await?;
    for a in &grupo.albaranes {
        repo::ligar_albaran(conexion, a.id, id, emitida_por).await?;
    }
    repo::crear_lineas_factura(conexion, id, &lineas).await?;
    let mut pendiente = base + impuestos;
    if pendiente > 0 {
        let cobros =
            repo::cobros_a_cuenta_de_albaranes(conexion, id, grupo.cliente_id, &grupo.moneda)
                .await?;
        for (pago_id, importe) in cobros {
            let disponible = importe - repo::consumido_de_cobro_a_cuenta(conexion, pago_id).await?;
            let aplicado = disponible.min(pendiente);
            if aplicado > 0 {
                repo::aplicar_pago(conexion, pago_id, id, aplicado).await?;
                pendiente -= aplicado;
            }
            if pendiente == 0 {
                break;
            }
        }
    }
    nueva.lineas = lineas;
    let codigo = dominio::codigo_factura(&serie, numero);
    let departamento =
        ident::interfaz::id_de_departamento(conexion, DEPARTAMENTO_CONTABILIDAD).await?;
    let mut apunte = Apunte::new(CODIGO, Accion::Alta, ENTIDAD_FACTURA)
        .con_entidad_id(id)
        .con_departamento(departamento)
        .con_despues(json!({
            "codigo": codigo,
            "tipo": "ordinaria",
            "cliente_id": nueva.cliente_id,
            "fecha_emision": fecha_emision,
            "periodo": periodo,
            "fecha_vencimiento": nueva.fecha_vencimiento,
            "moneda": nueva.moneda,
            "base_cent": base,
            "impuestos_cent": impuestos,
            "total_cent": base + impuestos,
            "origen": origen,
            "albaranes": grupo.albaranes.iter().map(|a| &a.codigo).collect::<Vec<_>>(),
        }));
    if let Some(u) = emitida_por {
        apunte = apunte.con_usuario(u);
    }
    auditoria::registrar(conexion, &apunte).await?;
    Ok(FacturaEmitida {
        id,
        codigo,
        cliente_id: nueva.cliente_id,
        total_cent: base + impuestos,
        moneda: nueva.moneda,
    })
}

/// Pedido cobrado, con factura si se emite en el acto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedidoCobrado {
    pub factura: Option<FacturaEmitida>,
    pub pago_id: u64,
}

/// Cobra un pedido entero. Para clientes de cobro periódico, deja el pago a cuenta del pedido.
/// En las demás modalidades, emite también la factura y vincula los albaranes del pedido.
///
/// `registrado_por` es quien registra el cobro: un empleado de Contabilidad o el propio comprador
/// del Marketplace. La factura la emite la aplicación (`emitida_por` vacío, origen automático).
pub(crate) async fn cobrar_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: u64,
    modalidad: Modalidad,
    referencia: Option<&str>,
    registrado_por: Option<u64>,
) -> Resultado<PedidoCobrado> {
    let pedido = pedidos::interfaz::pedido_para_facturar(conexion, pedido_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("pedido".into()))?;
    if repo::cobro_a_cuenta_de_pedido(conexion, pedido.id)
        .await?
        .is_some()
    {
        return Err(ErrorNucleo::Conflicto("el pedido ya está cobrado".into()));
    }
    if pedido.estado == "cancelado" {
        return Err(ErrorNucleo::Conflicto(
            "el pedido está cancelado: no se puede cobrar".into(),
        ));
    }
    if repo::factura_de_pedido(conexion, pedido.id)
        .await?
        .is_some()
    {
        return Err(ErrorNucleo::Conflicto(
            "el pedido ya está cobrado y facturado".into(),
        ));
    }
    let a_cuenta = terceros::interfaz::condiciones_cobro(conexion, pedido.cliente_id, false)
        .await?
        .is_some_and(|c| matches!(c.modalidad_pago.as_str(), "acumulado" | "plazos"));
    let hoy = Utc::now().date_naive();
    let lineas = lineas_de_pedido(conexion, &pedido).await?;
    let (factura, importe_cent) = if a_cuenta {
        let total = lineas.iter().map(|l| l.base_cent + l.cuota_cent).sum();
        if total <= 0 {
            return Err(ErrorNucleo::Conflicto(
                "el pedido no tiene nada que cobrar".into(),
            ));
        }
        (None, total)
    } else {
        let factura = emitir(
            conexion,
            &NuevaFactura {
                tipo: TipoFactura::Ordinaria,
                cliente_id: pedido.cliente_id,
                pedido_id: Some(pedido.id),
                fecha_emision: hoy,
                periodo: None,
                // Ya está pagada: vence el mismo día.
                fecha_vencimiento: hoy,
                moneda: pedido.moneda.clone(),
                origen: "automatica",
                rectifica_id: None,
                emitida_por: None,
                lineas,
            },
        )
        .await?;
        let total = factura.total_cent;
        (Some(factura), total)
    };
    let referencia = match (
        modalidad,
        referencia.map(str::trim).filter(|r| !r.is_empty()),
    ) {
        (_, Some(r)) => Some(dominio::texto("referencia", r, 64)?),
        (Modalidad::Tarjeta, None) => Some(dominio::referencia_ficticia(
            &pedido.codigo,
            Utc::now().timestamp_millis(),
        )),
        _ => None,
    };
    let cobro = CobroNuevo {
        cliente_id: Some(pedido.cliente_id),
        importe_cent,
        moneda: &pedido.moneda,
        modalidad,
        referencia: referencia.as_deref(),
        registrado_por,
    };
    let pago_id = if let Some(factura) = &factura {
        let id = registrar_cobro(conexion, &cobro, factura.id).await?;
        repo::ligar_albaranes_de_pedido(conexion, pedido.id, factura.id, registrado_por).await?;
        id
    } else {
        guardar_cobro(conexion, &cobro, None, Some(pedido.id)).await?
    };
    Ok(PedidoCobrado { factura, pago_id })
}

/// Cobro que se registra para una factura o a cuenta de un pedido.
pub(crate) struct CobroNuevo<'a> {
    pub cliente_id: Option<u64>,
    pub importe_cent: i64,
    pub moneda: &'a str,
    pub modalidad: Modalidad,
    pub referencia: Option<&'a str>,
    pub registrado_por: Option<u64>,
}

/// Registra un cobro confirmado, lo aplica a la factura y lo apunta en la auditoría.
pub(crate) async fn registrar_cobro(
    conexion: &mut MySqlConnection,
    cobro: &CobroNuevo<'_>,
    factura_id: u64,
) -> Resultado<u64> {
    if cobro.importe_cent <= 0 {
        // Una factura a cero (todo con descuento) no lleva cobro.
        return Ok(0);
    }
    guardar_cobro(conexion, cobro, Some(factura_id), None).await
}

async fn guardar_cobro(
    conexion: &mut MySqlConnection,
    cobro: &CobroNuevo<'_>,
    factura_id: Option<u64>,
    pedido_id: Option<u64>,
) -> Resultado<u64> {
    let pago_id = repo::crear_pago(
        conexion,
        &DatosPago {
            cliente_id: cobro.cliente_id,
            pedido_id,
            tipo: "cobro",
            importe_cent: cobro.importe_cent,
            moneda: cobro.moneda,
            modalidad: cobro.modalidad.como_texto(),
            referencia_redsys: cobro.referencia,
            pago_original_id: None,
            reclamacion_id: None,
            autorizado_por: None,
            registrado_por: cobro.registrado_por,
        },
    )
    .await?;
    if let Some(factura_id) = factura_id {
        repo::aplicar_pago(conexion, pago_id, factura_id, cobro.importe_cent).await?;
    }
    let departamento =
        ident::interfaz::id_de_departamento(conexion, DEPARTAMENTO_CONTABILIDAD).await?;
    let mut despues = json!({
        "tipo": "cobro",
        "cliente_id": cobro.cliente_id,
        "factura_id": factura_id,
        "importe_cent": cobro.importe_cent,
        "moneda": cobro.moneda,
        "modalidad": cobro.modalidad.como_texto(),
    });
    if let Some(pedido_id) = pedido_id {
        despues["pedido_id"] = json!(pedido_id);
    }
    let mut apunte = Apunte::new(CODIGO, Accion::Alta, ENTIDAD_PAGO)
        .con_entidad_id(pago_id)
        .con_departamento(departamento)
        .con_despues(despues);
    if let Some(u) = cobro.registrado_por {
        apunte = apunte.con_usuario(u);
    }
    auditoria::registrar(conexion, &apunte).await?;
    Ok(pago_id)
}
