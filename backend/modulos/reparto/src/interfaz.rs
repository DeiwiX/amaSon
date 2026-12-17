//! Lo que usan el servidor y, más adelante, el simulador sin pasar por los casos de uso con
//! permisos (ADR-0023). Estas funciones **no comprueban permisos** y trabajan con la conexión o
//! la transacción del llamante.
//!
//! - [`atender_cancelacion`]: lo que hace el reparto al oír `envios.orden_cancelada` (RF-55,
//!   RF-74).
//! - [`planificar`], [`iniciar_ruta`], [`registrar_intento`] y [`cerrar_ruta`]: las mismas
//!   acciones que el panel y la app, para el simulador (con origen «sistema»).

use chrono::NaiveDate;
use envios::interfaz::OrigenCambio;
use nucleo::{ErrorNucleo, Resultado};
use sqlx::MySqlConnection;

use crate::dominio::ResultadoIntento;
use crate::repositorio as repo;
use crate::rutas;

pub use crate::dominio::{Enrutador, LineaRecta, Punto};
pub use crate::planificacion::ResumenPlanificacion;

/// Suceso del aviso al repartidor de una cancelación en su ruta.
pub const EVENTO_CANCELACION: &str = "reparto.pedido_cancelado";

/// Una orden se ha cancelado: anula sus paradas pendientes, recalcula sus rutas y avisa al
/// repartidor de cada una, que debe confirmar que lo ha visto (RF-55, PI-107). Devuelve los
/// usuarios avisados, para anunciarlos en el bus. Si la orden no tenía paradas, no hace nada.
pub async fn atender_cancelacion(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<Vec<u64>> {
    let mut avisados = Vec::new();
    let mut rutas_tocadas: Vec<u64> = Vec::new();
    for p in repo::paradas_pendientes_de_orden(conexion, orden_id).await? {
        repo::cambiar_estado_parada(conexion, p.id, "anulada", None).await?;
        if !rutas_tocadas.contains(&p.ruta_id) {
            rutas_tocadas.push(p.ruta_id);
        }
    }
    let codigo = envios::interfaz::destino_de_orden(conexion, orden_id)
        .await?
        .map(|d| d.codigo)
        .unwrap_or_default();
    for ruta_id in rutas_tocadas {
        let Some(ruta) = repo::ruta_por_id(conexion, ruta_id, true).await? else {
            continue;
        };
        rutas::recalcular(conexion, &ruta, None).await?;
        let cuerpo = format!(
            "La orden {codigo} se ha cancelado: no la entregues y devuélvela al centro al acabar la ruta."
        );
        if let Some(usuario_id) = crate::servicio::avisar_repartidor(
            conexion,
            &ruta,
            EVENTO_CANCELACION,
            "Entrega cancelada",
            &cuerpo,
        )
        .await?
        {
            avisados.push(usuario_id);
        }
    }
    Ok(avisados)
}

/// Planifica un día (como [`crate::servicio::ServicioReparto::planificar`], sin permisos).
pub async fn planificar(
    conexion: &mut MySqlConnection,
    fecha: NaiveDate,
) -> Resultado<ResumenPlanificacion> {
    crate::planificacion::planificar_en(conexion, fecha, None).await
}

/// Inicia una ruta planificada.
pub async fn iniciar_ruta(conexion: &mut MySqlConnection, ruta_id: u64) -> Resultado<()> {
    rutas::iniciar_en(conexion, ruta_id, None, OrigenCambio::Sistema).await
}

/// Registra el intento en una parada (`entregado`, `ausente`…).
pub async fn registrar_intento(
    conexion: &mut MySqlConnection,
    parada_id: u64,
    resultado: &str,
) -> Resultado<()> {
    let resultado = ResultadoIntento::desde_texto(resultado)
        .ok_or_else(|| ErrorNucleo::validacion("resultado", "resultado de intento no válido"))?;
    rutas::registrar_intento_en(
        conexion,
        parada_id,
        resultado,
        None,
        None,
        OrigenCambio::Sistema,
    )
    .await
}

/// Cierra una ruta en curso.
pub async fn cerrar_ruta(conexion: &mut MySqlConnection, ruta_id: u64) -> Resultado<()> {
    rutas::cerrar_en(conexion, ruta_id, None, OrigenCambio::Sistema).await
}

impl crate::servicio::ServicioReparto {
    /// [`atender_cancelacion`] en su propia transacción. Lo llama el servidor al oír
    /// `envios.orden_cancelada` en el bus; devuelve los usuarios avisados.
    pub async fn atender_cancelacion(&self, orden_id: u64) -> Resultado<Vec<u64>> {
        let mut tx = self.pool.begin().await?;
        let avisados = atender_cancelacion(&mut tx, orden_id).await?;
        tx.commit().await?;
        Ok(avisados)
    }
}

/// Mete una orden recién preparada en las rutas de hoy en marcha o deja una decisión pendiente
/// (§2.4 del plan, RN-25, PI-108). Para el simulador.
pub async fn insertar_orden(
    conexion: &mut MySqlConnection,
    orden_id: u64,
) -> Resultado<crate::insercion::ResultadoInsercion> {
    crate::insercion::insertar_orden_en(conexion, orden_id, None).await
}

/// Posición de una ruta en curso (simulador): la guarda si `guardar` (PI-35) y comprueba el
/// desvío (RF-41). Devuelve la alerta si se abre una nueva.
pub async fn registrar_posicion(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    punto: Punto,
    guardar: bool,
) -> Resultado<Option<u64>> {
    let ruta = repo::ruta_por_id(conexion, ruta_id, false)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("ruta".into()))?;
    if ruta.estado != "en_curso" {
        return Ok(None);
    }
    crate::alertas::posicion_en(conexion, &ruta, punto, None, "simulacion", guardar).await
}
