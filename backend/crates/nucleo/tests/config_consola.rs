//! Configuración de la consola Telnet de diagnóstico (plan de pruebas del bloque de David,
//! `pruebas/modulos/nucleo-servidor.md`, T-NUC-D01 y T-NUC-D02; RNF-05, RNF-17, PI-118).
//!
//! `config.rs` ya prueba el valor por defecto, 127.0.0.1 y 0.0.0.0; aquí van IPv6 y las
//! direcciones de la red local o con nombre.

use std::collections::HashMap;

use nucleo::config::Configuracion;

fn con_consola(valor: Option<&str>) -> nucleo::Resultado<Configuracion> {
    let mut v = HashMap::from([("AMASON_BD_URL".to_string(), "mysql://u:p@h/db".to_string())]);
    if let Some(valor) = valor {
        v.insert("AMASON_CONSOLA_TELNET".into(), valor.into());
    }
    Configuracion::desde_mapa(&v)
}

#[test]
fn d01_desactivada_si_no_se_configura() {
    assert_eq!(con_consola(None).expect("válida").consola_telnet, None);
}

#[test]
fn d02_solo_escucha_en_el_propio_equipo() {
    let c = con_consola(Some("[::1]:2323")).expect("::1 vale");
    assert!(c.consola_telnet.is_some_and(|d| d.ip().is_loopback()));
    for valor in [
        "192.168.1.10:2323",
        "10.0.0.5:23",
        "[::]:2323",
        "[fe80::1]:2323",
        "localhost:2323",
        "127.0.0.1",
        "2323",
    ] {
        let e = con_consola(Some(valor)).expect_err(valor);
        assert!(
            e.to_string().contains("AMASON_CONSOLA_TELNET"),
            "{valor}: {e}"
        );
    }
}
