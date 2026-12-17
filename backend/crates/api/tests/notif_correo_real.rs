//! Avisos por correo real a clientes dados de alta (PI-86, PI-65, RN-20, RNF-08; decisión del
//! Product Owner del 17 dic 2026, ADR-0025), contra una MariaDB real y un servidor SMTP de mentira.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): ningún correo sale
//! de la máquina.

mod qa_comun;

use std::sync::{Arc, Mutex};

use notif::correo::EnviadorAvisos;
use notif::interfaz::{self, Destino, NuevoAviso};
use notif::servicio::ServicioNotif;
use nucleo::config::{ConfigServidorCorreo, SeguridadCorreo};
use qa_comun::preparar;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

/// Lo que ha recibido el servidor SMTP de mentira.
#[derive(Debug, Default, Clone)]
struct Recibido {
    destinatarios: Vec<String>,
    datos: String,
}

/// Servidor SMTP de mentira. `rcpt` es la respuesta a cada `RCPT TO`.
async fn smtp_de_prueba(rcpt: &'static str) -> (u16, Arc<Mutex<Vec<Recibido>>>) {
    let oyente = TcpListener::bind("127.0.0.1:0").await.expect("puerto");
    let puerto = oyente.local_addr().expect("dirección").port();
    let recibidos = Arc::new(Mutex::new(Vec::new()));
    let copia = recibidos.clone();
    tokio::spawn(async move {
        while let Ok((flujo, _)) = oyente.accept().await {
            let recibidos = copia.clone();
            tokio::spawn(async move {
                let (lector, mut escritor) = flujo.into_split();
                let mut lector = BufReader::new(lector);
                let mut actual = Recibido::default();
                escritor.write_all(b"220 prueba ESMTP\r\n").await.ok();
                let mut linea = String::new();
                loop {
                    linea.clear();
                    if lector.read_line(&mut linea).await.unwrap_or(0) == 0 {
                        return;
                    }
                    let orden = linea.trim_end().to_string();
                    let mayus = orden.to_uppercase();
                    let respuesta = if mayus.starts_with("EHLO") || mayus.starts_with("HELO") {
                        "250 prueba".to_string()
                    } else if mayus.starts_with("MAIL FROM:") {
                        actual = Recibido::default();
                        "250 OK".into()
                    } else if mayus.starts_with("RCPT TO:") {
                        actual
                            .destinatarios
                            .push(orden[8..].trim_matches(['<', '>', ' ']).to_string());
                        rcpt.into()
                    } else if mayus == "DATA" {
                        escritor.write_all(b"354 adelante\r\n").await.ok();
                        loop {
                            linea.clear();
                            if lector.read_line(&mut linea).await.unwrap_or(0) == 0 {
                                return;
                            }
                            if linea == ".\r\n" {
                                break;
                            }
                            actual.datos.push_str(&linea);
                        }
                        recibidos.lock().expect("cerrojo").push(actual.clone());
                        "250 en cola".into()
                    } else if mayus == "QUIT" {
                        escritor.write_all(b"221 adios\r\n").await.ok();
                        return;
                    } else {
                        "250 OK".into()
                    };
                    escritor
                        .write_all(format!("{respuesta}\r\n").as_bytes())
                        .await
                        .ok();
                }
            });
        }
    });
    (puerto, recibidos)
}

fn enviador(puerto: u16) -> EnviadorAvisos {
    EnviadorAvisos::new(
        &ConfigServidorCorreo {
            servidor: "127.0.0.1".into(),
            puerto,
            seguridad: SeguridadCorreo::Ninguna,
            usuario: None,
            clave: None,
        },
        Some("amasonerp@example.com"),
    )
    .expect("enviador")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn los_avisos_a_clientes_salen_por_correo_con_su_adjunto() {
    let Some(e) = preparar("notifcorreo").await else {
        return;
    };
    let raiz = e.raiz().await;
    let correo_cliente = e.interno("cliente");
    let cliente: u64 = e
        .alta(&raiz, &correo_cliente, "cliente", "CLIENTE", None)
        .await
        .parse()
        .expect("id");
    let repartidor: u64 = e
        .alta(
            &raiz,
            &e.interno("repartidor"),
            "interno",
            "REPARTIDOR",
            Some("LOG"),
        )
        .await
        .parse()
        .expect("id");
    let pdf = b"%PDF-1.4\n% factura de prueba\n".to_vec();

    let mut c = e.pool.acquire().await.expect("conexión");
    // Con la factura adjunta: a la cola de correo.
    let con_factura = interfaz::avisar(
        &mut c,
        &Destino::Usuario(cliente),
        &NuevoAviso::new("marketplace.compra_confirmada", "Pedido PED-QA confirmado")
            .con_cuerpo("Gracias por tu compra.\n\nTe adjuntamos la factura.")
            .con_adjunto("factura-A2026-QA.pdf", "application/pdf", &pdf),
    )
    .await
    .expect("aviso con factura");
    assert_eq!(
        interfaz::estado_correo(&mut c, con_factura)
            .await
            .expect("estado")
            .as_deref(),
        Some("pendiente")
    );
    // Sin pedirlo, solo en la campana.
    let solo_app = interfaz::avisar(
        &mut c,
        &Destino::Usuario(cliente),
        &NuevoAviso::new("envios.estado_cambiado", "Tu pedido: recibida"),
    )
    .await
    .expect("aviso sin correo");
    assert_eq!(
        interfaz::estado_correo(&mut c, solo_app)
            .await
            .expect("estado"),
        None
    );
    // A un trabajador no le llega por correo aunque se pida (RN-20).
    let trabajador = interfaz::avisar(
        &mut c,
        &Destino::Usuario(repartidor),
        &NuevoAviso::new("envios.estado_cambiado", "Para un trabajador").tambien_por_correo(),
    )
    .await
    .expect("aviso a trabajador");
    assert_eq!(
        interfaz::estado_correo(&mut c, trabajador)
            .await
            .expect("estado"),
        None
    );
    // En un aviso de grupo, solo el cliente.
    let grupo = interfaz::avisar_a_usuarios(
        &mut c,
        &[repartidor, cliente],
        &NuevoAviso::new("envios.estado_cambiado", "Tu pedido: en reparto").tambien_por_correo(),
    )
    .await
    .expect("aviso de grupo");
    assert_eq!(grupo.len(), 2);
    let (en_cola,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_correo c JOIN notif_notificacion n ON n.id = c.notificacion_id \
         WHERE n.titulo = 'Tu pedido: en reparto' AND n.usuario_id = ?",
    )
    .bind(cliente)
    .fetch_one(&e.pool)
    .await
    .expect("cola");
    assert_eq!(en_cola, 1);
    let (del_trabajador,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM notif_correo c JOIN notif_notificacion n ON n.id = c.notificacion_id \
         WHERE n.usuario_id = ?",
    )
    .bind(repartidor)
    .fetch_one(&e.pool)
    .await
    .expect("cola");
    assert_eq!(del_trabajador, 0);
    // A quien no está dado de alta no se le escribe de verdad (RN-20).
    let externo = interfaz::avisar(
        &mut c,
        &Destino::Externo(e.externo("sin-cuenta")),
        &NuevoAviso::new("terceros.solicitud_resuelta", "Solicitud resuelta").tambien_por_correo(),
    )
    .await
    .expect("aviso externo");
    assert_eq!(
        interfaz::estado_correo(&mut c, externo)
            .await
            .expect("estado"),
        None
    );
    // Un adjunto sin nombre no vale.
    let malo = interfaz::avisar(
        &mut c,
        &Destino::Usuario(cliente),
        &NuevoAviso::new("marketplace.compra_confirmada", "Malo").con_adjunto(
            " ",
            "application/pdf",
            &pdf,
        ),
    )
    .await;
    assert!(malo.is_err());

    // --- Envío: el SMTP acepta y el correo lleva texto, HTML y la factura.
    let servicio = ServicioNotif::new(e.pool.clone());
    let (puerto, recibidos) = smtp_de_prueba("250 OK").await;
    let resumen = servicio
        .enviar_correos(&enviador(puerto))
        .await
        .expect("envío");
    assert!(resumen.enviados >= 2, "{resumen:?}");
    assert_eq!(
        interfaz::estado_correo(&mut c, con_factura)
            .await
            .expect("estado")
            .as_deref(),
        Some("enviado")
    );
    let al_cliente: Vec<Recibido> = recibidos
        .lock()
        .expect("cerrojo")
        .iter()
        .filter(|r| {
            r.destinatarios
                .iter()
                .any(|d| d.eq_ignore_ascii_case(&correo_cliente))
        })
        .cloned()
        .collect();
    assert_eq!(al_cliente.len(), 2, "{al_cliente:?}");
    let factura = al_cliente
        .iter()
        .find(|r| r.datos.contains("factura-A2026-QA.pdf"))
        .expect("correo con la factura");
    assert!(factura.datos.contains("application/pdf"));
    assert!(factura.datos.contains("text/html"));
    assert!(factura.datos.contains("amasonerp@example.com"));

    // --- Si el servidor lo rechaza del todo (5xx), queda en «error» con su motivo (RNF-08).
    let rechazado = interfaz::avisar(
        &mut c,
        &Destino::Usuario(cliente),
        &NuevoAviso::new("envios.estado_cambiado", "Tu pedido: entregado").tambien_por_correo(),
    )
    .await
    .expect("aviso");
    let (puerto, _) = smtp_de_prueba("550 no existe").await;
    let resumen = servicio
        .enviar_correos(&enviador(puerto))
        .await
        .expect("envío");
    assert!(resumen.fallidos >= 1, "{resumen:?}");
    assert_eq!(
        interfaz::estado_correo(&mut c, rechazado)
            .await
            .expect("estado")
            .as_deref(),
        Some("error")
    );
    let (error,): (Option<String>,) =
        sqlx::query_as("SELECT ultimo_error FROM notif_correo WHERE notificacion_id = ?")
            .bind(rechazado)
            .fetch_one(&e.pool)
            .await
            .expect("error");
    assert!(error.is_some_and(|t| t.contains("550")));
    drop(c);
    e.limpiar().await;
}
