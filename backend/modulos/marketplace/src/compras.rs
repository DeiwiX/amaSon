//! Compras del cliente en el Marketplace (RF-142, RF-143, RF-144) **[PROPUESTA · RL2]**.
//!
//! - Confirma compras y consulta las suyas quien tiene `marketplace.comprar` (rol CLIENTE, «lo
//!   suyo»). El permiso no da acceso a compras ajenas: el servicio busca la ficha de cliente
//!   vinculada al usuario y solo trabaja con ella.
//! - El pago es ficticio y no hay pasarela (PI-112): confirmar es registrar la compra.
//! - Al confirmar, **en la misma transacción** (todo o nada, RNF-08):
//!   1. se registra el pedido comercial con canal `marketplace`, copiando precio e impuesto del
//!      catálogo ([`pedidos::interfaz::crear_pedido_marketplace`], RF-18, RN-22);
//!   2. se crea la orden de envío de Logística con el origen de la mercancía, el destino y el
//!      plazo ([`envios::interfaz::crear_orden`], RL2 §4). El pedido y la orden son documentos
//!      distintos (RN-22).
//!   3. se cobra el pedido. La factura sale al pagar si el cliente es de contado, o al cierre
//!      si tiene cobro periódico ([`facturacion::interfaz::cobrar_pedido_con_tarjeta`], PI-66).
//! - Si algún artículo lo custodia el vendedor, la orden sale con recorrido «desde el vendedor» y
//!   lleva dónde recogerlo: el domicilio de su proveedor preferente, con las unidades de cada uno
//!   **[PROVISIONAL · PI-119, PI-120]**. Una compra mixta sale en una sola orden «del vendedor».
//! - Antes se comprueba que hay unidades suficientes de los artículos cuyas existencias lleva
//!   amaSón y, en la misma transacción, **se reservan** en el almacén de salida (o, si no basta,
//!   en los demás): bajan las disponibles que ve el siguiente comprador. Las existencias se
//!   bloquean mientras tanto, así dos compras a la vez no se llevan la misma unidad. La reserva se
//!   **descuenta** con un movimiento de salida cuando la orden sale del almacén y se libera si la
//!   orden se cancela antes ([`almacen::interfaz::reservar_para_pedido`],
//!   **[PROVISIONAL · PI-120, HU-19]**).
//! - «Mis compras» muestra los pedidos del canal `marketplace` del cliente con el estado de su
//!   orden de envío (RF-144, RF-26) y, si la hay, de su devolución, con el último día para
//!   pedirla ([`crate::devoluciones`], **[PROVISIONAL · PI-112]**).

use chrono::{NaiveDate, Utc};
use envios::interfaz::{DatosRecogida, DireccionDestino, NuevaOrden, Origen, TipoOrden};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{ErrorNucleo, Resultado};
use pedidos::dominio::Canal;
use pedidos::interfaz::{LineaMarketplace, PedidoMarketplace};
use serde_json::json;
use terceros::interfaz as terceros_if;

use crate::dominio::{self, LineaCompra};
use crate::escaparate::existencias_disponibles;
use crate::servicio::{
    Pagina, ServicioMarketplace, denegar, desplazamiento, prohibido, validar_paginacion,
};
use crate::{CODIGO, permiso};

/// Entidad de los apuntes de auditoría del módulo: la compra (pedido más orden de envío).
const ENTIDAD: &str = "marketplace_compra";

/// Evento del aviso que confirma una compra al comprador (con la factura por correo).
pub const EVENTO_COMPRA_CONFIRMADA: &str = "marketplace.compra_confirmada";

/// Tamaño de página máximo de «Mis compras» (ADR-0010).
pub const TAM_MAXIMO_COMPRAS: u32 = 200;

/// Datos de una compra.
#[derive(Debug, Clone)]
pub struct NuevaCompra<'a> {
    pub lineas: &'a [LineaCompra],
    /// Una de las direcciones del cliente. Sin ella, se usa su dirección de envío
    /// predeterminada.
    pub direccion_entrega_id: Option<u64>,
    /// Dirección nueva escrita al comprar. Se comprueba (PI-97), se guarda entre las de envío
    /// del cliente y la compra va a ella. Excluye `direccion_entrega_id`.
    pub direccion_nueva: Option<DireccionNueva<'a>>,
    /// Código del punto de recogida (`PUN-000001`) si el comprador lo recoge allí en lugar de
    /// recibirlo en casa (RF-63, RF-64). La dirección sigue siendo la del pedido; la orden de
    /// envío va al punto. **[PROPUESTA]**
    pub punto_recogida: Option<&'a str>,
}

/// Dirección nueva que el comprador escribe al confirmar la compra (RF-142).
#[derive(Debug, Clone)]
pub struct DireccionNueva<'a> {
    pub datos: terceros::clientes::DatosDireccion<'a>,
    /// Si pasa a ser su dirección de envío por defecto para las próximas compras.
    pub predeterminada: bool,
}

/// Dirección guardada del comprador, para elegir dónde recibir la compra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MiDireccion {
    pub id: u64,
    /// Si es la que se usa cuando no se elige ninguna.
    pub predeterminada: bool,
    pub direccion: terceros_if::Direccion,
}

/// Compra confirmada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompraConfirmada {
    pub pedido_id: u64,
    /// `PED-2026-000123`.
    pub pedido_codigo: String,
    /// `ENV-2026-000123`.
    pub orden_codigo: String,
    /// Factura inmediata, si el cliente es de contado (PI-66).
    pub factura_codigo: Option<String>,
    /// Total con impuestos, en céntimos.
    pub total_cent: i64,
    pub moneda: String,
    pub plazo_entrega: NaiveDate,
}

/// Compra tal como se muestra en «Mis compras».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compra {
    pub pedido_id: u64,
    pub pedido_codigo: String,
    pub momento: chrono::DateTime<Utc>,
    pub numero_lineas: usize,
    /// Total con impuestos, en céntimos.
    pub total_cent: i64,
    pub moneda: String,
    /// Orden de envío de Logística, si ya existe.
    pub orden_codigo: Option<String>,
    /// Estado de la orden de envío (`recibida`, `en_preparacion`, `recogida_pendiente`,
    /// `recogida`, `en_transito`, `en_reparto`, `entregada`, `incidencia` o `cancelada`).
    pub estado_envio: Option<String>,
    pub plazo_entrega: Option<NaiveDate>,
    /// Devolución más reciente del pedido (`DEV-…`), si la hay.
    pub devolucion_codigo: Option<String>,
    /// Estado de esa devolución (`recibida`, `recogida_pendiente`, `recogida`, `en_transito`,
    /// `en_centro`, `devuelta`, `incidencia` o `cancelada`).
    pub estado_devolucion: Option<String>,
    /// Último día para pedir la devolución, si ya se entregó (RF-78, PI-55).
    pub devolver_hasta: Option<NaiveDate>,
    /// Si hoy se puede pedir la devolución: entregado, dentro de plazo y sin otra en curso.
    pub puede_devolver: bool,
}

/// Página y filtro de «Mis compras».
#[derive(Debug, Clone)]
pub struct FiltroMisCompras {
    pub orden: Option<String>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`TAM_MAXIMO_COMPRAS`].
    pub tam: u32,
}

impl Default for FiltroMisCompras {
    fn default() -> Self {
        Self {
            orden: None,
            pagina: 1,
            tam: 50,
        }
    }
}

impl ServicioMarketplace {
    /// Confirma una compra del cliente que ha iniciado sesión: registra el pedido y la orden de
    /// envío en la misma operación (permiso `marketplace.comprar`; RF-142, RF-143). La factura
    /// queda además en «Mis documentos» del cliente, en su carpeta «Facturas», que se crea con
    /// la primera compra (RF-150; `almacen` es el de la gestión documental).
    pub async fn comprar(
        &self,
        actor: &Sujeto,
        datos: &NuevaCompra<'_>,
        almacen: &facturacion::interfaz::Almacen,
    ) -> Resultado<CompraConfirmada> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !matriz.puede(actor, permiso::COMPRAR, None) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                json!({ "cambio": "alta" }),
                permiso::COMPRAR,
            )
            .await);
        }
        let lineas = dominio::normalizar_lineas(datos.lineas)?;
        let cliente = terceros_if::cliente_de_usuario(&mut tx, actor.usuario_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::Conflicto(
                    "tu cuenta no tiene ficha de cliente: pide a amaSón que la complete".into(),
                )
            })?;
        let direccion_id = match (datos.direccion_entrega_id, &datos.direccion_nueva) {
            (Some(_), Some(_)) => {
                return Err(ErrorNucleo::validacion(
                    "direccion_nueva",
                    "elige una dirección guardada o escribe una nueva, no las dos",
                ));
            }
            (None, Some(nueva)) => {
                terceros_if::anadir_direccion_de_envio(
                    &mut tx,
                    cliente.id,
                    &nueva.datos,
                    nueva.predeterminada,
                    actor.usuario_id,
                )
                .await?
            }
            (Some(d), None) => d,
            (None, None) => terceros_if::direccion_de_envio_preferida(&mut tx, cliente.id)
                .await?
                .ok_or_else(|| {
                    ErrorNucleo::validacion(
                        "direccion_entrega_id",
                        "no tienes ninguna dirección de entrega guardada",
                    )
                })?,
        };

        // Artículos, disponibilidad y origen de la mercancía.
        let ids: Vec<u64> = lineas.iter().map(|l| l.articulo_id).collect();
        let articulos = ::catalogo::interfaz::articulos(&mut tx, &ids).await?;
        let mut origenes = Vec::with_capacity(lineas.len());
        let mut necesidades = Vec::new();
        // Unidades que hay que reservar en el almacén: (artículo, cantidad, nombre).
        let mut por_reservar: Vec<(u64, u32, String)> = Vec::new();
        // Unidades que hay que recoger en cada proveedor (vendedor), en orden de aparición.
        let mut por_proveedor: Vec<(u64, u32)> = Vec::new();
        for (i, l) in lineas.iter().enumerate() {
            let n = i + 1;
            let articulo = articulos
                .iter()
                .find(|a| a.id == l.articulo_id)
                .filter(|a| a.estado == ::catalogo::interfaz::ESTADO_ALTA)
                .ok_or_else(|| {
                    ErrorNucleo::validacion(
                        "lineas",
                        format!("línea {n}: ese artículo ya no está a la venta"),
                    )
                })?;
            origenes.push(articulo.origen_stock.as_str());
            if articulo.origen_stock == dominio::ORIGEN_VENDEDOR {
                let proveedor = ::catalogo::interfaz::proveedor_preferente(&mut tx, articulo.id)
                    .await?
                    .ok_or_else(|| {
                        ErrorNucleo::Conflicto(format!(
                            "línea {n}: «{}» no tiene vendedor del que recogerlo; avisa a amaSón",
                            articulo.nombre
                        ))
                    })?;
                match por_proveedor.iter_mut().find(|(p, _)| *p == proveedor) {
                    Some((_, unidades)) => *unidades += l.cantidad,
                    None => por_proveedor.push((proveedor, l.cantidad)),
                }
            }
            if dominio::cuenta_existencias(articulo.gestiona_stock, &articulo.origen_stock) {
                let por_almacen = existencias_disponibles(&mut tx, articulo.id).await?;
                let disponibles: u64 = por_almacen.values().sum();
                if disponibles < u64::from(l.cantidad) {
                    return Err(ErrorNucleo::validacion(
                        "lineas",
                        format!(
                            "línea {n}: solo quedan {disponibles} unidades de «{}»",
                            articulo.nombre
                        ),
                    ));
                }
                necesidades.push((u64::from(l.cantidad), por_almacen));
                por_reservar.push((articulo.id, l.cantidad, articulo.nombre.clone()));
            }
        }
        let origen = dominio::origen_de_la_orden(origenes);
        let origen = Origen::desde_texto(origen).unwrap_or(Origen::AlmacenPropio);
        let almacen_id = match origen {
            // Una compra nunca sale del cliente: eso solo lo hacen las devoluciones.
            Origen::Vendedor | Origen::Cliente => None,
            Origen::AlmacenPropio => match dominio::almacen_que_cubre(&necesidades) {
                Some(a) => Some(a),
                // [PROVISIONAL · PI-120, HU-19] Ningún almacén tiene él solo toda la mercancía (o
                // amaSón no lleva sus existencias): sale del primero de alta y Logística reparte.
                None => Some(
                    almacen::interfaz::almacenes_de_alta(&mut tx)
                        .await?
                        .first()
                        .copied()
                        .ok_or_else(|| {
                            ErrorNucleo::Conflicto(
                                "no hay ningún almacén de alta del que pueda salir la mercancía"
                                    .into(),
                            )
                        })?,
                ),
            },
        };
        let plazo_entrega = dominio::plazo_entrega(
            Utc::now().date_naive(),
            dominio::dias_de_plazo(origen.como_texto()),
        );
        let unidades: u32 = lineas.iter().map(|l| l.cantidad).sum();
        // Peso del envío si se conoce el de todos los artículos; si no, Envíos pone el de por
        // defecto a cada unidad (RN-01, ADR-0023).
        let peso_g: Option<u32> = lineas
            .iter()
            .map(|l| {
                articulos
                    .iter()
                    .find(|a| a.id == l.articulo_id)
                    .and_then(|a| a.peso_g)
                    .map(|p| p.saturating_mul(l.cantidad))
            })
            .try_fold(0u32, |total, p| p.map(|p| total.saturating_add(p)));

        // 1. Pedido comercial (RF-18, RN-22).
        let lineas_pedido: Vec<LineaMarketplace> = lineas
            .iter()
            .map(|l| LineaMarketplace {
                articulo_id: l.articulo_id,
                cantidad: l.cantidad,
            })
            .collect();
        let pedido = pedidos::interfaz::crear_pedido_marketplace(
            &mut tx,
            &PedidoMarketplace {
                cliente_id: cliente.id,
                direccion_entrega_id: direccion_id,
                lineas: &lineas_pedido,
            },
            actor.usuario_id,
        )
        .await?;

        // Reserva de las unidades en el almacén [PROVISIONAL · PI-120, HU-19].
        for (articulo_id, cantidad, nombre) in &por_reservar {
            almacen::interfaz::reservar_para_pedido(
                &mut tx,
                &almacen::interfaz::ReservaPedido {
                    articulo_id: *articulo_id,
                    cantidad: *cantidad,
                    pedido_id: pedido.id,
                    almacen_preferido: almacen_id,
                    usuario_id: Some(actor.usuario_id),
                },
            )
            .await
            .map_err(|e| match e {
                ErrorNucleo::Conflicto(_) => ErrorNucleo::validacion(
                    "lineas",
                    format!("ya no quedan unidades suficientes de «{nombre}»"),
                ),
                otro => otro,
            })?;
        }

        // 2. Orden de envío de Logística (RL2 §4).
        let direccion = terceros_if::direccion(&mut tx, direccion_id)
            .await?
            .ok_or_else(|| {
                ErrorNucleo::validacion("direccion_entrega_id", "no es una de tus direcciones")
            })?;
        // Dónde recoger lo que custodia el vendedor ([PROVISIONAL · PI-119, PI-120]).
        let mut vendedores = Vec::with_capacity(por_proveedor.len());
        for (proveedor_id, unidades) in &por_proveedor {
            let proveedor = terceros_if::proveedor(&mut tx, *proveedor_id)
                .await?
                .ok_or_else(|| ErrorNucleo::Interno(format!("proveedor {proveedor_id}")))?;
            let domicilio = terceros_if::direccion(&mut tx, proveedor.direccion_id)
                .await?
                .ok_or_else(|| {
                    ErrorNucleo::Interno(format!("domicilio del proveedor {proveedor_id}"))
                })?;
            vendedores.push((proveedor, domicilio, *unidades));
        }
        let recogidas: Vec<DatosRecogida<'_>> = match origen {
            Origen::AlmacenPropio | Origen::Cliente => Vec::new(),
            Origen::Vendedor => vendedores
                .iter()
                .map(|(p, d, unidades)| DatosRecogida {
                    proveedor_id: Some(p.id),
                    direccion: DireccionDestino {
                        destinatario: &p.razon_social,
                        linea1: &d.linea1,
                        linea2: d.linea2.as_deref(),
                        codigo_postal: &d.codigo_postal,
                        localidad: &d.localidad,
                        provincia: &d.provincia,
                        pais: &d.pais,
                    },
                    telefono: Some(&p.telefono),
                    unidades: *unidades,
                })
                .collect(),
        };
        let orden = envios::interfaz::crear_orden(
            &mut tx,
            &NuevaOrden {
                pedido_id: pedido.id,
                pedido_codigo: &pedido.codigo,
                cliente_usuario_id: Some(actor.usuario_id),
                origen,
                almacen_id,
                unidades,
                destino: DireccionDestino {
                    destinatario: &cliente.nombre,
                    linea1: &direccion.linea1,
                    linea2: direccion.linea2.as_deref(),
                    codigo_postal: &direccion.codigo_postal,
                    localidad: &direccion.localidad,
                    provincia: &direccion.provincia,
                    pais: &direccion.pais,
                },
                direccion_destino_id: Some(direccion_id),
                punto_recogida: datos.punto_recogida,
                plazo_entrega,
                peso_g,
                recogidas: &recogidas,
            },
            actor.usuario_id,
        )
        .await?;
        // El cobro queda a cuenta si el cliente tiene cobro periódico (PI-66).
        // El pago es ficticio mientras no haya pasarela [PROVISIONAL · PI-112].
        let cobro =
            facturacion::interfaz::cobrar_pedido_con_tarjeta(&mut tx, pedido.id, actor.usuario_id)
                .await?;
        // Carpeta «Facturas» de «Mis documentos» del cliente, con la factura si ya se ha emitido
        // (RF-150; petición del Product Owner del 21 dic 2026).
        facturacion::interfaz::archivar_facturas_en_zona_del_cliente(
            &mut tx,
            almacen,
            cliente.id,
            actor.usuario_id,
            true,
        )
        .await?;

        // La confirmación de compra va en la misma transacción (PI-65, PI-86, RN-20).
        // [PROVISIONAL · RF-139] textos en el código.
        let factura_codigo = cobro.factura.as_ref().map(|f| f.codigo.as_str());
        let adjunto = match &cobro.factura {
            Some(f) => Some(facturacion::interfaz::pdf_factura(&mut tx, f.id).await?),
            None => None,
        };
        let titulo = format!("Pedido {} confirmado", pedido.codigo);
        let cuerpo = texto_confirmacion(
            &cliente.nombre,
            &pedido.codigo,
            &facturacion::dominio::formatear_importe(pedido.importes.total, &pedido.moneda),
            factura_codigo,
            &orden.codigo,
            plazo_entrega,
        );
        let mut aviso = notif::interfaz::NuevoAviso::new(EVENTO_COMPRA_CONFIRMADA, &titulo)
            .con_cuerpo(&cuerpo)
            .sobre(crate::logistica::ENTIDAD_PEDIDO, pedido.id)
            .por(actor.usuario_id);
        if let Some((nombre, pdf)) = &adjunto {
            aviso = aviso.con_adjunto(nombre, "application/pdf", pdf);
        }
        let factura_codigo = cobro.factura.map(|f| f.codigo);
        notif::interfaz::avisar(
            &mut tx,
            &notif::interfaz::Destino::Usuario(actor.usuario_id),
            &aviso,
        )
        .await?;

        let departamento = interfaz::id_de_departamento(&mut tx, "VENT").await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(pedido.id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "pedido_codigo": pedido.codigo,
                    "orden_codigo": orden.codigo,
                    "cliente_id": cliente.id,
                    "origen": origen.como_texto(),
                    "almacen_id": almacen_id,
                    "vendedores": por_proveedor.iter().map(|(p, _)| p).collect::<Vec<_>>(),
                    "plazo_entrega": plazo_entrega.to_string(),
                    "total_cent": pedido.importes.total,
                    "moneda": pedido.moneda,
                    "pago": "ficticio",
                    "direccion_entrega_id": direccion_id,
                    "direccion_nueva": datos.direccion_nueva.is_some(),
                    "unidades_reservadas": por_reservar.iter().map(|(a, c, _)| json!({ "articulo_id": a, "cantidad": c })).collect::<Vec<_>>(),
                    "factura_codigo": factura_codigo,
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(CompraConfirmada {
            pedido_id: pedido.id,
            pedido_codigo: pedido.codigo,
            orden_codigo: orden.codigo,
            factura_codigo,
            total_cent: pedido.importes.total,
            moneda: pedido.moneda,
            plazo_entrega,
        })
    }

    /// Direcciones guardadas del cliente que ha iniciado sesión, la predeterminada primero
    /// (permiso `marketplace.comprar`; RF-142). Vacía si su cuenta no tiene ficha de cliente.
    pub async fn mis_direcciones(&self, actor: &Sujeto) -> Resultado<Vec<MiDireccion>> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::COMPRAR, None) {
            return Err(prohibido(permiso::COMPRAR));
        }
        let Some(cliente) =
            terceros_if::cliente_de_usuario(&mut conexion, actor.usuario_id).await?
        else {
            return Ok(Vec::new());
        };
        let preferida =
            terceros_if::direccion_de_envio_preferida(&mut conexion, cliente.id).await?;
        let mut lista: Vec<MiDireccion> =
            terceros_if::direcciones_de_cliente(&mut conexion, cliente.id)
                .await?
                .into_iter()
                .map(|d| MiDireccion {
                    id: d.id,
                    predeterminada: Some(d.id) == preferida,
                    direccion: d.direccion,
                })
                .collect();
        lista.sort_by_key(|d| !d.predeterminada);
        Ok(lista)
    }

    /// Lista las compras del cliente que ha iniciado sesión, de la más reciente a la más
    /// antigua, con el estado de su orden de envío (permiso `marketplace.comprar`; RF-144).
    pub async fn listar_mis_compras(
        &self,
        actor: &Sujeto,
        filtro: &FiltroMisCompras,
    ) -> Resultado<Pagina<Compra>> {
        let orden = pedidos::interfaz::orden_compras(filtro.orden.as_deref())?;
        validar_paginacion(filtro.pagina, filtro.tam, TAM_MAXIMO_COMPRAS)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !matriz.puede(actor, permiso::COMPRAR, None) {
            return Err(prohibido(permiso::COMPRAR));
        }
        let vacia = Pagina {
            datos: Vec::new(),
            pagina: filtro.pagina,
            tam: filtro.tam,
            total: 0,
        };
        let Some(cliente) =
            terceros_if::cliente_de_usuario(&mut conexion, actor.usuario_id).await?
        else {
            return Ok(vacia);
        };
        let (pedidos, total) = pedidos::interfaz::pedidos_de_cliente(
            &mut conexion,
            cliente.id,
            Some(Canal::Marketplace),
            filtro.tam,
            desplazamiento(filtro.pagina, filtro.tam),
            orden,
        )
        .await?;
        let ids: Vec<u64> = pedidos.iter().map(|p| p.id).collect();
        let ordenes = envios::interfaz::estados_por_pedidos(&mut conexion, &ids).await?;
        let dias = crate::devoluciones::dias_de_devolucion(&mut conexion).await?;
        let hoy = Utc::now().date_naive();
        let datos = pedidos
            .into_iter()
            .map(|p| {
                let de_tipo = |tipo| {
                    ordenes
                        .iter()
                        .find(|o| o.pedido_id == Some(p.id) && o.tipo == tipo)
                };
                let orden = de_tipo(TipoOrden::Entrega);
                let devolucion = de_tipo(TipoOrden::Devolucion);
                let devolver_hasta = orden
                    .and_then(envios::interfaz::EstadoDeOrden::entregada_en)
                    .map(|e| dominio::devolver_hasta(e.date_naive(), dias));
                let devolucion_viva =
                    devolucion.is_some_and(|d| d.estado != envios::interfaz::Estado::Cancelada);
                Compra {
                    pedido_id: p.id,
                    pedido_codigo: p.codigo,
                    momento: p.momento,
                    numero_lineas: p.numero_lineas,
                    total_cent: p.importes.total,
                    moneda: p.moneda,
                    orden_codigo: orden.map(|o| o.codigo.clone()),
                    estado_envio: orden.map(|o| o.estado.como_texto().to_string()),
                    plazo_entrega: orden.map(|o| o.plazo_entrega),
                    devolucion_codigo: devolucion.map(|d| d.codigo.clone()),
                    estado_devolucion: devolucion.map(|d| d.estado.como_texto().to_string()),
                    puede_devolver: !devolucion_viva && devolver_hasta.is_some_and(|h| hoy <= h),
                    devolver_hasta,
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
}

/// Texto del aviso de confirmación de una compra. **[PROVISIONAL · RF-139]**
fn texto_confirmacion(
    nombre: &str,
    pedido: &str,
    total: &str,
    factura: Option<&str>,
    seguimiento: &str,
    plazo: NaiveDate,
) -> String {
    let facturacion = match factura {
        Some(codigo) => format!("Te adjuntamos la factura {codigo}."),
        None => "Hemos registrado el cobro a cuenta. Emitiremos la factura al cierre del periodo."
            .into(),
    };
    format!(
        "{nombre}, gracias por tu compra en amaSón.\n\n\
         Hemos recibido tu pedido {pedido} y el pago de {total}. {facturacion}\n\n\
         Te lo entregamos como tarde el {plazo}. Puedes seguir el envío con el código {seguimiento} \
         o con el número de pedido, en «Mis compras» o en la página de seguimiento.",
        plazo = plazo.format("%d/%m/%Y"),
    )
}
