//! Envíos nuevos a mitad de ruta y cambios de paradas a mano (§2.4 del plan; RF-132, RN-25,
//! PI-107, PI-108; ADR-0023).
//!
//! - **Inserción automática** ([`crate::interfaz::insertar_orden`], la usará el simulador): con
//!   rutas en marcha (en curso, o planificadas para hoy) y la orden lista en el centro (o pendiente de recogida), busca en cada
//!   ruta el hueco que menos la alarga y se queda con la mejor. Si queda fuera de ruta en todas
//!   (otra zona, o alarga más de `reparto.fuera_ruta_pct` % o de `reparto.fuera_ruta_km` km) o no
//!   hay rutas, deja una **decisión pendiente** para quien tiene `reparto.rutas_modificar`.
//! - **Decisiones**: aceptar la orden en una ruta (aunque quede fuera de ruta, RN-25) o pasarla al
//!   día siguiente, donde la recoge la planificación.
//! - **Añadir y mover paradas a mano** (RF-132): se comprueba que tiene sentido, se avisa si queda
//!   fuera de ruta sin impedirlo (RN-25) y se avisa al repartidor (PI-107).
//!
//! Una parada que queda fuera de ruta abre una alerta `fuera_de_ruta` (RF-41).

use chrono::Utc;
use envios::interfaz::{self as envios_if, Estado, OrigenCambio, TipoOrden};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, Punto};
use crate::permiso;
use crate::planificacion::{centro_logistico, situar};
use crate::repositorio::{self as repo, FilaDecision, FilaRuta, NuevaParada};
use crate::rutas::{self, Ruta, vista_ruta};
use crate::servicio::{
    self, Contexto, ENTIDAD_PARADA, ServicioReparto, avisar_a_logistica, avisar_repartidor, denegar,
};

/// Suceso del aviso al repartidor cuando cambia su ruta (PI-107).
pub const EVENTO_CAMBIO_RUTA: &str = "reparto.ruta_cambiada";
/// Suceso del aviso de una decisión pendiente (RN-25).
pub const EVENTO_DECISION: &str = "reparto.decision_pendiente";
/// Suceso del aviso de una alerta (RF-41).
pub const EVENTO_ALERTA: &str = "reparto.alerta";
/// Entidad de la auditoría.
pub const ENTIDAD_DECISION: &str = "decision";

/// Qué ha pasado al intentar meter una orden en una ruta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResultadoInsercion {
    /// Entra en la ruta; `fuera_de_ruta` si se avisó pero se permitió (RN-25).
    Insertada {
        ruta_id: u64,
        parada_id: u64,
        fuera_de_ruta: bool,
    },
    /// Queda pendiente de que alguien decida (RN-25, PI-108).
    Pendiente { decision_id: u64 },
    /// Ya tenía una decisión pendiente o una parada: no se hace nada.
    SinCambios,
}

/// Decisión vista desde fuera.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    pub id: u64,
    pub orden_id: u64,
    pub orden_codigo: Option<String>,
    pub ruta_propuesta_id: Option<u64>,
    pub coste_m: Option<u32>,
    pub coste_pct: Option<f64>,
    pub motivo: String,
    /// `pendiente`, `aceptada` o `pospuesta`.
    pub estado: String,
    pub creada_en: chrono::DateTime<Utc>,
}

/// Lo que sale de añadir una parada a mano.
#[derive(Debug, Clone, PartialEq)]
pub struct ParadaAnadida {
    pub ruta: Ruta,
    /// Se avisa pero se permite (RN-25, PI-108).
    pub fuera_de_ruta: bool,
}

/// Lo que hay que llevar a una ruta para una orden: tipo de parada, paquetes, punto, peso y zona.
struct Carga {
    tipo: &'static str,
    accion: &'static str,
    paquetes: Vec<u64>,
    punto: Punto,
    zona_id: Option<u64>,
    /// Estado de la orden antes de entrar en la ruta.
    estado: Estado,
}

/// Qué lleva una orden si está lista en el centro o pendiente de recogida; si no, 409.
async fn carga_de_orden(conexion: &mut MySqlConnection, orden_id: u64) -> Resultado<Carga> {
    let destino = envios_if::destino_de_orden(conexion, orden_id)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("orden de envío".into()))?;
    if !repo::paradas_pendientes_de_orden(conexion, orden_id)
        .await?
        .is_empty()
    {
        return Err(ErrorNucleo::Conflicto(
            "la orden ya tiene una parada pendiente en una ruta".into(),
        ));
    }
    let (almacen_id, _) = centro_logistico(conexion).await?;
    let listos: Vec<(u64, Option<u32>)> = envios_if::paquetes_listos(conexion, almacen_id)
        .await?
        .into_iter()
        .filter(|p| p.orden_id == orden_id)
        .map(|p| (p.paquete_id, p.peso_g))
        .collect();
    let (tipo, accion, paquetes, sitio) = if !listos.is_empty() {
        ("entrega", "entregar", listos, &destino.destino)
    } else if envios_if::ordenes_por_recoger(conexion)
        .await?
        .contains(&orden_id)
    {
        let sitio = destino
            .recogidas
            .first()
            .ok_or_else(|| ErrorNucleo::Conflicto("la orden no tiene dónde recogerla".into()))?;
        (
            if destino.tipo == TipoOrden::Devolucion {
                "recogida_devolucion"
            } else {
                "recogida"
            },
            "recoger",
            envios_if::paquetes_de_orden(conexion, orden_id).await?,
            sitio,
        )
    } else {
        return Err(ErrorNucleo::Conflicto(
            "la orden no está lista en el centro ni pendiente de recogida".into(),
        ));
    };
    let (punto, zona_id) = situar(conexion, &sitio.codigo_postal, orden_id)
        .await?
        .ok_or_else(|| {
            ErrorNucleo::Conflicto(format!(
                "el código postal {} no está en la tabla de códigos postales",
                sitio.codigo_postal
            ))
        })?;
    Ok(Carga {
        tipo,
        accion,
        paquetes: paquetes.into_iter().map(|p| p.0).collect(),
        punto,
        zona_id,
        estado: destino.estado,
    })
}

/// Mejor hueco de una ruta para un punto: `(posición entre las pendientes, inserción)`.
async fn hueco_en(
    conexion: &mut MySqlConnection,
    ruta: &FilaRuta,
    punto: Punto,
) -> Resultado<dominio::Insercion> {
    let enrutador = servicio::enrutador(conexion).await?;
    let (_, centro) = centro_logistico(conexion).await?;
    let paradas = repo::paradas_de_ruta(conexion, ruta.id).await?;
    let desde = paradas
        .iter()
        .filter(|p| p.estado == "completada" || p.estado == "fallida")
        .max_by_key(|p| (p.hora_real, p.orden))
        .and_then(|p| Some(Punto::new(p.latitud?, p.longitud?)))
        .unwrap_or(centro);
    let pendientes: Vec<Punto> = paradas
        .iter()
        .filter(|p| p.estado == "pendiente")
        .map(|p| {
            Punto::new(
                p.latitud.unwrap_or(desde.latitud),
                p.longitud.unwrap_or(desde.longitud),
            )
        })
        .collect();
    Ok(dominio::mejor_insercion(
        desde,
        &pendientes,
        centro,
        punto,
        &enrutador,
    ))
}

/// Mete la parada de una orden en una ruta en la posición dada, cambia el estado de la orden,
/// recalcula la ruta, avisa al repartidor y, si queda fuera de ruta, abre una alerta.
#[allow(clippy::too_many_arguments)]
async fn meter_en_ruta(
    conexion: &mut MySqlConnection,
    ruta: &FilaRuta,
    orden_id: u64,
    carga: &Carga,
    posicion: usize,
    fuera_de_ruta: bool,
    anadida_por: Option<u64>,
    origen: OrigenCambio,
) -> Resultado<u64> {
    let paradas = repo::paradas_de_ruta(conexion, ruta.id).await?;
    let pendientes: Vec<_> = paradas.iter().filter(|p| p.estado == "pendiente").collect();
    let numero = match pendientes.get(posicion) {
        Some(p) => p.orden,
        None => paradas.iter().map(|p| p.orden).max().unwrap_or(0) + 1,
    };
    repo::hacer_hueco(conexion, ruta.id, numero).await?;
    let parada_id = repo::crear_parada(
        conexion,
        &NuevaParada {
            ruta_id: ruta.id,
            orden: numero,
            tipo: carga.tipo,
            orden_id: Some(orden_id),
            direccion_id: None,
            latitud: carga.punto.latitud,
            longitud: carga.punto.longitud,
            hora_estimada: None,
            anadida_por,
            fuera_de_ruta,
        },
        anadida_por,
    )
    .await?;
    for paquete_id in &carga.paquetes {
        repo::anadir_paquete_a_parada(conexion, parada_id, *paquete_id, carga.accion).await?;
    }
    // La orden sale con la ruta: en tránsito y, si la ruta ya está en marcha, en reparto.
    if carga.tipo == "entrega" {
        envios_if::avanzar(
            conexion,
            orden_id,
            Estado::EnTransito,
            origen,
            anadida_por,
            None,
        )
        .await?;
        if ruta.estado == "en_curso" {
            envios_if::avanzar(
                conexion,
                orden_id,
                Estado::EnReparto,
                origen,
                anadida_por,
                None,
            )
            .await?;
        }
    } else if carga.estado == Estado::Recibida {
        envios_if::avanzar(
            conexion,
            orden_id,
            Estado::RecogidaPendiente,
            origen,
            anadida_por,
            None,
        )
        .await?;
    }
    let ruta_al_dia = repo::ruta_por_id(conexion, ruta.id, false)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("ruta".into()))?;
    rutas::recalcular(conexion, &ruta_al_dia, anadida_por).await?;
    let codigo = envios_if::destino_de_orden(conexion, orden_id)
        .await?
        .map(|d| d.codigo)
        .unwrap_or_default();
    avisar_repartidor(
        conexion,
        ruta,
        EVENTO_CAMBIO_RUTA,
        "Parada nueva en tu ruta",
        &format!("Se ha añadido la orden {codigo} a tu ruta en la parada {numero}."),
    )
    .await?;
    if fuera_de_ruta {
        let clave = format!("fuera-parada-{parada_id}");
        if repo::crear_alerta(conexion, ruta.id, "fuera_de_ruta", None, &clave)
            .await?
            .is_some()
        {
            avisar_a_logistica(
                conexion,
                permiso::ALERTAS_GESTIONAR,
                EVENTO_ALERTA,
                "Parada fuera de ruta",
                &format!("La orden {codigo} se ha añadido fuera de ruta (RN-25)."),
                ("reparto_ruta", ruta.id),
            )
            .await?;
        }
    }
    Ok(parada_id)
}

/// Umbrales de fuera de ruta (PI-108).
async fn umbrales(conexion: &mut MySqlConnection) -> Resultado<(f64, f64)> {
    Ok((
        servicio::parametro_f64(conexion, "reparto.fuera_ruta_pct", 15.0).await?,
        servicio::parametro_f64(conexion, "reparto.fuera_ruta_km", 5.0).await?,
    ))
}

/// Inserción automática de una orden en las rutas de hoy en marcha (§2.4). Sin comprobar
/// permisos.
pub(crate) async fn insertar_orden_en(
    conexion: &mut MySqlConnection,
    orden_id: u64,
    usuario_id: Option<u64>,
) -> Resultado<ResultadoInsercion> {
    if repo::decision_pendiente_de_orden(conexion, orden_id).await?
        || !repo::paradas_pendientes_de_orden(conexion, orden_id)
            .await?
            .is_empty()
    {
        return Ok(ResultadoInsercion::SinCambios);
    }
    let carga = carga_de_orden(conexion, orden_id).await?;
    let hoy = Utc::now().date_naive();
    let mut mejor: Option<(FilaRuta, dominio::Insercion)> = None;
    for ruta in repo::rutas_en_marcha(conexion, hoy).await? {
        let i = hueco_en(conexion, &ruta, carga.punto).await?;
        if mejor.as_ref().is_none_or(|(_, m)| i.coste_m < m.coste_m) {
            mejor = Some((ruta, i));
        }
    }
    let (max_pct, max_km) = umbrales(conexion).await?;
    let motivo = match &mejor {
        Some((ruta, i))
            if !dominio::fuera_de_ruta(i, ruta.zona_id, carga.zona_id, max_pct, max_km) =>
        {
            let parada_id = meter_en_ruta(
                conexion,
                ruta,
                orden_id,
                &carga,
                i.posicion,
                false,
                None,
                OrigenCambio::Sistema,
            )
            .await?;
            return Ok(ResultadoInsercion::Insertada {
                ruta_id: ruta.id,
                parada_id,
                fuera_de_ruta: false,
            });
        }
        Some((_, i)) => format!(
            "Fuera de ruta en todas las rutas en marcha: la mejor alarga {:.1} km ({:.0} %)",
            i.coste_m / 1000.0,
            i.coste_pct
        ),
        None => "No hay rutas en marcha hoy".to_string(),
    };
    let decision_id = repo::crear_decision(
        conexion,
        orden_id,
        mejor.as_ref().map(|(r, _)| r.id),
        mejor.as_ref().map(|(_, i)| i.coste_m.round() as u32),
        mejor.as_ref().map(|(_, i)| i.coste_pct),
        &motivo,
        usuario_id,
    )
    .await?;
    avisar_a_logistica(
        conexion,
        permiso::RUTAS_MODIFICAR,
        EVENTO_DECISION,
        "Envío pendiente de decidir",
        &format!("{motivo}. Acéptalo en una ruta o pásalo a mañana (RN-25)."),
        ("reparto_decision", decision_id),
    )
    .await?;
    Ok(ResultadoInsercion::Pendiente { decision_id })
}

/// Vista de una decisión con el código de su orden.
async fn vista_decision(conexion: &mut MySqlConnection, f: FilaDecision) -> Resultado<Decision> {
    let orden_codigo = envios_if::destino_de_orden(conexion, f.orden_id)
        .await?
        .map(|d| d.codigo);
    Ok(Decision {
        id: f.id,
        orden_id: f.orden_id,
        orden_codigo,
        ruta_propuesta_id: f.ruta_propuesta_id,
        coste_m: f.coste_m,
        coste_pct: f.coste_pct,
        motivo: f.motivo,
        estado: f.estado,
        creada_en: f.creado_en,
    })
}

impl ServicioReparto {
    /// Decisiones (permiso `reparto.rutas_ver`): las pendientes, o todas las recientes.
    pub async fn listar_decisiones(
        &self,
        actor: &Sujeto,
        solo_pendientes: bool,
    ) -> Resultado<Vec<Decision>> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        if !ctx.ve_listado(actor, permiso::RUTAS_VER)? {
            return Ok(Vec::new());
        }
        let mut lista = Vec::new();
        for f in repo::listar_decisiones(&mut conexion, solo_pendientes).await? {
            lista.push(vista_decision(&mut conexion, f).await?);
        }
        Ok(lista)
    }

    /// Acepta una decisión pendiente metiendo la orden en una ruta (la propuesta o la indicada),
    /// aunque quede fuera de ruta (RN-25). Permiso `reparto.rutas_modificar`.
    pub async fn aceptar_decision(
        &self,
        actor: &Sujeto,
        id: u64,
        ruta_id: Option<u64>,
    ) -> Resultado<ParadaAnadida> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RUTAS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_DECISION,
                Some(id),
                json!({ "aceptar": ruta_id }),
                permiso::RUTAS_MODIFICAR,
            )
            .await);
        }
        let decision = repo::decision_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("decisión".into()))?;
        if decision.estado != "pendiente" {
            return Err(ErrorNucleo::Conflicto(
                "la decisión ya está resuelta".into(),
            ));
        }
        let ruta_id = ruta_id.or(decision.ruta_propuesta_id).ok_or_else(|| {
            ErrorNucleo::validacion("ruta_id", "no hay ruta propuesta: indica una")
        })?;
        let anadida = anadir_en(&mut tx, ruta_id, decision.orden_id, actor.usuario_id).await?;
        repo::resolver_decision(&mut tx, id, "aceptada", actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(Some(actor.usuario_id), Accion::Modificacion, ENTIDAD_DECISION, id)
                .con_despues(json!({ "estado": "aceptada", "ruta_id": ruta_id, "fuera_de_ruta": anadida.fuera_de_ruta })),
        )
        .await?;
        tx.commit().await?;
        Ok(anadida)
    }

    /// Pasa una decisión pendiente al día siguiente: la orden se queda esperando a la
    /// planificación (permiso `reparto.rutas_modificar`).
    pub async fn posponer_decision(&self, actor: &Sujeto, id: u64) -> Resultado<Decision> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RUTAS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_DECISION,
                Some(id),
                json!({ "posponer": true }),
                permiso::RUTAS_MODIFICAR,
            )
            .await);
        }
        let decision = repo::decision_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("decisión".into()))?;
        if decision.estado != "pendiente" {
            return Err(ErrorNucleo::Conflicto(
                "la decisión ya está resuelta".into(),
            ));
        }
        repo::resolver_decision(&mut tx, id, "pospuesta", actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Modificacion,
                ENTIDAD_DECISION,
                id,
            )
            .con_despues(json!({ "estado": "pospuesta" })),
        )
        .await?;
        let fila = repo::decision_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("decisión".into()))?;
        let vista = vista_decision(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(vista)
    }

    /// Añade a mano la parada de una orden a una ruta planificada o en curso, en el hueco que
    /// menos la alarga (RF-132). Si queda fuera de ruta se avisa sin impedirlo (RN-25). Permiso
    /// `reparto.rutas_modificar`.
    pub async fn anadir_parada(
        &self,
        actor: &Sujeto,
        ruta_id: u64,
        orden_id: u64,
    ) -> Resultado<ParadaAnadida> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RUTAS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_PARADA,
                None,
                json!({ "ruta_id": ruta_id, "orden_id": orden_id }),
                permiso::RUTAS_MODIFICAR,
            )
            .await);
        }
        let anadida = anadir_en(&mut tx, ruta_id, orden_id, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(Some(actor.usuario_id), Accion::Alta, ENTIDAD_PARADA, ruta_id)
                .con_despues(json!({ "ruta_id": ruta_id, "orden_id": orden_id, "fuera_de_ruta": anadida.fuera_de_ruta })),
        )
        .await?;
        tx.commit().await?;
        Ok(anadida)
    }

    /// Mueve una parada pendiente a otra posición de su ruta (RF-132) y avisa al repartidor
    /// (PI-107). Permiso `reparto.rutas_modificar`. 409 si la parada no está pendiente o la ruta
    /// está cerrada; 422 si la posición no existe.
    pub async fn mover_parada(
        &self,
        actor: &Sujeto,
        parada_id: u64,
        orden: u16,
    ) -> Resultado<Ruta> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RUTAS_MODIFICAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_PARADA,
                Some(parada_id),
                json!({ "orden": orden }),
                permiso::RUTAS_MODIFICAR,
            )
            .await);
        }
        let parada = repo::parada_por_id(&mut tx, parada_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("parada".into()))?;
        let ruta = repo::ruta_por_id(&mut tx, parada.ruta_id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("ruta".into()))?;
        if ruta.estado != "planificada" && ruta.estado != "en_curso" {
            return Err(ErrorNucleo::Conflicto("la ruta ya está cerrada".into()));
        }
        if parada.estado != "pendiente" {
            return Err(ErrorNucleo::Conflicto(
                "solo se mueve una parada pendiente".into(),
            ));
        }
        let paradas = repo::paradas_de_ruta(&mut tx, ruta.id).await?;
        let pendientes: Vec<u16> = paradas
            .iter()
            .filter(|p| p.estado == "pendiente")
            .map(|p| p.orden)
            .collect();
        if !pendientes.contains(&orden) {
            return Err(ErrorNucleo::validacion(
                "orden",
                "debe ser la posición de otra parada pendiente de la ruta",
            ));
        }
        if orden != parada.orden {
            repo::mover_parada(&mut tx, ruta.id, parada_id, parada.orden, orden).await?;
            rutas::recalcular(&mut tx, &ruta, Some(actor.usuario_id)).await?;
            avisar_repartidor(
                &mut tx,
                &ruta,
                EVENTO_CAMBIO_RUTA,
                "Cambio de orden en tu ruta",
                &format!("La parada {} pasa a ser la {orden}.", parada.orden),
            )
            .await?;
            auditoria::registrar(
                &mut tx,
                &ctx.apunte(
                    Some(actor.usuario_id),
                    Accion::Modificacion,
                    ENTIDAD_PARADA,
                    parada_id,
                )
                .con_antes(json!({ "orden": parada.orden }))
                .con_despues(json!({ "orden": orden })),
            )
            .await?;
        }
        let fila = repo::ruta_por_id(&mut tx, ruta.id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("ruta".into()))?;
        let vista = vista_ruta(&mut tx, fila).await?;
        tx.commit().await?;
        Ok(vista)
    }
}

/// Añade a mano una orden a una ruta en el mejor hueco, avisando si queda fuera de ruta.
async fn anadir_en(
    conexion: &mut MySqlConnection,
    ruta_id: u64,
    orden_id: u64,
    usuario_id: u64,
) -> Resultado<ParadaAnadida> {
    let ruta = repo::ruta_por_id(conexion, ruta_id, true)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("ruta".into()))?;
    if ruta.estado != "planificada" && ruta.estado != "en_curso" {
        return Err(ErrorNucleo::Conflicto(
            "solo se añaden paradas a una ruta planificada o en curso".into(),
        ));
    }
    let carga = carga_de_orden(conexion, orden_id).await?;
    let i = hueco_en(conexion, &ruta, carga.punto).await?;
    let (max_pct, max_km) = umbrales(conexion).await?;
    let fuera = dominio::fuera_de_ruta(&i, ruta.zona_id, carga.zona_id, max_pct, max_km);
    meter_en_ruta(
        conexion,
        &ruta,
        orden_id,
        &carga,
        i.posicion,
        fuera,
        Some(usuario_id),
        OrigenCambio::Panel,
    )
    .await?;
    let fila = repo::ruta_por_id(conexion, ruta_id, false)
        .await?
        .ok_or_else(|| ErrorNucleo::NoEncontrado("ruta".into()))?;
    Ok(ParadaAnadida {
        ruta: vista_ruta(conexion, fila).await?,
        fuera_de_ruta: fuera,
    })
}
