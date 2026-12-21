//! Planificación de las rutas de un día (RF-37, RF-38, RF-44, RF-47; RN-01, RN-15; PI-28, PI-29,
//! PI-31; ADR-0023).
//!
//! Toma las furgonetas disponibles (de alta, fuera del taller y con un repartidor asignado que no
//! esté ausente), los paquetes listos en el centro logístico y las recogidas pendientes (vendedor
//! y devoluciones con la vuelta pagada, RF-57), las reparte con [`dominio::planificar`] y guarda
//! las rutas con sus paradas y horas estimadas. Las órdenes que salen pasan a «en tránsito» y las
//! recogidas a «recogida pendiente», por el mismo camino que un cambio manual (ADR-0023).
//!
//! Un día se planifica una vez: lo que llegue después entra con la inserción en ruta (PR 5 del
//! plan) o al día siguiente. La mercancía recogida al vendedor pasa por el centro y sale al día
//! siguiente (plan §2.2).

use std::collections::{BTreeSet, HashMap};

use chrono::{Duration, NaiveDate, Utc};
use envios::interfaz::{self as envios_if, OrigenCambio, TipoOrden};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, Enrutador, FurgonetaDisponible, ParadaPorPlanificar, Punto};
use crate::permiso;
use crate::repositorio::{self as repo, NuevaParada, NuevaRuta};
use crate::servicio::{self, Contexto, ENTIDAD_RUTA, ServicioReparto, denegar};

/// Peso de una parada sin peso conocido (1 kg).
const PESO_DEFECTO_KG: f64 = 1.0;

/// Lo que ha salido de planificar un día.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResumenPlanificacion {
    pub fecha: Option<NaiveDate>,
    /// Rutas creadas.
    pub rutas: Vec<u64>,
    /// Paradas en total.
    pub paradas: u32,
    /// Órdenes que no caben en ninguna furgoneta: quedan para otro día.
    pub sin_hueco: Vec<u64>,
    /// Órdenes cuyo código postal no tiene coordenadas (D-13): hay que darlo de alta.
    pub sin_coordenadas: Vec<u64>,
}

/// Una parada candidata antes de planificar.
struct Candidata {
    orden_id: u64,
    tipo: &'static str,
    /// Paquetes con la acción (`entregar` o `recoger`).
    paquetes: Vec<u64>,
    accion: &'static str,
    punto: Punto,
    peso_kg: f64,
    zona_id: Option<u64>,
    /// Estado al que pasa la orden al planificar, si cambia.
    pasa_a: Option<envios_if::Estado>,
}

impl ServicioReparto {
    /// Planifica las rutas de un día (permiso `reparto.rutas_crear`). 409 si ese día ya tiene
    /// rutas, si no hay almacén con coordenadas o si no hay furgonetas con repartidor.
    pub async fn planificar(
        &self,
        actor: &Sujeto,
        fecha: NaiveDate,
    ) -> Resultado<ResumenPlanificacion> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::RUTAS_CREAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_RUTA,
                None,
                json!({ "planificar": fecha }),
                permiso::RUTAS_CREAR,
            )
            .await);
        }
        let resumen = planificar_en(&mut tx, fecha, Some(actor.usuario_id)).await?;
        for id in &resumen.rutas {
            auditoria::registrar(
                &mut tx,
                &ctx.apunte(Some(actor.usuario_id), Accion::Alta, ENTIDAD_RUTA, *id)
                    .con_despues(json!({ "fecha": fecha, "automatica": true })),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(resumen)
    }
}

/// Coordenadas y zona de un código postal; la semilla separa las direcciones del mismo código
/// postal (D-13).
pub(crate) async fn situar(
    conexion: &mut MySqlConnection,
    codigo_postal: &str,
    semilla: u64,
) -> Resultado<Option<(Punto, Option<u64>)>> {
    Ok(repo::centro_codigo_postal(conexion, codigo_postal)
        .await?
        .map(|(lat, lon, zona)| {
            (
                dominio::coordenadas_aproximadas(Punto::new(lat, lon), semilla),
                zona,
            )
        }))
}

/// Peso en kilos de unos paquetes (sin peso, 1 kg cada uno).
pub(crate) fn peso_kg(paquetes: &[(u64, Option<u32>)]) -> f64 {
    let total: f64 = paquetes
        .iter()
        .map(|(_, p)| p.map_or(PESO_DEFECTO_KG, |g| f64::from(g) / 1000.0))
        .sum();
    if total > 0.0 { total } else { PESO_DEFECTO_KG }
}

/// Centro logístico (el único almacén de alta, §1) y sus coordenadas.
pub(crate) async fn centro_logistico(conexion: &mut MySqlConnection) -> Resultado<(u64, Punto)> {
    let almacen_id = *almacen::interfaz::almacenes_de_alta(conexion)
        .await?
        .first()
        .ok_or_else(|| ErrorNucleo::Conflicto("no hay ningún almacén de alta".into()))?;
    let almacen = almacen::interfaz::almacen(conexion, almacen_id)
        .await?
        .ok_or_else(|| ErrorNucleo::Conflicto("no hay ningún almacén de alta".into()))?;
    let direccion = terceros::interfaz::direccion(conexion, almacen.direccion_id)
        .await?
        .ok_or_else(|| ErrorNucleo::Conflicto("el almacén no tiene dirección".into()))?;
    let (lat, lon, _) = repo::centro_codigo_postal(conexion, &direccion.codigo_postal)
        .await?
        .ok_or_else(|| {
            ErrorNucleo::Conflicto(format!(
                "el código postal del almacén ({}) no está en la tabla de códigos postales",
                direccion.codigo_postal
            ))
        })?;
    Ok((almacen_id, Punto::new(lat, lon)))
}

/// Planifica un día dentro de la transacción recibida, sin comprobar permisos. Lo usan el caso de
/// uso [`ServicioReparto::planificar`] y, más adelante, el simulador (ADR-0023).
pub async fn planificar_en(
    conexion: &mut MySqlConnection,
    fecha: NaiveDate,
    usuario_id: Option<u64>,
) -> Resultado<ResumenPlanificacion> {
    planificar_con(conexion, fecha, usuario_id, None).await
}

/// Como [`planificar_en`], pero si llega `solo`, únicamente con esas órdenes: el simulador
/// planifica solo las creadas después de encenderlo, para no tocar los datos de la demo (D-08).
pub(crate) async fn planificar_con(
    conexion: &mut MySqlConnection,
    fecha: NaiveDate,
    usuario_id: Option<u64>,
    solo: Option<&BTreeSet<u64>>,
) -> Resultado<ResumenPlanificacion> {
    let fuera = |orden_id: u64| solo.is_some_and(|s| !s.contains(&orden_id));
    if !repo::rutas_del_dia(conexion, fecha).await?.is_empty() {
        return Err(ErrorNucleo::Conflicto(
            "ese día ya tiene rutas planificadas".into(),
        ));
    }
    let (almacen_id, centro) = centro_logistico(conexion).await?;
    let enrutador = servicio::enrutador(conexion).await?;
    let servicio_parada = servicio::tiempo_servicio(conexion).await?;
    let hora = dominio::hora_de_parametro(
        &servicio::parametro_texto(conexion, "reparto.hora_salida", "09:00").await?,
    )
    .unwrap_or_default();
    let salida = dominio::hora_peninsular_a_utc(fecha, hora).max(Utc::now());

    // Furgonetas con repartidor que no esté ausente ese día.
    let mut furgonetas = Vec::new();
    for v in flota::interfaz::vehiculos_con_repartidor(conexion, salida.naive_utc()).await? {
        if !rrhh::interfaz::esta_ausente(conexion, v.empleado_id, fecha).await? {
            furgonetas.push(v);
        }
    }
    if furgonetas.is_empty() {
        return Err(ErrorNucleo::Conflicto(
            "no hay furgonetas de alta con un repartidor disponible ese día".into(),
        ));
    }

    let mut resumen = ResumenPlanificacion {
        fecha: Some(fecha),
        ..Default::default()
    };
    let mut candidatas: Vec<Candidata> = Vec::new();

    // Entregas: paquetes listos en el centro, una parada por orden.
    let mut por_orden: HashMap<u64, Vec<(u64, Option<u32>)>> = HashMap::new();
    for p in envios_if::paquetes_listos(conexion, almacen_id).await? {
        if fuera(p.orden_id) {
            continue;
        }
        por_orden
            .entry(p.orden_id)
            .or_default()
            .push((p.paquete_id, p.peso_g));
    }
    let mut ordenes: Vec<u64> = por_orden.keys().copied().collect();
    ordenes.sort_unstable();
    for orden_id in ordenes {
        let paquetes = &por_orden[&orden_id];
        let Some(destino) = envios_if::destino_de_orden(conexion, orden_id).await? else {
            continue;
        };
        match situar(conexion, &destino.destino.codigo_postal, orden_id).await? {
            Some((punto, zona_id)) => candidatas.push(Candidata {
                orden_id,
                tipo: "entrega",
                paquetes: paquetes.iter().map(|p| p.0).collect(),
                accion: "entregar",
                punto,
                peso_kg: peso_kg(paquetes),
                zona_id,
                pasa_a: Some(envios_if::Estado::EnTransito),
            }),
            None => resumen.sin_coordenadas.push(orden_id),
        }
    }

    // Recogidas en el vendedor o en el comprador (devoluciones), si no están ya en una ruta.
    let ya_en_ruta = repo::ordenes_con_parada_pendiente(conexion).await?;
    for orden_id in envios_if::ordenes_por_recoger(conexion).await? {
        if ya_en_ruta.contains(&orden_id) || fuera(orden_id) {
            continue;
        }
        let Some(destino) = envios_if::destino_de_orden(conexion, orden_id).await? else {
            continue;
        };
        let Some(recogida) = destino.recogidas.first() else {
            continue;
        };
        let paquetes = envios_if::paquetes_de_orden(conexion, orden_id).await?;
        match situar(conexion, &recogida.codigo_postal, orden_id).await? {
            Some((punto, zona_id)) => candidatas.push(Candidata {
                orden_id,
                tipo: if destino.tipo == TipoOrden::Devolucion {
                    "recogida_devolucion"
                } else {
                    "recogida"
                },
                paquetes: paquetes.iter().map(|p| p.0).collect(),
                accion: "recoger",
                punto,
                peso_kg: peso_kg(&paquetes),
                zona_id,
                pasa_a: (destino.estado == envios_if::Estado::Recibida)
                    .then_some(envios_if::Estado::RecogidaPendiente),
            }),
            None => resumen.sin_coordenadas.push(orden_id),
        }
    }

    let plan = dominio::planificar(
        centro,
        &furgonetas
            .iter()
            .map(|v| FurgonetaDisponible {
                carga_max_kg: v.vehiculo.carga_max_kg,
            })
            .collect::<Vec<_>>(),
        &candidatas
            .iter()
            .map(|c| ParadaPorPlanificar {
                punto: c.punto,
                peso_kg: c.peso_kg,
                zona_id: c.zona_id,
            })
            .collect::<Vec<_>>(),
        &enrutador,
    );
    resumen.sin_hueco = plan
        .sin_hueco
        .iter()
        .map(|i| candidatas[*i].orden_id)
        .collect();

    for ruta in &plan.rutas {
        let v = &furgonetas[ruta.furgoneta];
        let puntos: Vec<Punto> = ruta.paradas.iter().map(|i| candidatas[*i].punto).collect();
        let horas = dominio::horas_estimadas(centro, salida, &puntos, servicio_parada, &enrutador);
        let ultima = puntos.last().copied().unwrap_or(centro);
        let vuelta = horas.last().copied().unwrap_or(salida)
            + servicio_parada
            + Duration::seconds(enrutador.tiempo_s(ultima, centro).round() as i64);
        let zona_id = zona_mayoritaria(ruta.paradas.iter().map(|i| candidatas[*i].zona_id));
        let ruta_id = repo::crear_ruta(
            conexion,
            &NuevaRuta {
                fecha,
                vehiculo_id: v.vehiculo.id,
                repartidor_id: v.empleado_id,
                zona_id,
                generada_automaticamente: true,
                distancia_estimada_m: ruta.distancia_m.round() as u32,
                duracion_estimada_s: (vuelta - salida).num_seconds().max(0) as u32,
                base: v.vehiculo.base.clone(),
                tipo_vehiculo: v.vehiculo.tipo.clone(),
            },
            usuario_id,
        )
        .await?;
        for (n, (i, hora)) in ruta.paradas.iter().zip(horas).enumerate() {
            let c = &candidatas[*i];
            let parada_id = repo::crear_parada(
                conexion,
                &NuevaParada {
                    ruta_id,
                    orden: u16::try_from(n + 1).unwrap_or(u16::MAX),
                    tipo: c.tipo,
                    orden_id: Some(c.orden_id),
                    direccion_id: None,
                    latitud: c.punto.latitud,
                    longitud: c.punto.longitud,
                    hora_estimada: Some(hora),
                    anadida_por: None,
                    fuera_de_ruta: false,
                },
                usuario_id,
            )
            .await?;
            for paquete_id in &c.paquetes {
                repo::anadir_paquete_a_parada(conexion, parada_id, *paquete_id, c.accion).await?;
            }
            if let Some(estado) = c.pasa_a {
                envios_if::avanzar(
                    conexion,
                    c.orden_id,
                    estado,
                    OrigenCambio::Sistema,
                    usuario_id,
                    None,
                )
                .await?;
            }
            resumen.paradas += 1;
        }
        resumen.rutas.push(ruta_id);
    }
    Ok(resumen)
}

/// Zona que más se repite entre las paradas, si alguna la tiene.
fn zona_mayoritaria(zonas: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    let mut cuenta: HashMap<u64, usize> = HashMap::new();
    for z in zonas.flatten() {
        *cuenta.entry(z).or_default() += 1;
    }
    cuenta
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(&a.0)))
        .map(|(z, _)| z)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn peso_y_zona() {
        assert_eq!(peso_kg(&[(1, Some(2500)), (2, None)]), 3.5);
        assert_eq!(peso_kg(&[]), 1.0);
        assert_eq!(
            zona_mayoritaria([Some(2), None, Some(3), Some(3)].into_iter()),
            Some(3)
        );
        assert_eq!(zona_mayoritaria([None, None].into_iter()), None);
    }
}
