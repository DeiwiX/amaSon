//! Límite de peticiones por dirección IP en las rutas públicas sensibles (QA-01, QA-02).
//!
//! - `POST /api/v1/ident/sesion`: frena probar contraseñas de muchas cuentas seguidas y bloquear
//!   cuentas ajenas a base de intentos fallidos (ADR-0009, RNF-05).
//! - `POST /api/v1/correo/entrada`: frena llenar la cola de solicitudes de colaboración
//!   (RF-98, RF-99).
//! - `GET /api/v1/envios/seguimiento/{numero_pedido}`: frena recorrer números de pedido en el
//!   seguimiento público (RF-26, PI-71).
//! - Marketplace (RF-142 a RF-144): las lecturas (`GET /api/v1/marketplace/escaparate`, la ficha
//!   de un artículo y `GET /api/v1/marketplace/mis-compras`) comparten un cupo, y las escrituras
//!   (`POST /api/v1/marketplace/compras` y la solicitud de devolución) tienen otro más estricto,
//!   por minuto y por hora. El límite va antes de comprobar la sesión, así que también frena a
//!   quien insiste sin cuenta.
//! - `POST /api/v1/contenidos/fallos` (RN-27, QA-60): frena llenar el registro con avisos de
//!   claves que faltan, que se pueden mandar sin sesión.
//!
//! Limitador propio y pequeño, en memoria y sin dependencias nuevas (RNF-03): ventana fija por
//! IP con una o varias reglas («N peticiones por minuto», «M por hora»). Al pasarse, la respuesta
//! es `429 Too Many Requests` en formato de problema (RFC 9457) con la cabecera `Retry-After` en
//! segundos. Se cuentan todas las peticiones, salgan bien o mal.
//!
//! La IP sale de [`ConnectInfo`], que pone el servidor (`into_make_service_with_connect_info`).
//! No se usa `X-Forwarded-For`: cualquiera puede falsificarla. Si un día hay un proxy delante,
//! habrá que configurarlo de forma explícita; mientras, todos los clientes de ese proxy
//! compartirían el mismo cupo. Las direcciones IPv6 se agrupan por su prefijo /64, que es lo que
//! suele tener un mismo cliente. Si no hay `ConnectInfo` (pruebas que montan el router sin
//! servidor), todas las peticiones comparten la clave «desconocida».
//!
//! **[PROVISIONAL]** Las cifras por defecto ([`ConfigLimites::default`]) no las fija ningún
//! requisito. Al estar en memoria, el contador se reinicia al reiniciar el servidor y no se
//! comparte entre varias instancias.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::{ConnectInfo, Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::Response;
use nucleo::config::ConfigLimites;

use crate::error::problema;

/// Cada cuánto se borran las entradas cuyas ventanas ya han vencido.
const INTERVALO_LIMPIEZA: Duration = Duration::from_secs(60);

/// Una regla: como mucho `maximo` peticiones en cada `ventana`.
#[derive(Debug, Clone, Copy)]
struct Regla {
    maximo: u32,
    ventana: Duration,
}

/// Cuenta de una IP en la ventana en curso de una regla.
#[derive(Debug, Clone, Copy)]
struct Cuenta {
    inicio: Instant,
    peticiones: u32,
}

#[derive(Debug)]
struct Contadores {
    por_clave: HashMap<Option<IpAddr>, Vec<Cuenta>>,
    ultima_limpieza: Instant,
}

/// Limitador de ventana fija por IP. Se clona barato: los clones comparten los contadores.
#[derive(Debug, Clone)]
pub struct Limitador {
    reglas: Arc<[Regla]>,
    contadores: Arc<Mutex<Contadores>>,
}

impl Limitador {
    /// Crea un limitador con las reglas `(máximo, ventana)`. Las de máximo 0 se ignoran; sin
    /// ninguna regla, deja pasar todo.
    pub fn new(reglas: &[(u32, Duration)]) -> Self {
        Self::new_en(reglas, Instant::now())
    }

    fn new_en(reglas: &[(u32, Duration)], ahora: Instant) -> Self {
        let reglas: Arc<[Regla]> = reglas
            .iter()
            .filter(|(maximo, ventana)| *maximo > 0 && !ventana.is_zero())
            .map(|&(maximo, ventana)| Regla { maximo, ventana })
            .collect();
        Self {
            reglas,
            contadores: Arc::new(Mutex::new(Contadores {
                por_clave: HashMap::new(),
                ultima_limpieza: ahora,
            })),
        }
    }

    /// Anota una petición de `ip`. Si supera alguna regla, no la anota y devuelve cuánto hay que
    /// esperar.
    pub fn comprobar(&self, ip: Option<IpAddr>) -> Result<(), Duration> {
        self.comprobar_en(ip, Instant::now())
    }

    fn comprobar_en(&self, ip: Option<IpAddr>, ahora: Instant) -> Result<(), Duration> {
        if self.reglas.is_empty() {
            return Ok(());
        }
        // Si otro hilo entró en pánico con el cerrojo, los contadores siguen siendo útiles.
        let mut c = self
            .contadores
            .lock()
            .unwrap_or_else(|envenenado| envenenado.into_inner());
        if ahora.duration_since(c.ultima_limpieza) >= INTERVALO_LIMPIEZA {
            let reglas = &self.reglas;
            c.por_clave.retain(|_, cuentas| {
                cuentas
                    .iter()
                    .zip(reglas.iter())
                    .any(|(cuenta, regla)| ahora.duration_since(cuenta.inicio) < regla.ventana)
            });
            c.ultima_limpieza = ahora;
        }
        let cuentas = c.por_clave.entry(clave(ip)).or_insert_with(|| {
            vec![
                Cuenta {
                    inicio: ahora,
                    peticiones: 0,
                };
                self.reglas.len()
            ]
        });
        let mut espera: Option<Duration> = None;
        for (cuenta, regla) in cuentas.iter_mut().zip(self.reglas.iter()) {
            let transcurrido = ahora.duration_since(cuenta.inicio);
            if transcurrido >= regla.ventana {
                *cuenta = Cuenta {
                    inicio: ahora,
                    peticiones: 0,
                };
            } else if cuenta.peticiones >= regla.maximo {
                let falta = regla.ventana - transcurrido;
                espera = Some(espera.map_or(falta, |e| e.max(falta)));
            }
        }
        if let Some(espera) = espera {
            return Err(espera);
        }
        for cuenta in cuentas.iter_mut() {
            cuenta.peticiones += 1;
        }
        Ok(())
    }
}

/// Clave de una IP: la v4 tal cual; la v6, por su prefijo /64; sin IP, `None` («desconocida»).
fn clave(ip: Option<IpAddr>) -> Option<IpAddr> {
    match ip?.to_canonical() {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            Some(IpAddr::V6(Ipv6Addr::new(
                s[0], s[1], s[2], s[3], 0, 0, 0, 0,
            )))
        }
        v4 => Some(v4),
    }
}

/// Limitadores de las rutas públicas, uno por ruta.
#[derive(Debug, Clone)]
pub struct LimitesPeticiones {
    /// `POST /api/v1/ident/sesion`.
    pub sesion: Limitador,
    /// `POST /api/v1/correo/entrada`.
    pub correo_entrada: Limitador,
    /// `GET /api/v1/envios/seguimiento/{numero_pedido}` (RF-26, PI-71): frena recorrer números
    /// de pedido.
    pub seguimiento: Limitador,
    /// `POST /api/v1/terceros/solicitudes/alta-cliente` (PI-68): formulario público, con las
    /// mismas cifras que el correo de fuera pero su propio recuento.
    pub alta_cliente: Limitador,
    /// Lecturas del Marketplace (RF-142, RF-144): escaparate, ficha de un artículo y «Mis
    /// compras», con un mismo recuento.
    pub marketplace: Limitador,
    /// Compras y devoluciones del Marketplace (RF-143): crean pedido, orden de envío y factura,
    /// así que tienen su propio cupo, más estricto.
    pub marketplace_compras: Limitador,
    /// `POST /api/v1/contenidos/fallos` (RN-27): avisos sin sesión de claves que faltan.
    pub contenidos_fallos: Limitador,
}

impl LimitesPeticiones {
    /// Limitadores con las cifras de la configuración.
    pub fn new(cfg: &ConfigLimites) -> Self {
        const MINUTO: Duration = Duration::from_secs(60);
        const HORA: Duration = Duration::from_secs(3600);
        Self {
            sesion: Limitador::new(&[(cfg.sesion_por_minuto, MINUTO)]),
            correo_entrada: Limitador::new(&[
                (cfg.correo_entrada_por_minuto, MINUTO),
                (cfg.correo_entrada_por_hora, HORA),
            ]),
            seguimiento: Limitador::new(&[(cfg.seguimiento_por_minuto, MINUTO)]),
            alta_cliente: Limitador::new(&[
                (cfg.correo_entrada_por_minuto, MINUTO),
                (cfg.correo_entrada_por_hora, HORA),
            ]),
            marketplace: Limitador::new(&[(cfg.marketplace_por_minuto, MINUTO)]),
            marketplace_compras: Limitador::new(&[
                (cfg.marketplace_compras_por_minuto, MINUTO),
                (cfg.marketplace_compras_por_hora, HORA),
            ]),
            contenidos_fallos: Limitador::new(&[(cfg.contenidos_fallos_por_minuto, MINUTO)]),
        }
    }
}

impl LimitesPeticiones {
    /// Sin ningún límite. Solo para pruebas que hacen muchas peticiones seguidas.
    pub fn sin_limite() -> Self {
        Self::new(&ConfigLimites::SIN_LIMITE)
    }
}

impl Default for LimitesPeticiones {
    /// Las cifras por defecto **[PROVISIONAL]** de [`ConfigLimites`].
    fn default() -> Self {
        Self::new(&ConfigLimites::default())
    }
}

/// Capa de Axum (`middleware::from_fn_with_state`) que aplica un [`Limitador`] a una ruta.
pub async fn limitar(
    State(limitador): State<Limitador>,
    peticion: Request,
    next: Next,
) -> Response {
    let ip = peticion
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip());
    match limitador.comprobar(ip) {
        Ok(()) => next.run(peticion).await,
        Err(espera) => demasiadas_peticiones(espera),
    }
}

/// Respuesta 429 en formato de problema, con `Retry-After` en segundos (al menos 1).
fn demasiadas_peticiones(espera: Duration) -> Response {
    let segundos = espera.as_secs() + u64::from(espera.subsec_nanos() > 0);
    let segundos = segundos.max(1);
    let mut r = problema(
        StatusCode::TOO_MANY_REQUESTS,
        "demasiadas_peticiones",
        &format!(
            "Demasiadas peticiones desde esta dirección. Vuelve a intentarlo dentro de {segundos} s."
        ),
        None,
    );
    r.headers_mut()
        .insert(header::RETRY_AFTER, HeaderValue::from(segundos));
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MINUTO: Duration = Duration::from_secs(60);
    const HORA: Duration = Duration::from_secs(3600);

    fn ip(texto: &str) -> Option<IpAddr> {
        Some(texto.parse().expect("IP"))
    }

    #[test]
    fn deja_pasar_hasta_el_maximo_y_luego_pide_esperar() {
        let t0 = Instant::now();
        let l = Limitador::new_en(&[(3, MINUTO)], t0);
        for _ in 0..3 {
            assert!(l.comprobar_en(ip("10.0.0.1"), t0).is_ok());
        }
        let espera = l
            .comprobar_en(ip("10.0.0.1"), t0 + Duration::from_secs(20))
            .expect_err("cuarta petición");
        assert_eq!(espera, Duration::from_secs(40));
        // Otra IP tiene su propio cupo.
        assert!(l.comprobar_en(ip("10.0.0.2"), t0).is_ok());
        // Al acabar la ventana, vuelve a dejar pasar.
        assert!(l.comprobar_en(ip("10.0.0.1"), t0 + MINUTO).is_ok());
    }

    #[test]
    fn varias_reglas_y_la_espera_mas_larga() {
        let t0 = Instant::now();
        let l = Limitador::new_en(&[(2, MINUTO), (3, HORA)], t0);
        let a = ip("192.0.2.7");
        assert!(l.comprobar_en(a, t0).is_ok());
        assert!(l.comprobar_en(a, t0).is_ok());
        assert_eq!(l.comprobar_en(a, t0), Err(MINUTO));
        // Pasado el minuto queda una de la hora; después, a esperar a que acabe la hora.
        let t1 = t0 + MINUTO;
        assert!(l.comprobar_en(a, t1).is_ok());
        assert_eq!(l.comprobar_en(a, t1), Err(HORA - MINUTO));
    }

    #[test]
    fn las_peticiones_rechazadas_no_cuentan() {
        let t0 = Instant::now();
        let l = Limitador::new_en(&[(1, MINUTO), (2, HORA)], t0);
        let a = ip("192.0.2.8");
        assert!(l.comprobar_en(a, t0).is_ok());
        for _ in 0..10 {
            assert!(l.comprobar_en(a, t0).is_err());
        }
        assert!(l.comprobar_en(a, t0 + MINUTO).is_ok());
    }

    #[test]
    fn ipv6_se_agrupa_por_prefijo_64_y_sin_ip_comparte_clave() {
        let t0 = Instant::now();
        let l = Limitador::new_en(&[(1, MINUTO)], t0);
        assert!(l.comprobar_en(ip("2001:db8:1:2::1"), t0).is_ok());
        assert!(l.comprobar_en(ip("2001:db8:1:2::ffff"), t0).is_err());
        assert!(l.comprobar_en(ip("2001:db8:1:3::1"), t0).is_ok());
        // IPv4 escrita como IPv6 es la misma IPv4.
        assert!(l.comprobar_en(ip("198.51.100.1"), t0).is_ok());
        assert!(l.comprobar_en(ip("::ffff:198.51.100.1"), t0).is_err());
        assert!(l.comprobar_en(None, t0).is_ok());
        assert!(l.comprobar_en(None, t0).is_err());
    }

    #[test]
    fn limpia_las_entradas_vencidas() {
        let t0 = Instant::now();
        let l = Limitador::new_en(&[(1, MINUTO)], t0);
        for i in 0..100u8 {
            assert!(l.comprobar_en(ip(&format!("10.1.0.{i}")), t0).is_ok());
        }
        let t1 = t0 + INTERVALO_LIMPIEZA + MINUTO;
        assert!(l.comprobar_en(ip("10.2.0.1"), t1).is_ok());
        let c = l.contadores.lock().expect("cerrojo");
        assert_eq!(c.por_clave.len(), 1);
    }

    #[test]
    fn sin_reglas_o_a_cero_no_limita() {
        let l = Limitador::new(&[(0, MINUTO)]);
        for _ in 0..1000 {
            assert!(l.comprobar(None).is_ok());
        }
        let l = LimitesPeticiones::sin_limite();
        assert!(l.sesion.comprobar(None).is_ok());
        assert!(l.correo_entrada.comprobar(None).is_ok());
    }

    #[test]
    fn la_respuesta_429_lleva_retry_after_redondeado_hacia_arriba() {
        let r = demasiadas_peticiones(Duration::from_millis(1500));
        assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(r.headers()[header::RETRY_AFTER], "2");
        assert_eq!(
            r.headers()[header::CONTENT_TYPE],
            "application/problem+json"
        );
        let r = demasiadas_peticiones(Duration::ZERO);
        assert_eq!(r.headers()[header::RETRY_AFTER], "1");
    }
}
