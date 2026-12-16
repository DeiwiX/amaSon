//! Avisos de Logística al Marketplace por HTTP (RF-144, RL2 §4, §7.4; ADR-0017)
//! **[PROVISIONAL · PI-122]**.
//!
//! Logística guarda sus avisos en `envios_aviso` (ver `envios::avisos`); este proceso del
//! servidor los manda, en orden, a la dirección del Marketplace con un `POST` cuyo cuerpo va
//! firmado con HMAC-SHA256 y una clave compartida:
//!
//! - `X-Amason-Aviso`: número del aviso.
//! - `X-Amason-Firma`: `sha256=<firma en hexadecimal del cuerpo>`.
//!
//! El Marketplace comprueba la firma (`POST /api/v1/marketplace/logistica/avisos`) y responde
//! 2xx cuando lo ha atendido (también si ya lo había atendido). Cualquier otra respuesta, o no
//! llegar, se reintenta más tarde con esperas crecientes; los avisos no se pierden (RNF-08).
//!
//! Solo `http://` y en la red local, sin servicios en la nube (RNF-18). Hoy emisor y receptor
//! son el mismo servidor; la dirección y la clave se pueden configurar para cuando no lo sean.

use std::sync::OnceLock;
use std::time::Duration;

use crate::estado::PoolBd;
use hmac::{KeyInit, Mac};
use sha2::Sha256;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Cabecera con el número del aviso.
pub const CABECERA_AVISO: &str = "x-amason-aviso";
/// Cabecera con la firma del cuerpo.
pub const CABECERA_FIRMA: &str = "x-amason-firma";
/// Ruta del Marketplace que recibe los avisos.
pub const RUTA_RECEPTOR: &str = "/api/v1/marketplace/logistica/avisos";

static SECRETO: OnceLock<Vec<u8>> = OnceLock::new();

/// Fija la clave compartida. Lo llama el servidor al arrancar (la configurada o una al azar) y
/// las pruebas con una suya. Solo vale la primera llamada; devuelve la que queda.
pub fn fijar_secreto(secreto: &[u8]) -> &'static [u8] {
    SECRETO.get_or_init(|| secreto.to_vec())
}

/// Clave compartida, si ya se ha fijado.
pub fn secreto() -> Option<&'static [u8]> {
    SECRETO.get().map(Vec::as_slice)
}

/// Clave al azar para cuando no se configura (vale si emisor y receptor son el mismo servidor).
pub fn secreto_al_azar() -> Vec<u8> {
    let mut clave = vec![0u8; 32];
    if getrandom::fill(&mut clave).is_err() {
        // Sin generador del sistema no se puede firmar con garantías: se deja una clave que no
        // coincide con nada y los avisos esperan a que se configure una.
        tracing::error!("no se pudo generar la clave de los avisos de Logística");
    }
    clave
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn mac(secreto: &[u8]) -> Option<hmac::Hmac<Sha256>> {
    <hmac::Hmac<Sha256> as KeyInit>::new_from_slice(secreto).ok()
}

/// Firma de un cuerpo, tal como va en `X-Amason-Firma`.
pub fn firmar(secreto: &[u8], cuerpo: &[u8]) -> String {
    let mut m = mac(secreto).expect("HMAC admite claves de cualquier longitud");
    m.update(cuerpo);
    format!("sha256={}", hex(&m.finalize().into_bytes()))
}

/// Comprueba la firma de un cuerpo en tiempo constante.
pub fn firma_valida(secreto: &[u8], cuerpo: &[u8], firma: &str) -> bool {
    let Some(hexa) = firma.trim().strip_prefix("sha256=") else {
        return false;
    };
    if hexa.len() != 64 {
        return false;
    }
    let mut bytes = [0u8; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        match u8::from_str_radix(&hexa[2 * i..2 * i + 2], 16) {
            Ok(v) => *b = v,
            Err(_) => return false,
        }
    }
    let Some(mut m) = mac(secreto) else {
        return false;
    };
    m.update(cuerpo);
    m.verify_slice(&bytes).is_ok()
}

/// Dirección `http://host:puerto/ruta` ya separada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destino {
    pub host: String,
    pub puerto: u16,
    pub ruta: String,
}

impl Destino {
    /// Lee una dirección `http://`. `None` si no lo es (no hay HTTPS: es la red local, RNF-18).
    pub fn desde_url(url: &str) -> Option<Self> {
        let resto = url.trim().strip_prefix("http://")?;
        let (autoridad, ruta) = match resto.find('/') {
            Some(i) => (&resto[..i], &resto[i..]),
            None => (resto, "/"),
        };
        let (host, puerto) = match autoridad.rsplit_once(':') {
            Some((h, p)) if !h.ends_with(']') || autoridad.starts_with('[') => {
                (h.to_string(), p.parse().ok()?)
            }
            _ => (autoridad.to_string(), 80),
        };
        if host.is_empty() {
            return None;
        }
        Some(Self {
            host,
            puerto,
            ruta: ruta.to_string(),
        })
    }
}

/// Manda un aviso y devuelve el código de estado HTTP de la respuesta.
async fn enviar(destino: &Destino, id: u64, cuerpo: &str, firma: &str) -> Result<u16, String> {
    let conectar = tokio::net::TcpStream::connect((destino.host.as_str(), destino.puerto));
    let mut flujo = tokio::time::timeout(Duration::from_secs(5), conectar)
        .await
        .map_err(|_| "tiempo de conexión agotado".to_string())?
        .map_err(|e| format!("no se pudo conectar: {e}"))?;
    let peticion = format!(
        "POST {ruta} HTTP/1.1\r\nHost: {host}:{puerto}\r\nContent-Type: application/json\r\n\
         Content-Length: {largo}\r\n{CABECERA_AVISO}: {id}\r\n{CABECERA_FIRMA}: {firma}\r\n\
         User-Agent: amason-logistica\r\nConnection: close\r\n\r\n{cuerpo}",
        ruta = destino.ruta,
        host = destino.host,
        puerto = destino.puerto,
        largo = cuerpo.len(),
    );
    let ida = async {
        flujo.write_all(peticion.as_bytes()).await?;
        let mut respuesta = Vec::with_capacity(512);
        let mut trozo = [0u8; 512];
        // Basta con la línea de estado; no hace falta leer toda la respuesta.
        while !respuesta.windows(2).any(|w| w == b"\r\n") && respuesta.len() < 4096 {
            let n = flujo.read(&mut trozo).await?;
            if n == 0 {
                break;
            }
            respuesta.extend_from_slice(&trozo[..n]);
        }
        Ok::<_, std::io::Error>(respuesta)
    };
    let respuesta = tokio::time::timeout(Duration::from_secs(10), ida)
        .await
        .map_err(|_| "sin respuesta a tiempo".to_string())?
        .map_err(|e| format!("error de red: {e}"))?;
    let linea = String::from_utf8_lossy(&respuesta);
    linea
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| "respuesta HTTP no válida".to_string())
}

/// Manda los avisos pendientes que ya toca intentar, en orden, y para en el primero que falla.
/// Devuelve cuántos se han entregado.
pub async fn repartir_una_vez(
    pool: &PoolBd,
    destino: &Destino,
    secreto: &[u8],
) -> nucleo::Resultado<usize> {
    let mut conexion = pool.acquire().await?;
    let pendientes = envios::avisos::pendientes(&mut conexion, 50).await?;
    let mut entregados = 0;
    for aviso in pendientes {
        let firma = firmar(secreto, aviso.cuerpo.as_bytes());
        match enviar(destino, aviso.id, &aviso.cuerpo, &firma).await {
            Ok(codigo) if (200..300).contains(&codigo) => {
                envios::avisos::marcar_entregado(&mut conexion, aviso.id).await?;
                entregados += 1;
            }
            resultado => {
                let error = match resultado {
                    Ok(codigo) => format!("el Marketplace respondió {codigo}"),
                    Err(e) => e,
                };
                tracing::warn!(aviso = aviso.id, tipo = %aviso.tipo, intentos = aviso.intentos + 1, %error,
                    "aviso de Logística sin entregar; se reintentará");
                envios::avisos::marcar_fallo(&mut conexion, aviso.id, aviso.intentos, &error)
                    .await?;
                break;
            }
        }
    }
    Ok(entregados)
}

/// Bucle del servidor: cada `intervalo` busca avisos pendientes y los manda. No termina nunca;
/// los errores de la base de datos se apuntan en el registro y se reintenta en la vuelta siguiente.
pub async fn repartir(pool: PoolBd, destino: Destino, secreto: Vec<u8>, intervalo: Duration) {
    tracing::info!(host = %destino.host, puerto = destino.puerto, ruta = %destino.ruta,
        "avisos de Logística al Marketplace por HTTP firmado (PI-122)");
    let mut reloj = tokio::time::interval(intervalo);
    reloj.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        reloj.tick().await;
        if let Err(e) = repartir_una_vez(&pool, &destino, &secreto).await {
            tracing::warn!(error = %e, "no se pudieron repartir los avisos de Logística");
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn firma_y_comprueba() {
        let firma = firmar(b"clave-de-prueba-larga", b"{\"id\":\"1\"}");
        assert!(firma.starts_with("sha256=") && firma.len() == 71, "{firma}");
        assert!(firma_valida(
            b"clave-de-prueba-larga",
            b"{\"id\":\"1\"}",
            &firma
        ));
        assert!(!firma_valida(
            b"otra-clave-de-prueba",
            b"{\"id\":\"1\"}",
            &firma
        ));
        assert!(!firma_valida(
            b"clave-de-prueba-larga",
            b"{\"id\":\"2\"}",
            &firma
        ));
        assert!(!firma_valida(b"clave-de-prueba-larga", b"{}", "sha256=zz"));
        assert!(!firma_valida(b"clave-de-prueba-larga", b"{}", "md5=00"));
    }

    #[test]
    fn lee_direcciones_http() {
        assert_eq!(
            Destino::desde_url("http://127.0.0.1:8080/api/v1/marketplace/logistica/avisos"),
            Some(Destino {
                host: "127.0.0.1".into(),
                puerto: 8080,
                ruta: "/api/v1/marketplace/logistica/avisos".into(),
            })
        );
        assert_eq!(
            Destino::desde_url("http://servidor.local").map(|d| (d.puerto, d.ruta)),
            Some((80, "/".into()))
        );
        assert_eq!(Destino::desde_url("https://nube.example/x"), None);
        assert_eq!(Destino::desde_url("http://:80/x"), None);
    }
}
