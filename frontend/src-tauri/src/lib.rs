//! amaSón para escritorio y Android.
//!
//! Con `tauri.conf.json` es la demostración: el frontend compilado con `demo-local` lleva dentro el
//! backend simulado y no se conecta a ningún servidor. Con `tauri.conectado.conf.json` es el
//! ejecutable conectado (ADR-0014, ADR-0016) [PROVISIONAL · PI-72], que busca el servidor en la
//! red local.
//!
//! La página ve la orden nativa `direcciones_locales`: las IP de este aparato en la red local,
//! para que la app conectada pueda buscar el servidor en su propia red (RNF-18). No envía nada ni
//! abre puertos. El escritorio conectado (`--features conectado`) ve además
//! `buscar_actualizacion` e `instalar_actualizacion`, que traen la versión nueva del propio
//! servidor (ADR-0019), y `servidor_propio`, `arrancar_servidor_propio` y `marcar_servidor`: en el
//! equipo marcado como servidor, la app arranca el servidor que lleva dentro (ADR-0021).

use std::net::{IpAddr, Ipv4Addr, UdpSocket};

#[cfg(all(feature = "conectado", desktop))]
mod actualizador;
#[cfg(all(feature = "conectado", desktop))]
mod servidor_propio;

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
    let constructor = tauri::Builder::default();
    #[cfg(all(feature = "conectado", desktop))]
    let constructor = constructor
        .plugin(tauri_plugin_updater::Builder::new().build())
        .invoke_handler(tauri::generate_handler![
            direcciones_locales,
            actualizador::buscar_actualizacion,
            actualizador::instalar_actualizacion,
            servidor_propio::servidor_propio,
            servidor_propio::arrancar_servidor_propio,
            servidor_propio::marcar_servidor
        ]);
    #[cfg(not(all(feature = "conectado", desktop)))]
    let constructor = constructor.invoke_handler(tauri::generate_handler![direcciones_locales]);
    constructor
        .run(tauri::generate_context!())
        .expect("no se ha podido abrir amaSón");
}
