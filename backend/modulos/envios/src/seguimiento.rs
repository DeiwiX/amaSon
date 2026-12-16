//! Seguimiento público de una orden por número de pedido (RF-26, PI-71, RF-144 [PROPUESTA · RL2]).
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

use crate::dominio::{self, EstadoOrden, Origen, Recorrido};
use crate::interfaz::estado_de_texto;
use crate::repositorio as repo;
use crate::servicio::ServicioEnvios;

/// Paso del historial que ve cualquiera.
#[derive(Debug, Clone)]
pub struct PasoPublico {
    pub estado: EstadoOrden,
    pub momento: DateTime<Utc>,
}

/// Lo que ve cualquiera con el número de pedido.
#[derive(Debug, Clone)]
pub struct SeguimientoPublico {
    pub numero_pedido: String,
    pub orden_codigo: String,
    pub estado: EstadoOrden,
    /// Recorrido de la orden, para enseñar el camino que le queda.
    pub recorrido: Recorrido,
    pub codigo_postal: String,
    pub localidad: String,
    pub plazo_entrega: NaiveDate,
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
        let fila = repo::ultima_orden_por_numero_pedido(&mut conexion, &numero, "entrega")
            .await?
            .ok_or_else(no_encontrado)?;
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
        Ok(SeguimientoPublico {
            estado: estado_de_texto(&fila.estado)?,
            recorrido: Recorrido::de_origen(origen),
            numero_pedido: fila.pedido_codigo,
            orden_codigo: fila.codigo,
            codigo_postal: fila.codigo_postal,
            localidad: fila.localidad,
            plazo_entrega: fila.plazo_entrega,
            eventos,
        })
    }
}
