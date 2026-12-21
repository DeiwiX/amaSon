//! Seguimiento en directo de un envío para quien tenga su número (RF-135, RN-26; PI-109, PI-110;
//! ADR-0023, revisión del 17 dic 2026).
//!
//! **[PROPUESTA · RF-135, RN-26]** Cualquiera con el número de seguimiento ve por dónde va el
//! paquete durante todo el reparto con el umbral por defecto (0). Un valor positivo de
//! `reparto.paradas_ver_posicion` exige que queden menos de N paradas antes de la suya.
//! El mapa muestra el centro logístico para los envíos propios que esperan para salir y los
//! devueltos tras un intento de entrega fallido (PI-34, PI-49, PI-50). Antes de la recogida de
//! mercancía del vendedor o de un envío directo (PI-120, RF-145), muestra el centro del primer
//! código postal de recogida y su localidad.
//! La posición se da redondeada a tres decimales (unos 100 m) **[PROVISIONAL · PI-112]**:
//! enseñar en público la posición de un trabajador necesita validación legal. El destino
//! también se muestra redondeado, sin la dirección.
//!
//! Sin sesión ni permisos, igual que el seguimiento público de `envios` (PI-71); lo protege el
//! límite de peticiones por IP de esa ruta. La posición es la última guardada de la ruta (la del
//! simulador o la que manda el repartidor, PI-35) o, si el repartidor ha atendido una parada
//! después, la de esa parada; si la ruta acaba de salir y aún no hay ninguna, la del centro
//! logístico, de donde salen todas (PI-34). El mapa deja de verse cuando
//! la parada deja de estar pendiente (PI-109: al confirmar la entrega).

use chrono::{DateTime, Utc};
use envios::interfaz as envios_if;
use nucleo::{ErrorNucleo, Resultado};

use crate::dominio::{Enrutador, LugarEspera, Punto, donde_espera};
use crate::planificacion::centro_logistico;
use crate::repositorio as repo;
use crate::servicio::{self, ServicioReparto};

/// Umbral por defecto: 0 permite ver la furgoneta durante todo el reparto.
pub const PARADAS_VER_POSICION_DEFECTO: u32 = 0;

/// Lo que se enseña del reparto de un envío a quien tiene su número.
#[derive(Debug, Clone, PartialEq)]
pub struct DirectoPublico {
    /// La ruta ya ha salido del almacén.
    pub en_curso: bool,
    /// Se ve la furgoneta: la ruta está en curso y el umbral permite mostrarla.
    pub visible: bool,
    /// Con 0 se ve todo el reparto. Si es positivo, deben quedar menos de `umbral` paradas antes.
    pub umbral: u32,
    /// Paradas pendientes que el repartidor hará antes de la de este envío.
    pub paradas_antes: u32,
    /// Hora estimada de llegada a su parada (PI-31).
    pub hora_estimada: Option<DateTime<Utc>>,
    /// Solo si `visible`: posición aproximada de la furgoneta.
    pub posicion: Option<PosicionAproximada>,
    /// Solo si `visible`: destino aproximado (unos 100 m), para dibujar el último tramo.
    pub destino: Option<Punto>,
    /// Solo si `visible`: minutos que faltan, en línea recta desde la posición y con las
    /// paradas de antes (ADR-0023, RNF-18: sin servicios de rutas de fuera).
    pub minutos: Option<u32>,
}

/// Posición redondeada y cuándo se tomó.
#[derive(Debug, Clone, PartialEq)]
pub struct PosicionAproximada {
    pub punto: Punto,
    /// `None` si es la del centro porque la ruta aún no ha mandado ninguna.
    pub momento: Option<DateTime<Utc>>,
}

/// Ubicación pública del paquete durante la espera [PROPUESTA · RF-135, RN-26].
pub struct EsperaPublica {
    pub tipo: LugarEspera,
    pub nombre: Option<String>,
    pub localidad: Option<String>,
    pub punto: Punto,
}

/// Redondea a tres decimales: unos 100 m de latitud (PI-110) **[PROVISIONAL · PI-112]**.
pub fn aproximar(p: Punto) -> Punto {
    let r = |x: f64| (x * 1000.0).round() / 1000.0;
    Punto::new(r(p.latitud), r(p.longitud))
}

/// Con la ruta en curso, un umbral 0 permite ver toda la ruta. Si es positivo, solo se ve
/// con menos de `umbral` paradas antes de la suya (RN-26, PI-109).
pub fn se_ve(ruta_en_curso: bool, paradas_antes: u32, umbral: u32) -> bool {
    ruta_en_curso && (umbral == 0 || paradas_antes < umbral)
}

/// Umbral de paradas para ver la furgoneta (`reparto.paradas_ver_posicion`).
pub(crate) async fn umbral(conexion: &mut sqlx::MySqlConnection) -> Resultado<u32> {
    let n = servicio::parametro_f64(
        conexion,
        "reparto.paradas_ver_posicion",
        f64::from(PARADAS_VER_POSICION_DEFECTO),
    )
    .await?;
    Ok(if n >= 0.0 {
        n.min(f64::from(u32::MAX)) as u32
    } else {
        PARADAS_VER_POSICION_DEFECTO
    })
}

impl ServicioReparto {
    /// Punto de espera del paquete para el mapa público [PROPUESTA · RF-135, RN-26].
    pub async fn espera_publica(
        &self,
        orden_id: u64,
        ruta_en_curso: Option<bool>,
    ) -> Resultado<Option<EsperaPublica>> {
        let mut conexion = self.pool.acquire().await?;
        let Some(orden) = envios_if::destino_de_orden(&mut conexion, orden_id).await? else {
            return Ok(None);
        };
        let estado = orden.estado.como_texto();
        let recogida = orden.recogidas.into_iter().next();
        let ultimo_intento = if estado == "incidencia" && ruta_en_curso != Some(true) {
            let paquete_ids: Vec<_> = envios_if::paquetes_de_orden(&mut conexion, orden_id)
                .await?
                .into_iter()
                .map(|(id, _)| id)
                .collect();
            repo::ultimo_intento_de_entrega(&mut conexion, &paquete_ids).await?
        } else {
            None
        };
        let tipo = donde_espera(
            estado,
            recogida.is_some(),
            ruta_en_curso,
            ultimo_intento.as_deref(),
        );
        match (tipo, recogida) {
            (Some(LugarEspera::Almacen), _) => {
                let (id, punto) = match centro_logistico(&mut conexion).await {
                    Err(ErrorNucleo::Conflicto(_)) => return Ok(None),
                    resultado => resultado?,
                };
                Ok(almacen::interfaz::almacen(&mut conexion, id)
                    .await?
                    .map(|almacen| EsperaPublica {
                        tipo: LugarEspera::Almacen,
                        nombre: Some(almacen.nombre),
                        localidad: None,
                        punto,
                    }))
            }
            (Some(LugarEspera::Origen), Some(recogida)) => {
                let centro =
                    repo::centro_codigo_postal(&mut conexion, &recogida.codigo_postal).await?;
                Ok(centro.map(|(lat, lon, _)| EsperaPublica {
                    tipo: LugarEspera::Origen,
                    nombre: None,
                    localidad: Some(recogida.localidad),
                    punto: aproximar(Punto::new(lat, lon)),
                }))
            }
            _ => Ok(None),
        }
    }

    /// Reparto en directo de la orden, para el seguimiento público.
    /// `None` si el envío no va en ninguna ruta planificada o en curso (por ejemplo, si se pasó
    /// a «en reparto» a mano sin ruta), o si su parada ya no está pendiente.
    pub async fn directo_publico(&self, orden_id: u64) -> Resultado<Option<DirectoPublico>> {
        let mut conexion = self.pool.acquire().await?;
        let Some(suya) = repo::paradas_pendientes_de_orden(&mut conexion, orden_id)
            .await?
            .into_iter()
            .find(|p| p.tipo == "entrega")
        else {
            return Ok(None);
        };
        let Some(ruta) = repo::ruta_por_id(&mut conexion, suya.ruta_id, false).await? else {
            return Ok(None);
        };
        let paradas = repo::paradas_de_ruta(&mut conexion, ruta.id).await?;
        // Última parada ya atendida: dónde estuvo la furgoneta por última vez si nadie ha mandado
        // su posición (el simulador apagado y sin GPS en la aplicación del repartidor).
        let ultima_atendida = paradas
            .iter()
            .filter(|p| p.estado == "completada" || p.estado == "fallida")
            .filter_map(|p| match (p.hora_real, p.latitud, p.longitud) {
                (Some(h), Some(la), Some(lo)) => Some((h, Punto::new(la, lo))),
                _ => None,
            })
            .max_by_key(|(h, _)| *h);
        let antes: Vec<_> = paradas
            .into_iter()
            .filter(|p| p.estado == "pendiente" && p.orden < suya.orden)
            .collect();
        let paradas_antes = u32::try_from(antes.len()).unwrap_or(u32::MAX);
        let umbral = umbral(&mut conexion).await?;
        let en_curso = ruta.estado == "en_curso";
        let mut directo = DirectoPublico {
            en_curso,
            visible: se_ve(en_curso, paradas_antes, umbral),
            umbral,
            paradas_antes,
            hora_estimada: suya.hora_estimada,
            posicion: None,
            destino: None,
            minutos: None,
        };
        if !directo.visible {
            return Ok(Some(directo));
        }
        let guardada = repo::ultima_posicion_de_ruta(&mut conexion, ruta.id).await?;
        let (momento, punto) = match (guardada, ultima_atendida) {
            // Si la última parada se atendió después de la última posición guardada, la
            // furgoneta está allí (o más adelante).
            (Some((momento, _, _)), Some((atendida, punto))) if atendida > momento => {
                (Some(atendida), punto)
            }
            (Some((momento, la, lo)), _) => (Some(momento), Punto::new(la, lo)),
            (None, Some((atendida, punto))) => (Some(atendida), punto),
            (None, None) => (None, centro_logistico(&mut conexion).await?.1),
        };
        let destino = match (suya.latitud, suya.longitud) {
            (Some(la), Some(lo)) => Some(Punto::new(la, lo)),
            _ => None,
        };
        if let Some(destino) = destino {
            // Desde la furgoneta, por las paradas de antes, hasta la suya; con el tiempo de servicio
            // de cada parada de antes (PI-31).
            let enrutador = servicio::enrutador(&mut conexion).await?;
            let servicio_s = servicio::tiempo_servicio(&mut conexion)
                .await?
                .num_seconds() as f64;
            let mut desde = punto;
            let mut segundos = 0.0;
            for p in &antes {
                if let (Some(la), Some(lo)) = (p.latitud, p.longitud) {
                    let siguiente = Punto::new(la, lo);
                    segundos += enrutador.tiempo_s(desde, siguiente) + servicio_s;
                    desde = siguiente;
                }
            }
            segundos += enrutador.tiempo_s(desde, destino);
            directo.minutos = Some((segundos / 60.0).ceil().clamp(0.0, f64::from(u32::MAX)) as u32);
            directo.destino = Some(aproximar(destino));
        }
        directo.posicion = Some(PosicionAproximada {
            punto: aproximar(punto),
            momento,
        });
        Ok(Some(directo))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn redondea_a_unos_cien_metros() {
        let p = aproximar(Punto::new(36.721_456, -4.421_789));
        assert_eq!(p, Punto::new(36.721, -4.422));
    }

    #[test]
    fn se_ve_con_menos_paradas_que_el_umbral_y_en_curso() {
        assert!(se_ve(true, 0, 7));
        assert!(se_ve(true, 6, 7));
        assert!(!se_ve(true, 7, 7));
        assert!(!se_ve(false, 0, 7));
        assert!(se_ve(true, 2, 3));
        assert!(!se_ve(true, 3, 3));
    }

    #[test]
    fn con_umbral_cero_se_ve_durante_todo_el_reparto() {
        for paradas in [0, 25] {
            assert!(se_ve(true, paradas, 0));
            assert!(!se_ve(false, paradas, 0));
        }
    }
}

/// Casos del plan de pruebas, bloque de Kenneth (T-REP-A09).
#[cfg(test)]
mod casos_qa {
    use super::*;

    // T-REP-A09 · RF-135, RN-26, PI-109, PI-110 · [PROVISIONAL · PI-112] precisión publicada
    #[test]
    fn pi109_el_mapa_se_activa_por_debajo_del_umbral() {
        for umbral in [1, 7] {
            assert!(se_ve(true, umbral - 1, umbral), "N-1 con N={umbral}");
            assert!(!se_ve(true, umbral, umbral), "N con N={umbral}");
            assert!(!se_ve(false, 0, umbral), "sin empezar la ruta");
        }
        // Redondeo a 3 decimales, también con longitudes negativas.
        assert_eq!(
            aproximar(Punto::new(36.72049, -4.42051)),
            Punto::new(36.72, -4.421)
        );
        assert_eq!(
            aproximar(Punto::new(-0.0004, -0.0006)),
            Punto::new(-0.0, -0.001)
        );
    }
}
