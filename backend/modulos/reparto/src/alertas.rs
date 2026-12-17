//! Posiciones de las furgonetas y alertas de la ruta (RF-41, RN-14; PI-35, PI-36, PI-38;
//! ADR-0023).
//!
//! Cada posición recibida (del simulador hoy, del móvil del repartidor mañana, PI-33) se compara
//! con el tramo que debería estar haciendo: de la última parada hecha (o el centro) a la
//! siguiente pendiente. Si se aparta más de `reparto.alerta_desvio_km` km (1 km,
//! **[PROVISIONAL · PI-36]**) se abre una alerta de desvío y se avisa a quien tiene
//! `reparto.alertas_gestionar` en Logística y al superadministrador (**[PROVISIONAL · PI-38]**).
//! Un episodio es una sola alerta (`clave_agrupacion`): mientras siga abierta o vista, los desvíos
//! siguientes solo suben su valor; cerrada, el siguiente desvío abre otra.
//!
//! La posición del repartidor es dato de geolocalización de un trabajador: validación legal
//! pendiente (**[PROVISIONAL · PI-112]**).

use chrono::{DateTime, Utc};
use ident::permisos::Sujeto;
use nucleo::auditoria::{self, Accion};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::json;
use sqlx::MySqlConnection;

use crate::dominio::{self, Punto};
use crate::insercion::EVENTO_ALERTA;
use crate::permiso;
use crate::planificacion::centro_logistico;
use crate::repositorio::{self as repo, FilaAlerta, FilaRuta};
use crate::servicio::{self, Contexto, ServicioReparto, avisar_a_logistica, denegar};

/// Entidad de la auditoría.
pub const ENTIDAD_ALERTA: &str = "alerta";

/// Alerta de una ruta.
#[derive(Debug, Clone, PartialEq)]
pub struct Alerta {
    pub id: u64,
    pub ruta_id: u64,
    /// `desviacion`, `fuera_de_ruta`…
    pub tipo: String,
    pub momento: DateTime<Utc>,
    /// Km de desvío (el máximo del episodio).
    pub valor: Option<f64>,
    /// `abierta`, `vista` o `cerrada`.
    pub estado: String,
    pub atendida_por: Option<u64>,
    pub atendida_en: Option<DateTime<Utc>>,
}

impl From<FilaAlerta> for Alerta {
    fn from(f: FilaAlerta) -> Self {
        Self {
            id: f.id,
            ruta_id: f.ruta_id,
            tipo: f.tipo,
            momento: f.momento,
            valor: f.valor,
            estado: f.estado,
            atendida_por: f.atendida_por,
            atendida_en: f.atendida_en,
        }
    }
}

/// Desvío en metros de un punto respecto al tramo que toca en una ruta en curso.
pub(crate) async fn desvio_m(
    conexion: &mut MySqlConnection,
    ruta: &FilaRuta,
    punto: Punto,
) -> Resultado<f64> {
    let (_, centro) = centro_logistico(conexion).await?;
    let paradas = repo::paradas_de_ruta(conexion, ruta.id).await?;
    let coordenadas = |p: &repo::FilaParada| Some(Punto::new(p.latitud?, p.longitud?));
    let desde = paradas
        .iter()
        .filter(|p| p.estado == "completada" || p.estado == "fallida")
        .max_by_key(|p| (p.hora_real, p.orden))
        .and_then(coordenadas)
        .unwrap_or(centro);
    let hasta = paradas
        .iter()
        .filter(|p| p.estado == "pendiente")
        .min_by_key(|p| p.orden)
        .and_then(coordenadas)
        .unwrap_or(centro);
    Ok(dominio::distancia_a_tramo_m(punto, desde, hasta))
}

/// Registra una posición de una ruta en curso: la guarda si `guardar` (PI-35) y comprueba el
/// desvío. Devuelve la alerta abierta si es nueva.
pub(crate) async fn posicion_en(
    conexion: &mut MySqlConnection,
    ruta: &FilaRuta,
    punto: Punto,
    velocidad_kmh: Option<f64>,
    origen: &str,
    guardar: bool,
) -> Resultado<Option<u64>> {
    if guardar {
        repo::guardar_posicion(
            conexion,
            ruta.vehiculo_id,
            Utc::now(),
            Some(ruta.id),
            punto.latitud,
            punto.longitud,
            velocidad_kmh,
            origen,
        )
        .await?;
    }
    let umbral_km = servicio::parametro_f64(conexion, "reparto.alerta_desvio_km", 1.0).await?;
    let desvio_km = desvio_m(conexion, ruta, punto).await? / 1000.0;
    if desvio_km <= umbral_km {
        return Ok(None);
    }
    if let Some(ultima) = repo::ultima_alerta(conexion, ruta.id, "desviacion").await?
        && ultima.estado != "cerrada"
    {
        repo::subir_valor_alerta(conexion, ultima.id, desvio_km).await?;
        return Ok(None);
    }
    let n = repo::contar_alertas(conexion, ruta.id, "desviacion").await? + 1;
    let nueva = repo::crear_alerta(
        conexion,
        ruta.id,
        "desviacion",
        Some(desvio_km),
        &format!("desvio-{n}"),
    )
    .await?;
    if let Some(id) = nueva {
        avisar_a_logistica(
            conexion,
            permiso::ALERTAS_GESTIONAR,
            EVENTO_ALERTA,
            "Furgoneta fuera de su ruta",
            &format!(
                "La ruta {} se ha desviado {desvio_km:.1} km de su recorrido (RF-41).",
                ruta.id
            ),
            ("reparto_alerta", id),
        )
        .await?;
    }
    Ok(nueva)
}

impl ServicioReparto {
    /// Alertas, las abiertas primero (permiso `reparto.alertas_gestionar`).
    pub async fn listar_alertas(
        &self,
        actor: &Sujeto,
        estado: Option<&str>,
    ) -> Resultado<Vec<Alerta>> {
        let mut conexion = self.pool.acquire().await?;
        let ctx = Contexto::leer(&mut conexion).await?;
        let ve = ctx.ve_listado(actor, permiso::ALERTAS_GESTIONAR)?;
        let estado = match estado.map(str::trim).filter(|e| !e.is_empty()) {
            None => None,
            Some(e @ ("abierta" | "vista" | "cerrada")) => Some(e),
            Some(_) => {
                return Err(ErrorNucleo::validacion(
                    "estado",
                    "abierta, vista o cerrada",
                ));
            }
        };
        if !ve {
            return Ok(Vec::new());
        }
        Ok(repo::listar_alertas(&mut conexion, estado)
            .await?
            .into_iter()
            .map(Alerta::from)
            .collect())
    }

    /// Marca una alerta como vista o la cierra (permiso `reparto.alertas_gestionar`, RN-14).
    /// 409 si ya estaba cerrada.
    pub async fn atender_alerta(&self, actor: &Sujeto, id: u64, cerrar: bool) -> Resultado<Alerta> {
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        if !ctx.puede(actor, permiso::ALERTAS_GESTIONAR) {
            return Err(denegar(
                tx,
                actor,
                Accion::Modificacion,
                ENTIDAD_ALERTA,
                Some(id),
                json!({ "cerrar": cerrar }),
                permiso::ALERTAS_GESTIONAR,
            )
            .await);
        }
        let alerta = repo::alerta_por_id(&mut tx, id, true)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("alerta".into()))?;
        if alerta.estado == "cerrada" {
            return Err(ErrorNucleo::Conflicto("la alerta ya está cerrada".into()));
        }
        let estado = if cerrar { "cerrada" } else { "vista" };
        repo::cambiar_estado_alerta(&mut tx, id, estado, actor.usuario_id).await?;
        auditoria::registrar(
            &mut tx,
            &ctx.apunte(
                Some(actor.usuario_id),
                Accion::Modificacion,
                ENTIDAD_ALERTA,
                id,
            )
            .con_antes(json!({ "estado": alerta.estado }))
            .con_despues(json!({ "estado": estado })),
        )
        .await?;
        let alerta = repo::alerta_por_id(&mut tx, id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("alerta".into()))?;
        tx.commit().await?;
        Ok(alerta.into())
    }

    /// Posición enviada por el móvil del repartidor de una ruta en curso (permiso
    /// `reparto.mis_entregas_registrar`, solo su ruta). Preparado para el GPS del móvil (PI-33);
    /// hoy solo lo usa el simulador por la interfaz (**[PROVISIONAL · PI-112]**). Devuelve el id
    /// de la alerta si se abre una.
    pub async fn registrar_posicion(
        &self,
        actor: &Sujeto,
        ruta_id: u64,
        latitud: f64,
        longitud: f64,
        velocidad_kmh: Option<f64>,
    ) -> Resultado<Option<u64>> {
        if !(-90.0..=90.0).contains(&latitud) || !(-180.0..=180.0).contains(&longitud) {
            return Err(ErrorNucleo::validacion(
                "latitud",
                "coordenadas fuera de rango",
            ));
        }
        let mut tx = self.pool.begin().await?;
        let ctx = Contexto::leer(&mut tx).await?;
        let ruta = repo::ruta_por_id(&mut tx, ruta_id, false)
            .await?
            .ok_or_else(|| ErrorNucleo::NoEncontrado("ruta".into()))?;
        let suya = ctx.puede_lo_suyo(actor, permiso::MIS_ENTREGAS_REGISTRAR)
            && rrhh::interfaz::empleado_de_usuario(&mut tx, actor.usuario_id)
                .await?
                .is_some_and(|e| e.id == ruta.repartidor_id);
        if !suya {
            return Err(denegar(
                tx,
                actor,
                Accion::Alta,
                ENTIDAD_ALERTA,
                Some(ruta_id),
                json!({ "posicion": true }),
                permiso::MIS_ENTREGAS_REGISTRAR,
            )
            .await);
        }
        if ruta.estado != "en_curso" {
            return Err(ErrorNucleo::Conflicto("la ruta no está en curso".into()));
        }
        let alerta = posicion_en(
            &mut tx,
            &ruta,
            Punto::new(latitud, longitud),
            velocidad_kmh,
            "gps_movil",
            true,
        )
        .await?;
        tx.commit().await?;
        Ok(alerta)
    }
}
