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
    .map(|_| ())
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

impl crate::servicio::ServicioReparto {
    /// Lo que hace el reparto al oír `envios.orden_preparada` (Almacén ha preparado una orden,
    /// ADR-0023): si `hoy` ya está planificado, la mete en las rutas en marcha o deja una
    /// decisión pendiente, igual que el simulador ([`insertar_orden`]). Si el día no está
    /// planificado no hace nada: la orden entra en la planificación. Devuelve si cambió algo.
    pub async fn atender_preparada(&self, orden_id: u64, hoy: NaiveDate) -> Resultado<bool> {
        let mut tx = self.pool.begin().await?;
        if !dia_planificado(&mut tx, hoy).await? {
            return Ok(false);
        }
        let cambio = match insertar_orden(&mut tx, orden_id).await {
            Ok(r) => r != crate::insercion::ResultadoInsercion::SinCambios,
            // Ya no está para entrar en una ruta (cancelada, ya metida…): nada que hacer.
            Err(ErrorNucleo::Conflicto(_)) => return Ok(false),
            Err(e) => return Err(e),
        };
        tx.commit().await?;
        Ok(cambio)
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

// ---------------------------------------------------------------------------------------------
// Para el simulador (PR 6 del plan, ADR-0023): lecturas sin permisos.

pub use crate::repositorio::FilaRutaSimulable as RutaSimulable;

/// Umbral si falta `reparto.paradas_ver_posicion`: 0 muestra la furgoneta durante todo el
/// reparto (RF-135, RN-26).
pub const PARADAS_PARA_VER_POSICION: usize = crate::directo::PARADAS_VER_POSICION_DEFECTO as usize;

/// Parada de una ruta tal como la recorre el simulador.
#[derive(Debug, Clone, PartialEq)]
pub struct ParadaSimulable {
    pub id: u64,
    pub orden: u16,
    /// `entrega`, `recogida`, `recogida_devolucion`…
    pub tipo: String,
    pub orden_id: Option<u64>,
    pub punto: Option<Punto>,
    /// `pendiente`, `completada`, `fallida` o `anulada`.
    pub estado: String,
}

/// El centro logístico (el único almacén de alta, §1): su id y sus coordenadas.
pub async fn centro_logistico(conexion: &mut MySqlConnection) -> Resultado<(u64, Punto)> {
    crate::planificacion::centro_logistico(conexion).await
}

/// Cálculo de distancias y tiempos con los parámetros vigentes (`LineaRecta`, RNF-18).
pub async fn enrutador(conexion: &mut MySqlConnection) -> Resultado<LineaRecta> {
    crate::servicio::enrutador(conexion).await
}

/// Rutas en curso y planificadas de `hoy`, con quién las creó y desde dónde se iniciaron.
pub async fn rutas_para_simular(
    conexion: &mut MySqlConnection,
    hoy: NaiveDate,
) -> Resultado<Vec<RutaSimulable>> {
    repo::rutas_para_simular(conexion, hoy).await
}

/// Indica si un día ya tiene rutas (no canceladas): un día se planifica una sola vez.
pub async fn dia_planificado(conexion: &mut MySqlConnection, fecha: NaiveDate) -> Resultado<bool> {
    Ok(!repo::rutas_del_dia(conexion, fecha).await?.is_empty())
}

/// Paradas de una ruta en su orden.
pub async fn paradas_de_ruta(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
) -> Resultado<Vec<ParadaSimulable>> {
    Ok(repo::paradas_de_ruta(conexion, ruta_id)
        .await?
        .into_iter()
        .map(|p| ParadaSimulable {
            punto: match (p.latitud, p.longitud) {
                (Some(la), Some(lo)) => Some(Punto::new(la, lo)),
                _ => None,
            },
            id: p.id,
            orden: p.orden,
            tipo: p.tipo,
            orden_id: p.orden_id,
            estado: p.estado,
        })
        .collect())
}

/// Última posición guardada de una ruta, para retomarla tras un corte (RNF-08).
pub async fn ultima_posicion(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
) -> Resultado<Option<Punto>> {
    Ok(repo::ultima_posicion_de_ruta(conexion, ruta_id)
        .await?
        .map(|(_, la, lo)| Punto::new(la, lo)))
}

/// Planifica un día solo con las órdenes de `solo` (las que toca el simulador, D-08).
pub async fn planificar_solo(
    conexion: &mut MySqlConnection,
    fecha: NaiveDate,
    solo: &std::collections::BTreeSet<u64>,
) -> Resultado<ResumenPlanificacion> {
    crate::planificacion::planificar_con(conexion, fecha, None, Some(solo)).await
}

/// Cuentas de los clientes con entrega pendiente durante todo el reparto si el umbral es 0, o
/// con menos de `reparto.paradas_ver_posicion` paradas antes si es positivo (RF-135, RN-26, PI-109).
/// Reciben la posición por el canal de eventos. Sin sesión, cualquiera con el número la ve en
/// el seguimiento público ([`crate::directo`], PI-110).
pub async fn clientes_que_ven_la_ruta(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
) -> Resultado<Vec<u64>> {
    let pendientes: Vec<_> = repo::paradas_de_ruta(conexion, ruta_id)
        .await?
        .into_iter()
        .filter(|p| p.estado == "pendiente")
        .collect();
    let umbral = crate::directo::umbral(conexion).await?;
    let mut clientes = Vec::new();
    for (antes, p) in pendientes.iter().enumerate() {
        if !crate::directo::se_ve(true, u32::try_from(antes).unwrap_or(u32::MAX), umbral) {
            break;
        }
        if p.tipo != "entrega" {
            continue;
        }
        let Some(orden_id) = p.orden_id else {
            continue;
        };
        if let Some(cliente) = envios::interfaz::cliente_de_orden(conexion, orden_id).await?
            && !clientes.contains(&cliente)
        {
            clientes.push(cliente);
        }
    }
    Ok(clientes)
}

impl crate::servicio::ServicioReparto {
    /// Indica si el actor ve la posición de las furgonetas de Logística
    /// (`reparto.posiciones_ver`). Lo usa el canal de eventos para repartir las posiciones.
    pub async fn ve_posiciones(&self, actor: &ident::permisos::Sujeto) -> Resultado<bool> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = crate::servicio::Contexto::leer(&mut conexion).await?;
        Ok(ctx.puede(actor, crate::permiso::POSICIONES_VER))
    }

    /// Indica si el actor consulta las rutas de Logística (`reparto.rutas_ver`).
    pub async fn ve_rutas(&self, actor: &ident::permisos::Sujeto) -> Resultado<bool> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = crate::servicio::Contexto::leer(&mut conexion).await?;
        Ok(ctx.puede(actor, crate::permiso::RUTAS_VER))
    }
}
