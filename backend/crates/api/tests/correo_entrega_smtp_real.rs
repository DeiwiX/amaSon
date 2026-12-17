//! El correo entre trabajadores enviado desde la aplicación viaja por el SMTP propio, contra una
//! MariaDB real (RNF-17, RF-95, RF-100, RNF-08; decisión del Product Owner del 16 dic 2026).
//!
//! El servidor SMTP es el de verdad (`pop3imap`), en un puerto libre de 127.0.0.1. Solo se
//! ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): usuarios
//! `prueba-qa-entrega-…`.

mod qa_comun;

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use correo::formato::base64;
use correo::interna::{ClaveEntrega, EntregaInterna, RecepcionInterna, USUARIO_ENTREGA};
use correo::servicio::ServicioCorreo;
use pop3imap::{Protocolo, ServidorBuzones};
use qa_comun::{Entorno, preparar_con_entrega};
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

const MENSAJES: &str = "/api/v1/correo/mensajes";

/// Estado de la entrega del último correo enviado desde el buzón `de`.
async fn entrega(e: &Entorno, de: &str) -> Option<(String, i16, Option<String>)> {
    sqlx::query_as(
        "SELECT CAST(x.estado AS CHAR), x.intentos, x.ultimo_error FROM correo_entrega x \
         JOIN correo_mensaje m ON m.id = x.mensaje_id JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.direccion = ? ORDER BY x.id DESC LIMIT 1",
    )
    .bind(de)
    .fetch_optional(&e.pool)
    .await
    .expect("consulta")
}

/// Espera a que la entrega del último correo de `de` deje de estar pendiente.
async fn esperar_entrega(e: &Entorno, de: &str) -> String {
    for _ in 0..100 {
        if let Some((estado, _, _)) = entrega(e, de).await {
            if estado != "pendiente" {
                return estado;
            }
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("la entrega sigue pendiente: {:?}", entrega(e, de).await);
}

async fn entrada(e: &Entorno, token: &str) -> serde_json::Value {
    let r = e
        .pedir(
            Method::GET,
            &format!("{MENSAJES}?carpeta=entrada"),
            Some(token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    r.cuerpo["datos"].clone()
}

/// Una línea de respuesta SMTP (de varias, la última).
async fn respuesta(lector: &mut BufReader<tokio::net::tcp::OwnedReadHalf>) -> String {
    loop {
        let mut l = String::new();
        tokio::time::timeout(Duration::from_secs(20), lector.read_line(&mut l))
            .await
            .expect("el servidor no responde")
            .expect("lee");
        assert!(!l.is_empty(), "conexión cerrada");
        if l.as_bytes().get(3) != Some(&b'-') {
            return l;
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn el_correo_interno_de_la_aplicacion_viaja_por_smtp() {
    if std::env::var("AMASON_BD_URL_PRUEBAS").is_err() {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    }
    let directorio = std::env::temp_dir().join(format!("amason-entrega-{}", std::process::id()));
    let almacen = docs::almacen::Almacen::new(&directorio);

    // El SMTP propio, con la clave de servicio de este «arranque».
    let clave = ClaveEntrega::nueva().expect("clave");
    let oyente = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let direccion = oyente.local_addr().expect("dirección");
    let pool = sqlx::MySqlPool::connect(&std::env::var("AMASON_BD_URL_PRUEBAS").expect("url"))
        .await
        .expect("BD");
    let entrega_buena = Arc::new(EntregaInterna::new(direccion, &clave, almacen.clone()));
    let Some(e) = preparar_con_entrega("entrega", entrega_buena.clone()).await else {
        return;
    };
    let servidor =
        ServidorBuzones::new(pool.clone(), almacen.clone(), None).con_entrega(clave.clone());
    tokio::spawn(servidor.servir(oyente, Protocolo::Smtp, false));

    let t_raiz = e.raiz().await;
    let ana = e.interno("ana");
    let luis = e.interno("luis");
    e.alta(&t_raiz, &ana, "interno", "VENTAS", Some("VENT"))
        .await;
    e.alta(&t_raiz, &luis, "interno", "VENTAS", Some("VENT"))
        .await;
    let t_ana = e.entrar(&ana).await;
    let t_luis = e.entrar(&luis).await;

    // --- Ana escribe a Luis desde la aplicación: la copia de Luis la deja el SMTP propio.
    let cuerpo = "Hola, Luis:\n.\n..con puntos al empezar la línea, tildes y eñes.\n\nAna";
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_ana),
            Some(json!({ "para": [luis], "asunto": "Reunión del martes", "cuerpo": cuerpo })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    assert_eq!(esperar_entrega(&e, &ana).await, "entregado");
    let recibidos = entrada(&e, &t_luis).await;
    assert_eq!(recibidos.as_array().map(Vec::len), Some(1), "{recibidos}");
    assert_eq!(recibidos[0]["asunto"], "Reunión del martes");
    let id = recibidos[0]["id"].to_string().trim_matches('"').to_string();
    let r = e
        .pedir(
            Method::GET,
            &format!("{MENSAJES}/{id}"),
            Some(&t_luis),
            None,
        )
        .await;
    assert_eq!(r.cuerpo["cuerpo"], cuerpo, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["de"]["correo"], ana.as_str(), "{}", r.cuerpo);

    // --- Una entrega repetida (p. ej., se cortó la conexión tras entregar) no duplica nada.
    let (message_id,): (String,) = sqlx::query_as(
        "SELECT m.message_id FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.direccion = ? ORDER BY m.id DESC LIMIT 1",
    )
    .bind(&luis)
    .fetch_one(&e.pool)
    .await
    .expect("message_id");
    let bruto = format!(
        "From: <{ana}>\r\nTo: <{luis}>\r\nSubject: Reunión\r\nMessage-ID: {message_id}\r\n\r\nHola\r\n"
    );
    let servicio = ServicioCorreo::new(e.pool.clone());
    let repetida = servicio
        .recibir_entrega_interna(&ana, std::slice::from_ref(&luis), bruto.as_bytes())
        .await
        .expect("entrega repetida");
    assert_eq!(repetida, RecepcionInterna::YaEntregado);
    assert_eq!(entrada(&e, &t_luis).await.as_array().map(Vec::len), Some(1));

    // --- Con el SMTP caído, el correo espera en la cola y nadie lo pierde (RNF-08).
    let cerrado = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("puerto");
        l.local_addr().expect("dirección")
    };
    let caida = ServicioCorreo::new(e.pool.clone()).con_entrega_interna(Some(Arc::new(
        EntregaInterna::new(cerrado, &clave, almacen.clone()),
    )));
    let resumen = caida.entregar_cola_interna().await.expect("pasada");
    assert_eq!(resumen.entregados, 0);
    // Se encola a mano, como lo deja la aplicación al enviar, apuntando al SMTP caído.
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_luis),
            Some(json!({ "para": [ana], "asunto": "Respuesta", "cuerpo": "De acuerdo." })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    // La aplicación lo entrega enseguida con el SMTP bueno; para probar el fallo, se vuelve a
    // dejar pendiente y se intenta con el caído.
    assert_eq!(esperar_entrega(&e, &luis).await, "entregado");
    // La pasada en segundo plano que lanzó el envío aún mira la cola una vez más antes de acabar:
    // si se deja pendiente antes, se lo lleva ella (con el SMTP bueno) y no el caído.
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    sqlx::query(
        "UPDATE correo_entrega x JOIN correo_mensaje m ON m.id = x.mensaje_id \
         JOIN correo_buzon b ON b.id = m.buzon_id SET x.estado = 'pendiente', \
         x.proximo_intento = CURRENT_TIMESTAMP(3) - INTERVAL 1 SECOND WHERE b.direccion = ?",
    )
    .bind(&luis)
    .execute(&e.pool)
    .await
    .expect("pendiente");
    sqlx::query(
        "DELETE m FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.direccion = ? AND CAST(m.carpeta AS CHAR) = 'entrada'",
    )
    .bind(&ana)
    .execute(&e.pool)
    .await
    .expect("vacía la entrada de Ana");
    let resumen = caida.entregar_cola_interna().await.expect("pasada");
    assert_eq!(resumen.reintentos, 1, "{resumen:?}");
    let (estado, intentos, error) = entrega(&e, &luis).await.expect("en la cola");
    assert_eq!((estado.as_str(), intentos), ("pendiente", 2), "{error:?}");
    assert!(error.is_some());
    assert_eq!(entrada(&e, &t_ana).await.as_array().map(Vec::len), Some(0));
    // Vuelve el SMTP: el reintento lo entrega.
    sqlx::query(
        "UPDATE correo_entrega SET proximo_intento = CURRENT_TIMESTAMP(3) - INTERVAL 1 SECOND \
         WHERE estado = 'pendiente'",
    )
    .execute(&e.pool)
    .await
    .expect("adelanta el reintento");
    let buena = ServicioCorreo::new(e.pool.clone()).con_entrega_interna(Some(entrega_buena));
    let resumen = buena.entregar_cola_interna().await.expect("pasada");
    assert!(resumen.entregados >= 1, "{resumen:?}");
    assert_eq!(entrega(&e, &luis).await.expect("cola").0, "entregado");
    assert_eq!(entrada(&e, &t_ana).await.as_array().map(Vec::len), Some(1));

    // --- La cuenta de servicio no entra con otra clave.
    let (r, mut w) = TcpStream::connect(direccion)
        .await
        .expect("conecta")
        .into_split();
    let mut r = BufReader::new(r);
    assert!(respuesta(&mut r).await.starts_with("220"));
    w.write_all(b"EHLO prueba\r\n").await.expect("escribe");
    respuesta(&mut r).await;
    let mala = format!(
        "AUTH PLAIN {}\r\n",
        base64(format!("\0{USUARIO_ENTREGA}\0no-es-la-clave").as_bytes())
    );
    w.write_all(mala.as_bytes()).await.expect("escribe");
    assert!(respuesta(&mut r).await.starts_with("535"));
    // Ni un trabajador puede hacerse pasar por la aplicación para dejar correo en otro buzón.
    w.write_all(b"MAIL FROM:<x@amason.example>\r\n")
        .await
        .expect("escribe");
    assert!(respuesta(&mut r).await.starts_with("530"));

    e.limpiar().await;
    let _ = std::fs::remove_dir_all(&directorio);
}
