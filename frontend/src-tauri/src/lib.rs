//! amaSón para escritorio y Android.
//!
//! Con `tauri.conf.json` es la demostración: el frontend compilado con `demo-local` lleva dentro el
//! backend simulado y no se conecta a ningún servidor. Con `tauri.conectado.conf.json` es el
//! ejecutable conectado (ADR-0014, ADR-0016) [PROVISIONAL · PI-72], que busca el servidor en la
//! red local.
//!
//! La única orden nativa que ve la página es `direcciones_locales`: las IP de este aparato en la
//! red local, para que la app conectada pueda buscar el servidor en su propia red (RNF-18). No
//! envía nada ni abre puertos.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

/// IPv4 de este aparato en las redes en las que está (wifi, cable o punto de acceso del móvil).
///
/// Se «conecta» un socket UDP hacia direcciones privadas y públicas: el sistema elige por qué
/// red saldría y deja ver la IP propia en ella. Conectar un socket UDP no envía ningún paquete.
#[tauri::command]
fn direcciones_locales() -> Vec<String> {
    let destinos = [
        "10.255.255.255:9",
        "172.31.255.255:9",
        "192.168.255.255:9",
        "1.1.1.1:9",
    ];
    let mut ips: Vec<String> = Vec::new();
    for destino in destinos {
        let Ok(socket) = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)) else {
            continue;
        };
        if socket.connect(destino).is_err() {
            continue;
        }
        if let Ok(local) = socket.local_addr()
            && let IpAddr::V4(ip) = local.ip()
            && !ip.is_loopback()
            && !ip.is_link_local()
            && !ip.is_unspecified()
        {
            let texto = ip.to_string();
            if !ips.contains(&texto) {
                ips.push(texto);
            }
        }
    }
    ips
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn ejecutar() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![direcciones_locales])
        .run(tauri::generate_context!())
        .expect("no se ha podido abrir amaSón");
}
