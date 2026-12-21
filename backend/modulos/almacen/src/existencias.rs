//! Existencias y movimientos de almacén (RF-114, RF-117; PI-16, PI-19, PI-22, PI-97, PI-100).
//!
//! - Las existencias se calculan con las entradas y las salidas (PI-100): cada movimiento se
//!   guarda (solo inserción) y actualiza la cantidad de su artículo en su almacén. Un error se
//!   corrige con otro movimiento, nunca cambiando ni borrando el anterior (RNF-08).
//! - Las cantidades son enteras y las existencias nunca quedan en negativo (PI-97).
//! - Solo tienen existencias los artículos que amaSón guarda en su almacén (PI-16); los que sirve
//!   el proveedor directamente (dropshipping) no.
//! - Si tras un movimiento las existencias quedan por debajo del umbral del artículo (o del
//!   general, 50 por defecto; PI-100), se abre una alerta (RF-117), una sola mientras siga
//!   abierta, y se avisa por `notif` a quien puede atenderla (QA-29). **[PROVISIONAL · PI-100]**
//! - El filtro «con alerta» del listado son las existencias que están ahora bajo el umbral: una
//!   alerta abierta de algo ya repuesto se ve en «Alertas», no aquí (QA-28).
//! - Dos movimientos del mismo artículo y almacén a la vez se esperan (FOR UPDATE).

use chrono::{DateTime, NaiveDate, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::Accion;
use nucleo::orden::Orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, OrigenMovimiento, TipoMovimiento};
use crate::permiso;
use crate::repositorio::{
    self as repo, DatosMovimiento, FilaExistencia, FiltroExistencias, FiltroMovimientos,
};
use crate::servicio::{
    DEPARTAMENTO_ALMACEN, Pagina, ServicioAlmacen, apuntar, denegar, permitido, prohibido,
    texto_de_busqueda, validar_paginacion,
};

const ENTIDAD_MOVIMIENTO: &str = "almacen_movimiento";
/// Artículos como mucho que se buscan por texto para filtrar un listado.
const MAXIMO_BUSQUEDA: u32 = 1000;

/// Existencias de un artículo en un almacén.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Existencia {
    pub articulo_id: u64,
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    pub almacen_id: u64,
    pub almacen_codigo: String,
    pub cantidad: u32,
    /// Comprometida en pedidos no servidos.
    pub cantidad_reservada: u32,
    /// Cantidad menos la reservada.
    pub disponible: u32,
    /// Umbral de existencias bajas que se aplica (PI-100).
    pub umbral: u32,
    pub bajo_minimo: bool,
    /// Alerta abierta, si la hay.
    pub alerta_id: Option<u64>,
}

/// Filtros y página del listado de existencias.
#[derive(Debug, Clone)]
pub struct FiltroListadoExistencias<'a> {
    pub orden: Option<&'a str>,
    pub almacen_id: Option<u64>,
    pub articulo_id: Option<u64>,
    /// Texto contenido en el nombre, el código, el EAN o el fabricante del artículo.
    pub buscar: Option<&'a str>,
    /// Solo las que están ahora bajo su umbral (stock bajo, RF-117), con o sin alerta abierta.
    pub con_alerta: bool,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListadoExistencias<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            almacen_id: None,
            articulo_id: None,
            buscar: None,
            con_alerta: false,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Movimiento de almacén.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Movimiento {
    pub id: u64,
    pub articulo_id: u64,
    pub articulo_codigo: String,
    pub articulo_nombre: String,
    pub almacen_id: u64,
    pub almacen_codigo: String,
    pub ubicacion_id: Option<u64>,
    pub tipo: String,
    /// Con signo: lo que sumó o restó.
    pub cantidad: i32,
    pub momento: DateTime<Utc>,
    /// `compra`, `albaran`, `devolucion`, `inventario` o `manual`.
    pub origen_tipo: String,
    pub origen_id: Option<u64>,
    pub usuario_id: Option<u64>,
    pub observaciones: Option<String>,
}

/// Filtros y página del listado de movimientos.
#[derive(Debug, Clone)]
pub struct FiltroListadoMovimientos {
    pub orden: Option<String>,
    pub articulo_id: Option<u64>,
    pub almacen_id: Option<u64>,
    pub tipo: Option<TipoMovimiento>,
    /// Desde este día (UTC).
    pub desde: Option<NaiveDate>,
    /// Hasta este día incluido (UTC).
    pub hasta: Option<NaiveDate>,
    pub pagina: u32,
    pub tam: u32,
}

impl Default for FiltroListadoMovimientos {
    fn default() -> Self {
        Self {
            orden: None,
            articulo_id: None,
            almacen_id: None,
            tipo: None,
            desde: None,
            hasta: None,
            pagina: 1,
            tam: 50,
        }
    }
}

/// Movimiento que se registra a mano desde el almacén.
#[derive(Debug, Clone)]
pub struct NuevoMovimiento<'a> {
    pub articulo_id: u64,
    pub almacen_id: u64,
    pub ubicacion_id: Option<u64>,
    pub tipo: TipoMovimiento,
    /// Positiva en entradas, salidas, devoluciones y mermas; con signo en ajustes; lo contado en
    /// inventarios (ver [`dominio::variacion`]).
    pub cantidad: i64,
    pub observaciones: Option<&'a str>,
}

/// Resultado de registrar un movimiento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovimientoRegistrado {
    /// `None` si era un recuento que coincidía: no hay nada que mover.
    pub id: Option<u64>,
    /// Lo que se ha sumado o restado.
    pub variacion: i64,
    /// Existencias que quedan en el almacén.
    pub existencias: u32,
    /// Alerta de existencias bajas abierta por este movimiento, si la hay.
    pub alerta_id: Option<u64>,
}

/// Datos de un movimiento ya comprobado, para [`aplicar_movimiento`].
pub(crate) struct Aplicar<'a> {
    pub articulo_id: u64,
    pub almacen_id: u64,
    pub ubicacion_id: Option<u64>,
    pub tipo: TipoMovimiento,
    pub cantidad: i64,
    pub origen: OrigenMovimiento,
    pub usuario_id: Option<u64>,
    pub observaciones: Option<&'a str>,
}

/// Registra un movimiento y actualiza las existencias y las alertas, dentro de la transacción
/// del llamante. No comprueba permisos ni apunta en la auditoría: lo hace quien llama.
pub(crate) async fn aplicar_movimiento(
    conexion: &mut MySqlConnection,
    m: &Aplicar<'_>,
) -> Resultado<MovimientoRegistrado> {
    let articulo = ::catalogo::interfaz::articulo(conexion, m.articulo_id)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("articulo_id", "no existe ese artículo"))?;
    if !articulo.gestiona_stock {
        return Err(ErrorNucleo::validacion(
            "articulo_id",
            "amaSón no guarda existencias de ese artículo (lo sirve el proveedor)",
        ));
    }
    let almacen = repo::almacen_por_id(conexion, m.almacen_id, false)
        .await?
        .ok_or_else(|| ErrorNucleo::validacion("almacen_id", "no existe ese almacén"))?;
    if almacen.estado != dominio::EstadoFicha::Alta.como_texto() {
        return Err(ErrorNucleo::validacion(
            "almacen_id",
            "el almacén está dado de baja",
        ));
    }
    if let Some(u) = m.ubicacion_id
        && repo::ubicacion(conexion, m.almacen_id, u).await?.is_none()
    {
        return Err(ErrorNucleo::validacion(
            "ubicacion_id",
            "no es una ubicación de ese almacén",
        ));
    }
    let existencia = repo::existencia_bloqueando(conexion, m.articulo_id, m.almacen_id).await?;
    let variacion = dominio::variacion(m.tipo, m.cantidad, existencia.cantidad)?;
    if variacion == 0 {
        return Ok(MovimientoRegistrado {
            id: None,
            variacion,
            existencias: existencia.cantidad,
            alerta_id: None,
        });
    }
    let cantidad = i32::try_from(variacion)
        .map_err(|_| ErrorNucleo::validacion("cantidad", "demasiado grande"))?;
    let despues = u32::try_from(i64::from(existencia.cantidad) + variacion)
        .map_err(|_| ErrorNucleo::validacion("cantidad", "demasiado grande"))?;
    let (id, _) = repo::crear_movimiento(
        conexion,
        &DatosMovimiento {
            articulo_id: m.articulo_id,
            almacen_id: m.almacen_id,
            ubicacion_id: m.ubicacion_id,
            tipo: m.tipo.como_texto(),
            cantidad,
            origen_tipo: m.origen.tipo(),
            origen_id: m.origen.id(),
            usuario_id: m.usuario_id,
            observaciones: m.observaciones,
        },
    )
    .await?;
    repo::fijar_cantidad(conexion, m.articulo_id, m.almacen_id, despues).await?;
    let general = repo::umbral_general(conexion).await?;
    let alerta_id = evaluar_alerta(
        conexion,
        &FilaExistencia {
            cantidad: despues,
            ..existencia
        },
        dominio::umbral(articulo.stock_minimo, general),
        m.usuario_id,
    )
    .await?;
    Ok(MovimientoRegistrado {
        id: Some(id),
        variacion,
        existencias: despues,
        alerta_id,
    })
}

/// Abre una alerta si las existencias están por debajo del umbral y no hay ya una abierta.
/// Devuelve la alerta abierta ahora, si la hay.
pub(crate) async fn evaluar_alerta(
    conexion: &mut MySqlConnection,
    existencia: &FilaExistencia,
    umbral: u32,
    usuario_id: Option<u64>,
) -> Resultado<Option<u64>> {
    if existencia.alerta_id.is_some() || !dominio::bajo_minimo(existencia.cantidad, umbral) {
        return Ok(None);
    }
    let alerta_id = repo::abrir_alerta(
        conexion,
        existencia.articulo_id,
        existencia.almacen_id,
        existencia.cantidad,
        usuario_id,
    )
    .await?;
    avisar_de_alerta(conexion, existencia, umbral, alerta_id, usuario_id).await?;
    Ok(Some(alerta_id))
}

/// Evento de `notif` de una alerta de existencias bajas.
pub const EVENTO_STOCK_BAJO: &str = "almacen.stock_bajo";

/// Avisa al departamento de almacén (quien puede atender alertas) de una alerta recién abierta
/// (RF-117, PI-100, QA-29). Solo al abrirla: mientras siga abierta no se repite.
/// **[PROVISIONAL · PI-100]** Destinatarios: `almacen.alertas_gestionar` sobre ALM.
async fn avisar_de_alerta(
    conexion: &mut MySqlConnection,
    existencia: &FilaExistencia,
    umbral: u32,
    alerta_id: u64,
    usuario_id: Option<u64>,
) -> Resultado<()> {
    let articulo = ::catalogo::interfaz::articulos(conexion, &[existencia.articulo_id])
        .await?
        .into_iter()
        .next();
    let nombre = articulo
        .map(|a| format!("{} {}", a.codigo, a.nombre))
        .unwrap_or_else(|| format!("artículo {}", existencia.articulo_id));
    let titulo = format!("Existencias bajas: {nombre}");
    let cuerpo = format!(
        "Quedan {} unidades y el mínimo es {umbral}. Atiende la alerta o pide al proveedor.",
        existencia.cantidad
    );
    let mut aviso = notif::interfaz::NuevoAviso::new(EVENTO_STOCK_BAJO, &titulo)
        .con_cuerpo(&cuerpo)
        .sobre("almacen_alerta_stock", alerta_id);
    if let Some(u) = usuario_id {
        aviso = aviso.por(u);
    }
    notif::interfaz::avisar_a_quien_puede(
        conexion,
        permiso::ALERTAS_GESTIONAR,
        Some(DEPARTAMENTO_ALMACEN),
        &aviso,
    )
    .await?;
    Ok(())
}

/// Códigos de los almacenes citados.
async fn codigos_de_almacen(
    conexion: &mut MySqlConnection,
    ids: impl Iterator<Item = u64>,
) -> Resultado<Vec<(u64, String)>> {
    let mut ids: Vec<u64> = ids.collect();
    ids.sort_unstable();
    ids.dedup();
    Ok(repo::almacenes_por_ids(conexion, &ids)
        .await?
        .into_iter()
        .map(|a| (a.id, a.codigo))
        .collect())
}

/// Artículos citados, por identificador.
async fn articulos_citados(
    conexion: &mut MySqlConnection,
    ids: impl Iterator<Item = u64>,
) -> Resultado<Vec<::catalogo::interfaz::ArticuloBreve>> {
    let mut ids: Vec<u64> = ids.collect();
    ids.sort_unstable();
    ids.dedup();
    ::catalogo::interfaz::articulos(conexion, &ids).await
}

impl ServicioAlmacen {
    /// Lista las existencias por artículo y almacén, con su umbral y si están bajas
    /// (permiso `almacen.existencias_ver`; RF-114, RF-117).
    pub async fn listar_existencias(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListadoExistencias<'_>,
    ) -> Resultado<Pagina<Existencia>> {
        let orden = Orden::analizar(filtro.orden, repo::ORDEN_EXISTENCIAS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let buscar = texto_de_busqueda(filtro.buscar)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::EXISTENCIAS_VER,
            DEPARTAMENTO_ALMACEN,
        ) {
            return Err(prohibido(permiso::EXISTENCIAS_VER));
        }
        let mut articulos: Option<Vec<u64>> = filtro.articulo_id.map(|a| vec![a]);
        if let Some(texto) = buscar {
            let encontrados =
                ::catalogo::interfaz::buscar_articulos(&mut conexion, texto, MAXIMO_BUSQUEDA)
                    .await?;
            articulos = Some(match articulos {
                Some(a) => a.into_iter().filter(|x| encontrados.contains(x)).collect(),
                None => encontrados,
            });
        }
        let desplazamiento = u64::from(filtro.pagina - 1) * u64::from(filtro.tam);
        let general = repo::umbral_general(&mut conexion).await?;
        let (filas, total) = if filtro.con_alerta {
            // Stock bajo (QA-28): las que están ahora bajo su umbral. El umbral sale del
            // catálogo, así que se filtra aquí y se pagina después.
            let (todas, _) = repo::listar_existencias(
                &mut conexion,
                &FiltroExistencias {
                    orden: Orden::default(),
                    almacen_id: filtro.almacen_id,
                    articulos: articulos.as_deref(),
                    limite: u32::MAX,
                    desplazamiento: 0,
                },
            )
            .await?;
            let citados =
                articulos_citados(&mut conexion, todas.iter().map(|f| f.articulo_id)).await?;
            let mut bajas: Vec<FilaExistencia> = todas
                .into_iter()
                .filter(|f| {
                    let minimo = citados
                        .iter()
                        .find(|a| a.id == f.articulo_id)
                        .and_then(|a| a.stock_minimo);
                    dominio::bajo_minimo(f.cantidad, dominio::umbral(minimo, general))
                })
                .collect();
            orden.ordenar(&mut bajas, |campo, a, b| match campo {
                "cantidad" => a.cantidad.cmp(&b.cantidad),
                "cantidad_reservada" => a.cantidad_reservada.cmp(&b.cantidad_reservada),
                _ => unreachable!("campo de orden validado"),
            });
            let total = u64::try_from(bajas.len()).unwrap_or(u64::MAX);
            let pagina = bajas
                .into_iter()
                .skip(usize::try_from(desplazamiento).unwrap_or(usize::MAX))
                .take(usize::try_from(filtro.tam).unwrap_or(usize::MAX))
                .collect();
            (pagina, total)
        } else {
            repo::listar_existencias(
                &mut conexion,
                &FiltroExistencias {
                    orden,
                    almacen_id: filtro.almacen_id,
                    articulos: articulos.as_deref(),
                    limite: filtro.tam,
                    desplazamiento,
                },
            )
            .await?
        };
        let almacenes =
            codigos_de_almacen(&mut conexion, filas.iter().map(|f| f.almacen_id)).await?;
        let articulos =
            articulos_citados(&mut conexion, filas.iter().map(|f| f.articulo_id)).await?;
        let datos = filas
            .into_iter()
            .map(|f| {
                let articulo = articulos.iter().find(|a| a.id == f.articulo_id);
                let umbral = dominio::umbral(articulo.and_then(|a| a.stock_minimo), general);
                Existencia {
                    articulo_id: f.articulo_id,
                    articulo_codigo: articulo.map(|a| a.codigo.clone()).unwrap_or_default(),
                    articulo_nombre: articulo.map(|a| a.nombre.clone()).unwrap_or_default(),
                    almacen_id: f.almacen_id,
                    almacen_codigo: almacenes
                        .iter()
                        .find(|a| a.0 == f.almacen_id)
                        .map(|a| a.1.clone())
                        .unwrap_or_default(),
                    cantidad: f.cantidad,
                    cantidad_reservada: f.cantidad_reservada,
                    disponible: f.cantidad.saturating_sub(f.cantidad_reservada),
                    umbral,
                    bajo_minimo: dominio::bajo_minimo(f.cantidad, umbral),
                    alerta_id: f.alerta_id,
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

    /// Lista los movimientos, del más reciente al más antiguo (permiso `almacen.existencias_ver`).
    pub async fn listar_movimientos(
        &self,
        actor: &Sujeto,
        filtro: &FiltroListadoMovimientos,
    ) -> Resultado<Pagina<Movimiento>> {
        let orden = Orden::analizar(filtro.orden.as_deref(), repo::ORDEN_MOVIMIENTOS)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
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
            permiso::EXISTENCIAS_VER,
            DEPARTAMENTO_ALMACEN,
        ) {
            return Err(prohibido(permiso::EXISTENCIAS_VER));
        }
        let (filas, total) = repo::listar_movimientos(
            &mut conexion,
            &FiltroMovimientos {
                orden,
                articulo_id: filtro.articulo_id,
                almacen_id: filtro.almacen_id,
                tipo: filtro.tipo.map(TipoMovimiento::como_texto),
                desde: filtro.desde,
                hasta: filtro.hasta,
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        let almacenes =
            codigos_de_almacen(&mut conexion, filas.iter().map(|f| f.almacen_id)).await?;
        let articulos =
            articulos_citados(&mut conexion, filas.iter().map(|f| f.articulo_id)).await?;
        let datos = filas
            .into_iter()
            .map(|f| {
                let articulo = articulos.iter().find(|a| a.id == f.articulo_id);
                Movimiento {
                    id: f.id,
                    articulo_id: f.articulo_id,
                    articulo_codigo: articulo.map(|a| a.codigo.clone()).unwrap_or_default(),
                    articulo_nombre: articulo.map(|a| a.nombre.clone()).unwrap_or_default(),
                    almacen_id: f.almacen_id,
                    almacen_codigo: almacenes
                        .iter()
                        .find(|a| a.0 == f.almacen_id)
                        .map(|a| a.1.clone())
                        .unwrap_or_default(),
                    ubicacion_id: f.ubicacion_id,
                    tipo: f.tipo,
                    cantidad: f.cantidad,
                    momento: f.momento,
                    origen_tipo: f.origen_tipo,
                    origen_id: f.origen_id,
                    usuario_id: f.usuario_id,
                    observaciones: f.observaciones,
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

    /// Registra a mano una entrada, salida, ajuste, devolución, recuento o merma
    /// (permiso `almacen.movimientos_crear`; PI-19, PI-22).
    ///
    /// Los movimientos no se modifican ni se borran: un error se corrige con otro (RNF-08).
    pub async fn registrar_movimiento(
        &self,
        actor: &Sujeto,
        datos: &NuevoMovimiento<'_>,
    ) -> Resultado<MovimientoRegistrado> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(
            &matriz,
            actor,
            permiso::MOVIMIENTOS_CREAR,
            DEPARTAMENTO_ALMACEN,
        ) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_MOVIMIENTO,
                None,
                json!({
                    "cambio": "alta",
                    "articulo_id": datos.articulo_id,
                    "tipo": datos.tipo.como_texto(),
                    "cantidad": datos.cantidad,
                }),
                permiso::MOVIMIENTOS_CREAR,
            )
            .await);
        }
        let observaciones = dominio::texto_opcional("observaciones", datos.observaciones, 255)?;
        let origen = if datos.tipo == TipoMovimiento::Inventario {
            OrigenMovimiento::Inventario
        } else {
            OrigenMovimiento::Manual
        };
        let registrado = aplicar_movimiento(
            &mut tx,
            &Aplicar {
                articulo_id: datos.articulo_id,
                almacen_id: datos.almacen_id,
                ubicacion_id: datos.ubicacion_id,
                tipo: datos.tipo,
                cantidad: datos.cantidad,
                origen,
                usuario_id: Some(actor.usuario_id),
                observaciones: observaciones.as_deref(),
            },
        )
        .await?;
        if let Some(id) = registrado.id {
            apuntar(
                &mut tx,
                actor,
                Accion::Alta,
                ENTIDAD_MOVIMIENTO,
                id,
                None,
                Some(json!({
                    "articulo_id": datos.articulo_id,
                    "almacen_id": datos.almacen_id,
                    "ubicacion_id": datos.ubicacion_id,
                    "tipo": datos.tipo.como_texto(),
                    "cantidad": registrado.variacion,
                    "existencias": registrado.existencias,
                    "origen": origen.tipo(),
                    "observaciones": observaciones,
                    "alerta_id": registrado.alerta_id,
                })),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(registrado)
    }
}
