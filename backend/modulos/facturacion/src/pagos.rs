//! Cobros y reembolsos (RF-85, RF-124; PI-59, PI-62, PI-65, PI-66, PI-104).
//!
//! - **Cobrar un pedido** (`facturacion.pagos_registrar`): se cobra el pedido entero. Para cobro
//!   acumulado o a plazos se registra a cuenta. En las demás modalidades se emite la factura
//!   (PI-66).
//! - **Cobrar una factura** (`facturacion.pagos_registrar`): cobros totales o parciales de una
//!   factura emitida, por ejemplo la mensual de un cliente con pagos acumulados. No se cobra más
//!   de lo pendiente.
//! - **Reembolsar** (`facturacion.pagos_registrar`): devuelve todo o parte de un cobro; quien lo
//!   registra queda como quien lo autoriza. En la factura del cobro (decisión del 18 dic 2026,
//!   PI-104): si con él queda devuelta entera, pasa a **reembolsada**; si no, en la misma
//!   transacción se emite una **rectificativa** por lo reembolsado, de la serie de rectificativas,
//!   que la referencia y reparte el importe entre sus líneas con su IVA
//!   **[PROVISIONAL · PI-112]**: falta la validación legal de la facturación.
//! - Consultan los pagos quienes tienen `facturacion.pagos_ver`, que es sensible: cada consulta
//!   queda en la auditoría (P-05).
//! - Todavía no hay pasarela de pago: el cobro con tarjeta es ficticio y la referencia la pone la
//!   aplicación si no se indica **[PROVISIONAL · PI-112]**.

use chrono::{DateTime, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;

use crate::dominio::{self, Modalidad, TipoFactura};
use crate::emision::{
    self, CobroNuevo, ENTIDAD_FACTURA, ENTIDAD_PAGO, FacturaEmitida, NuevaFactura, PedidoCobrado,
};
use crate::permiso;
use crate::repositorio::{self as repo, DatosLineaFactura, DatosPago, FiltroPagos};
use crate::servicio::{
    Contexto, Pagina, ServicioFacturacion, denegar, desplazamiento, sin_permiso, validar_paginacion,
};

/// Cobro o reembolso tal como se muestra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pago {
    pub id: u64,
    pub cliente_id: Option<u64>,
    /// `cobro` o `reembolso`.
    pub tipo: String,
    pub momento: DateTime<Utc>,
    pub importe_cent: i64,
    pub moneda: String,
    pub modalidad: String,
    pub estado: String,
    pub referencia: Option<String>,
    pub pago_original_id: Option<u64>,
}

impl From<repo::FilaPago> for Pago {
    fn from(p: repo::FilaPago) -> Self {
        Self {
            id: p.id,
            cliente_id: p.cliente_id,
            tipo: p.tipo,
            momento: p.momento,
            importe_cent: p.importe_cent,
            moneda: p.moneda,
            modalidad: p.modalidad,
            estado: p.estado,
            referencia: p.referencia_redsys,
            pago_original_id: p.pago_original_id,
        }
    }
}

/// Cobro que se registra.
#[derive(Debug, Clone)]
pub struct NuevoCobro<'a> {
    /// `efectivo` o `tarjeta`.
    pub modalidad: &'a str,
    pub referencia: Option<&'a str>,
}

/// Cobro parcial o total de una factura.
#[derive(Debug, Clone)]
pub struct CobroDeFacturaNuevo<'a> {
    /// Sin importe: todo lo pendiente.
    pub importe_cent: Option<i64>,
    pub modalidad: &'a str,
    pub referencia: Option<&'a str>,
}

/// Reembolso registrado y lo que ha supuesto en la factura del cobro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reembolso {
    pub id: u64,
    /// Factura del cobro reembolsado: (id, código). Vacía si el cobro no está aplicado a una
    /// sola factura ordinaria emitida.
    pub factura: Option<(u64, String)>,
    /// La factura ha quedado reembolsada entera.
    pub factura_reembolsada: bool,
    /// Rectificativa emitida por un reembolso parcial.
    pub rectificativa: Option<FacturaEmitida>,
}

/// Lleva un reembolso ya registrado a la factura de su cobro (decisión del 18 dic 2026, PI-104):
/// devuelta entera, queda **reembolsada**; si no, se emite una **rectificativa** por lo
/// reembolsado. Si el cobro no está aplicado a una sola factura ordinaria emitida, no toca
/// ninguna factura.
async fn llevar_a_factura(
    conexion: &mut sqlx::MySqlConnection,
    factura_id: u64,
    reembolso_id: u64,
    importe: i64,
    motivo: &str,
    cobro_a_cuenta: bool,
) -> Resultado<(Option<(u64, String)>, bool, Option<FacturaEmitida>)> {
    let Some(original) = repo::factura_por_id(conexion, factura_id, true).await? else {
        return Ok((None, false, None));
    };
    if original.estado != "emitida"
        || TipoFactura::de_serie(&original.serie) == TipoFactura::Rectificativa
    {
        return Ok((None, false, None));
    }
    if cobro_a_cuenta {
        repo::aplicar_pago(conexion, reembolso_id, factura_id, importe).await?;
    }
    let codigo = dominio::codigo_factura(&original.serie, original.numero);
    let saldo = repo::factura_con_saldo(conexion, factura_id)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("factura".into()))?;
    if saldo.estado_pago == "reembolsada" {
        return Ok((Some((factura_id, codigo)), true, None));
    }
    let originales = repo::lineas_factura(conexion, factura_id).await?;
    let totales: Vec<(i64, i64)> = originales
        .iter()
        .map(|l| (l.base_cent + l.cuota_cent, l.porcentaje_centesimas))
        .collect();
    let lineas: Vec<DatosLineaFactura> = dominio::repartir_reembolso(importe, &totales)
        .into_iter()
        .map(|p| {
            let l = &originales[p.indice];
            DatosLineaFactura {
                albaran_linea_id: None,
                concepto: format!("Reembolso parcial de {codigo}: {}", l.concepto)
                    .chars()
                    .take(255)
                    .collect(),
                cantidad: 1,
                precio_unitario_cent: -p.base_cent,
                porcentaje_centesimas: l.porcentaje_centesimas,
                base_cent: -p.base_cent,
                cuota_cent: -p.cuota_cent,
            }
        })
        .collect();
    if lineas.is_empty() {
        return Ok((Some((factura_id, codigo)), false, None));
    }
    let hoy = Utc::now().date_naive();
    let emitida = emision::emitir(
        conexion,
        &NuevaFactura {
            tipo: TipoFactura::Rectificativa,
            cliente_id: original.cliente_id,
            pedido_id: original.pedido_id,
            fecha_emision: hoy,
            periodo: original.periodo_desde.zip(original.periodo_hasta),
            fecha_vencimiento: hoy,
            moneda: original.moneda.clone(),
            // Sale sola, como las demás facturas automáticas (PI-66).
            origen: "automatica",
            rectifica_id: Some(factura_id),
            emitida_por: None,
            lineas,
        },
    )
    .await?;
    let departamento =
        ident::interfaz::id_de_departamento(conexion, dominio::DEPARTAMENTO_CONTABILIDAD).await?;
    auditoria::registrar(
        conexion,
        &nucleo::auditoria::Apunte::new(crate::CODIGO, Accion::Modificacion, ENTIDAD_FACTURA)
            .con_entidad_id(factura_id)
            .con_departamento(departamento)
            .con_despues(json!({
                "rectificada_en_parte_por": emitida.codigo,
                "reembolso_id": reembolso_id,
                "importe_cent": importe,
                "motivo": motivo,
            })),
    )
    .await?;
    Ok((Some((factura_id, codigo)), false, Some(emitida)))
}

/// Filtro del listado de pagos.
#[derive(Debug, Clone, Default)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub cliente_id: Option<u64>,
    pub tipo: Option<&'a str>,
}

/// Cobra lo pendiente (o parte) de una factura emitida. Lo usan el empleado de Contabilidad y el
/// propio cliente desde «Mis facturas».
pub(crate) async fn cobrar_factura_en(
    conexion: &mut sqlx::MySqlConnection,
    factura_id: u64,
    importe: Option<i64>,
    modalidad: Modalidad,
    referencia: Option<&str>,
    registrado_por: u64,
) -> Resultado<u64> {
    let factura = repo::factura_por_id(conexion, factura_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("factura".into()))?;
    if factura.estado != "emitida" || factura.total_cent <= 0 {
        return Err(ErrorNucleo::Conflicto(
            "la factura no tiene nada que cobrar".into(),
        ));
    }
    let saldo = repo::factura_con_saldo(conexion, factura_id)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("factura".into()))?;
    if saldo.pendiente_cent <= 0 {
        return Err(ErrorNucleo::Conflicto("la factura ya está pagada".into()));
    }
    let importe = match importe {
        Some(i) => dominio::importe_positivo("importe_cent", i)?,
        None => saldo.pendiente_cent,
    };
    if importe > saldo.pendiente_cent {
        return Err(ErrorNucleo::validacion(
            "importe_cent",
            format!(
                "no puede pasar de lo pendiente ({})",
                dominio::formatear_importe(saldo.pendiente_cent, &factura.moneda)
            ),
        ));
    }
    let referencia = match (
        modalidad,
        referencia.map(str::trim).filter(|r| !r.is_empty()),
    ) {
        (_, Some(r)) => Some(dominio::texto("referencia", r, 64)?),
        (Modalidad::Tarjeta, None) => Some(dominio::referencia_ficticia(
            &dominio::codigo_factura(&factura.serie, factura.numero),
            Utc::now().timestamp_millis(),
        )),
        _ => None,
    };
    emision::registrar_cobro(
        conexion,
        &CobroNuevo {
            cliente_id: Some(factura.cliente_id),
            importe_cent: importe,
            moneda: &factura.moneda,
            modalidad,
            referencia: referencia.as_deref(),
            registrado_por: Some(registrado_por),
        },
        factura_id,
    )
    .await
}

impl ServicioFacturacion {
    /// Cobra un pedido entero, a cuenta si el cliente tiene cobro periódico (PI-66).
    pub async fn cobrar_pedido(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        cobro: &NuevoCobro<'_>,
    ) -> Resultado<PedidoCobrado> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::PAGOS_REGISTRAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_PAGO,
                None,
                json!({ "pedido_id": pedido_id }),
                permiso::PAGOS_REGISTRAR,
            )
            .await);
        }
        let modalidad = Modalidad::de_cobro(cobro.modalidad)?;
        let cobrado = emision::cobrar_pedido(
            &mut tx,
            pedido_id,
            modalidad,
            cobro.referencia,
            Some(actor.usuario_id),
        )
        .await?;
        tx.commit().await?;
        Ok(cobrado)
    }

    /// Registra un cobro de una factura emitida (`facturacion.pagos_registrar`). Devuelve el
    /// identificador del cobro.
    pub async fn cobrar_factura(
        &self,
        actor: &Sujeto,
        factura_id: u64,
        cobro: &CobroDeFacturaNuevo<'_>,
    ) -> Resultado<u64> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::PAGOS_REGISTRAR) {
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
        let modalidad = Modalidad::de_cobro(cobro.modalidad)?;
        let id = cobrar_factura_en(
            &mut tx,
            factura_id,
            cobro.importe_cent,
            modalidad,
            cobro.referencia,
            actor.usuario_id,
        )
        .await?;
        tx.commit().await?;
        Ok(id)
    }

    /// Página de cobros y reembolsos (`facturacion.pagos_ver`, sensible: la consulta queda en la
    /// auditoría).
    pub async fn listar_pagos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
        pagina: u32,
        tam: u32,
    ) -> Resultado<Pagina<Pago>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_PAGOS)?;
        validar_paginacion(pagina, tam)?;
        let tipo = match filtro.tipo.map(str::trim) {
            None => None,
            Some(t @ ("cobro" | "reembolso")) => Some(t.to_string()),
            Some(_) => {
                return Err(ErrorNucleo::validacion(
                    "tipo",
                    "debe ser «cobro» o «reembolso»",
                ));
            }
        };
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::PAGOS_VER) {
            if ctx.tiene(actor, permiso::PAGOS_VER) {
                return Ok(Pagina::vacia(pagina, tam));
            }
            return Err(sin_permiso(permiso::PAGOS_VER));
        }
        let (filas, total) = repo::listar_pagos(
            &mut tx,
            &FiltroPagos {
                orden,
                cliente_id: filtro.cliente_id,
                tipo,
                limite: tam,
                desplazamiento: desplazamiento(pagina, tam),
            },
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Consulta, ENTIDAD_PAGO, 0)
                .con_despues(json!({
                    "cliente_id": filtro.cliente_id,
                    "pagina": pagina,
                    "resultados": filas.len(),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(Pagina {
            datos: filas.into_iter().map(Into::into).collect(),
            pagina,
            tam,
            total,
        })
    }

    /// Reembolsa todo o parte de un cobro (`facturacion.pagos_registrar`, PI-57, PI-62). Quien
    /// lo registra queda como quien lo autoriza. Si con él la factura del cobro queda devuelta
    /// entera, pasa a reembolsada; si no, se emite una rectificativa por lo reembolsado
    /// (decisión del 18 dic 2026), todo en la misma transacción (RNF-08).
    pub async fn reembolsar(
        &self,
        actor: &Sujeto,
        pago_id: u64,
        importe_cent: Option<i64>,
        motivo: &str,
    ) -> Resultado<Reembolso> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let cobro = repo::pago_por_id(&mut tx, pago_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("pago".into()))?;
        if !ctx.puede(actor, permiso::PAGOS_REGISTRAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_PAGO,
                Some(pago_id),
                json!({ "reembolso_de": pago_id }),
                permiso::PAGOS_REGISTRAR,
            )
            .await);
        }
        let motivo = dominio::texto("motivo", motivo, 500)?;
        if cobro.tipo != "cobro" || cobro.estado != "confirmado" {
            return Err(ErrorNucleo::Conflicto(
                "solo se reembolsa un cobro confirmado".into(),
            ));
        }
        let disponible = cobro.importe_cent - repo::reembolsado_de(&mut tx, pago_id).await?;
        if disponible <= 0 {
            return Err(ErrorNucleo::Conflicto(
                "el cobro ya está reembolsado entero".into(),
            ));
        }
        let importe = match importe_cent {
            Some(i) => dominio::importe_positivo("importe_cent", i)?,
            None => disponible,
        };
        if importe > disponible {
            return Err(ErrorNucleo::validacion(
                "importe_cent",
                format!(
                    "no puede pasar de lo que queda por reembolsar ({})",
                    dominio::formatear_importe(disponible, &cobro.moneda)
                ),
            ));
        }
        let referencia = (cobro.modalidad == "tarjeta").then(|| {
            dominio::referencia_ficticia(&format!("DEV-{pago_id}"), Utc::now().timestamp_millis())
        });
        let id = repo::crear_pago(
            &mut tx,
            &DatosPago {
                cliente_id: cobro.cliente_id,
                pedido_id: None,
                tipo: "reembolso",
                importe_cent: importe,
                moneda: &cobro.moneda,
                modalidad: &cobro.modalidad,
                // Un reembolso con tarjeta confirmado necesita su propia referencia (restricción
                // y clave única de la tabla); sin pasarela, es ficticia como la del cobro (PI-112).
                referencia_redsys: referencia.as_deref(),
                pago_original_id: Some(pago_id),
                reclamacion_id: None,
                autorizado_por: Some(actor.usuario_id),
                registrado_por: Some(actor.usuario_id),
            },
        )
        .await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(actor, Accion::Alta, ENTIDAD_PAGO, id)
                .con_despues(json!({
                    "tipo": "reembolso",
                    "reembolso_de": pago_id,
                    "importe_cent": importe,
                    "moneda": cobro.moneda,
                    "motivo": motivo,
                })),
        )
        .await?;
        let cobro_a_cuenta = cobro.pedido_id.is_some();
        let importe_facturado = if cobro_a_cuenta {
            // Primero se devuelve el saldo que todavía no se ha aplicado al cierre.
            let consumido = repo::consumido_de_cobro_a_cuenta(&mut tx, pago_id).await?;
            let sin_aplicar_antes = (cobro.importe_cent - (consumido - importe)).max(0);
            (importe - sin_aplicar_antes).max(0)
        } else {
            importe
        };
        let facturas = repo::facturas_de_cobro(&mut tx, pago_id).await?;
        let (factura, factura_reembolsada, rectificativa) = match facturas.as_slice() {
            [factura_id] if importe_facturado > 0 => {
                llevar_a_factura(
                    &mut tx,
                    *factura_id,
                    id,
                    importe_facturado,
                    &motivo,
                    cobro_a_cuenta,
                )
                .await?
            }
            _ => (None, false, None),
        };
        tx.commit().await?;
        Ok(Reembolso {
            id,
            factura,
            factura_reembolsada,
            rectificativa,
        })
    }
}
