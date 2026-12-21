//! Un paso del simulador (ADR-0023). Recibe la hora como argumento para poder probarlo sin
//! esperas reales; el bucle del servidor le pasa la hora real cada dos segundos.
//!
//! En cada paso, si está encendido:
//! 1. **Almacén:** las órdenes recibidas que salen del almacén pasan a «en preparación» y, pasado
//!    el tiempo de preparación, quedan preparadas. Si el día ya está planificado, entran en una
//!    ruta en marcha o se deja una decisión a Logística (`reparto::interfaz::insertar_orden`).
//! 2. **Planificación:** si el día no tiene rutas y hay algo listo, a su hora (ver [`agenda`]).
//! 3. **Salida:** las rutas planificadas por el sistema se inician a su hora.
//! 4. **Furgonetas:** avanzan hacia la parada siguiente; al llegar esperan el tiempo de servicio y
//!    registran el intento; sin paradas pendientes vuelven al centro y cierran la ruta.
//!
//! Respeta lo que hacen las personas: una orden en incidencia o cancelada no se toca, y cualquier
//! cambio a mano en una ruta (su versión sube) hace que el simulador vuelva a leer sus paradas.
//! Las rutas que lleva una persona (planificadas en «Rutas» o iniciadas desde la aplicación del
//! repartidor) no las atiende el simulador: solo **simula la posición** de su furgoneta (no hay
//! GPS real, RF-40, RF-48), que avanza hasta la parada siguiente y espera allí a que el
//! repartidor registre la entrega. Así el cliente ve el mapa (RF-135) sin que el simulador
//! entregue nada por su cuenta, ni toque los pedidos de antes de encenderlo (D-08).

use std::collections::{BTreeSet, HashMap};

use chrono::{DateTime, Duration, Utc};
use envios::interfaz::{self as envios_if, Estado, OrdenSimulable, OrigenCambio, TipoOrden};
use nucleo::eventos::{BusEventos, EventoDominio};
use nucleo::{ErrorNucleo, Resultado};
use reparto::interfaz::{self as reparto_if, ParadaSimulable, Punto, RutaSimulable};
use serde_json::json;
use sqlx::MySqlPool;

use crate::agenda;
use crate::movimiento;
use crate::parametros::Parametros;

/// Tipo del suceso con la posición de una furgoneta en el canal de eventos (`reparto/posicion`).
pub const SUCESO_POSICION: &str = "posicion";

/// Salto máximo de tiempo real entre dos pasos: tras una pausa larga del servidor la furgoneta no
/// se teletransporta.
const SALTO_MAXIMO_S: f64 = 30.0;

/// Cada cuánto se reintenta meter en una ruta una orden que no ha entrado.
const REINTENTO_INSERCION_S: i64 = 30;

/// Cada cuánto se reintenta planificar si ha fallado (por ejemplo, sin furgonetas libres).
const REINTENTO_PLANIFICACION_S: i64 = 60;

/// Lo que ha hecho un paso (para las pruebas y el registro).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResumenPaso {
    /// Estaba encendido.
    pub activo: bool,
    pub a_preparacion: Vec<u64>,
    pub preparadas: Vec<u64>,
    /// Órdenes metidas en una ruta en marcha o dejadas como decisión.
    pub insertadas: Vec<u64>,
    /// Rutas creadas al planificar.
    pub planificadas: Vec<u64>,
    pub iniciadas: Vec<u64>,
    /// Paradas atendidas: `(parada, resultado)`.
    pub intentos: Vec<(u64, String)>,
    pub cerradas: Vec<u64>,
}

/// Furgoneta en memoria.
#[derive(Debug, Clone)]
struct Movil {
    vehiculo_id: u64,
    version: u32,
    paradas: Vec<ParadaSimulable>,
    posicion: Punto,
    /// Parada en la que está y hasta cuándo dura el servicio.
    en_parada: Option<(u64, DateTime<Utc>)>,
    guardada_en: Option<DateTime<Utc>>,
    /// Clientes que ven la furgoneta (RN-26, [PROVISIONAL · PI-110]).
    clientes: Vec<u64>,
}

impl Movil {
    /// Primera parada pendiente, en su orden.
    fn siguiente(&self) -> Option<&ParadaSimulable> {
        self.paradas
            .iter()
            .filter(|p| p.estado == "pendiente")
            .min_by_key(|p| p.orden)
    }
}

/// Estado del simulador entre pasos (solo en memoria: tras un corte se rehace desde la BD).
pub struct Simulador {
    pool: MySqlPool,
    eventos: Option<BusEventos>,
    azar: Box<dyn FnMut() -> f64 + Send>,
    ultimo_paso: Option<DateTime<Utc>>,
    moviles: HashMap<u64, Movil>,
    /// Cuándo se vio por primera vez cada ruta planificada: referencia de su salida.
    vistas: HashMap<u64, DateTime<Utc>>,
    /// Órdenes que no han entrado en una ruta: cuándo volver a intentarlo.
    reintentos: HashMap<u64, DateTime<Utc>>,
    reintento_planificacion: Option<DateTime<Utc>>,
}

/// Número al azar en `[0, 1)` con `getrandom`.
fn azar_del_sistema() -> f64 {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        return 1.0;
    }
    (u64::from_le_bytes(b) >> 11) as f64 / (1u64 << 53) as f64
}

impl Simulador {
    pub fn new(pool: MySqlPool) -> Self {
        Self {
            pool,
            eventos: None,
            azar: Box::new(azar_del_sistema),
            ultimo_paso: None,
            moviles: HashMap::new(),
            vistas: HashMap::new(),
            reintentos: HashMap::new(),
            reintento_planificacion: None,
        }
    }

    /// Empuja las posiciones por el canal de eventos (RNF-12).
    pub fn con_eventos(mut self, eventos: BusEventos) -> Self {
        self.eventos = Some(eventos);
        self
    }

    /// Cambia el azar (pruebas): devuelve números en `[0, 1)`; ausente si es menor que
    /// `simulador.prob_ausente`.
    pub fn con_azar(mut self, azar: impl FnMut() -> f64 + Send + 'static) -> Self {
        self.azar = Box::new(azar);
        self
    }

    /// Posición en memoria de la furgoneta de una ruta.
    pub fn posicion(&self, ruta_id: u64) -> Option<Punto> {
        self.moviles.get(&ruta_id).map(|m| m.posicion)
    }

    /// Da un paso con la hora `ahora`.
    pub async fn paso(&mut self, ahora: DateTime<Utc>) -> Resultado<ResumenPaso> {
        let mut resumen = ResumenPaso::default();
        let p = {
            let mut c = self.pool.acquire().await?;
            Parametros::leer(&mut c).await?
        };
        let Some(desde) = p.desde.filter(|_| p.activo) else {
            // Apagado: se olvida todo; al encenderlo se rehace desde la BD.
            self.ultimo_paso = None;
            self.moviles.clear();
            self.vistas.clear();
            return Ok(resumen);
        };
        resumen.activo = true;
        let dt_real = self
            .ultimo_paso
            .map(|u| ((ahora - u).num_milliseconds() as f64 / 1000.0).clamp(0.0, SALTO_MAXIMO_S))
            .unwrap_or(0.0);
        self.ultimo_paso = Some(ahora);
        let hoy = agenda::dia(ahora);

        let ordenes = {
            let mut c = self.pool.acquire().await?;
            envios_if::ordenes_simulables(&mut c, desde).await?
        };
        let planificado = {
            let mut c = self.pool.acquire().await?;
            reparto_if::dia_planificado(&mut c, hoy).await?
        };
        self.almacen(&p, ahora, &ordenes, planificado, &mut resumen)
            .await?;
        if !planificado {
            self.planificar(&p, ahora, &ordenes, &mut resumen).await?;
        }
        let rutas = {
            let mut c = self.pool.acquire().await?;
            reparto_if::rutas_para_simular(&mut c, hoy).await?
        };
        self.moviles
            .retain(|id, _| rutas.iter().any(|r| r.id == *id && r.estado == "en_curso"));
        self.vistas
            .retain(|id, _| rutas.iter().any(|r| r.id == *id));
        for ruta in &rutas {
            let de_una_persona = lleva_una_persona(ruta);
            let resultado = match ruta.estado.as_str() {
                // Una ruta planificada por una persona sale cuando ella la inicia.
                "planificada" if ruta.creado_por.is_none() => {
                    self.salir(&p, ahora, ruta, &mut resumen).await
                }
                "en_curso" => {
                    self.mover(&p, ahora, dt_real, ruta, de_una_persona, &mut resumen)
                        .await
                }
                _ => Ok(()),
            };
            if let Err(error) = resultado {
                // Se vuelve a leer la ruta en el paso siguiente.
                tracing::warn!(%error, ruta = ruta.id, "simulador: fallo en una ruta");
                self.moviles.remove(&ruta.id);
            }
        }
        Ok(resumen)
    }

    /// Paso 1: preparación en el almacén y entrada en las rutas del día ya planificado.
    async fn almacen(
        &mut self,
        p: &Parametros,
        ahora: DateTime<Utc>,
        ordenes: &[OrdenSimulable],
        planificado: bool,
        resumen: &mut ResumenPaso,
    ) -> Resultado<()> {
        let preparacion = agenda::dividir(
            Duration::seconds((p.minutos_preparacion * 60.0).round() as i64),
            p.velocidad,
        );
        for o in ordenes {
            let entrega_del_almacen = o.tipo == TipoOrden::Entrega && o.desde_almacen;
            if entrega_del_almacen && o.estado == Estado::Recibida {
                let mut tx = self.pool.begin().await?;
                envios_if::avanzar(
                    &mut tx,
                    o.id,
                    Estado::EnPreparacion,
                    OrigenCambio::Sistema,
                    None,
                    None,
                )
                .await?;
                tx.commit().await?;
                resumen.a_preparacion.push(o.id);
                continue;
            }
            if entrega_del_almacen
                && o.estado == Estado::EnPreparacion
                && !o.preparada
                && ahora - o.cambiada_en >= preparacion
            {
                let mut tx = self.pool.begin().await?;
                envios_if::marcar_preparada(&mut tx, o.id).await?;
                if planificado && insertar(&mut tx, o.id).await? {
                    resumen.insertadas.push(o.id);
                }
                tx.commit().await?;
                resumen.preparadas.push(o.id);
                continue;
            }
            // Lo que está listo y no ha entrado en ninguna ruta: preparado antes de planificar
            // pero fuera del plan, recogido al vendedor y ya en el centro, o por recoger.
            if planificado && listo(o) {
                if self.reintentos.get(&o.id).is_some_and(|r| ahora < *r) {
                    continue;
                }
                self.reintentos
                    .insert(o.id, ahora + Duration::seconds(REINTENTO_INSERCION_S));
                let mut tx = self.pool.begin().await?;
                let metida = insertar(&mut tx, o.id).await?;
                tx.commit().await?;
                if metida {
                    resumen.insertadas.push(o.id);
                }
            }
        }
        self.reintentos
            .retain(|id, _| ordenes.iter().any(|o| o.id == *id));
        Ok(())
    }

    /// Paso 2: planificación del día con lo que esté listo, a su hora.
    async fn planificar(
        &mut self,
        p: &Parametros,
        ahora: DateTime<Utc>,
        ordenes: &[OrdenSimulable],
        resumen: &mut ResumenPaso,
    ) -> Resultado<()> {
        let listas: Vec<&OrdenSimulable> = ordenes.iter().filter(|o| listo(o)).collect();
        // Lo listo desde antes marca la hora: así un corte del servidor no retrasa el plan.
        let Some(listo_desde) = listas.iter().map(|o| o.cambiada_en).min() else {
            return Ok(());
        };
        if ahora < agenda::momento_de_planificar(listo_desde, p.hora_planificacion, p.velocidad)
            || self.reintento_planificacion.is_some_and(|r| ahora < r)
        {
            return Ok(());
        }
        let solo: BTreeSet<u64> = listas.iter().map(|o| o.id).collect();
        let mut tx = self.pool.begin().await?;
        match reparto_if::planificar_solo(&mut tx, agenda::dia(ahora), &solo).await {
            Ok(plan) => {
                tx.commit().await?;
                self.reintento_planificacion = None;
                for ruta in &plan.rutas {
                    self.vistas.insert(*ruta, ahora);
                }
                tracing::info!(
                    rutas = plan.rutas.len(),
                    paradas = plan.paradas,
                    "simulador: día planificado"
                );
                resumen.planificadas.extend(plan.rutas);
            }
            Err(ErrorNucleo::Conflicto(motivo)) => {
                // Sin furgonetas, sin almacén… Se reintenta más tarde; no es un fallo del paso.
                tracing::info!(%motivo, "simulador: no se ha podido planificar");
                self.reintento_planificacion =
                    Some(ahora + Duration::seconds(REINTENTO_PLANIFICACION_S));
            }
            Err(e) => return Err(e),
        }
        Ok(())
    }

    /// Paso 3: una ruta planificada por el sistema sale a su hora.
    async fn salir(
        &mut self,
        p: &Parametros,
        ahora: DateTime<Utc>,
        ruta: &RutaSimulable,
        resumen: &mut ResumenPaso,
    ) -> Resultado<()> {
        let vista = *self.vistas.entry(ruta.id).or_insert(ahora);
        if ahora
            < agenda::momento_de_salida(vista, p.hora_planificacion, p.hora_salida, p.velocidad)
        {
            return Ok(());
        }
        let mut tx = self.pool.begin().await?;
        reparto_if::iniciar_ruta(&mut tx, ruta.id).await?;
        let (_, centro) = reparto_if::centro_logistico(&mut tx).await?;
        reparto_if::registrar_posicion(&mut tx, ruta.id, centro, true).await?;
        tx.commit().await?;
        resumen.iniciadas.push(ruta.id);
        // La furgoneta se carga en el paso siguiente, ya en curso.
        Ok(())
    }

    /// Paso 4: la furgoneta de una ruta en curso avanza, atiende su parada o vuelve y cierra.
    ///
    /// Con `solo_posicion` (una ruta que lleva una persona) solo se mueve la furgoneta: al llegar a
    /// una parada espera allí a que el repartidor registre el intento, y sin paradas pendientes
    /// vuelve al centro sin cerrar la ruta, que cierra la persona.
    async fn mover(
        &mut self,
        p: &Parametros,
        ahora: DateTime<Utc>,
        dt_real: f64,
        ruta: &RutaSimulable,
        solo_posicion: bool,
        resumen: &mut ResumenPaso,
    ) -> Resultado<()> {
        let mut c = self.pool.acquire().await?;
        let (_, centro) = reparto_if::centro_logistico(&mut c).await?;
        let mut movil = match self.moviles.remove(&ruta.id) {
            Some(m) if m.version == ruta.version => m,
            anterior => {
                // Primera vez o la ruta ha cambiado (a mano, una cancelación…): se vuelve a leer.
                let posicion = match &anterior {
                    Some(m) => m.posicion,
                    None => reparto_if::ultima_posicion(&mut c, ruta.id)
                        .await?
                        .unwrap_or(centro),
                };
                let paradas = reparto_if::paradas_de_ruta(&mut c, ruta.id).await?;
                // Si sigue pendiente la parada en la que estaba, sigue el servicio.
                let en_parada = anterior.and_then(|m| m.en_parada).filter(|(id, _)| {
                    paradas
                        .iter()
                        .any(|q| q.id == *id && q.estado == "pendiente")
                });
                Movil {
                    vehiculo_id: ruta.vehiculo_id,
                    version: ruta.version,
                    clientes: reparto_if::clientes_que_ven_la_ruta(&mut c, ruta.id).await?,
                    paradas,
                    posicion,
                    en_parada,
                    guardada_en: None,
                }
            }
        };
        drop(c);

        let mut guardar = false;
        match (movil.en_parada, movil.siguiente().cloned()) {
            // En una puerta: cuando acaba el servicio, el resultado.
            (Some((parada_id, hasta)), _) => {
                if ahora >= hasta {
                    let parada = movil.paradas.iter().find(|q| q.id == parada_id).cloned();
                    let resultado = match parada {
                        Some(q) if q.tipo == "entrega" && (self.azar)() < p.prob_ausente => {
                            "ausente"
                        }
                        _ => "entregado",
                    };
                    let mut tx = self.pool.begin().await?;
                    reparto_if::registrar_intento(&mut tx, parada_id, resultado).await?;
                    tx.commit().await?;
                    resumen.intentos.push((parada_id, resultado.to_string()));
                    // La versión de la ruta ha subido: se vuelve a leer en el paso siguiente.
                    movil.en_parada = None;
                    movil.version = 0;
                }
            }
            // Hacia la parada siguiente.
            (None, Some(siguiente)) => {
                let destino = siguiente.punto.unwrap_or(movil.posicion);
                let metros = movimiento::metros_en_linea_recta(&p.enrutador, dt_real * p.velocidad);
                let antes = movil.posicion;
                let (posicion, llega) = movimiento::avanzar(movil.posicion, destino, metros);
                movil.posicion = posicion;
                if solo_posicion {
                    // Espera en la puerta a que el repartidor registre el intento (sube la
                    // versión de la ruta y se vuelve a leer). Se guarda al llegar.
                    guardar = llega && antes != posicion;
                } else if llega {
                    let servicio = agenda::dividir(
                        Duration::seconds((p.minutos_servicio * 60.0).round() as i64),
                        p.velocidad,
                    );
                    movil.en_parada = Some((siguiente.id, ahora + servicio));
                    guardar = true;
                }
            }
            // Sin paradas pendientes: vuelta al centro y cierre.
            (None, None) => {
                let metros = movimiento::metros_en_linea_recta(&p.enrutador, dt_real * p.velocidad);
                let antes = movil.posicion;
                let (posicion, llega) = movimiento::avanzar(movil.posicion, centro, metros);
                movil.posicion = posicion;
                if solo_posicion {
                    // La ruta la cierra la persona.
                    guardar = llega && antes != posicion;
                } else if llega {
                    let mut tx = self.pool.begin().await?;
                    reparto_if::registrar_posicion(&mut tx, ruta.id, centro, true).await?;
                    reparto_if::cerrar_ruta(&mut tx, ruta.id).await?;
                    tx.commit().await?;
                    resumen.cerradas.push(ruta.id);
                    self.empujar(ruta.id, &movil);
                    return Ok(());
                }
            }
        }

        let toca_guardar = movil.guardada_en.is_none_or(|g| {
            (ahora - g).num_milliseconds() as f64 / 1000.0 >= p.segundos_entre_guardados()
        });
        if guardar || toca_guardar {
            let mut tx = self.pool.begin().await?;
            reparto_if::registrar_posicion(&mut tx, ruta.id, movil.posicion, true).await?;
            tx.commit().await?;
            movil.guardada_en = Some(ahora);
        }
        self.empujar(ruta.id, &movil);
        self.moviles.insert(ruta.id, movil);
        Ok(())
    }

    /// Empuja la posición por el canal de eventos: la ve quien tiene `reparto.posiciones_ver` y,
    /// redondeada, los clientes de `clientes` ([PROVISIONAL · PI-110]).
    fn empujar(&self, ruta_id: u64, movil: &Movil) {
        let Some(eventos) = &self.eventos else {
            return;
        };
        eventos.publicar(EventoDominio::new(
            reparto::CODIGO,
            SUCESO_POSICION,
            json!({
                "ruta_id": ruta_id.to_string(),
                "vehiculo_id": movil.vehiculo_id.to_string(),
                "latitud": movil.posicion.latitud,
                "longitud": movil.posicion.longitud,
                "clientes": movil.clientes.iter().map(u64::to_string).collect::<Vec<_>>(),
            }),
        ));
    }
}

/// La ruta la lleva una persona: la planificó alguien en «Rutas» o el repartidor la inició
/// desde su aplicación. El simulador no registra intentos en ella; solo mueve la furgoneta.
pub fn lleva_una_persona(ruta: &RutaSimulable) -> bool {
    ruta.creado_por.is_some() || ruta.iniciada_desde.as_deref() == Some("app_repartidor")
}

/// Lo que puede salir en una ruta: preparado en el almacén, recogido y ya en el centro, o por
/// recoger en el vendedor o en el comprador.
fn listo(o: &OrdenSimulable) -> bool {
    match o.estado {
        Estado::EnPreparacion => o.preparada,
        Estado::Recogida => o.tipo == TipoOrden::Entrega,
        Estado::Recibida => !o.desde_almacen,
        _ => false,
    }
}

/// Intenta meter una orden en una ruta en marcha (o deja una decisión). `false` si no estaba lista
/// (por ejemplo, el paquete aún viaja en la furgoneta) o ya estaba en una ruta. Va en un punto de
/// guardado: si no entra, no queda nada a medias.
async fn insertar(tx: &mut sqlx::Transaction<'_, sqlx::MySql>, orden_id: u64) -> Resultado<bool> {
    let mut punto = sqlx::Acquire::begin(&mut **tx).await?;
    match reparto_if::insertar_orden(&mut punto, orden_id).await {
        Ok(r) => {
            punto.commit().await?;
            Ok(r != reparto::insercion::ResultadoInsercion::SinCambios)
        }
        Err(ErrorNucleo::Conflicto(_)) => {
            punto.rollback().await?;
            Ok(false)
        }
        Err(e) => Err(e),
    }
}
