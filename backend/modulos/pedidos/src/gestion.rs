//! Pedidos comerciales desde la gestión de amaSón (RF-18, RF-27, RF-74; PI-10, PI-12, PI-102).
//!
//! - Consultan, crean, modifican y cancelan quienes tienen el permiso `pedidos.pedidos_*` sobre
//!   ventas, el departamento responsable de los pedidos (matriz de permisos).
//! - Un pedido es de un cliente de alta que compra en la distribución, con una o varias líneas de
//!   artículos de alta del catálogo (RN-22). Al pedir se copian el precio y el porcentaje del
//!   impuesto de cada artículo, para que un cambio posterior del catálogo no altere el pedido.
//!   Todas las líneas van en la misma moneda (ADR-0007; conversión pendiente, PI-113).
//! - Los pedidos que llegan por teléfono o por correo se registran igual que los del portal; solo
//!   cambia el canal (PI-10).
//! - Las líneas, la dirección y las observaciones solo se cambian mientras el pedido está en
//!   preparación. Los estados avanzan a mano según PI-12 (ver [`EstadoPedido::puede_pasar_a`]).
//! - Cancelar (RF-74) es la «baja» del pedido: se puede hasta que se recibe, también en reparto;
//!   reactivar lo devuelve a preparación. La entrega asociada se cancela por `envios::interfaz`
//!   en la misma transacción. Tras confirmarla, el aviso permite a `reparto` anular la parada,
//!   avisar al repartidor (RF-55) y gestionar la vuelta al almacén al cerrar la ruta (RN-10).
//! - La eliminación definitiva solo se hace con el pedido cancelado y si ningún albarán, envío ni
//!   factura lo cita (PI-98, P-08, RNF-08).

use chrono::{DateTime, NaiveDate, Utc};
use envios::interfaz::{self as envios_if, Estado as EstadoOrden, OrigenCambio};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;
use terceros::interfaz::{self as terceros_if, ClienteBreve, Direccion};

use crate::dominio::{self, Canal, EstadoPedido, ImportesLinea, importes_linea, sumar};
use crate::repositorio::{
    self as repo, DatosLinea, DatosPedido, FilaLinea, FilaPedido, FiltroPedidos,
};
use crate::servicio::{
    DEPARTAMENTO_PEDIDOS, Pagina, ServicioPedidos, denegar, permitido, prohibido,
    texto_de_busqueda, validar_paginacion,
};
use crate::{CODIGO, permiso};

pub(crate) const ENTIDAD: &str = "pedidos_pedido";
/// Longitud máxima de las observaciones.
const MAXIMO_OBSERVACIONES: usize = 1000;

/// Línea que se pide.
#[derive(Debug, Clone, PartialEq)]
pub struct LineaNueva {
    pub articulo_id: u64,
    pub cantidad: u32,
    /// Porcentaje de descuento (0 a 100, dos decimales como mucho). Por defecto, 0.
    pub descuento_pct: Option<f64>,
}

/// Datos para registrar un pedido.
#[derive(Debug, Clone)]
pub struct NuevoPedido<'a> {
    pub cliente_id: u64,
    pub canal: Canal,
    /// Una de las direcciones del cliente. Sin ella, la entrega se acuerda después.
    pub direccion_entrega_id: Option<u64>,
    pub observaciones: Option<&'a str>,
    pub lineas: &'a [LineaNueva],
}

/// Cambios en un pedido en preparación. Lo que va a `None` no se toca; `Some(None)` borra.
#[derive(Debug, Clone, Default)]
pub struct CambiosPedido<'a> {
    pub direccion_entrega_id: Option<Option<u64>>,
    pub observaciones: Option<Option<&'a str>>,
    /// Sustituyen a todas las líneas.
    pub lineas: Option<&'a [LineaNueva]>,
}

/// Filtros y página del listado de pedidos.
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub estado: Option<EstadoPedido>,
    pub canal: Option<Canal>,
    pub cliente_id: Option<u64>,
    /// Texto contenido en el código del pedido.
    pub buscar: Option<&'a str>,
    /// Pedidos de este día en adelante (UTC).
    pub desde: Option<NaiveDate>,
    /// Pedidos hasta este día incluido (UTC).
    pub hasta: Option<NaiveDate>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::servicio::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroListado<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            estado: None,
            canal: None,
            cliente_id: None,
            buscar: None,
            desde: None,
            hasta: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Pedido tal como se muestra en los listados.
#[derive(Debug, Clone, PartialEq)]
pub struct ResumenPedido {
    pub id: u64,
    /// `PED-2026-000123`.
    pub codigo: String,
    pub cliente_id: u64,
    pub cliente_codigo: String,
    pub cliente_nombre: String,
    pub momento: DateTime<Utc>,
    pub canal: String,
    pub estado: String,
    /// `pendiente`, `parcial` o `completo` (PI-102).
    pub servicio: String,
    pub moneda: String,
    pub numero_lineas: usize,
    pub importes: ImportesLinea,
}

/// Línea de un pedido con sus importes.
#[derive(Debug, Clone, PartialEq)]
pub struct Linea {
    pub linea: u16,
    pub articulo_id: u64,
    /// Código y nombre actuales del artículo en el catálogo.
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    pub cantidad: u32,
    /// Precio copiado al pedir, sin impuestos.
    pub precio_unitario_cent: i64,
    pub descuento_pct: f64,
    /// Porcentaje del impuesto copiado al pedir.
    pub porcentaje_impuesto: f64,
    pub importes: ImportesLinea,
}

/// Ficha completa de un pedido.
#[derive(Debug, Clone, PartialEq)]
pub struct Pedido {
    pub resumen: ResumenPedido,
    pub direccion_entrega_id: Option<u64>,
    pub direccion_entrega: Option<Direccion>,
    pub observaciones: Option<String>,
    pub lineas: Vec<Linea>,
}

fn importes_de(l: &FilaLinea) -> ImportesLinea {
    importes_linea(
        l.cantidad,
        l.precio_unitario_cent,
        l.descuento_centesimas,
        l.porcentaje_centesimas,
    )
}

/// Resúmenes de varios pedidos, con su cliente y sus totales.
pub(crate) async fn resumenes(
    conexion: &mut MySqlConnection,
    filas: Vec<FilaPedido>,
) -> Resultado<Vec<ResumenPedido>> {
    let ids: Vec<u64> = filas.iter().map(|f| f.id).collect();
    let lineas = repo::lineas_de(conexion, &ids).await?;
    let mut clientes: Vec<u64> = filas.iter().map(|f| f.cliente_id).collect();
    clientes.sort_unstable();
    clientes.dedup();
    let clientes = terceros_if::clientes(conexion, &clientes).await?;
    Ok(filas
        .into_iter()
        .map(|f| {
            let suyas: Vec<ImportesLinea> = lineas
                .iter()
                .filter(|l| l.pedido_id == f.id)
                .map(importes_de)
                .collect();
            let cliente = clientes.iter().find(|c| c.id == f.cliente_id);
            ResumenPedido {
                id: f.id,
                codigo: f.codigo,
                cliente_id: f.cliente_id,
                cliente_codigo: cliente.map(|c| c.codigo.clone()).unwrap_or_default(),
                cliente_nombre: cliente.map(|c| c.nombre.clone()).unwrap_or_default(),
                momento: f.momento,
                canal: f.canal,
                estado: f.estado,
                servicio: f.servicio,
                moneda: f.moneda,
                numero_lineas: suyas.len(),
                importes: sumar(&suyas),
            }
        })
        .collect())
}

/// Ficha completa de un pedido ya leído.
pub(crate) async fn ficha(conexion: &mut MySqlConnection, fila: FilaPedido) -> Resultado<Pedido> {
    let direccion_entrega_id = fila.direccion_entrega_id;
    let observaciones = fila.observaciones.clone();
    let lineas = repo::lineas_de(conexion, &[fila.id]).await?;
    let articulos_ids: Vec<u64> = lineas.iter().map(|l| l.articulo_id).collect();
    let articulos = ::catalogo::interfaz::articulos(conexion, &articulos_ids).await?;
    let direccion_entrega = match direccion_entrega_id {
        Some(id) => terceros_if::direccion(conexion, id).await?,
        None => None,
    };
    let mut resumen = resumenes(conexion, vec![fila]).await?;
    let resumen = resumen
        .pop()
        .ok_or_else(|| ErrorNucleo::NoEncontrado("pedido".into()))?;
    Ok(Pedido {
        resumen,
        direccion_entrega_id,
        direccion_entrega,
        observaciones,
        lineas: lineas
            .iter()
            .map(|l| {
                let articulo = articulos.iter().find(|a| a.id == l.articulo_id);
                Linea {
                    linea: l.linea,
                    articulo_id: l.articulo_id,
                    articulo_codigo: articulo.map(|a| a.codigo.clone()).unwrap_or_default(),
                    articulo_nombre: articulo.map(|a| a.nombre.clone()).unwrap_or_default(),
                    cantidad: l.cantidad,
                    precio_unitario_cent: l.precio_unitario_cent,
                    descuento_pct: l.descuento_centesimas as f64 / 100.0,
                    porcentaje_impuesto: l.porcentaje_centesimas as f64 / 100.0,
                    importes: importes_de(l),
                }
            })
            .collect(),
    })
}

/// Comprueba que el cliente existe, está de alta y compra en la distribución.
pub(crate) async fn cliente_que_compra(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
) -> Resultado<ClienteBreve> {
    let cliente = terceros_if::cliente(conexion, cliente_id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("cliente_id", "no existe ese cliente"))?;
    if cliente.estado != terceros_if::ESTADO_ALTA {
        return Err(ErrorNucleo::validacion(
            "cliente_id",
            "el cliente está dado de baja",
        ));
    }
    if !cliente.es_comercial {
        return Err(ErrorNucleo::validacion(
            "cliente_id",
            "el cliente no compra en la distribución (solo contrata envíos)",
        ));
    }
    Ok(cliente)
}

/// Comprueba que la dirección de entrega es una de las del cliente.
pub(crate) async fn comprobar_direccion(
    conexion: &mut MySqlConnection,
    cliente_id: u64,
    direccion_id: Option<u64>,
) -> Resultado<()> {
    if let Some(d) = direccion_id
        && !terceros_if::direccion_es_del_cliente(conexion, cliente_id, d).await?
    {
        return Err(ErrorNucleo::validacion(
            "direccion_entrega_id",
            "no es una de las direcciones del cliente",
        ));
    }
    Ok(())
}

/// Comprueba las líneas pedidas y copia el precio y el impuesto actuales de cada artículo.
/// Devuelve las líneas listas para guardar y su moneda común.
pub(crate) async fn preparar_lineas(
    conexion: &mut MySqlConnection,
    lineas: &[LineaNueva],
) -> Resultado<(Vec<DatosLinea>, String)> {
    if lineas.is_empty() || lineas.len() > dominio::MAXIMO_LINEAS {
        return Err(ErrorNucleo::validacion(
            "lineas",
            format!(
                "un pedido lleva entre 1 y {} líneas",
                dominio::MAXIMO_LINEAS
            ),
        ));
    }
    let mut ids: Vec<u64> = lineas.iter().map(|l| l.articulo_id).collect();
    ids.sort_unstable();
    if ids.windows(2).any(|w| w[0] == w[1]) {
        return Err(ErrorNucleo::validacion(
            "lineas",
            "un artículo solo puede aparecer en una línea; suma las cantidades",
        ));
    }
    let articulos = ::catalogo::interfaz::articulos(conexion, &ids).await?;
    let mut moneda: Option<String> = None;
    let mut preparadas = Vec::with_capacity(lineas.len());
    for (i, l) in lineas.iter().enumerate() {
        let n = i + 1;
        let articulo = articulos
            .iter()
            .find(|a| a.id == l.articulo_id)
            .ok_or_else(|| {
                ErrorNucleo::validacion("lineas", format!("línea {n}: no existe ese artículo"))
            })?;
        if articulo.estado != ::catalogo::interfaz::ESTADO_ALTA {
            return Err(ErrorNucleo::validacion(
                "lineas",
                format!(
                    "línea {n}: el artículo {} está dado de baja",
                    articulo.codigo
                ),
            ));
        }
        match &moneda {
            None => moneda = Some(articulo.moneda.clone()),
            Some(m) if *m != articulo.moneda => {
                return Err(ErrorNucleo::validacion(
                    "lineas",
                    format!(
                        "línea {n}: el artículo {} tiene precio en {} y el pedido va en {m}",
                        articulo.codigo, articulo.moneda
                    ),
                ));
            }
            Some(_) => {}
        }
        let cantidad = dominio::cantidad(l.cantidad).map_err(|_| {
            ErrorNucleo::validacion(
                "lineas",
                format!(
                    "línea {n}: la cantidad debe estar entre 1 y {}",
                    dominio::MAXIMO_CANTIDAD
                ),
            )
        })?;
        let descuento = dominio::descuento(l.descuento_pct.unwrap_or(0.0)).map_err(|_| {
            ErrorNucleo::validacion(
                "lineas",
                format!("línea {n}: el descuento debe estar entre 0 y 100, con dos decimales"),
            )
        })?;
        preparadas.push(DatosLinea {
            articulo_id: articulo.id,
            cantidad,
            precio_unitario_cent: articulo.precio_venta_cent,
            descuento_centesimas: descuento,
            tipo_impuesto_id: articulo.tipo_impuesto_id,
            porcentaje_centesimas: articulo.porcentaje_impuesto_centesimas,
        });
    }
    Ok((preparadas, moneda.unwrap_or_default()))
}

pub(crate) fn lineas_para_auditoria(lineas: &[DatosLinea]) -> Value {
    json!(
        lineas
            .iter()
            .map(|l| json!({
                "articulo_id": l.articulo_id,
                "cantidad": l.cantidad,
                "precio_unitario_cent": l.precio_unitario_cent,
                "descuento_pct": f64::from(l.descuento_centesimas) / 100.0,
                "porcentaje_impuesto": l.porcentaje_centesimas as f64 / 100.0,
            }))
            .collect::<Vec<_>>()
    )
}

fn filas_para_auditoria(lineas: &[FilaLinea]) -> Value {
    json!(
        lineas
            .iter()
            .map(|l| json!({
                "articulo_id": l.articulo_id,
                "cantidad": l.cantidad,
                "precio_unitario_cent": l.precio_unitario_cent,
                "descuento_pct": l.descuento_centesimas as f64 / 100.0,
                "porcentaje_impuesto": l.porcentaje_centesimas as f64 / 100.0,
            }))
            .collect::<Vec<_>>()
    )
}

impl ServicioPedidos {
    /// Lista pedidos con filtros combinables (permiso `pedidos.pedidos_ver`; RF-18, RF-27).
    pub async fn listar_pedidos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<ResumenPedido>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_PEDIDOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = texto_de_busqueda(filtro.buscar)?;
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
        if !permitido(&matriz, actor, permiso::PEDIDOS_VER, DEPARTAMENTO_PEDIDOS) {
            return Err(prohibido(permiso::PEDIDOS_VER));
        }
        let clientes = filtro.cliente_id.map(|c| [c]);
        let (filas, total) = repo::listar_pedidos(
            &mut conexion,
            &FiltroPedidos {
                orden,
                estado: filtro.estado.map(EstadoPedido::como_texto),
                canal: filtro.canal.map(Canal::como_texto),
                clientes: clientes.as_ref().map(|c| c.as_slice()),
                codigo: buscar,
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

    /// Devuelve un pedido con sus líneas y totales (permiso `pedidos.pedidos_ver`).
    pub async fn consultar_pedido(&self, actor: &Sujeto, pedido_id: u64) -> Resultado<Pedido> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::PEDIDOS_VER, DEPARTAMENTO_PEDIDOS) {
            return Err(prohibido(permiso::PEDIDOS_VER));
        }
        let fila = repo::pedido_por_id(&mut conexion, pedido_id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("pedido".into()))?;
        ficha(&mut conexion, fila).await
    }

    /// Registra un pedido comercial (permiso `pedidos.pedidos_crear`; RF-18, PI-10).
    ///
    /// Devuelve su identificador y su código (`PED-2026-000123`).
    pub async fn crear_pedido(
        &self,
        actor: &Sujeto,
        datos: &NuevoPedido<'_>,
    ) -> Resultado<(u64, String)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::PEDIDOS_CREAR, DEPARTAMENTO_PEDIDOS) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "cambio": "alta" }),
                permiso::PEDIDOS_CREAR,
            )
            .await);
        }
        if datos.canal == Canal::Marketplace {
            return Err(ErrorNucleo::validacion(
                "canal",
                "el canal marketplace solo lo pone el Marketplace al confirmar una compra",
            ));
        }
        let observaciones = crate::servicio::texto_largo(
            "observaciones",
            datos.observaciones,
            MAXIMO_OBSERVACIONES,
        )?;
        let cliente = cliente_que_compra(&mut tx, datos.cliente_id).await?;
        comprobar_direccion(&mut tx, cliente.id, datos.direccion_entrega_id).await?;
        let (lineas, moneda) = preparar_lineas(&mut tx, datos.lineas).await?;
        let (id, codigo, momento) = repo::crear_pedido(
            &mut tx,
            &DatosPedido {
                cliente_id: cliente.id,
                canal: datos.canal.como_texto(),
                direccion_entrega_id: datos.direccion_entrega_id,
                moneda: &moneda,
                observaciones: observaciones.as_deref(),
            },
            actor.usuario_id,
        )
        .await?;
        repo::crear_lineas(&mut tx, id, &lineas, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PEDIDOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "codigo": codigo,
                    "cliente_id": cliente.id,
                    "momento": momento.to_rfc3339(),
                    "canal": datos.canal.como_texto(),
                    "direccion_entrega_id": datos.direccion_entrega_id,
                    "moneda": moneda,
                    "observaciones": observaciones,
                    "lineas": lineas_para_auditoria(&lineas),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok((id, codigo))
    }

    /// Cambia las líneas, la dirección de entrega o las observaciones de un pedido en
    /// preparación (permiso `pedidos.pedidos_modificar`).
    ///
    /// Si se envían líneas, sustituyen a todas y se vuelven a copiar los precios actuales.
    pub async fn modificar_pedido(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        cambios: &CambiosPedido<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PEDIDOS_MODIFICAR,
            DEPARTAMENTO_PEDIDOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD,
                Some(pedido_id),
                json!({ "cambio": "modificar" }),
                permiso::PEDIDOS_MODIFICAR,
            )
            .await);
        }
        if cambios.direccion_entrega_id.is_none()
            && cambios.observaciones.is_none()
            && cambios.lineas.is_none()
        {
            return Err(ErrorNucleo::validacion(
                "lineas",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::pedido_por_id(&mut tx, pedido_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("pedido".into()))?;
        if !EstadoPedido::desde_texto(&actual.estado).is_some_and(EstadoPedido::editable) {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede modificar un pedido en preparación".into(),
            ));
        }
        let observaciones = match cambios.observaciones {
            Some(o) => crate::servicio::texto_largo("observaciones", o, MAXIMO_OBSERVACIONES)?,
            None => actual.observaciones.clone(),
        };
        let direccion = cambios
            .direccion_entrega_id
            .unwrap_or(actual.direccion_entrega_id);
        if direccion != actual.direccion_entrega_id {
            comprobar_direccion(&mut tx, actual.cliente_id, direccion).await?;
        }
        let lineas_antes = repo::lineas_de(&mut tx, &[pedido_id]).await?;
        let mut moneda = actual.moneda.clone();
        let mut lineas_despues = None;
        if let Some(nuevas) = cambios.lineas {
            let (preparadas, m) = preparar_lineas(&mut tx, nuevas).await?;
            repo::borrar_lineas(&mut tx, pedido_id).await?;
            repo::crear_lineas(&mut tx, pedido_id, &preparadas, actor.usuario_id).await?;
            moneda = m;
            lineas_despues = Some(preparadas);
        }
        repo::modificar_pedido(
            &mut tx,
            pedido_id,
            direccion,
            observaciones.as_deref(),
            &moneda,
            actor.usuario_id,
        )
        .await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PEDIDOS).await?;
        let mut antes = json!({
            "direccion_entrega_id": actual.direccion_entrega_id,
            "observaciones": actual.observaciones,
            "moneda": actual.moneda,
        });
        let mut despues = json!({
            "direccion_entrega_id": direccion,
            "observaciones": observaciones,
            "moneda": moneda,
        });
        if let Some(l) = &lineas_despues {
            antes["lineas"] = filas_para_auditoria(&lineas_antes);
            despues["lineas"] = lineas_para_auditoria(l);
        }
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Modificacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(pedido_id)
                .con_departamento(departamento)
                .con_antes(antes)
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Pasa un pedido a otro estado (permiso `pedidos.pedidos_modificar`; PI-12).
    ///
    /// Para cancelar se usa [`Self::cancelar_pedido`].
    pub async fn cambiar_estado_pedido(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        destino: EstadoPedido,
    ) -> Resultado<()> {
        if destino == EstadoPedido::Cancelado {
            return Err(ErrorNucleo::validacion(
                "estado",
                "para cancelar un pedido usa la cancelación",
            ));
        }
        self.mover(
            actor,
            pedido_id,
            destino,
            permiso::PEDIDOS_MODIFICAR,
            Accion::Modificacion,
            None,
        )
        .await
    }

    /// Cancela un pedido, incluso durante el reparto (permiso `pedidos.pedidos_dar_baja`; RF-74).
    ///
    /// La matriz no tiene un permiso «cancelar»: la cancelación es la baja del pedido (aceptado
    /// por el Product Owner el 14 dic 2026). El motivo queda en la auditoría.
    pub async fn cancelar_pedido(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        self.mover(
            actor,
            pedido_id,
            EstadoPedido::Cancelado,
            permiso::PEDIDOS_DAR_BAJA,
            Accion::Baja,
            motivo,
        )
        .await
    }

    /// Reactiva un pedido cancelado: vuelve a preparación (permiso `pedidos.pedidos_dar_baja`;
    /// PI-98).
    pub async fn reactivar_pedido(&self, actor: &Sujeto, pedido_id: u64) -> Resultado<()> {
        self.mover(
            actor,
            pedido_id,
            EstadoPedido::EnPreparacion,
            permiso::PEDIDOS_DAR_BAJA,
            Accion::Alta,
            None,
        )
        .await
    }

    async fn mover(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        destino: EstadoPedido,
        permiso: &'static str,
        accion: Accion,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso, DEPARTAMENTO_PEDIDOS) {
            return Err(denegar(
                tx,
                actor,
                accion,
                ENTIDAD,
                Some(pedido_id),
                json!({ "cambio": "estado", "estado": destino.como_texto() }),
                permiso,
            )
            .await);
        }
        let motivo = crate::servicio::texto_largo("motivo", motivo, 255)?;
        let actual = repo::pedido_por_id(&mut tx, pedido_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("pedido".into()))?;
        let origen = EstadoPedido::desde_texto(&actual.estado)
            .ok_or_else(|| ErrorNucleo::Interno(format!("estado «{}»", actual.estado)))?;
        let valido = match (permiso == crate::permiso::PEDIDOS_DAR_BAJA, destino) {
            (true, EstadoPedido::Cancelado) => origen.cancelable(),
            (true, _) => origen == EstadoPedido::Cancelado,
            (false, _) => origen.puede_pasar_a(destino),
        };
        if !valido {
            return Err(ErrorNucleo::Conflicto(match (origen, destino) {
                (EstadoPedido::Cancelado, EstadoPedido::Cancelado) => {
                    "el pedido ya está cancelado".into()
                }
                (_, EstadoPedido::Cancelado) => "un pedido recibido no se puede cancelar".into(),
                _ if permiso == crate::permiso::PEDIDOS_DAR_BAJA => {
                    "solo se reactiva un pedido cancelado".into()
                }
                _ => format!(
                    "un pedido «{}» no puede pasar a «{}»",
                    origen.como_texto(),
                    destino.como_texto()
                ),
            }));
        }
        repo::cambiar_estado(
            &mut tx,
            pedido_id,
            destino.como_texto(),
            Some(actor.usuario_id),
        )
        .await?;
        let orden_cancelada = if destino == EstadoPedido::Cancelado
            && self.envios_activo
            && let Some(orden) = envios_if::estado_por_pedido(&mut tx, pedido_id).await?
            && !matches!(
                orden.estado,
                EstadoOrden::Cancelada | EstadoOrden::Entregada
            ) {
            envios_if::avanzar(
                &mut tx,
                orden.orden_id,
                EstadoOrden::Cancelada,
                OrigenCambio::Panel,
                Some(actor.usuario_id),
                motivo.as_deref(),
            )
            .await?;
            Some(orden.orden_id)
        } else {
            None
        };
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PEDIDOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, accion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(pedido_id)
                .con_departamento(departamento)
                .con_antes(json!({ "estado": actual.estado }))
                .con_despues(json!({ "estado": destino.como_texto(), "motivo": motivo })),
        )
        .await?;
        tx.commit().await?;
        if let Some(orden_id) = orden_cancelada {
            envios_if::anunciar_cancelacion(&self.bus, orden_id);
        }
        Ok(())
    }

    /// Elimina definitivamente un pedido cancelado (permiso `pedidos.pedidos_eliminar`; PI-98,
    /// P-08).
    ///
    /// Si algún albarán, envío o factura lo cita, no se elimina (RNF-08).
    pub async fn eliminar_pedido(&self, actor: &Sujeto, pedido_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PEDIDOS_ELIMINAR,
            DEPARTAMENTO_PEDIDOS,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Eliminacion,
                ENTIDAD,
                Some(pedido_id),
                json!({ "cambio": "eliminar" }),
                permiso::PEDIDOS_ELIMINAR,
            )
            .await);
        }
        let actual = repo::pedido_por_id(&mut tx, pedido_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("pedido".into()))?;
        if actual.estado != EstadoPedido::Cancelado.como_texto() {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede eliminar un pedido cancelado".into(),
            ));
        }
        let lineas = repo::lineas_de(&mut tx, &[pedido_id]).await?;
        if !repo::eliminar_pedido(&mut tx, pedido_id).await? {
            return Err(ErrorNucleo::Conflicto(
                "el pedido aparece en albaranes, envíos o facturas: no se puede eliminar".into(),
            ));
        }
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_PEDIDOS).await?;
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(pedido_id)
                .con_departamento(departamento)
                .con_antes(json!({
                    "codigo": actual.codigo,
                    "cliente_id": actual.cliente_id,
                    "momento": actual.momento.to_rfc3339(),
                    "canal": actual.canal,
                    "moneda": actual.moneda,
                    "observaciones": actual.observaciones,
                    "lineas": filas_para_auditoria(&lineas),
                })),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}
