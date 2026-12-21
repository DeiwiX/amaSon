//! Pedidos de compra a mano (RF-113, RF-114, RN-22; PI-16, PI-97, PI-98, PI-99).
//!
//! - Consultan, crean, modifican, cancelan y eliminan quienes tienen el permiso
//!   `compras.pedidos_*` sobre Compras, el departamento responsable (matriz de permisos).
//! - Un pedido de compra es de **un proveedor** de alta y de **un almacén destino** de alta: el
//!   proveedor manda la mercancía al centro logístico (PI-99). Puede ir ligado a un pedido de
//!   venta (dropshipping, PI-99) o no (compra de existencias propias, PI-16).
//! - Cada línea es un artículo de alta que gestiona existencias y que ese proveedor sirve en el
//!   catálogo. Al pedir se copian su precio de compra y el porcentaje de su impuesto, para que un
//!   cambio posterior del catálogo no altere el pedido (RN-22); el precio se puede cambiar por el
//!   acordado con el proveedor mientras el pedido es un borrador.
//! - **[PROVISIONAL · PI-120]:** los artículos cuya mercancía guarda el vendedor no se compran.
//! - **[PROVISIONAL · PI-113]:** solo en euros.
//! - Los estados avanzan a mano: enviar y confirmar ([`EstadoCompra::puede_pasar_a`]). Mandar el
//!   pedido por correo al proveedor queda pendiente **[PROPUESTA · D-04]**.
//! - Cancelar es la baja del pedido (PI-98) y solo se puede mientras no haya llegado nada;
//!   reactivar lo devuelve a borrador.
//! - La eliminación definitiva solo se hace con un borrador o un pedido cancelado que ninguna
//!   factura de proveedor cite (PI-98, P-08, RNF-08).

use chrono::NaiveDate;
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::orden::Orden;
use nucleo::importe::Importe;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sqlx::MySqlConnection;

use crate::dominio::{self, EstadoCompra, Importes, importes_linea, sumar};
use crate::repositorio::{self as repo, DatosLinea, DatosPedido, FilaLinea, FilaPedido};
use crate::servicio::{
    DEPARTAMENTO_COMPRAS, Pagina, ServicioCompras, denegar, permitido, prohibido,
    texto_de_busqueda, validar_paginacion,
};
use crate::{CODIGO, permiso};

pub(crate) const ENTIDAD: &str = "compras_pedido";

/// Artículos como mucho que se buscan para filtrar el listado por artículo (RF-114).
const MAXIMO_ARTICULOS_FILTRO: u32 = 500;

/// Línea que se pide al proveedor.
#[derive(Debug, Clone, PartialEq)]
pub struct LineaNueva {
    pub articulo_id: u64,
    pub cantidad: u32,
    /// Precio unitario acordado, sin impuestos. Sin él se copia el precio de compra del catálogo.
    pub precio_unitario: Option<Importe>,
}

/// Datos para registrar un pedido de compra.
#[derive(Debug, Clone)]
pub struct NuevoPedidoCompra<'a> {
    pub proveedor_id: u64,
    pub almacen_destino_id: u64,
    /// Pedido de venta que lo origina (PI-99). Sin él, es una compra de existencias (PI-16).
    pub pedido_venta_id: Option<u64>,
    pub lineas: &'a [LineaNueva],
}

/// Cambios en un pedido de compra en borrador. Lo que va a `None` no se toca; `Some(None)`
/// quita el pedido de venta.
#[derive(Debug, Clone, Default)]
pub struct CambiosPedidoCompra<'a> {
    /// Si cambia el proveedor y no se envían líneas, las actuales se vuelven a preparar con las
    /// condiciones del nuevo proveedor.
    pub proveedor_id: Option<u64>,
    pub almacen_destino_id: Option<u64>,
    pub pedido_venta_id: Option<Option<u64>>,
    /// Sustituyen a todas las líneas.
    pub lineas: Option<&'a [LineaNueva]>,
}

/// Filtros combinables y página del listado de pedidos de compra (RF-114).
#[derive(Debug, Clone)]
pub struct FiltroListado<'a> {
    pub orden: Option<&'a str>,
    pub estado: Option<EstadoCompra>,
    pub proveedor_id: Option<u64>,
    pub almacen_destino_id: Option<u64>,
    pub pedido_venta_id: Option<u64>,
    /// Texto contenido en el nombre, el código, el EAN o el fabricante de algún artículo pedido.
    pub articulo: Option<&'a str>,
    /// Texto contenido en el código del pedido.
    pub buscar: Option<&'a str>,
    /// Pedidos de este día en adelante.
    pub desde: Option<NaiveDate>,
    /// Pedidos hasta este día incluido.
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
            proveedor_id: None,
            almacen_destino_id: None,
            pedido_venta_id: None,
            articulo: None,
            buscar: None,
            desde: None,
            hasta: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Pedido de compra tal como se muestra en los listados.
#[derive(Debug, Clone, PartialEq)]
pub struct ResumenPedidoCompra {
    pub id: u64,
    /// `COM-2026-000123`.
    pub codigo: String,
    pub proveedor_id: u64,
    /// `PRV-000045`.
    pub proveedor_codigo: String,
    pub proveedor_nombre: String,
    pub almacen_destino_id: u64,
    pub almacen_codigo: String,
    pub almacen_nombre: String,
    pub pedido_venta_id: Option<u64>,
    /// `PED-2026-000123`.
    pub pedido_venta_codigo: Option<String>,
    pub fecha: NaiveDate,
    pub estado: String,
    pub moneda: String,
    pub numero_lineas: usize,
    /// Unidades pedidas y recibidas, sumando todas las líneas.
    pub unidades: u64,
    pub unidades_recibidas: u64,
    pub importes: Importes,
}

/// Línea de un pedido de compra con sus importes.
#[derive(Debug, Clone, PartialEq)]
pub struct LineaCompra {
    pub linea: u16,
    pub articulo_id: u64,
    /// Código y nombre actuales del artículo en el catálogo.
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    pub cantidad: u32,
    pub cantidad_recibida: u32,
    /// Precio de compra copiado al pedir (o el acordado), sin impuestos.
    pub precio_unitario_cent: i64,
    /// Porcentaje del impuesto copiado al pedir.
    pub porcentaje_impuesto: f64,
    pub importes: Importes,
}

/// Mercancía recibida de una línea: una entrada en el almacén (HU-49, segunda parte). El
/// historial de recepciones son estas entradas, que el almacén solo añade y nunca cambia
/// (RNF-08).
#[derive(Debug, Clone, PartialEq)]
pub struct EntradaRecibida {
    /// Movimiento de almacén que la registra.
    pub movimiento_id: u64,
    /// Número de la línea del pedido de compra.
    pub linea: u16,
    pub articulo_id: u64,
    pub cantidad: u32,
    pub ubicacion_id: Option<u64>,
    pub momento: chrono::DateTime<chrono::Utc>,
    pub usuario_id: Option<u64>,
    /// Lleva el número del albarán del proveedor.
    pub observaciones: Option<String>,
}

/// Ficha completa de un pedido de compra.
#[derive(Debug, Clone, PartialEq)]
pub struct PedidoCompra {
    pub resumen: ResumenPedidoCompra,
    pub lineas: Vec<LineaCompra>,
    /// Lo recibido, de lo más antiguo a lo más reciente.
    pub recepciones: Vec<EntradaRecibida>,
}

fn importes_de(l: &FilaLinea) -> Importes {
    importes_linea(l.cantidad, l.precio_unitario_cent, l.porcentaje_centesimas)
}

fn distintos(mut ids: Vec<u64>) -> Vec<u64> {
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// Resúmenes de varios pedidos de compra, con su proveedor, su almacén y sus totales.
async fn resumenes(
    conexion: &mut MySqlConnection,
    filas: Vec<FilaPedido>,
) -> Resultado<Vec<ResumenPedidoCompra>> {
    let ids: Vec<u64> = filas.iter().map(|f| f.id).collect();
    let lineas = repo::lineas_de(conexion, &ids).await?;
    let proveedores = terceros::interfaz::proveedores(
        conexion,
        &distintos(filas.iter().map(|f| f.proveedor_id).collect()),
    )
    .await?;
    let mut almacenes = Vec::new();
    for id in distintos(filas.iter().map(|f| f.almacen_destino_id).collect()) {
        if let Some(a) = almacen::interfaz::almacen(conexion, id).await? {
            almacenes.push(a);
        }
    }
    let ventas = pedidos::interfaz::codigos_de_pedidos(
        conexion,
        &distintos(filas.iter().filter_map(|f| f.pedido_venta_id).collect()),
    )
    .await?;
    Ok(filas
        .into_iter()
        .map(|f| {
            let suyas: Vec<&FilaLinea> = lineas.iter().filter(|l| l.pedido_id == f.id).collect();
            let importes: Vec<Importes> = suyas.iter().map(|l| importes_de(l)).collect();
            let proveedor = proveedores.iter().find(|p| p.id == f.proveedor_id);
            let almacen = almacenes.iter().find(|a| a.id == f.almacen_destino_id);
            let venta = f
                .pedido_venta_id
                .and_then(|v| ventas.iter().find(|(id, _)| *id == v))
                .map(|(_, c)| c.clone());
            ResumenPedidoCompra {
                id: f.id,
                codigo: f.codigo,
                proveedor_id: f.proveedor_id,
                proveedor_codigo: proveedor.map(|p| p.codigo.clone()).unwrap_or_default(),
                proveedor_nombre: proveedor
                    .map(|p| p.razon_social.clone())
                    .unwrap_or_default(),
                almacen_destino_id: f.almacen_destino_id,
                almacen_codigo: almacen.map(|a| a.codigo.clone()).unwrap_or_default(),
                almacen_nombre: almacen.map(|a| a.nombre.clone()).unwrap_or_default(),
                pedido_venta_id: f.pedido_venta_id,
                pedido_venta_codigo: venta,
                fecha: f.fecha,
                estado: f.estado,
                moneda: f.moneda,
                numero_lineas: suyas.len(),
                unidades: suyas.iter().map(|l| u64::from(l.cantidad)).sum(),
                unidades_recibidas: suyas.iter().map(|l| u64::from(l.cantidad_recibida)).sum(),
                importes: sumar(&importes),
            }
        })
        .collect())
}

/// Ficha completa de un pedido de compra ya leído.
async fn ficha(conexion: &mut MySqlConnection, fila: FilaPedido) -> Resultado<PedidoCompra> {
    let lineas = repo::lineas_de(conexion, &[fila.id]).await?;
    let articulos = ::catalogo::interfaz::articulos(
        conexion,
        &distintos(lineas.iter().map(|l| l.articulo_id).collect()),
    )
    .await?;
    let resumen = resumenes(conexion, vec![fila])
        .await?
        .pop()
        .ok_or_else(|| ErrorNucleo::NoEncontrado("pedido de compra".into()))?;
    let ids: Vec<u64> = lineas.iter().map(|l| l.id).collect();
    let recepciones = almacen::interfaz::entradas_de_compra(conexion, &ids)
        .await?
        .into_iter()
        .filter_map(|e| {
            let linea = lineas.iter().find(|l| l.id == e.linea_compra_id)?;
            Some(EntradaRecibida {
                movimiento_id: e.movimiento_id,
                linea: linea.linea,
                articulo_id: e.articulo_id,
                cantidad: e.cantidad,
                ubicacion_id: e.ubicacion_id,
                momento: e.momento,
                usuario_id: e.usuario_id,
                observaciones: e.observaciones,
            })
        })
        .collect();
    Ok(PedidoCompra {
        resumen,
        recepciones,
        lineas: lineas
            .iter()
            .map(|l| {
                let articulo = articulos.iter().find(|a| a.id == l.articulo_id);
                LineaCompra {
                    linea: l.linea,
                    articulo_id: l.articulo_id,
                    articulo_codigo: articulo.map(|a| a.codigo.clone()).unwrap_or_default(),
                    articulo_nombre: articulo.map(|a| a.nombre.clone()).unwrap_or_default(),
                    cantidad: l.cantidad,
                    cantidad_recibida: l.cantidad_recibida,
                    precio_unitario_cent: l.precio_unitario_cent,
                    porcentaje_impuesto: l.porcentaje_centesimas as f64 / 100.0,
                    importes: importes_de(l),
                }
            })
            .collect(),
    })
}

/// Comprueba que el proveedor existe y está de alta (RF-112).
async fn comprobar_proveedor(conexion: &mut MySqlConnection, proveedor_id: u64) -> Resultado<()> {
    let proveedor = terceros::interfaz::proveedor(conexion, proveedor_id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("proveedor_id", "no existe ese proveedor"))?;
    if proveedor.estado != terceros::interfaz::ESTADO_ALTA {
        return Err(ErrorNucleo::validacion(
            "proveedor_id",
            format!("el proveedor {} está dado de baja", proveedor.codigo),
        ));
    }
    Ok(())
}

/// Comprueba que el almacén destino existe y está de alta.
async fn comprobar_almacen(conexion: &mut MySqlConnection, almacen_id: u64) -> Resultado<()> {
    let almacen = almacen::interfaz::almacen(conexion, almacen_id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("almacen_destino_id", "no existe ese almacén"))?;
    if almacen.estado != "alta" {
        return Err(ErrorNucleo::validacion(
            "almacen_destino_id",
            format!("el almacén {} está dado de baja", almacen.codigo),
        ));
    }
    Ok(())
}

/// Comprueba que el pedido de venta existe y no está cancelado (PI-99).
async fn comprobar_pedido_venta(
    conexion: &mut MySqlConnection,
    pedido_venta_id: Option<u64>,
) -> Resultado<()> {
    let Some(id) = pedido_venta_id else {
        return Ok(());
    };
    let venta = pedidos::interfaz::pedido(conexion, id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("pedido_venta_id", "no existe ese pedido"))?;
    if venta.estado == "cancelado" {
        return Err(ErrorNucleo::validacion(
            "pedido_venta_id",
            format!("el pedido {} está cancelado", venta.codigo),
        ));
    }
    Ok(())
}

/// Comprueba las líneas pedidas al proveedor y copia el precio de compra (salvo que se acuerde
/// otro) y el impuesto actuales de cada artículo.
async fn preparar_lineas(
    conexion: &mut MySqlConnection,
    proveedor_id: u64,
    lineas: &[LineaNueva],
) -> Resultado<Vec<DatosLinea>> {
    if lineas.is_empty() || lineas.len() > dominio::MAXIMO_LINEAS {
        return Err(ErrorNucleo::validacion(
            "lineas",
            format!(
                "un pedido de compra lleva entre 1 y {} líneas",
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
    let mut preparadas = Vec::with_capacity(lineas.len());
    for (i, l) in lineas.iter().enumerate() {
        let n = i + 1;
        let error =
            |texto: String| ErrorNucleo::validacion("lineas", format!("línea {n}: {texto}"));
        let articulo = articulos
            .iter()
            .find(|a| a.id == l.articulo_id)
            .ok_or_else(|| error("no existe ese artículo".into()))?;
        if articulo.estado != ::catalogo::interfaz::ESTADO_ALTA {
            return Err(error(format!(
                "el artículo {} está dado de baja",
                articulo.codigo
            )));
        }
        dominio::se_puede_comprar(articulo.gestiona_stock, &articulo.origen_stock)
            .map_err(|motivo| error(format!("el artículo {} {motivo}", articulo.codigo)))?;
        let condiciones =
            ::catalogo::interfaz::condiciones_de_compra(conexion, articulo.id, proveedor_id)
                .await?
                .ok_or_else(|| {
                    error(format!(
                        "el proveedor no sirve el artículo {}; añádelo antes entre los \
                         proveedores del artículo en el catálogo",
                        articulo.codigo
                    ))
                })?;
        let cantidad = dominio::cantidad(l.cantidad).map_err(|_| {
            error(format!(
                "la cantidad debe estar entre 1 y {}",
                dominio::MAXIMO_CANTIDAD
            ))
        })?;
        let (precio, moneda) = match &l.precio_unitario {
            Some(p) => (p.centimos, p.moneda.codigo().to_string()),
            None => (condiciones.precio_compra_cent, condiciones.moneda.clone()),
        };
        // [PROVISIONAL · PI-113] Solo euros: la moneda se guarda, pero no se convierte.
        if moneda != dominio::MONEDA {
            return Err(error(format!(
                "el precio está en {moneda} y las compras solo se hacen en {} por ahora (PI-113)",
                dominio::MONEDA
            )));
        }
        let precio = dominio::precio(precio).map_err(|_| {
            error(format!(
                "el precio debe estar entre 0 y {} céntimos",
                dominio::MAXIMO_PRECIO_CENT
            ))
        })?;
        preparadas.push(DatosLinea {
            articulo_id: articulo.id,
            cantidad,
            precio_unitario_cent: precio,
            porcentaje_centesimas: articulo.porcentaje_impuesto_centesimas,
        });
    }
    Ok(preparadas)
}

fn lineas_para_auditoria(lineas: &[DatosLinea]) -> Value {
    json!(
        lineas
            .iter()
            .map(|l| json!({
                "articulo_id": l.articulo_id,
                "cantidad": l.cantidad,
                "precio_unitario_cent": l.precio_unitario_cent,
                "porcentaje_impuesto": l.porcentaje_centesimas as f64 / 100.0,
            }))
            .collect::<Vec<_>>()
    )
}

fn filas_a_datos(lineas: &[FilaLinea]) -> Vec<DatosLinea> {
    lineas
        .iter()
        .map(|l| DatosLinea {
            articulo_id: l.articulo_id,
            cantidad: l.cantidad,
            precio_unitario_cent: l.precio_unitario_cent,
            porcentaje_centesimas: l.porcentaje_centesimas,
        })
        .collect()
}

fn cabecera_para_auditoria(datos: &DatosPedido<'_>) -> Value {
    json!({
        "proveedor_id": datos.proveedor_id,
        "almacen_destino_id": datos.almacen_destino_id,
        "pedido_venta_id": datos.pedido_venta_id,
        "moneda": datos.moneda,
    })
}

pub(crate) fn no_encontrado() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("pedido de compra".into())
}

impl ServicioCompras {
    /// Lista pedidos de compra con filtros combinables (permiso `compras.pedidos_ver`; RF-113,
    /// RF-114).
    pub async fn listar_pedidos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListado<'_>,
    ) -> Resultado<Pagina<ResumenPedidoCompra>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_PEDIDOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = texto_de_busqueda(filtro.buscar)?;
        let articulo = texto_de_busqueda(filtro.articulo)
            .map_err(|_| ErrorNucleo::validacion("articulo", "admite hasta 100 caracteres"))?;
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
        if !permitido(&matriz, actor, permiso::PEDIDOS_VER, DEPARTAMENTO_COMPRAS) {
            return Err(prohibido(permiso::PEDIDOS_VER));
        }
        let articulos = match articulo {
            Some(texto) => Some(
                ::catalogo::interfaz::buscar_articulos(
                    &mut conexion,
                    texto,
                    MAXIMO_ARTICULOS_FILTRO,
                )
                .await?,
            ),
            None => None,
        };
        let (filas, total) = repo::listar_pedidos(
            &mut conexion,
            &repo::FiltroPedidos {
                orden,
                estado: filtro.estado.map(EstadoCompra::como_texto),
                proveedor_id: filtro.proveedor_id,
                almacen_destino_id: filtro.almacen_destino_id,
                pedido_venta_id: filtro.pedido_venta_id,
                articulos: articulos.as_deref(),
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

    /// Devuelve un pedido de compra con sus líneas y totales (permiso `compras.pedidos_ver`).
    pub async fn consultar_pedido(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
    ) -> Resultado<PedidoCompra> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::PEDIDOS_VER, DEPARTAMENTO_COMPRAS) {
            return Err(prohibido(permiso::PEDIDOS_VER));
        }
        let fila = repo::pedido_por_id(&mut conexion, pedido_id, false)
            .await?
            .ok_or_else(no_encontrado)?;
        ficha(&mut conexion, fila).await
    }

    /// Registra un pedido de compra en borrador (permiso `compras.pedidos_crear`; RF-113, PI-16,
    /// PI-99).
    ///
    /// Devuelve su identificador y su código (`COM-2026-000123`, PI-97).
    pub async fn crear_pedido(
        &self,
        actor: &Sujeto,
        datos: &NuevoPedidoCompra<'_>,
    ) -> Resultado<(u64, String)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::PEDIDOS_CREAR, DEPARTAMENTO_COMPRAS) {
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
        comprobar_proveedor(&mut tx, datos.proveedor_id).await?;
        comprobar_almacen(&mut tx, datos.almacen_destino_id).await?;
        comprobar_pedido_venta(&mut tx, datos.pedido_venta_id).await?;
        let lineas = preparar_lineas(&mut tx, datos.proveedor_id, datos.lineas).await?;
        let cabecera = DatosPedido {
            proveedor_id: datos.proveedor_id,
            pedido_venta_id: datos.pedido_venta_id,
            almacen_destino_id: datos.almacen_destino_id,
            moneda: dominio::MONEDA,
        };
        let (id, codigo, fecha) =
            repo::crear_pedido(&mut tx, &cabecera, Some(actor.usuario_id)).await?;
        repo::crear_lineas(&mut tx, id, &lineas, Some(actor.usuario_id)).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_COMPRAS).await?;
        let mut despues = cabecera_para_auditoria(&cabecera);
        despues["codigo"] = json!(codigo);
        despues["fecha"] = json!(fecha.to_string());
        despues["estado"] = json!(EstadoCompra::Borrador.como_texto());
        despues["lineas"] = lineas_para_auditoria(&lineas);
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(despues),
        )
        .await?;
        tx.commit().await?;
        Ok((id, codigo))
    }

    /// Cambia el proveedor, el almacén destino, el pedido de venta o las líneas de un pedido de
    /// compra en borrador (permiso `compras.pedidos_modificar`).
    ///
    /// Si se envían líneas, sustituyen a todas y se vuelven a copiar los precios del catálogo
    /// (salvo los acordados que se indiquen).
    pub async fn modificar_pedido(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        cambios: &CambiosPedidoCompra<'_>,
    ) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PEDIDOS_MODIFICAR,
            DEPARTAMENTO_COMPRAS,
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
        if cambios.proveedor_id.is_none()
            && cambios.almacen_destino_id.is_none()
            && cambios.pedido_venta_id.is_none()
            && cambios.lineas.is_none()
        {
            return Err(ErrorNucleo::validacion(
                "lineas",
                "indica al menos un dato que cambiar",
            ));
        }
        let actual = repo::pedido_por_id(&mut tx, pedido_id, true)
            .await?
            .ok_or_else(no_encontrado)?;
        if !EstadoCompra::desde_texto(&actual.estado).is_some_and(EstadoCompra::editable) {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede modificar un pedido de compra en borrador".into(),
            ));
        }
        let proveedor_id = cambios.proveedor_id.unwrap_or(actual.proveedor_id);
        if proveedor_id != actual.proveedor_id {
            comprobar_proveedor(&mut tx, proveedor_id).await?;
        }
        let almacen_destino_id = cambios
            .almacen_destino_id
            .unwrap_or(actual.almacen_destino_id);
        if almacen_destino_id != actual.almacen_destino_id {
            comprobar_almacen(&mut tx, almacen_destino_id).await?;
        }
        let pedido_venta_id = cambios.pedido_venta_id.unwrap_or(actual.pedido_venta_id);
        if pedido_venta_id != actual.pedido_venta_id {
            comprobar_pedido_venta(&mut tx, pedido_venta_id).await?;
        }
        let lineas_antes = repo::lineas_de(&mut tx, &[pedido_id]).await?;
        // Con otro proveedor, las líneas actuales se vuelven a comprobar con sus condiciones.
        let a_preparar: Option<Vec<LineaNueva>> = match cambios.lineas {
            Some(nuevas) => Some(nuevas.to_vec()),
            None if proveedor_id != actual.proveedor_id => Some(
                lineas_antes
                    .iter()
                    .map(|l| LineaNueva {
                        articulo_id: l.articulo_id,
                        cantidad: l.cantidad,
                        precio_unitario: None,
                    })
                    .collect(),
            ),
            None => None,
        };
        let mut lineas_despues = None;
        if let Some(nuevas) = a_preparar {
            let preparadas = preparar_lineas(&mut tx, proveedor_id, &nuevas).await?;
            repo::borrar_lineas(&mut tx, pedido_id).await?;
            repo::crear_lineas(&mut tx, pedido_id, &preparadas, Some(actor.usuario_id)).await?;
            lineas_despues = Some(preparadas);
        }
        let cabecera = DatosPedido {
            proveedor_id,
            pedido_venta_id,
            almacen_destino_id,
            moneda: dominio::MONEDA,
        };
        repo::modificar_pedido(&mut tx, pedido_id, &cabecera, actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_COMPRAS).await?;
        let mut antes = cabecera_para_auditoria(&DatosPedido {
            proveedor_id: actual.proveedor_id,
            pedido_venta_id: actual.pedido_venta_id,
            almacen_destino_id: actual.almacen_destino_id,
            moneda: &actual.moneda,
        });
        let mut despues = cabecera_para_auditoria(&cabecera);
        if let Some(l) = &lineas_despues {
            antes["lineas"] = lineas_para_auditoria(&filas_a_datos(&lineas_antes));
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

    /// Marca un borrador como enviado al proveedor (permiso `compras.pedidos_modificar`).
    ///
    /// Se marca a mano: mandar el PDF por correo al proveedor está pendiente
    /// **[PROPUESTA · D-04]** (PI-86, ADR-0017).
    pub async fn enviar_pedido(&self, actor: &Sujeto, pedido_id: u64) -> Resultado<()> {
        self.mover(actor, pedido_id, Movimiento::Enviar, None).await
    }

    /// Anota que el proveedor ha confirmado un pedido enviado (permiso
    /// `compras.pedidos_modificar`).
    pub async fn confirmar_pedido(&self, actor: &Sujeto, pedido_id: u64) -> Resultado<()> {
        self.mover(actor, pedido_id, Movimiento::Confirmar, None)
            .await
    }

    /// Cancela un pedido de compra al que aún no ha llegado nada (permiso
    /// `compras.pedidos_dar_baja`; PI-98). El motivo queda en la auditoría.
    pub async fn cancelar_pedido(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        self.mover(actor, pedido_id, Movimiento::Cancelar, motivo)
            .await
    }

    /// Reactiva un pedido de compra cancelado: vuelve a borrador (permiso
    /// `compras.pedidos_dar_baja`; PI-98).
    pub async fn reactivar_pedido(&self, actor: &Sujeto, pedido_id: u64) -> Resultado<()> {
        self.mover(actor, pedido_id, Movimiento::Reactivar, None)
            .await
    }

    async fn mover(
        &self,
        actor: &Sujeto,
        pedido_id: u64,
        movimiento: Movimiento,
        motivo: Option<&str>,
    ) -> Resultado<()> {
        let (permiso, accion, destino) = movimiento.datos();
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso, DEPARTAMENTO_COMPRAS) {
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
            .ok_or_else(no_encontrado)?;
        let origen = EstadoCompra::desde_texto(&actual.estado)
            .ok_or_else(|| ErrorNucleo::Interno(format!("estado «{}»", actual.estado)))?;
        let lineas = repo::lineas_de(&mut tx, &[pedido_id]).await?;
        let recibido = lineas.iter().any(|l| l.cantidad_recibida > 0);
        match movimiento {
            Movimiento::Enviar | Movimiento::Confirmar if !origen.puede_pasar_a(destino) => {
                return Err(ErrorNucleo::Conflicto(format!(
                    "un pedido de compra «{}» no puede pasar a «{}»",
                    origen.como_texto(),
                    destino.como_texto()
                )));
            }
            Movimiento::Enviar if lineas.is_empty() => {
                return Err(ErrorNucleo::Conflicto(
                    "el pedido de compra no tiene líneas".into(),
                ));
            }
            Movimiento::Cancelar if origen == EstadoCompra::Cancelado => {
                return Err(ErrorNucleo::Conflicto(
                    "el pedido de compra ya está cancelado".into(),
                ));
            }
            Movimiento::Cancelar if !origen.cancelable() || recibido => {
                return Err(ErrorNucleo::Conflicto(
                    "ya ha llegado mercancía de este pedido de compra: no se puede cancelar".into(),
                ));
            }
            Movimiento::Reactivar if origen != EstadoCompra::Cancelado => {
                return Err(ErrorNucleo::Conflicto(
                    "solo se reactiva un pedido de compra cancelado".into(),
                ));
            }
            _ => {}
        }
        repo::cambiar_estado(&mut tx, pedido_id, destino.como_texto(), actor.usuario_id).await?;
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_COMPRAS).await?;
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
        Ok(())
    }

    /// Elimina definitivamente un pedido de compra en borrador o cancelado (permiso
    /// `compras.pedidos_eliminar`; PI-98, P-08).
    ///
    /// Si ha llegado mercancía o alguna factura de proveedor lo cita, no se elimina (RNF-08).
    pub async fn eliminar_pedido(&self, actor: &Sujeto, pedido_id: u64) -> Resultado<()> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::PEDIDOS_ELIMINAR,
            DEPARTAMENTO_COMPRAS,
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
            .ok_or_else(no_encontrado)?;
        if !EstadoCompra::desde_texto(&actual.estado).is_some_and(EstadoCompra::eliminable) {
            return Err(ErrorNucleo::Conflicto(
                "solo se puede eliminar un pedido de compra en borrador o cancelado".into(),
            ));
        }
        let lineas = repo::lineas_de(&mut tx, &[pedido_id]).await?;
        if lineas.iter().any(|l| l.cantidad_recibida > 0) {
            return Err(ErrorNucleo::Conflicto(
                "ya ha llegado mercancía de este pedido de compra: no se puede eliminar".into(),
            ));
        }
        if !repo::eliminar_pedido(&mut tx, pedido_id).await? {
            return Err(ErrorNucleo::Conflicto(
                "el pedido de compra aparece en facturas de proveedor: no se puede eliminar".into(),
            ));
        }
        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_COMPRAS).await?;
        let mut antes = cabecera_para_auditoria(&DatosPedido {
            proveedor_id: actual.proveedor_id,
            pedido_venta_id: actual.pedido_venta_id,
            almacen_destino_id: actual.almacen_destino_id,
            moneda: &actual.moneda,
        });
        antes["codigo"] = json!(actual.codigo);
        antes["estado"] = json!(actual.estado);
        antes["lineas"] = lineas_para_auditoria(&filas_a_datos(&lineas));
        auditoria::registrar(
            &mut tx,
            &Apunte::new(CODIGO, Accion::Eliminacion, ENTIDAD)
                .con_usuario(actor.usuario_id)
                .con_entidad_id(pedido_id)
                .con_departamento(departamento)
                .con_antes(antes),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

/// Cambios de estado a mano de un pedido de compra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Movimiento {
    Enviar,
    Confirmar,
    Cancelar,
    Reactivar,
}

impl Movimiento {
    /// Permiso que exige, acción de la auditoría y estado al que lleva.
    fn datos(self) -> (&'static str, Accion, EstadoCompra) {
        match self {
            Movimiento::Enviar => (
                permiso::PEDIDOS_MODIFICAR,
                Accion::Modificacion,
                EstadoCompra::Enviado,
            ),
            Movimiento::Confirmar => (
                permiso::PEDIDOS_MODIFICAR,
                Accion::Modificacion,
                EstadoCompra::Confirmado,
            ),
            Movimiento::Cancelar => (
                permiso::PEDIDOS_DAR_BAJA,
                Accion::Baja,
                EstadoCompra::Cancelado,
            ),
            Movimiento::Reactivar => (
                permiso::PEDIDOS_DAR_BAJA,
                Accion::Alta,
                EstadoCompra::Borrador,
            ),
        }
    }
}
