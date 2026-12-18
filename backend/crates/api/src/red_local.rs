//! Acceso al escaparate desde la red local (RNF-18, ADR-0016).
//!
//! La IP sale de [`ConnectInfo`], que pone el servidor (`into_make_service_with_connect_info`).
//! Se ignora `X-Forwarded-For`. Si no hay `ConnectInfo` (pruebas que montan el router sin
//! servidor), la petición sigue su curso.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::extract::{ConnectInfo, Request};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::Response;

use crate::error::problema;

/// Admite loopback, direcciones privadas IPv4, locales únicas IPv6 y de enlace local.
/// Las IPv4 mapeadas en IPv6 se clasifican según su IPv4.
pub fn es_de_red_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ipv4_de_red_local(ip),
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(ip) => ipv4_de_red_local(ip),
            None => {
                ip.is_loopback() || matches!(ip.segments()[0], 0xfc00..=0xfdff | 0xfe80..=0xfebf)
            }
        },
    }
}

fn ipv4_de_red_local(ip: Ipv4Addr) -> bool {
    ip.is_loopback() || ip.is_private() || ip.is_link_local()
}

/// Capa de Axum (`middleware::from_fn`) que restringe una ruta a la red local.
pub async fn solo_red_local(peticion: Request, siguiente: Next) -> Response {
    let fuera_de_red_local = peticion
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .is_some_and(|c| !es_de_red_local(c.0.ip()));
    if fuera_de_red_local {
        return problema(
            StatusCode::FORBIDDEN,
            "fuera_de_red_local",
            "El escaparate solo está disponible desde la red local.",
            None,
        );
    }
    siguiente.run(peticion).await
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rnf18_clasifica_ipv4() {
        for direccion in [
            "127.0.0.1",
            "127.255.255.254",
            "10.9.7.1",
            "172.16.0.1",
            "172.31.255.254",
            "192.168.1.20",
            "169.254.1.1",
        ] {
            assert!(
                es_de_red_local(direccion.parse().expect("IP")),
                "{direccion}"
            );
        }
        for direccion in [
            "8.8.8.8",
            "100.64.0.1",
            "172.15.255.254",
            "172.32.0.1",
            "169.253.255.254",
            "169.255.0.1",
            "0.0.0.0",
        ] {
            assert!(
                !es_de_red_local(direccion.parse().expect("IP")),
                "{direccion}"
            );
        }
    }

    #[test]
    fn rnf18_clasifica_ipv6() {
        for direccion in ["::1", "fc00::1", "fdff::1", "fe80::1", "febf::1"] {
            assert!(
                es_de_red_local(direccion.parse().expect("IP")),
                "{direccion}"
            );
        }
        for direccion in ["::", "2001:db8::1", "fe7f::1", "fec0::1", "ff02::1"] {
            assert!(
                !es_de_red_local(direccion.parse().expect("IP")),
                "{direccion}"
            );
        }
    }

    #[test]
    fn rnf18_clasifica_ipv4_mapeada_segun_su_ipv4() {
        for direccion in [
            "::ffff:127.0.0.1",
            "::ffff:10.9.7.1",
            "::ffff:172.16.0.1",
            "::ffff:192.168.1.20",
            "::ffff:169.254.1.1",
        ] {
            assert!(
                es_de_red_local(direccion.parse().expect("IP")),
                "{direccion}"
            );
        }
        for direccion in ["::ffff:8.8.8.8", "::ffff:0.0.0.0", "::192.168.1.20"] {
            assert!(
                !es_de_red_local(direccion.parse().expect("IP")),
                "{direccion}"
            );
        }
    }
}
