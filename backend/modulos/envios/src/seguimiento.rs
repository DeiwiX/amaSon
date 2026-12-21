//! Seguimiento público de una orden por número de pedido (RF-26, PI-71, RF-144 [PROPUESTA · RL2])
//! o, en un envío directo, por su propio número (RF-145).
//!
//! No pide sesión: quien tiene el número de pedido ve el estado, el plazo, la localidad de
//! destino y los pasos del historial. Para no abrir datos personales, **no** muestra el
//! destinatario, la calle ni las notas internas de Logística (RNF-05). La capa HTTP limita las
//! peticiones por IP (429) para que no se puedan recorrer números de pedido.
//!
//! **[PROVISIONAL] PI-71:** cuando exista el código de consulta de un solo uso por correo
//! (`envios_codigo_consulta`), el seguimiento con más detalle pasará por él.

use chrono::{DateTime, NaiveDate, Utc};
use nucleo::{ErrorNucleo, Resultado};

use crate::dominio::{self, EstadoOrden, Origen, Recorrido, TipoOrden};
use crate::interfaz::estado_de_texto;
use crate::repositorio as repo;
use crate::servicio::ServicioEnvios;

/// Paso del historial que ve cualquiera.
#[derive(Debug, Clone)]
pub struct PasoPublico {
    pub estado: EstadoOrden,
    pub momento: DateTime<Utc>,
}

/// Punto de recogida al que va el pedido: los mismos datos públicos de RF-63.
#[derive(Debug, Clone)]
pub struct PuntoDelSeguimiento {
    pub codigo: String,
    pub nombre_comercio: String,
    pub linea1: String,
    pub codigo_postal: String,
    pub localidad: String,
}

/// Lo que ve cualquiera con el número de pedido.
#[derive(Debug, Clone)]
pub struct SeguimientoPublico {
    /// Identificador interno de la orden para consultar el reparto.
    pub orden_id: u64,
    pub numero_pedido: String,
    pub orden_codigo: String,
    pub estado: EstadoOrden,
    /// Recorrido de la orden, para enseñar el camino que le queda.
    pub recorrido: Recorrido,
    pub codigo_postal: String,
    pub localidad: String,
    pub plazo_entrega: NaiveDate,
    /// Si se recoge en un punto (RF-64): cuál.
    pub punto_recogida: Option<PuntoDelSeguimiento>,
    /// Si ya espera en el punto: hasta cuándo se puede recoger (PI-45).
    pub recoger_antes_de: Option<DateTime<Utc>>,
    pub eventos: Vec<PasoPublico>,
}

impl ServicioEnvios {
    /// Estado de la orden de envío más reciente del pedido con ese número. 404 si no existe
    /// (también si el número no tiene buena forma, sin decir por qué).
    pub async fn seguimiento_publico(&self, numero_pedido: &str) -> Resultado<SeguimientoPublico> {
        let numero = numero_pedido.trim().to_ascii_uppercase();
        let no_encontrado = || ErrorNucleo::NoEncontrado("pedido".into());
        if !dominio::numero_pedido_valido(&numero) {
            return Err(no_encontrado());
        }
        let mut conexion = self.pool.acquire().await?;
        // El número de un pedido o, en un envío directo (RF-145), el número del propio envío.
        let fila =
            match repo::ultima_orden_por_numero_pedido(&mut conexion, &numero, "entrega").await? {
                Some(f) => f,
                None => repo::ultima_orden_por_numero_pedido(&mut conexion, &numero, "directo")
                    .await?
                    .ok_or_else(no_encontrado)?,
            };
        let eventos = repo::eventos_de_orden(&mut conexion, fila.id)
            .await?
            .into_iter()
            .map(|e| {
                Ok(PasoPublico {
                    estado: estado_de_texto(&e.estado)?,
                    momento: e.momento,
                })
            })
            .collect::<Resultado<Vec<_>>>()?;
        let origen = Origen::desde_texto(&fila.origen)
            .ok_or_else(|| ErrorNucleo::Interno(format!("origen desconocido: {}", fila.origen)))?;
        let estado = estado_de_texto(&fila.estado)?;
        let mut punto_recogida = None;
        let mut recoger_antes_de = None;
        if let Some(punto_id) = fila.punto_destino_id
            && let Some(p) = puntos::interfaz::punto_por_id(&mut conexion, punto_id).await?
        {
            if estado == EstadoOrden::EnPunto {
                recoger_antes_de = repo::llegada_a_punto(&mut conexion, fila.id)
                    .await?
                    .map(|l| dominio::vence_custodia(l, p.dias_custodia));
            }
            punto_recogida = Some(PuntoDelSeguimiento {
                codigo: p.codigo,
                nombre_comercio: p.nombre_comercio,
                linea1: p.direccion.linea1,
                codigo_postal: p.direccion.codigo_postal,
                localidad: p.direccion.localidad,
            });
        }
        Ok(SeguimientoPublico {
            orden_id: fila.id,
            estado,
            punto_recogida,
            recoger_antes_de,
            recorrido: Recorrido::de_tipo(
                TipoOrden::desde_texto(&fila.tipo).unwrap_or(TipoOrden::Entrega),
                origen,
                fila.punto_destino_id.is_some(),
            ),
            numero_pedido: fila.pedido_codigo,
            orden_codigo: fila.codigo,
            codigo_postal: fila.codigo_postal,
            localidad: fila.localidad,
            plazo_entrega: fila.plazo_entrega,
            eventos,
        })
    }
}
