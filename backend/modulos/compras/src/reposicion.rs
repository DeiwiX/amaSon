//! Pedido de compra automático para los pedidos de venta sin existencias (PI-99, RF-117,
//! PI-100).
//!
//! - Lee las líneas de los pedidos de venta en preparación por la interfaz de `pedidos`, del más
//!   antiguo al más nuevo, y reparte entre ellos lo que hay en el almacén destino sin reservar más
//!   lo que falta por recibir de compras de existencias propias ([`dominio::faltas`]).
//! - Por cada pedido de venta y proveedor preferente con faltas crea **un borrador** con el precio
//!   de compra del catálogo (D-03). Un pedido de venta que ya tiene compra abierta de ese artículo
//!   no se vuelve a pedir: revisar dos veces no duplica.
//! - **[PROVISIONAL · D-02]:** el borrador **no** se manda al proveedor: lo revisa Compras, que lo
//!   envía a mano. Así no es una automatización nueva frente al proveedor (RN-16, RN-18).
//! - Avisa por `notif` a quien puede crear pedidos de compra de cada borrador nuevo y, una sola
//!   vez por artículo, de los artículos sin proveedor preferente.
//! - Solo artículos que gestionan existencias y cuya mercancía no guarda el vendedor
//!   **[PROVISIONAL · PI-120]**.
//! - Lo lanza una tarea del servidor cada `compras.reposicion_intervalo_min` minutos si
//!   `compras.reposicion_activa = si`, o una persona con `compras.pedidos_crear` con «Revisar
//!   ahora». El almacén destino es el de código `compras.almacen_destino_defecto` o, si no hay,
//!   el primero de alta.
//! - **[PROVISIONAL]:** el cálculo es aproximado porque ni pedidos ni el Marketplace reservan
//!   existencias todavía; Compras revisa cada borrador antes de enviarlo.
//! - Los borradores automáticos se distinguen por la auditoría (`"origen": "automatico"`); el
//!   modelo no tiene columna `origen` (D-07).

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion, Apunte};
use nucleo::{Resultado, parametros};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, Demanda};
use crate::pedidos_compra::ENTIDAD;
use crate::repositorio::{self as repo, DatosLinea, DatosPedido};
use crate::servicio::{DEPARTAMENTO_COMPRAS, ServicioCompras, denegar, permitido};
use crate::{CODIGO, permiso};

/// Parámetro que enciende o apaga la revisión periódica (`si`/`no`).
pub const PARAMETRO_ACTIVA: &str = "compras.reposicion_activa";
/// Parámetro con los minutos entre revisiones.
pub const PARAMETRO_INTERVALO: &str = "compras.reposicion_intervalo_min";
/// Parámetro con el código del almacén al que manda el proveedor.
pub const PARAMETRO_ALMACEN: &str = "compras.almacen_destino_defecto";

/// Minutos entre revisiones si el parámetro falta o no es válido.
const INTERVALO_DEFECTO_MIN: u64 = 5;

/// Evento del aviso de un borrador nuevo.
pub const EVENTO_BORRADOR: &str = "compras.borrador_automatico";
/// Evento del aviso de un artículo sin proveedor preferente.
pub const EVENTO_SIN_PROVEEDOR: &str = "compras.sin_proveedor";

/// Borrador creado por la revisión.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorradorAutomatico {
    pub id: u64,
    /// `COM-2026-000123`.
    pub codigo: String,
    pub pedido_venta_id: u64,
    pub proveedor_id: u64,
    pub lineas: usize,
}

/// Resultado de una revisión.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReposicionRevisada {
    /// Almacén destino usado; `None` si no hay ninguno de alta.
    pub almacen_destino_id: Option<u64>,
    pub creados: Vec<BorradorAutomatico>,
    /// Artículos con faltas que no tienen proveedor preferente.
    pub sin_proveedor: Vec<u64>,
}

async fn parametro(conexion: &mut MySqlConnection, clave: &str) -> Resultado<Option<String>> {
    Ok(parametros::por_clave(conexion, clave)
        .await?
        .map(|p| p.valor.trim().to_string()))
}

/// Almacén destino: el del parámetro si existe y está de alta; si no, el primero de alta.
async fn almacen_destino(conexion: &mut MySqlConnection) -> Resultado<Option<u64>> {
    let codigo = parametro(conexion, PARAMETRO_ALMACEN)
        .await?
        .filter(|c| !c.is_empty());
    let de_alta = almacen::interfaz::almacenes_de_alta(conexion).await?;
    if let Some(codigo) = codigo {
        for id in &de_alta {
            if almacen::interfaz::almacen(conexion, *id)
                .await?
                .is_some_and(|a| a.codigo == codigo)
            {
                return Ok(Some(*id));
            }
        }
        tracing::warn!(
            codigo,
            "el almacén destino de las compras no existe o está de baja; uso el primero de alta"
        );
    }
    Ok(de_alta.first().copied())
}

impl ServicioCompras {
    /// Revisa ahora los pedidos de venta sin existencias y crea sus borradores de compra (permiso
    /// `compras.pedidos_crear`; PI-99). Funciona aunque la revisión periódica esté apagada.
    pub async fn revisar_reposicion(&self, actor: &Sujeto) -> Resultado<ReposicionRevisada> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::PEDIDOS_CREAR, DEPARTAMENTO_COMPRAS) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD,
                None,
                json!({ "cambio": "reposicion" }),
                permiso::PEDIDOS_CREAR,
            )
            .await);
        }
        tx.commit().await?;
        self.reponer(Some(actor.usuario_id)).await
    }

    /// Revisión de la tarea periódica del servidor: no hace nada si
    /// `compras.reposicion_activa` no es `si`.
    pub async fn revisar_reposicion_programada(&self) -> Resultado<Option<ReposicionRevisada>> {
        let mut conexion = self.pool.acquire().await?;
        let activa = parametro(&mut conexion, PARAMETRO_ACTIVA).await?;
        drop(conexion);
        if activa.as_deref() != Some("si") {
            return Ok(None);
        }
        self.reponer(None).await.map(Some)
    }

    /// Tiempo hasta la siguiente revisión periódica (`compras.reposicion_intervalo_min`, al menos
    /// un minuto).
    pub async fn intervalo_reposicion(&self) -> Resultado<Duration> {
        let mut conexion = self.pool.acquire().await?;
        let minutos = parametro(&mut conexion, PARAMETRO_INTERVALO)
            .await?
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|m| *m >= 1)
            .unwrap_or(INTERVALO_DEFECTO_MIN);
        Ok(Duration::from_secs(minutos * 60))
    }

    async fn reponer(&self, usuario: Option<u64>) -> Resultado<ReposicionRevisada> {
        let mut tx = self.pool.begin().await?;
        // Dos revisiones a la vez (la tarea y el botón) no crean dos borradores: la segunda
        // espera a que acabe la primera.
        parametros::por_clave_bloqueando(&mut tx, PARAMETRO_ACTIVA).await?;
        let Some(almacen_id) = almacen_destino(&mut tx).await? else {
            return Ok(ReposicionRevisada::default());
        };
        let pendientes = pedidos::interfaz::lineas_pendientes_de_servir(&mut tx).await?;
        let mut ids: Vec<u64> = pendientes.iter().map(|l| l.articulo_id).collect();
        ids.sort_unstable();
        ids.dedup();
        let articulos: Vec<_> = ::catalogo::interfaz::articulos(&mut tx, &ids)
            .await?
            .into_iter()
            .filter(|a| {
                a.estado == ::catalogo::interfaz::ESTADO_ALTA
                    && dominio::se_puede_comprar(a.gestiona_stock, &a.origen_stock).is_ok()
            })
            .collect();
        let comprables: Vec<u64> = articulos.iter().map(|a| a.id).collect();
        let mut libre: BTreeMap<u64, i64> = BTreeMap::new();
        for id in &comprables {
            let disponible = almacen::interfaz::existencias_de_articulo(&mut tx, *id)
                .await?
                .into_iter()
                .find(|e| e.almacen_id == almacen_id)
                .map(|e| i64::from(e.cantidad) - i64::from(e.cantidad_reservada))
                .unwrap_or(0)
                .max(0);
            libre.insert(*id, disponible);
        }
        let mut cubiertos = BTreeSet::new();
        for fila in repo::en_camino(&mut tx, almacen_id, &comprables).await? {
            match fila.pedido_venta_id {
                Some(venta) => {
                    cubiertos.insert((venta, fila.articulo_id));
                }
                None => *libre.entry(fila.articulo_id).or_insert(0) += fila.pendiente.max(0),
            }
        }
        let demanda: Vec<Demanda> = pendientes
            .iter()
            .filter(|l| comprables.contains(&l.articulo_id))
            .map(|l| Demanda {
                pedido_venta_id: l.pedido_id,
                articulo_id: l.articulo_id,
                cantidad: l.cantidad,
            })
            .collect();
        let faltas = dominio::faltas(&demanda, &libre, &cubiertos);

        // Un borrador por pedido de venta y proveedor preferente (D-03).
        let mut grupos: BTreeMap<(u64, u64), Vec<DatosLinea>> = BTreeMap::new();
        let mut sin_proveedor: Vec<u64> = Vec::new();
        for f in &faltas {
            let Some(articulo) = articulos.iter().find(|a| a.id == f.articulo_id) else {
                continue;
            };
            let condiciones =
                match ::catalogo::interfaz::proveedor_preferente(&mut tx, articulo.id).await? {
                    Some(p) => ::catalogo::interfaz::condiciones_de_compra(&mut tx, articulo.id, p)
                        .await?
                        .map(|c| (p, c)),
                    None => None,
                };
            let Some((proveedor_id, condiciones)) = condiciones else {
                if !sin_proveedor.contains(&articulo.id) {
                    sin_proveedor.push(articulo.id);
                }
                continue;
            };
            // [PROVISIONAL · PI-113] Solo se compra en euros.
            if condiciones.moneda != dominio::MONEDA {
                tracing::warn!(
                    articulo = articulo.codigo,
                    "precio de compra en otra moneda: no se crea el borrador"
                );
                continue;
            }
            grupos
                .entry((f.pedido_venta_id, proveedor_id))
                .or_default()
                .push(DatosLinea {
                    articulo_id: articulo.id,
                    cantidad: f.cantidad.min(dominio::MAXIMO_CANTIDAD),
                    precio_unitario_cent: condiciones.precio_compra_cent,
                    porcentaje_centesimas: articulo.porcentaje_impuesto_centesimas,
                });
        }

        let departamento = interfaz::id_de_departamento(&mut tx, DEPARTAMENTO_COMPRAS).await?;
        let mut creados = Vec::with_capacity(grupos.len());
        for ((pedido_venta_id, proveedor_id), lineas) in grupos {
            let cabecera = DatosPedido {
                proveedor_id,
                pedido_venta_id: Some(pedido_venta_id),
                almacen_destino_id: almacen_id,
                moneda: dominio::MONEDA,
            };
            let (id, codigo, _) = repo::crear_pedido(&mut tx, &cabecera, usuario).await?;
            repo::crear_lineas(&mut tx, id, &lineas, usuario).await?;
            let venta = pendientes
                .iter()
                .find(|l| l.pedido_id == pedido_venta_id)
                .map(|l| l.codigo.clone())
                .unwrap_or_default();
            let mut apunte = Apunte::new(CODIGO, Accion::Alta, ENTIDAD)
                .con_entidad_id(id)
                .con_departamento(departamento)
                .con_despues(json!({
                    "origen": "automatico",
                    "codigo": codigo,
                    "proveedor_id": proveedor_id,
                    "almacen_destino_id": almacen_id,
                    "pedido_venta_id": pedido_venta_id,
                    "pedido_venta_codigo": venta,
                    "estado": "borrador",
                    "lineas": lineas.iter().map(|l| json!({
                        "articulo_id": l.articulo_id,
                        "cantidad": l.cantidad,
                        "precio_unitario_cent": l.precio_unitario_cent,
                    })).collect::<Vec<_>>(),
                }));
            if let Some(u) = usuario {
                apunte = apunte.con_usuario(u);
            }
            auditoria::registrar(&mut tx, &apunte).await?;
            let titulo = format!("Borrador de compra {codigo} para el pedido {venta}");
            let cuerpo = "Faltan existencias para servir el pedido. Revisa el borrador y envíalo \
                          al proveedor.";
            let mut aviso = notif::interfaz::NuevoAviso::new(EVENTO_BORRADOR, &titulo)
                .con_cuerpo(cuerpo)
                .sobre(ENTIDAD, id);
            if let Some(u) = usuario {
                aviso = aviso.por(u);
            }
            notif::interfaz::avisar_a_quien_puede(
                &mut tx,
                permiso::PEDIDOS_CREAR,
                Some(DEPARTAMENTO_COMPRAS),
                &aviso,
            )
            .await?;
            creados.push(BorradorAutomatico {
                id,
                codigo,
                pedido_venta_id,
                proveedor_id,
                lineas: lineas.len(),
            });
        }

        // Un solo aviso por artículo sin proveedor preferente, aunque se revise muchas veces.
        for articulo_id in &sin_proveedor {
            let avisado = notif::interfaz::avisos_de(&mut tx, "catalogo_articulo", *articulo_id)
                .await?
                .iter()
                .any(|a| a.evento == EVENTO_SIN_PROVEEDOR);
            if avisado {
                continue;
            }
            let codigo = articulos
                .iter()
                .find(|a| a.id == *articulo_id)
                .map(|a| a.codigo.clone())
                .unwrap_or_default();
            let titulo = format!("El artículo {codigo} no tiene proveedor preferente");
            let aviso = notif::interfaz::NuevoAviso::new(EVENTO_SIN_PROVEEDOR, &titulo)
                .con_cuerpo(
                    "Hay pedidos de venta sin existencias de este artículo y no se puede pedir \
                     al proveedor. Añádele un proveedor en el catálogo.",
                )
                .sobre("catalogo_articulo", *articulo_id);
            notif::interfaz::avisar_a_quien_puede(
                &mut tx,
                permiso::PEDIDOS_CREAR,
                Some(DEPARTAMENTO_COMPRAS),
                &aviso,
            )
            .await?;
        }
        tx.commit().await?;
        Ok(ReposicionRevisada {
            almacen_destino_id: Some(almacen_id),
            creados,
            sin_proveedor,
        })
    }
}
