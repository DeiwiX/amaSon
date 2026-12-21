//! Facturas de proveedor, sus pagos y el IVA soportado (RF-113, RN-22; PI-99, PI-101).
//!
//! - Una factura de proveedor **no es** el pedido de compra ni su recepción (RN-22): se registra
//!   a mano con el número que pone el proveedor (único por proveedor), la fecha, el vencimiento,
//!   el total y su desglose de IVA por tipo. El PDF recibido se sube antes a `docs` y aquí solo se
//!   cita su identificador.
//! - Las bases más las cuotas tienen que sumar el total, con un céntimo de margen por redondeos.
//! - Si la factura cita un pedido de compra, se compara con lo recibido valorado a su precio de
//!   compra: si no cuadra, se guarda igual y se devuelve la diferencia para que la revise
//!   Contabilidad (PI-99).
//! - Consultan las facturas quienes tienen `compras.facturas_ver`; las registran y corrigen
//!   quienes tienen `compras.facturas_gestionar`, sobre Contabilidad (matriz de permisos).
//! - Los pagos son sensibles (`compras.pagos_ver`, `compras.pagos_registrar`): cada consulta y
//!   cada registro quedan en la auditoría. No se paga más que el total de la factura (409).
//! - **[PROVISIONAL · PI-112]:** ni las facturas ni los pagos se borran. Una factura se corrige
//!   mientras no tenga pagos; con pagos ya no se toca. Anularla necesitaría una columna de estado
//!   que el modelo de datos no tiene (D-07: las tablas se copian tal cual), así que queda
//!   pendiente.
//! - **[PROVISIONAL · PI-113]:** solo en euros.
//! - El IVA soportado del trimestre sale de la vista `compras_v_iva_trimestre` y complementa al
//!   repercutido de facturación (PI-101). No hay asientos contables.

use chrono::{NaiveDate, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::importe::Importe;
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::dominio::{self, EstadoCompra, EstadoPago, TipoImpuesto, importes_linea};
use crate::repositorio::{self as repo, DatosFactura, DatosPago, FilaFactura};
use crate::servicio::{
    DEPARTAMENTO_CONTABILIDAD, Pagina, ServicioCompras, denegar, permitido, prohibido,
    texto_de_busqueda, texto_largo, validar_paginacion,
};
use crate::{CODIGO, permiso};

pub(crate) const ENTIDAD_FACTURA: &str = "compras_factura";
pub(crate) const ENTIDAD_PAGO: &str = "compras_pago";

/// Datos de una factura de proveedor, para registrarla o para corregirla entera.
#[derive(Debug, Clone)]
pub struct DatosFacturaProveedor<'a> {
    pub proveedor_id: u64,
    /// Número que pone el proveedor.
    pub numero_proveedor: &'a str,
    /// Pedido de compra que factura, si lo hay.
    pub pedido_id: Option<u64>,
    pub fecha: NaiveDate,
    pub vencimiento: Option<NaiveDate>,
    /// Total con IVA, tal como figura en la factura.
    pub total: Importe,
    /// Desglose de IVA por tipo.
    pub impuestos: &'a [TipoImpuesto],
    /// PDF recibido, ya guardado en `docs`.
    pub documento_id: Option<u64>,
}

/// Resultado de registrar o corregir una factura de proveedor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FacturaGuardada {
    pub id: u64,
    /// Total de la factura menos lo recibido del pedido valorado a precio de compra, si cita un
    /// pedido. Distinto de cero: hay que revisarla.
    pub diferencia_cent: Option<i64>,
}

/// Filtros combinables y página del listado de facturas de proveedor (RF-114).
#[derive(Debug, Clone)]
pub struct FiltroFacturas<'a> {
    pub orden: Option<&'a str>,
    pub proveedor_id: Option<u64>,
    pub pedido_id: Option<u64>,
    pub estado_pago: Option<EstadoPago>,
    /// Texto contenido en el número del proveedor.
    pub numero: Option<&'a str>,
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroFacturas<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            proveedor_id: None,
            pedido_id: None,
            estado_pago: None,
            numero: None,
            desde: None,
            hasta: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Factura de proveedor tal como se muestra en los listados.
#[derive(Debug, Clone, PartialEq)]
pub struct ResumenFactura {
    pub id: u64,
    pub proveedor_id: u64,
    pub proveedor_codigo: String,
    pub proveedor_nombre: String,
    pub numero_proveedor: String,
    pub pedido_id: Option<u64>,
    /// `COM-2026-000123`.
    pub pedido_codigo: Option<String>,
    pub fecha: NaiveDate,
    pub vencimiento: Option<NaiveDate>,
    pub moneda: String,
    pub total_cent: i64,
    pub pagado_cent: i64,
    pub estado_pago: EstadoPago,
    pub documento_id: Option<u64>,
}

/// Ficha de una factura de proveedor.
#[derive(Debug, Clone, PartialEq)]
pub struct FacturaProveedor {
    pub resumen: ResumenFactura,
    pub impuestos: Vec<TipoImpuesto>,
    /// Ver [`FacturaGuardada::diferencia_cent`].
    pub diferencia_cent: Option<i64>,
}

/// Pago a un proveedor tal como se muestra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PagoProveedor {
    pub id: u64,
    pub factura_id: u64,
    pub fecha: NaiveDate,
    pub importe_cent: i64,
    pub moneda: String,
    pub metodo: String,
    pub referencia: Option<String>,
    pub registrado_por: Option<u64>,
}

/// Pago que se registra.
#[derive(Debug, Clone)]
pub struct NuevoPago<'a> {
    /// Sin fecha: hoy.
    pub fecha: Option<NaiveDate>,
    pub importe: Importe,
    pub metodo: &'a str,
    pub referencia: Option<&'a str>,
}

/// IVA soportado de un tipo en un trimestre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IvaPorTipo {
    pub moneda: String,
    pub porcentaje_centesimas: i64,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

/// Resumen trimestral del IVA soportado (PI-101).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IvaSoportado {
    pub anio: i32,
    pub trimestre: u8,
    pub tipos: Vec<IvaPorTipo>,
    pub base_cent: i64,
    pub cuota_cent: i64,
}

fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("factura de proveedor".into())
}

pub(crate) fn hoy() -> NaiveDate {
    Utc::now().date_naive()
}

/// Total menos lo recibido del pedido valorado a su precio de compra con impuestos.
async fn diferencia_con_pedido(
    conexion: &mut MySqlConnection,
    pedido_id: Option<u64>,
    total_cent: i64,
) -> Resultado<Option<i64>> {
    let Some(id) = pedido_id else {
        return Ok(None);
    };
    let recibido: i64 = repo::lineas_de(conexion, &[id])
        .await?
        .iter()
        .map(|l| {
            importes_linea(
                l.cantidad_recibida,
                l.precio_unitario_cent,
                l.porcentaje_centesimas,
            )
            .total
        })
        .sum();
    Ok(Some(total_cent - recibido))
}

pub(crate) async fn resumenes(
    conexion: &mut MySqlConnection,
    filas: Vec<FilaFactura>,
) -> Resultado<Vec<ResumenFactura>> {
    let mut proveedores_ids: Vec<u64> = filas.iter().map(|f| f.proveedor_id).collect();
    proveedores_ids.sort_unstable();
    proveedores_ids.dedup();
    let proveedores = terceros::interfaz::proveedores(conexion, &proveedores_ids).await?;
    let mut pedidos = Vec::new();
    for id in filas.iter().filter_map(|f| f.pedido_id) {
        if !pedidos.iter().any(|(p, _)| *p == id)
            && let Some(p) = repo::pedido_por_id(conexion, id, false).await?
        {
            pedidos.push((id, p.codigo));
        }
    }
    let hoy = hoy();
    Ok(filas
        .into_iter()
        .map(|f| {
            let proveedor = proveedores.iter().find(|p| p.id == f.proveedor_id);
            ResumenFactura {
                id: f.id,
                proveedor_id: f.proveedor_id,
                proveedor_codigo: proveedor.map(|p| p.codigo.clone()).unwrap_or_default(),
                proveedor_nombre: proveedor
                    .map(|p| p.razon_social.clone())
                    .unwrap_or_default(),
                numero_proveedor: f.numero_proveedor,
                pedido_id: f.pedido_id,
                pedido_codigo: f
                    .pedido_id
                    .and_then(|id| pedidos.iter().find(|(p, _)| *p == id))
                    .map(|(_, c)| c.clone()),
                fecha: f.fecha,
                vencimiento: f.vencimiento,
                moneda: f.moneda,
                total_cent: f.total_cent,
                pagado_cent: f.pagado_cent,
                estado_pago: dominio::estado_pago(f.total_cent, f.pagado_cent, f.vencimiento, hoy),
                documento_id: f.documento_id,
            }
        })
        .collect())
}

/// Comprueba los datos de una factura y los deja listos para guardar.
async fn preparar_factura(
    conexion: &mut MySqlConnection,
    datos: &DatosFacturaProveedor<'_>,
) -> Resultado<String> {
    let numero = dominio::numero_factura(datos.numero_proveedor)?;
    terceros::interfaz::proveedor(conexion, datos.proveedor_id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("proveedor_id", "no existe ese proveedor"))?;
    if let Some(v) = datos.vencimiento
        && v < datos.fecha
    {
        return Err(ErrorNucleo::validacion(
            "vencimiento",
            "no puede ser anterior a la fecha de la factura",
        ));
    }
    // [PROVISIONAL · PI-113] Solo euros: la moneda se guarda, pero no se convierte.
    if datos.total.moneda.codigo() != dominio::MONEDA {
        return Err(ErrorNucleo::validacion(
            "total",
            format!(
                "las facturas de proveedor solo se registran en {} por ahora (PI-113)",
                dominio::MONEDA
            ),
        ));
    }
    dominio::validar_desglose(datos.total.centimos, datos.impuestos)?;
    if let Some(id) = datos.pedido_id {
        let pedido = repo::pedido_por_id(conexion, id, false)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::validacion("pedido_id", "no existe ese pedido de compra")
            })?;
        if pedido.proveedor_id != datos.proveedor_id {
            return Err(ErrorNucleo::validacion(
                "pedido_id",
                format!("el pedido {} es de otro proveedor", pedido.codigo),
            ));
        }
        if matches!(
            EstadoCompra::desde_texto(&pedido.estado),
            Some(EstadoCompra::Borrador | EstadoCompra::Cancelado)
        ) {
            return Err(ErrorNucleo::validacion(
                "pedido_id",
                format!(
                    "el pedido {} está en «{}»: solo se facturan pedidos enviados al proveedor",
                    pedido.codigo, pedido.estado
                ),
            ));
        }
    }
    if let Some(id) = datos.documento_id
        && docs::interfaz::ficha_documento(conexion, id)
            .await?
            .is_none()
    {
        return Err(ErrorNucleo::validacion(
            "documento_id",
            "no existe ese documento",
        ));
    }
    Ok(numero)
}

fn factura_para_auditoria(datos: &DatosFacturaProveedor<'_>, numero: &str) -> Value {
    json!({
        "proveedor_id": datos.proveedor_id,
        "numero_proveedor": numero,
        "pedido_id": datos.pedido_id,
        "fecha": datos.fecha.to_string(),
        "vencimiento": datos.vencimiento.map(|v| v.to_string()),
        "total_cent": datos.total.centimos,
        "moneda": datos.total.moneda.codigo(),
        "documento_id": datos.documento_id,
        "impuestos": datos.impuestos.iter().map(|t| json!({
            "porcentaje": t.porcentaje_centesimas as f64 / 100.0,
            "base_cent": t.base_cent,
            "cuota_cent": t.cuota_cent,
        })).collect::<Vec<_>>(),
    })
}

fn numero_repetido(numero: &str) -> ErrorNucleo {
    ErrorNucleo::Conflicto(format!(
        "ese proveedor ya tiene registrada la factura «{numero}»"
    ))
}

impl ServicioCompras {
    /// Lista facturas de proveedor con filtros combinables (permiso `compras.facturas_ver`;
    /// RF-114, PI-101).
    pub async fn listar_facturas(
        &self,
        actor: &Sujeto,
        filtro: &FiltroFacturas<'_>,
    ) -> Resultado<Pagina<ResumenFactura>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_FACTURAS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let numero = texto_de_busqueda(filtro.numero)
            .map_err(|_| ErrorNucleo::validacion("numero", "admite hasta 100 caracteres"))?;
        if let (Some(d), Some(h)) = (filtro.desde, filtro.hasta)
            && d > h
        {
            return Err(ErrorNucleo::validacion(
                "hasta",
                "no puede ser anterior a desde",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::FACTURAS_VER,
            DEPARTAMENTO_CONTABILIDAD,
        ) {
            return Err(prohibido(permiso::FACTURAS_VER));
        }
        let (filas, total) = repo::listar_facturas(
            &mut conexion,
            &repo::FiltroFacturas {
                orden,
                proveedor_id: filtro.proveedor_id,
                pedido_id: filtro.pedido_id,
                estado_pago: filtro.estado_pago.map(EstadoPago::como_texto),
                numero,
                desde: filtro.desde,
                hasta: filtro.hasta,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: resumenes(&mut conexion, filas).await?,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Ficha de una factura de proveedor con su desglose de IVA (permiso
    /// `compras.facturas_ver`).
    pub async fn consultar_factura(
        &self,
        actor: &Sujeto,
        factura_id: u64,
    ) -> Resultado<FacturaProveedor> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::FACTURAS_VER,
            DEPARTAMENTO_CONTABILIDAD,
        ) {
            return Err(prohibido(permiso::FACTURAS_VER));
        }
        let fila = repo::factura_por_id(&mut conexion, factura_id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let diferencia =
            diferencia_con_pedido(&mut conexion, fila.pedido_id, fila.total_cent).await?;
        let impuestos = repo::impuestos_de(&mut conexion, &[factura_id])
            .await?
            .into_iter()
            .map(|i| TipoImpuesto {
                porcentaje_centesimas: i.porcentaje_centesimas,
                base_cent: i.base_cent,
                cuota_cent: i.cuota_cent,
            })
            .collect();
        let resumen = resumenes(&mut conexion, vec![fila])
            .await?
            .pop()
            .ok_or_else(no_encontrada)?;
        Ok(FacturaProveedor {
            resumen,
            impuestos,
            diferencia_cent: diferencia,
        })
    }

    /// Registra una factura de proveedor con su desglose de IVA (permiso
    /// `compras.facturas_gestionar`; RN-22, PI-101).
    pub async fn registrar_factura(
        &self,
        actor: &Sujeto,
        datos: &DatosFacturaProveedor<'_>,
    ) -> Resultado<FacturaGuardada> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::FACTURAS_GESTIONAR,
            DEPARTAMENTO_CONTABILIDAD,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_FACTURA,
                None,
                json!({ "cambio": "alta" }),
                permiso::FACTURAS_GESTIONAR,
            )
            .await);
        }
        let numero = preparar_factura(&mut tx, datos).await?;
        let id = repo::crear_factura(
            &mut tx,
            &DatosFactura {
                proveedor_id: datos.proveedor_id,
                numero_proveedor: &numero,
                pedido_id: datos.pedido_id,
                fecha: datos.fecha,
                vencimiento: datos.vencimiento,
                moneda: dominio::MONEDA,
                total_cent: datos.total.centimos,
                documento_id: datos.documento_id,
            },
            actor.usuario_id,
        )
        .await?
        .ok_or_else(|| numero_repetido(&numero))?;
        repo::guardar_impuestos(&mut tx, id, datos.impuestos).await?;
        let diferencia =
            diferencia_con_pedido(&mut tx, datos.pedido_id, datos.total.centimos).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_CONTABILIDAD).await?;
        let mut despues = factura_para_auditoria(datos, &numero);
        despues["diferencia_cent"] = json!(diferencia);
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_FACTURA)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok(FacturaGuardada {
            id,
            diferencia_cent: diferencia,
        })
    }

    /// Corrige una factura de proveedor que aún no tiene pagos (permiso
    /// `compras.facturas_gestionar`). Con pagos no se toca **[PROVISIONAL · PI-112]**.
    pub async fn corregir_factura(
        &self,
        actor: &Sujeto,
        factura_id: u64,
        datos: &DatosFacturaProveedor<'_>,
    ) -> Resultado<FacturaGuardada> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::FACTURAS_GESTIONAR,
            DEPARTAMENTO_CONTABILIDAD,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_FACTURA,
                Some(factura_id),
                json!({ "cambio": "corregir" }),
                permiso::FACTURAS_GESTIONAR,
            )
            .await);
        }
        let antes = repo::factura_por_id(&mut tx, factura_id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        if antes.pagado_cent > 0 {
            return Err(ErrorNucleo::Conflicto(
                "la factura ya tiene pagos y no se puede corregir (PI-112)".into(),
            ));
        }
        let impuestos_antes = repo::impuestos_de(&mut tx, &[factura_id]).await?;
        let numero = preparar_factura(&mut tx, datos).await?;
        let guardada = repo::modificar_factura(
            &mut tx,
            factura_id,
            &DatosFactura {
                proveedor_id: datos.proveedor_id,
                numero_proveedor: &numero,
                pedido_id: datos.pedido_id,
                fecha: datos.fecha,
                vencimiento: datos.vencimiento,
                moneda: dominio::MONEDA,
                total_cent: datos.total.centimos,
                documento_id: datos.documento_id,
            },
            actor.usuario_id,
        )
        .await?;
        if !guardada {
            return Err(numero_repetido(&numero));
        }
        repo::guardar_impuestos(&mut tx, factura_id, datos.impuestos).await?;
        let diferencia =
            diferencia_con_pedido(&mut tx, datos.pedido_id, datos.total.centimos).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_CONTABILIDAD).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD_FACTURA)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(factura_id)
                .con_departamento(departamento)
                .con_antes(json!({
                    "proveedor_id": antes.proveedor_id,
                    "numero_proveedor": antes.numero_proveedor,
                    "pedido_id": antes.pedido_id,
                    "fecha": antes.fecha.to_string(),
                    "vencimiento": antes.vencimiento.map(|v| v.to_string()),
                    "total_cent": antes.total_cent,
                    "documento_id": antes.documento_id,
                    "impuestos": impuestos_antes.iter().map(|t| json!({
                        "porcentaje": t.porcentaje_centesimas as f64 / 100.0,
                        "base_cent": t.base_cent,
                        "cuota_cent": t.cuota_cent,
                    })).collect::<Vec<_>>(),
                }))
                .con_despues(factura_para_auditoria(datos, &numero)),
        )
        .await?;
        tx.commit().await?;
        Ok(FacturaGuardada {
            id: factura_id,
            diferencia_cent: diferencia,
        })
    }

    /// Pagos de una factura de proveedor (permiso sensible `compras.pagos_ver`: la consulta
    /// queda en la auditoría).
    pub async fn pagos_de_factura(
        &self,
        actor: &Sujeto,
        factura_id: u64,
    ) -> Resultado<Vec<PagoProveedor>> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PAGOS_VER,
            DEPARTAMENTO_CONTABILIDAD,
        ) {
            return Err(prohibido(permiso::PAGOS_VER));
        }
        repo::factura_por_id(&mut tx, factura_id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let pagos = repo::pagos_de(&mut tx, factura_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_CONTABILIDAD).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Consulta, ENTIDAD_PAGO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(factura_id)
                .con_departamento(departamento)
                .con_despues(json!({ "factura_id": factura_id, "resultados": pagos.len() })),
        )
        .await?;
        tx.commit().await?;
        Ok(pagos
            .into_iter()
            .map(|p| PagoProveedor {
                id: p.id,
                factura_id: p.factura_id,
                fecha: p.fecha,
                importe_cent: p.importe_cent,
                moneda: p.moneda,
                metodo: p.metodo,
                referencia: p.referencia,
                registrado_por: p.creado_por,
            })
            .collect())
    }

    /// Registra un pago a un proveedor (permiso sensible `compras.pagos_registrar`; PI-101). No
    /// se paga más que lo que queda de la factura (409). Devuelve el id del pago.
    pub async fn registrar_pago(
        &self,
        actor: &Sujeto,
        factura_id: u64,
        datos: &NuevoPago<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PAGOS_REGISTRAR,
            DEPARTAMENTO_CONTABILIDAD,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_PAGO,
                None,
                json!({ "factura_id": factura_id }),
                permiso::PAGOS_REGISTRAR,
            )
            .await);
        }
        let metodo = dominio::metodo_pago(datos.metodo)?;
        let referencia = texto_largo(
            "referencia",
            datos.referencia,
            dominio::MAXIMO_REFERENCIA_PAGO,
        )?;
        if datos.importe.centimos <= 0 {
            return Err(ErrorNucleo::validacion(
                "importe",
                "debe ser mayor que cero",
            ));
        }
        if datos.importe.moneda.codigo() != dominio::MONEDA {
            return Err(ErrorNucleo::validacion(
                "importe",
                format!(
                    "los pagos a proveedores solo se registran en {} por ahora (PI-113)",
                    dominio::MONEDA
                ),
            ));
        }
        let factura = repo::factura_por_id(&mut tx, factura_id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let fecha = datos.fecha.unwrap_or_else(hoy);
        if fecha < factura.fecha {
            return Err(ErrorNucleo::validacion(
                "fecha",
                "no puede ser anterior a la fecha de la factura",
            ));
        }
        let pendiente = factura.total_cent - factura.pagado_cent;
        if datos.importe.centimos > pendiente {
            return Err(ErrorNucleo::Conflicto(format!(
                "el pago es de {} céntimos y a la factura solo le quedan {pendiente} por pagar",
                datos.importe.centimos
            )));
        }
        let id = repo::crear_pago(
            &mut tx,
            &DatosPago {
                factura_id,
                fecha,
                importe_cent: datos.importe.centimos,
                moneda: dominio::MONEDA,
                metodo,
                referencia: referencia.as_deref(),
            },
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_CONTABILIDAD).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD_PAGO)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "factura_id": factura_id,
                    "fecha": fecha.to_string(),
                    "importe_cent": datos.importe.centimos,
                    "metodo": metodo,
                    "referencia": referencia,
                    "pendiente_cent": pendiente - datos.importe.centimos,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// IVA soportado de un trimestre por tipo (permiso `compras.facturas_ver`; PI-101).
    pub async fn iva_soportado(
        &self,
        actor: &Sujeto,
        anio: i32,
        trimestre: u8,
    ) -> Resultado<IvaSoportado> {
        if !(2000..=2100).contains(&anio) {
            return Err(ErrorNucleo::validacion(
                "anio",
                "debe estar entre 2000 y 2100",
            ));
        }
        if !(1..=4).contains(&trimestre) {
            return Err(ErrorNucleo::validacion(
                "trimestre",
                "debe estar entre 1 y 4",
            ));
        }
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::FACTURAS_VER,
            DEPARTAMENTO_CONTABILIDAD,
        ) {
            return Err(prohibido(permiso::FACTURAS_VER));
        }
        let tipos: Vec<IvaPorTipo> = repo::iva_trimestre(&mut conexion, anio, trimestre)
            .await?
            .into_iter()
            .map(|f| IvaPorTipo {
                moneda: f.moneda,
                porcentaje_centesimas: f.porcentaje_centesimas,
                base_cent: f.base_cent,
                cuota_cent: f.cuota_cent,
            })
            .collect();
        Ok(IvaSoportado {
            anio,
            trimestre,
            base_cent: tipos.iter().map(|t| t.base_cent).sum(),
            cuota_cent: tipos.iter().map(|t| t.cuota_cent).sum(),
            tipos,
        })
    }
}
