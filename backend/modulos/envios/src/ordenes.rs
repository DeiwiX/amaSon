//! Bandeja de órdenes de envío de Logística (HU-17, HU-20, RL2 §4).
//!
//! - Consultar: permiso `envios.ordenes_ver`. Listado con filtro por estado y búsqueda libre
//!   (RNF-01) y ficha con su historial (RF-25).
//! - Cambiar el estado: permiso `envios.ordenes_gestionar`. Cada cambio queda en el historial y
//!   en la auditoría (RF-106) y deja un aviso para el Marketplace, que es quien avisa al
//!   comprador ([`crate::avisos`], HU-20, **[PROVISIONAL] PI-122**). Logística puede cambiar
//!   cualquier orden a mano; el reparto automático usa el mismo camino ([`crate::transiciones`],
//!   ADR-0023).
//!
//! Las consultas no se apuntan en la auditoría (las denegadas las apunta la capa HTTP, PI-94):
//! la orden no lleva datos sensibles más allá de la dirección de entrega.

use chrono::{DateTime, NaiveDate, Utc};
use ident::interfaz;
use ident::permisos::Sujeto;
use nucleo::auditoria::Accion;
use nucleo::orden;
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{DestinoValido, EstadoOrden, Origen, OrigenCambio, Recorrido, TipoOrden};
use crate::interfaz::estado_de_texto;
use crate::permiso;
use crate::repositorio::{
    self as repo, FilaEvento, FilaOrden, FilaRecogida, FiltroOrdenes as FiltroRepo,
};
use crate::servicio::{
    Pagina, ServicioEnvios, denegar, patron_contiene, permitido, prohibido, texto_de_busqueda,
    validar_paginacion,
};
use crate::transiciones;

/// Orden de envío tal y como la ve Logística.
#[derive(Debug, Clone)]
pub struct Orden {
    pub id: u64,
    pub codigo: String,
    /// Entrega al comprador, devolución (RF-73, **[PROVISIONAL] PI-112**) o envío directo de un
    /// cliente (RF-145).
    pub tipo: TipoOrden,
    /// En una devolución, la orden de entrega de la que sale.
    pub orden_origen_id: Option<u64>,
    /// Motivo que dio el comprador al pedir la devolución.
    pub motivo: Option<String>,
    /// Pago del envío de vuelta (RF-57) o del envío directo (RF-145): `no_aplica`, `pendiente`
    /// o `simulado` (sin cobro real, **[PROVISIONAL] PI-112**, RN-03).
    pub pago_vuelta: String,
    /// Vacío en un envío directo (RF-145); entonces `pedido_codigo` es su propio número.
    pub pedido_id: Option<u64>,
    pub pedido_codigo: String,
    pub origen: Origen,
    /// Estados por los que pasa, según el origen (**[PROVISIONAL] PI-120**).
    pub recorrido: Recorrido,
    pub almacen_id: Option<u64>,
    /// Punto de entrega donde se recoge la mercancía y punto al que va (hoja del cliente;
    /// ADR-0027, RF-64).
    pub punto_origen_id: Option<u64>,
    pub punto_destino_id: Option<u64>,
    pub unidades: u32,
    pub destino: DestinoValido,
    pub plazo_entrega: NaiveDate,
    pub estado: EstadoOrden,
    pub creada_en: DateTime<Utc>,
    pub actualizada_en: DateTime<Utc>,
}

impl TryFrom<FilaOrden> for Orden {
    type Error = ErrorNucleo;

    fn try_from(f: FilaOrden) -> Resultado<Self> {
        let origen = Origen::desde_texto(&f.origen)
            .ok_or_else(|| ErrorNucleo::Interno(format!("origen desconocido: {}", f.origen)))?;
        let tipo = TipoOrden::desde_texto(&f.tipo).ok_or_else(|| {
            ErrorNucleo::Interno(format!("tipo de orden desconocido: {}", f.tipo))
        })?;
        Ok(Self {
            id: f.id,
            tipo,
            orden_origen_id: f.orden_origen_id,
            motivo: f.motivo,
            pago_vuelta: f.pago_vuelta,
            estado: estado_de_texto(&f.estado)?,
            origen,
            recorrido: Recorrido::de_tipo(tipo, origen, f.punto_destino_id.is_some()),
            codigo: f.codigo,
            pedido_id: f.pedido_id,
            pedido_codigo: f.pedido_codigo,
            almacen_id: f.almacen_id,
            punto_origen_id: f.punto_origen_id,
            punto_destino_id: f.punto_destino_id,
            unidades: f.unidades,
            destino: DestinoValido {
                destinatario: f.destinatario,
                linea1: f.linea1,
                linea2: f.linea2,
                codigo_postal: f.codigo_postal,
                localidad: f.localidad,
                provincia: f.provincia,
                pais: f.pais,
            },
            plazo_entrega: f.plazo_entrega,
            creada_en: f.creado_en,
            actualizada_en: f.actualizado_en.unwrap_or(f.creado_en),
        })
    }
}

/// Un paso del historial de una orden.
#[derive(Debug, Clone)]
pub struct EventoOrden {
    pub estado: EstadoOrden,
    pub momento: DateTime<Utc>,
    pub nota: Option<String>,
    /// Nombre del trabajador que hizo el cambio; vacío si lo provocó el cliente o el sistema.
    pub usuario_nombre: Option<String>,
}

/// Sitio donde Logística recoge la mercancía del vendedor (**[PROVISIONAL] PI-120**).
#[derive(Debug, Clone)]
pub struct Recogida {
    /// Vendedor (proveedor) al que se recoge (**[PROVISIONAL] PI-119**).
    pub proveedor_id: Option<u64>,
    /// En `destinatario`, quién entrega la mercancía.
    pub direccion: DestinoValido,
    pub telefono: Option<String>,
    pub unidades: u32,
}

impl From<FilaRecogida> for Recogida {
    fn from(f: FilaRecogida) -> Self {
        Self {
            proveedor_id: f.proveedor_id,
            direccion: DestinoValido {
                destinatario: f.nombre,
                linea1: f.linea1,
                linea2: f.linea2,
                codigo_postal: f.codigo_postal,
                localidad: f.localidad,
                provincia: f.provincia,
                pais: f.pais,
            },
            telefono: f.telefono,
            unidades: f.unidades,
        }
    }
}

/// Ficha de una orden con su historial, del más antiguo al más reciente.
#[derive(Debug, Clone)]
pub struct FichaOrden {
    pub orden: Orden,
    /// Dónde recoger la mercancía, si la custodia el vendedor.
    pub recogidas: Vec<Recogida>,
    /// Estados a los que puede pasar ahora, el paso siguiente primero.
    pub siguientes: Vec<EstadoOrden>,
    pub eventos: Vec<EventoOrden>,
    /// Cuándo dejó Almacén preparados todos sus paquetes (RF-51, ADR-0023); nulo si falta alguno.
    pub preparada_en: Option<DateTime<Utc>>,
}

/// Filtros y página del listado de órdenes.
#[derive(Debug, Clone)]
pub struct FiltroOrdenes<'a> {
    pub orden: Option<&'a str>,
    /// Solo entregas o solo devoluciones.
    pub tipo: Option<TipoOrden>,
    pub estado: Option<EstadoOrden>,
    /// Texto contenido en el código de la orden, el número de pedido, el destinatario, la
    /// localidad o el código postal.
    pub q: Option<&'a str>,
    /// Página, empezando en 1.
    pub pagina: u32,
    /// Elementos por página, entre 1 y [`crate::servicio::TAM_MAXIMO`].
    pub tam: u32,
}

impl Default for FiltroOrdenes<'_> {
    fn default() -> Self {
        Self {
            orden: None,
            tipo: None,
            estado: None,
            q: None,
            pagina: 1,
            tam: 50,
        }
    }
}

pub(crate) async fn eventos(
    conexion: &mut MySqlConnection,
    filas: Vec<FilaEvento>,
) -> Resultado<Vec<EventoOrden>> {
    let mut eventos = Vec::with_capacity(filas.len());
    for f in filas {
        let usuario_nombre = match f.usuario_id {
            Some(id) => interfaz::trabajador_por_id(conexion, id)
                .await?
                .map(|t| t.nombre),
            None => None,
        };
        eventos.push(EventoOrden {
            estado: estado_de_texto(&f.estado)?,
            momento: f.momento,
            nota: f.nota,
            usuario_nombre,
        });
    }
    Ok(eventos)
}

pub(crate) async fn ficha(
    conexion: &mut MySqlConnection,
    fila: FilaOrden,
) -> Resultado<FichaOrden> {
    let filas = repo::eventos_de_orden(conexion, fila.id).await?;
    let preparada_en = repo::preparada_en(conexion, fila.id).await?;
    let recogidas = repo::recogidas_de_orden(conexion, fila.id)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();
    let orden = Orden::try_from(fila)?;
    Ok(FichaOrden {
        siguientes: orden.recorrido.siguientes(orden.estado),
        recogidas,
        orden,
        eventos: eventos(conexion, filas).await?,
        preparada_en,
    })
}

pub(crate) fn no_encontrada() -> ErrorNucleo {
    ErrorNucleo::NoEncontrado("orden de envío".into())
}

impl ServicioEnvios {
    /// Lista las órdenes de envío, de la más reciente a la más antigua (permiso
    /// `envios.ordenes_ver`; HU-17).
    pub async fn listar_ordenes(
        &self,
        actor: &Sujeto,
        filtro: &FiltroOrdenes<'_>,
    ) -> Resultado<Pagina<Orden>> {
        let orden = orden::Orden::analizar(filtro.orden, repo::ORDEN_ORDENES)?;
        validar_paginacion(filtro.pagina, filtro.tam)?;
        let q = texto_de_busqueda(filtro.q)?;
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::ORDENES_VER) {
            return Err(prohibido(permiso::ORDENES_VER));
        }
        let patron = q.map(patron_contiene);
        let (filas, total) = repo::listar_ordenes(
            &mut conexion,
            &FiltroRepo {
                orden,
                tipo: filtro.tipo.map(TipoOrden::como_texto),
                estado: filtro.estado.map(EstadoOrden::como_texto),
                patron: patron.as_deref(),
                limite: filtro.tam,
                desplazamiento: u64::from(filtro.pagina - 1) * u64::from(filtro.tam),
            },
        )
        .await?;
        Ok(Pagina {
            datos: filas
                .into_iter()
                .map(Orden::try_from)
                .collect::<Resultado<_>>()?,
            pagina: filtro.pagina,
            tam: filtro.tam,
            total,
        })
    }

    /// Ficha de una orden con su historial (permiso `envios.ordenes_ver`; RF-25).
    pub async fn consultar_orden(&self, actor: &Sujeto, id: u64) -> Resultado<FichaOrden> {
        let mut conexion = self.pool.acquire().await?;
        let matriz = interfaz::matriz_vigente(&mut conexion).await?;
        if !permitido(&matriz, actor, permiso::ORDENES_VER) {
            return Err(prohibido(permiso::ORDENES_VER));
        }
        let fila = repo::orden_por_id(&mut conexion, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        ficha(&mut conexion, fila).await
    }

    /// Pasa una orden a otro estado (permiso `envios.ordenes_gestionar`), lo apunta en el
    /// historial y en la auditoría y deja el aviso `orden.estado_cambiado` para el Marketplace
    /// (HU-20, **[PROVISIONAL] PI-122**). Devuelve la ficha actualizada.
    ///
    /// Errores: 403 sin permiso (apuntado), 422 si el estado no existe o falta la nota de una
    /// incidencia, 404 si la orden no existe y 409 si la transición no está permitida.
    ///
    /// Devuelve la ficha y el usuario al que se avisó del cambio (el cliente de un envío
    /// directo, RF-145), para que quien llama lo anuncie a su campana tras confirmar (RNF-12).
    pub async fn cambiar_estado_orden(
        &self,
        actor: &Sujeto,
        id: u64,
        estado: &str,
        nota: Option<&str>,
    ) -> Resultado<(FichaOrden, Option<u64>)> {
        let mut tx = self.pool.begin().await?;
        let matriz = interfaz::matriz_vigente(&mut tx).await?;
        if !permitido(&matriz, actor, permiso::ORDENES_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                Some(id),
                json!({ "estado": estado }),
                permiso::ORDENES_GESTIONAR,
            )
            .await);
        }
        let destino = EstadoOrden::desde_texto(estado.trim()).ok_or_else(|| {
            ErrorNucleo::validacion(
                "estado",
                "debe ser recibida, en_preparacion, recogida_pendiente, recogida, en_transito, \
                 en_reparto, en_punto, entregada, en_centro, devuelta, incidencia o cancelada",
            )
        })?;
        let fila = repo::orden_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(no_encontrada)?;
        let cambio = transiciones::aplicar_cambio(
            &mut tx,
            &fila,
            destino,
            nota,
            Some(actor.usuario_id),
            OrigenCambio::Panel,
        )
        .await?;

        let fila = repo::orden_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(no_encontrada)?;
        let ficha = ficha(&mut tx, fila).await?;
        tx.commit().await?;
        Ok((ficha, cambio.avisado))
    }
}
