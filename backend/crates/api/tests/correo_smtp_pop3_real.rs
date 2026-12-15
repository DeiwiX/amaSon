//! Correo con el exterior: envío por SMTP desde la cola de salida y recogida por POP3, contra una
//! MariaDB real (RF-95, RF-96, RF-98, RNF-08).
//!
//! Los servidores SMTP y POP3 son de mentira, dentro de la propia prueba, para que funcione sin
//! Docker ni red. Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06):
//! usuarios `prueba-qa-smtp-…`.

mod qa_comun;

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use axum::http::{Method, StatusCode};
use correo::salida::EnviadorSmtp;
use correo::servicio::ServicioCorreo;
use nucleo::config::{ConfigServidorCorreo, SeguridadCorreo};
use qa_comun::{Entorno, preparar};
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

const MENSAJES: &str = "/api/v1/correo/mensajes";

/// Las pruebas de este fichero vacían la misma cola de salida: una a la vez.
static UNA_A_LA_VEZ: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Lo que ha recibido el servidor SMTP de mentira.
#[derive(Debug, Default, Clone)]
struct Recibido {
    remitente: String,
    destinatarios: Vec<String>,
    datos: String,
}

/// Servidor SMTP de mentira. `rcpt` es la respuesta a cada `RCPT TO` (por ejemplo `250 OK` o
/// `550 no existe`).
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
                        actual.remitente = orden[10..].trim_matches(['<', '>', ' ']).to_string();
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

/// Lo que ha pedido el cliente al servidor POP3 de mentira.
#[derive(Debug, Default)]
struct Pedidos {
    descargados: Vec<u32>,
    borrados: Vec<u32>,
}

/// Servidor POP3 de mentira con estos correos (identificador único, contenido).
async fn pop3_de_prueba(correos: Vec<(String, String)>) -> (u16, Arc<Mutex<Pedidos>>) {
    let oyente = TcpListener::bind("127.0.0.1:0").await.expect("puerto");
    let puerto = oyente.local_addr().expect("dirección").port();
    let pedidos = Arc::new(Mutex::new(Pedidos::default()));
    let copia = pedidos.clone();
    tokio::spawn(async move {
        while let Ok((flujo, _)) = oyente.accept().await {
            let pedidos = copia.clone();
            let correos = correos.clone();
            tokio::spawn(async move {
                let (lector, mut escritor) = flujo.into_split();
                let mut lector = BufReader::new(lector);
                escritor.write_all(b"+OK POP3 de prueba\r\n").await.ok();
                let mut linea = String::new();
                loop {
                    linea.clear();
                    if lector.read_line(&mut linea).await.unwrap_or(0) == 0 {
                        return;
                    }
                    let orden = linea.trim_end().to_string();
                    let (verbo, arg) = orden.split_once(' ').unwrap_or((&orden, ""));
                    let numero: usize = arg.parse().unwrap_or(0);
                    let respuesta = match verbo.to_uppercase().as_str() {
                        "USER" | "PASS" => "+OK\r\n".to_string(),
                        "UIDL" => {
                            let mut r = String::from("+OK\r\n");
                            for (i, (uid, _)) in correos.iter().enumerate() {
                                r.push_str(&format!("{} {uid}\r\n", i + 1));
                            }
                            r + ".\r\n"
                        }
                        "LIST" => {
                            let mut r = String::from("+OK\r\n");
                            for (i, (_, c)) in correos.iter().enumerate() {
                                r.push_str(&format!("{} {}\r\n", i + 1, c.len()));
                            }
                            r + ".\r\n"
                        }
                        "RETR" if (1..=correos.len()).contains(&numero) => {
                            pedidos
                                .lock()
                                .expect("cerrojo")
                                .descargados
                                .push(numero as u32);
                            let mut r = String::from("+OK\r\n");
                            for l in correos[numero - 1].1.split("\r\n") {
                                if l.starts_with('.') {
                                    r.push('.');
                                }
                                r.push_str(l);
                                r.push_str("\r\n");
                            }
                            r + ".\r\n"
                        }
                        "DELE" if (1..=correos.len()).contains(&numero) => {
                            pedidos
                                .lock()
                                .expect("cerrojo")
                                .borrados
                                .push(numero as u32);
                            "+OK\r\n".into()
                        }
                        "QUIT" => {
                            escritor.write_all(b"+OK adios\r\n").await.ok();
                            return;
                        }
                        _ => "-ERR no entiendo\r\n".into(),
                    };
                    escritor.write_all(respuesta.as_bytes()).await.ok();
                }
            });
        }
    });
    (puerto, pedidos)
}

fn servidor(puerto: u16) -> ConfigServidorCorreo {
    ConfigServidorCorreo {
        servidor: "127.0.0.1".into(),
        puerto,
        seguridad: SeguridadCorreo::Ninguna,
        usuario: Some("amason".into()),
        clave: Some("clave-de-prueba".into()),
    }
}

/// Como Mailpit en local: SMTP sin usuario.
fn sin_usuario(puerto: u16) -> ConfigServidorCorreo {
    ConfigServidorCorreo {
        usuario: None,
        clave: None,
        ..servidor(puerto)
    }
}

fn correo(de: &str, para: &str, id: &str, extra: &str, asunto: &str, texto: &str) -> String {
    format!(
        "From: {de}\r\nTo: {para}\r\nSubject: {asunto}\r\nMessage-ID: {id}\r\n{extra}\
         Content-Type: text/plain; charset=utf-8\r\n\r\n{texto}\r\n"
    )
}

async fn limpiar_extra(e: &Entorno) {
    sqlx::query("DELETE FROM correo_contacto_confianza WHERE email LIKE ?")
        .bind(format!("{}%@externo.example", e.prefijo))
        .execute(&e.pool)
        .await
        .expect("limpia confianza");
}

async fn salida(e: &Entorno, mensaje: u64) -> (String, i16, Option<String>) {
    sqlx::query_as(
        "SELECT CAST(estado AS CHAR), intentos, ultimo_error FROM correo_salida \
         WHERE mensaje_id = ?",
    )
    .bind(mensaje)
    .fetch_one(&e.pool)
    .await
    .expect("fila de salida")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn envio_por_smtp_y_recogida_por_pop3() {
    let _turno = UNA_A_LA_VEZ.lock().await;
    let Some(e) = preparar("smtp").await else {
        return;
    };
    limpiar_extra(&e).await;
    let directorio = std::env::temp_dir().join(format!("amason-smtp-{}", std::process::id()));
    let almacen = docs::almacen::Almacen::new(&directorio);
    let servicio = ServicioCorreo::new(e.pool.clone());

    let raiz = e.interno("root");
    let t_raiz = e.raiz().await;
    let ana = e.interno("ana");
    e.alta(&t_raiz, &ana, "interno", "VENTAS", Some("VENT"))
        .await;
    let socio = e.externo("socio");
    sqlx::query("INSERT INTO correo_contacto_confianza (email, nombre) VALUES (?, 'Socio')")
        .bind(&socio)
        .execute(&e.pool)
        .await
        .expect("contacto de confianza");

    // --- Un correo a un externo y a una trabajadora: a ella se le entrega dentro; al externo
    // le queda pendiente de salir por SMTP.
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_raiz),
            Some(json!({
                "para": [socio],
                "cc": [ana],
                "asunto": "Propuesta de colaboración",
                "cuerpo": "Hola:\n.\nlínea que empieza por punto y acentos: ñandú.",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let enviado: u64 = r.cuerpo["id"]
        .as_str()
        .expect("id")
        .parse()
        .expect("número");
    let r = e
        .pedir(
            Method::GET,
            &format!("{MENSAJES}/{enviado}"),
            Some(&t_raiz),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["envio_externo"], "pendiente", "{}", r.cuerpo);
    let (message_id,): (String,) =
        sqlx::query_as("SELECT message_id FROM correo_mensaje WHERE id = ?")
            .bind(enviado)
            .fetch_one(&e.pool)
            .await
            .expect("message_id");

    // --- Servidor SMTP caído: se reintenta más tarde, sin perder el correo (RNF-08).
    let libre = TcpListener::bind("127.0.0.1:0").await.expect("puerto");
    let sin_servidor = libre.local_addr().expect("dirección").port();
    drop(libre);
    let caido = EnviadorSmtp::new(&sin_usuario(sin_servidor)).expect("smtp");
    let resumen = servicio
        .enviar_cola(&caido, &almacen)
        .await
        .expect("pasada");
    assert!(resumen.reintentos >= 1, "{resumen:?}");
    let (estado, intentos, error) = salida(&e, enviado).await;
    assert_eq!((estado.as_str(), intentos), ("pendiente", 1));
    assert!(error.is_some());
    // Hasta que pase la espera no se vuelve a intentar.
    let (puerto, recibidos) = smtp_de_prueba("250 OK").await;
    let smtp = EnviadorSmtp::new(&sin_usuario(puerto)).expect("smtp");
    servicio.enviar_cola(&smtp, &almacen).await.expect("pasada");
    assert_eq!(salida(&e, enviado).await.0, "pendiente");
    sqlx::query("UPDATE correo_salida SET proximo_intento = '2000-01-01' WHERE mensaje_id = ?")
        .bind(enviado)
        .execute(&e.pool)
        .await
        .expect("adelanta el reintento");

    // --- Con el servidor en marcha sale: el sobre solo lleva al externo; las cabeceras, a todos.
    let resumen = servicio.enviar_cola(&smtp, &almacen).await.expect("pasada");
    assert!(
        resumen.enviados >= 1,
        "{resumen:?} {:?}",
        salida(&e, enviado).await
    );
    assert_eq!(salida(&e, enviado).await.0, "enviado");
    let lista = recibidos.lock().expect("cerrojo").clone();
    let nuestro = lista
        .iter()
        .find(|c| c.datos.contains(&message_id))
        .unwrap_or_else(|| panic!("no ha llegado {message_id}: {lista:?}"));
    assert_eq!(nuestro.remitente, raiz);
    assert_eq!(nuestro.destinatarios, vec![socio.clone()]);
    assert!(
        nuestro.datos.contains("Subject: Propuesta de"),
        "{}",
        nuestro.datos
    );
    assert!(nuestro.datos.contains(&ana), "{}", nuestro.datos);
    let r = e
        .pedir(
            Method::GET,
            &format!("{MENSAJES}/{enviado}"),
            Some(&t_raiz),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["envio_externo"], "enviado", "{}", r.cuerpo);

    // --- Un destinatario que el servidor rechaza del todo (5xx) queda en error, sin reintentos.
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_raiz),
            Some(json!({ "para": [socio], "asunto": "Otra", "cuerpo": "Segundo correo." })),
        )
        .await;
    let segundo: u64 = r.cuerpo["id"]
        .as_str()
        .expect("id")
        .parse()
        .expect("número");
    let (puerto_malo, _) = smtp_de_prueba("550 buzón inexistente").await;
    let rechaza = EnviadorSmtp::new(&sin_usuario(puerto_malo)).expect("smtp");
    servicio
        .enviar_cola(&rechaza, &almacen)
        .await
        .expect("pasada");
    assert_eq!(salida(&e, segundo).await.0, "error");

    // --- Recogida por POP3: la respuesta del socio entra en la conversación; lo de un
    // desconocido, en solicitudes; lo enviado por amaSón y lo que no es para amaSón se deja.
    let desconocido = e.externo("nuevo");
    let correos = vec![
        (
            "uid-respuesta".to_string(),
            correo(
                &format!("Socio <{socio}>"),
                &raiz,
                "<respuesta-1@externo.example>",
                &format!("In-Reply-To: {message_id}\r\nReferences: {message_id}\r\n"),
                "Re: Propuesta de colaboración",
                "Nos interesa, hablamos el lunes.",
            ),
        ),
        (
            "uid-desconocido".to_string(),
            correo(
                &format!("Comercio Nuevo <{desconocido}>"),
                &ana,
                "<nuevo-1@externo.example>",
                "",
                "Queremos vender con vosotros",
                "Somos una tienda de Burgos y queremos colaborar.",
            ),
        ),
        (
            "uid-propio".to_string(),
            correo(&raiz, &socio, &message_id, "", "Propuesta", "copia"),
        ),
        (
            "uid-ajeno".to_string(),
            correo(
                &socio,
                "otro@fuera.example",
                "<ajeno@externo.example>",
                "",
                "Nada",
                "No es para amaSón.",
            ),
        ),
    ];
    let (puerto_pop3, pedidos) = pop3_de_prueba(correos.clone()).await;
    let mut vistos = HashSet::new();
    let resumen = servicio
        .recoger_pop3(&servidor(puerto_pop3), &almacen, &mut vistos)
        .await
        .expect("recogida");
    assert_eq!((resumen.recogidos, resumen.omitidos), (2, 2), "{resumen:?}");
    {
        let p = pedidos.lock().expect("cerrojo");
        assert_eq!(p.borrados, vec![1, 2]);
        assert_eq!(p.descargados, vec![1, 2, 3, 4]);
    }
    let (hilo,): (Option<String>,) = sqlx::query_as(
        "SELECT m.hilo_id FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.direccion = ? AND m.message_id = '<respuesta-1@externo.example>'",
    )
    .bind(&raiz)
    .fetch_one(&e.pool)
    .await
    .expect("respuesta entregada");
    assert_eq!(hilo.as_deref(), Some(message_id.as_str()));
    let (solicitudes,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM terceros_solicitud WHERE email = ?")
            .bind(&desconocido)
            .fetch_one(&e.pool)
            .await
            .expect("solicitud");
    assert_eq!(solicitudes, 1);

    // La pasada siguiente no vuelve a descargar lo que se dejó en el servidor.
    servicio
        .recoger_pop3(&servidor(puerto_pop3), &almacen, &mut vistos)
        .await
        .expect("recogida");
    assert_eq!(
        pedidos.lock().expect("cerrojo").descargados,
        vec![1, 2, 3, 4, 1, 2]
    );

    // Si el mismo correo llega otra vez (el servidor no llegó a borrarlo), no se duplica.
    let (otro_pop3, _) = pop3_de_prueba(vec![correos[0].clone()]).await;
    let resumen = servicio
        .recoger_pop3(&servidor(otro_pop3), &almacen, &mut HashSet::new())
        .await
        .expect("recogida");
    assert_eq!(resumen.recogidos, 1);
    let (copias,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM correo_mensaje WHERE message_id = '<respuesta-1@externo.example>'",
    )
    .fetch_one(&e.pool)
    .await
    .expect("copias");
    assert_eq!(copias, 1);

    limpiar_extra(&e).await;
    e.limpiar().await;
    let _ = std::fs::remove_dir_all(&directorio);
}

/// Con una sola cuenta real (`AMASON_CORREO_CUENTA`): el correo sale «De:» la cuenta con
/// «Responder a:» la dirección pública del trabajador, y lo que llega a `cuenta+etiqueta@…`
/// entra en su buzón (RF-95, RF-96, RNF-17).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn cuenta_publica_con_etiquetas() {
    let _turno = UNA_A_LA_VEZ.lock().await;
    let Some(e) = preparar("smtpcta").await else {
        return;
    };
    limpiar_extra(&e).await;
    let directorio = std::env::temp_dir().join(format!("amason-smtpcta-{}", std::process::id()));
    let almacen = docs::almacen::Almacen::new(&directorio);
    let cuenta = "cuenta.real@correo.example";
    let publica =
        Arc::new(correo::publica::CuentaPublica::new(cuenta, None).expect("cuenta válida"));
    let servicio = ServicioCorreo::new(e.pool.clone()).con_cuenta_publica(Some(publica.clone()));

    let raiz = e.interno("root");
    let t_raiz = e.raiz().await;
    let ana = e.interno("ana");
    e.alta(&t_raiz, &ana, "interno", "VENTAS", Some("VENT"))
        .await;
    let socio = e.externo("socio");
    sqlx::query("INSERT INTO correo_contacto_confianza (email, nombre) VALUES (?, 'Socio')")
        .bind(&socio)
        .execute(&e.pool)
        .await
        .expect("contacto de confianza");

    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_raiz),
            Some(json!({
                "para": [socio],
                "cc": [ana],
                "asunto": "Desde la cuenta real",
                "cuerpo": "Contestad a esta dirección.",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let enviado: u64 = r.cuerpo["id"]
        .as_str()
        .expect("id")
        .parse()
        .expect("número");
    let (message_id,): (String,) =
        sqlx::query_as("SELECT message_id FROM correo_mensaje WHERE id = ?")
            .bind(enviado)
            .fetch_one(&e.pool)
            .await
            .expect("message_id");

    let (puerto, recibidos) = smtp_de_prueba("250 OK").await;
    let smtp = EnviadorSmtp::new(&sin_usuario(puerto)).expect("smtp");
    servicio.enviar_cola(&smtp, &almacen).await.expect("pasada");
    assert_eq!(salida(&e, enviado).await.0, "enviado");
    let lista = recibidos.lock().expect("cerrojo").clone();
    let nuestro = lista
        .iter()
        .find(|c| c.datos.contains(&message_id))
        .unwrap_or_else(|| panic!("no ha llegado {message_id}: {lista:?}"));
    // El sobre y el «De:» son de la cuenta real; las respuestas van a la dirección pública.
    assert_eq!(nuestro.remitente, cuenta);
    assert_eq!(nuestro.destinatarios, vec![socio.clone()]);
    let publica_raiz = publica.direccion_de(&raiz);
    let publica_ana = publica.direccion_de(&ana);
    assert!(publica_raiz.starts_with("cuenta.real+"), "{publica_raiz}");
    let datos = nuestro.datos.replace("\r\n ", " ");
    assert!(datos.contains(&format!("<{cuenta}>")), "{datos}");
    assert!(datos.contains("Reply-To:"), "{datos}");
    assert!(datos.contains(&publica_raiz), "{datos}");
    assert!(datos.contains(&publica_ana), "{datos}");
    assert!(!datos.contains("@amason.example"), "{datos}");

    // La respuesta del socio llega a la dirección pública y entra en el buzón de quien escribió;
    // la de un desconocido a la cuenta de Ana, en solicitudes y en copia a los rangos superiores;
    // lo que va a la cuenta sin etiqueta y sin buzón general, en copia a los rangos superiores.
    let desconocido = e.externo("nuevo");
    let correos = vec![
        (
            "uid-cta-respuesta".to_string(),
            correo(
                &format!("Socio <{socio}>"),
                &publica_raiz.to_uppercase(),
                "<cta-respuesta@externo.example>",
                &format!("In-Reply-To: {message_id}\r\n"),
                "Re: Desde la cuenta real",
                "Recibido.",
            ),
        ),
        (
            "uid-cta-desconocido".to_string(),
            correo(
                &desconocido,
                &publica_ana,
                "<cta-nuevo@externo.example>",
                "",
                "Queremos colaborar",
                "Somos una tienda.",
            ),
        ),
        (
            "uid-cta-general".to_string(),
            correo(
                &socio,
                cuenta,
                "<cta-general@externo.example>",
                "",
                "Sin etiqueta",
                "A la cuenta.",
            ),
        ),
    ];
    let (puerto_pop3, _) = pop3_de_prueba(correos).await;
    let resumen = servicio
        .recoger_pop3(&servidor(puerto_pop3), &almacen, &mut HashSet::new())
        .await
        .expect("recogida");
    assert_eq!((resumen.recogidos, resumen.omitidos), (3, 0), "{resumen:?}");
    let (hilo,): (Option<String>,) = sqlx::query_as(
        "SELECT m.hilo_id FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.direccion = ? AND m.message_id = '<cta-respuesta@externo.example>'",
    )
    .bind(&raiz)
    .fetch_one(&e.pool)
    .await
    .expect("respuesta entregada");
    assert_eq!(hilo.as_deref(), Some(message_id.as_str()));
    let (solicitudes,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM terceros_solicitud WHERE email = ?")
            .bind(&desconocido)
            .fetch_one(&e.pool)
            .await
            .expect("solicitud");
    assert_eq!(solicitudes, 1);

    // El superadministrador (rangos superiores) recibe copia de los dos que no tenían a quién
    // llegar; Ana, que no es rango superior, no recibe la del desconocido.
    let asuntos_de = |direccion: String| {
        let pool = e.pool.clone();
        async move {
            let filas: Vec<(String,)> = sqlx::query_as(
                "SELECT m.asunto FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
                 WHERE b.direccion = ? AND m.message_id IN \
                 ('<cta-nuevo@externo.example>', '<cta-general@externo.example>') ORDER BY m.asunto",
            )
            .bind(direccion)
            .fetch_all(&pool)
            .await
            .expect("copias");
            filas.into_iter().map(|(a,)| a).collect::<Vec<_>>()
        }
    };
    let del_raiz = asuntos_de(raiz.clone()).await;
    assert_eq!(del_raiz.len(), 2, "{del_raiz:?}");
    assert!(
        del_raiz[0].starts_with("[Sin destinatario] Sin etiqueta"),
        "{del_raiz:?}"
    );
    assert!(del_raiz[1].starts_with("[Solicitud nº "), "{del_raiz:?}");
    assert!(
        del_raiz[1].ends_with("] Queremos colaborar"),
        "{del_raiz:?}"
    );
    assert!(asuntos_de(ana.to_lowercase()).await.is_empty());

    limpiar_extra(&e).await;
    e.limpiar().await;
    let _ = std::fs::remove_dir_all(&directorio);
}
