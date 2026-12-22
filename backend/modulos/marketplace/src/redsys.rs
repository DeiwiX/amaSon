//! Entorno de **pruebas** de Redsys, por redirección (RF-124, PI-59) **[PROVISIONAL · PI-112]**.
//!
//! Aquí solo está el formato: qué se manda, cómo se firma (`HMAC_SHA512_V2`) y cómo se lee la
//! vuelta. El comercio, el terminal y la clave son los genéricos que Redsys publica para probar
//! sin contratar un TPV: no son un secreto, y con ellos y [`URL`] no se puede cobrar de verdad.
//! <https://pagosonline.redsys.es/desarrolladores-inicio/integrate-con-nosotros/tarjetas-y-entornos-de-prueba/>

use aes::Aes128;
use aes::cipher::{BlockCipherEncrypt, KeyInit};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use nucleo::{ErrorNucleo, Resultado};
use serde_json::{Value, json};
use sha2::Sha512;

/// Página de pago del entorno de pruebas.
pub const URL: &str = "https://sis-t.redsys.es:25443/sis/realizarPago";
pub const VERSION_FIRMA: &str = "HMAC_SHA512_V2";
const COMERCIO: &str = "999008881";
const TERMINAL: &str = "1";
/// Primeros 16 caracteres de la clave pública de pruebas: la firma V2 no usa el resto.
const CLAVE: [u8; 16] = *b"sq7HjrUOBfKmC576";
/// Euro (ISO 4217). Es la única moneda del comercio de pruebas.
const EUR: &str = "978";
/// Longitud del número de pedido: 4 cifras y 8 letras o cifras.
const LARGO_REFERENCIA: usize = 12;

/// Petición firmada, con los campos del formulario que se envía a [`URL`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peticion {
    pub parametros: String,
    pub firma: String,
}

/// Respuesta de Redsys con la firma ya comprobada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Respuesta {
    pub referencia: String,
    pub importe_cent: i64,
    /// `Ds_Response`: de 0000 a 0099, aceptado.
    pub codigo: String,
    pub autorizacion: String,
}

impl Respuesta {
    pub fn aceptada(&self) -> bool {
        self.codigo.parse::<u32>().is_ok_and(|c| c <= 99)
    }
}

/// Número de pedido nuevo para Redsys: empieza por 4 cifras y no se puede adivinar.
pub fn nueva_referencia() -> Resultado<String> {
    const LETRAS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut azar = [0u8; LARGO_REFERENCIA];
    getrandom::fill(&mut azar)
        .map_err(|e| ErrorNucleo::Interno(format!("no hay fuente de aleatoriedad: {e}")))?;
    Ok(azar
        .iter()
        .enumerate()
        .map(|(i, b)| match i {
            0..4 => char::from(b'0' + b % 10),
            _ => char::from(LETRAS[usize::from(b % 32)]),
        })
        .collect())
}

/// HMAC-SHA512 con la clave del pedido: su número cifrado con AES-128-CBC (vector a cero), en
/// Base64. Como cabe en un bloque, CBC equivale a cifrar ese bloque con su relleno PKCS#7.
fn hmac(referencia: &str) -> Resultado<Hmac<Sha512>> {
    let texto = referencia.as_bytes();
    if texto.is_empty() || texto.len() > LARGO_REFERENCIA {
        return Err(ErrorNucleo::validacion("Ds_Order", "no es válido"));
    }
    let mut bloque = [(16 - texto.len()) as u8; 16];
    bloque[..texto.len()].copy_from_slice(texto);
    let mut bloque = bloque.into();
    Aes128::new(&CLAVE.into()).encrypt_block(&mut bloque);
    <Hmac<Sha512> as hmac::KeyInit>::new_from_slice(STANDARD.encode(bloque).as_bytes())
        .map_err(|e| ErrorNucleo::Interno(format!("clave de firma: {e}")))
}

/// Firma de `parametros` (en Base64) para el pago `referencia`.
pub fn firmar(referencia: &str, parametros: &str) -> Resultado<String> {
    let mut mac = hmac(referencia)?;
    mac.update(parametros.as_bytes());
    Ok(URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes()))
}

/// Prepara un pago con tarjeta en euros. Al terminar, Redsys devuelve al cliente a `vuelta`.
pub fn preparar(referencia: &str, importe_cent: i64, vuelta: &str) -> Resultado<Peticion> {
    let parametros = URL_SAFE_NO_PAD.encode(
        json!({
            "DS_MERCHANT_AMOUNT": importe_cent.to_string(),
            "DS_MERCHANT_ORDER": referencia,
            "DS_MERCHANT_MERCHANTCODE": COMERCIO,
            "DS_MERCHANT_TERMINAL": TERMINAL,
            "DS_MERCHANT_CURRENCY": EUR,
            "DS_MERCHANT_TRANSACTIONTYPE": "0",
            "DS_MERCHANT_PAYMETHODS": "C",
            "DS_MERCHANT_URLOK": vuelta,
            "DS_MERCHANT_URLKO": vuelta,
        })
        .to_string(),
    );
    Ok(Peticion {
        firma: firmar(referencia, &parametros)?,
        parametros,
    })
}

/// Base64 normal o de URL, con o sin relleno; un `+` sin escapar en una URL llega como espacio.
fn de_base64(texto: &str) -> Option<Vec<u8>> {
    let normal: String = texto
        .trim_end_matches('=')
        .chars()
        .map(|c| match c {
            '+' | ' ' => '-',
            '/' => '_',
            c => c,
        })
        .collect();
    URL_SAFE_NO_PAD.decode(normal).ok()
}

/// Lee la vuelta de Redsys. 422 si la firma no es suya o no es un cobro de este comercio.
pub fn leer_respuesta(version: &str, parametros: &str, firma: &str) -> Resultado<Respuesta> {
    let no_valida = || ErrorNucleo::validacion("Ds_Signature", "la respuesta no es de Redsys");
    if version != VERSION_FIRMA {
        return Err(no_valida());
    }
    let datos: Value = de_base64(parametros)
        .and_then(|d| serde_json::from_slice(&d).ok())
        .ok_or_else(no_valida)?;
    let texto = |campo: &str| match datos.get(campo) {
        Some(Value::String(t)) => t.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    };
    let referencia = texto("Ds_Order");
    let mut mac = hmac(&referencia)?;
    mac.update(parametros.as_bytes());
    mac.verify_slice(&de_base64(firma).ok_or_else(no_valida)?)
        .map_err(|_| no_valida())?;
    if texto("Ds_MerchantCode") != COMERCIO
        || texto("Ds_Currency") != EUR
        || texto("Ds_TransactionType") != "0"
    {
        return Err(no_valida());
    }
    Ok(Respuesta {
        importe_cent: texto("Ds_Amount").parse().map_err(|_| no_valida())?,
        codigo: texto("Ds_Response"),
        autorizacion: texto("Ds_AuthorisationCode"),
        referencia,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Ejemplo de la documentación oficial («Firmar una operación»).
    #[test]
    fn pi59_firma_como_el_ejemplo_de_redsys() {
        let parametros = "eyJEU19NRVJDSEFOVF9BTU9VTlQiOiI5OTkiLCJEU19NRVJDSEFOVF9PUkRFUiI6IjEyMzQ1Njc4OTAiLCJEU19NRVJDSEFOVF9NRVJDSEFOVENPREUiOiI5OTkwMDg4ODEiLCJEU19NRVJDSEFOVF9DVVJSRU5DWSI6Ijk3OCIsIkRTX01FUkNIQU5UX1RSQU5TQUNUSU9OVFlQRSI6IjAiLCJEU19NRVJDSEFOVF9URVJNSU5BTCI6IjEiLCJEU19NRVJDSEFOVF9NRVJDSEFOVFVSTCI6Imh0dHA6XC9cL3d3dy5wcnVlYmEuY29tXC91cmxOb3RpZmljYWNpb24ucGhwIiwiRFNfTUVSQ0hBTlRfVVJMT0siOiJodHRwOlwvXC93d3cucHJ1ZWJhLmNvbVwvdXJsT0sucGhwIiwiRFNfTUVSQ0hBTlRfVVJMS08iOiJodHRwOlwvXC93d3cucHJ1ZWJhLmNvbVwvdXJsS08ucGhwIn0";
        assert_eq!(
            firmar("1234567890", parametros).expect("firma"),
            "Vjo02eSWq249IeZZp3R-ArFnGLhKY0OuzDDlx1BuVtZDC2yhczA7_11uZhsYzLZBCMFAz8u8uzGDX3AErHKmmw"
        );
    }

    #[test]
    fn pi59_solo_admite_respuestas_firmadas_del_comercio() {
        let respuesta = |comercio: &str, codigo: &str| {
            let p = STANDARD.encode(
                json!({
                    "Ds_Order": "1222ABCDEFGH", "Ds_Amount": "2420", "Ds_Currency": "978",
                    "Ds_MerchantCode": comercio, "Ds_TransactionType": "0",
                    "Ds_Response": codigo, "Ds_AuthorisationCode": "123456",
                })
                .to_string(),
            );
            let f = firmar("1222ABCDEFGH", &p).expect("firma");
            (p, f)
        };
        let (p, f) = respuesta(COMERCIO, "0000");
        let r = leer_respuesta(VERSION_FIRMA, &p, &f).expect("válida");
        assert!(r.aceptada());
        assert_eq!(
            (r.importe_cent, r.referencia.as_str()),
            (2420, "1222ABCDEFGH")
        );

        let (denegada, firma_denegada) = respuesta(COMERCIO, "0190");
        let r = leer_respuesta(VERSION_FIRMA, &denegada, &firma_denegada).expect("válida");
        assert!(!r.aceptada());
        // Los datos de una con la firma de otra, otra versión de firma y otro comercio.
        assert!(leer_respuesta(VERSION_FIRMA, &denegada, &f).is_err());
        assert!(leer_respuesta("HMAC_SHA256_V1", &p, &f).is_err());
        let (p, f) = respuesta("999999999", "0000");
        assert!(leer_respuesta(VERSION_FIRMA, &p, &f).is_err());
        assert!(leer_respuesta(VERSION_FIRMA, "%%%", "").is_err());
    }

    #[test]
    fn pi59_la_referencia_tiene_la_forma_que_pide_redsys() {
        let r = nueva_referencia().expect("referencia");
        assert_eq!(r.len(), LARGO_REFERENCIA);
        assert!(r[..4].bytes().all(|b| b.is_ascii_digit()));
        assert!(r.bytes().all(|b| b.is_ascii_alphanumeric()));
    }
}
