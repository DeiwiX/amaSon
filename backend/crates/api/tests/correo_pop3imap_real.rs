//! Adjuntos del correo de fuera y lectura del buzón con un programa de correo por POP3 e IMAP,
//! contra una MariaDB real (RF-95, RF-98, RNF-08, RNF-17).
//!
//! El programa de correo es un cliente de prueba que habla el protocolo por TCP. El servidor
//! POP3 e IMAP es el de verdad (`pop3imap`), en un puerto libre de 127.0.0.1. Solo se ejecuta si
//! existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): usuarios `prueba-qa-buzones-…`.

mod qa_comun;

use std::collections::HashSet;

use axum::http::{Method, StatusCode};
use correo::borradores::FicheroAdjunto;
use correo::mensajes::{Cabeceras, CorreoExterno, Recepcion};
use correo::servicio::ServicioCorreo;
use mail_parser::{MessageParser, MimeHeaders};
use nucleo::config::{ConfigServidorCorreo, SeguridadCorreo};
use pop3imap::{Protocolo, ServidorBuzones};
use qa_comun::{CLAVE_NUEVA, Entorno, preparar};
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

const MENSAJES: &str = "/api/v1/correo/mensajes";

const PREFIJO: &str = "prueba-qa-buzones-";

/// Los adjuntos de fuera son documentos «subidos» por la destinataria: hay que borrarlos antes
/// que a ella, también los que haya dejado una ejecución anterior que no terminó.
async fn limpiar_documentos(pool: &sqlx::MySqlPool) {
    let interno = format!("{PREFIJO}%@amason.example");
    for sql in [
        "DELETE a FROM correo_adjunto a JOIN docs_documento d ON d.id = a.documento_id \
         JOIN ident_usuario u ON u.id = d.creado_por WHERE u.login LIKE ?",
        "DELETE v FROM docs_version v JOIN ident_usuario u ON u.id = v.subido_por \
         WHERE u.login LIKE ?",
        "DELETE d FROM docs_documento d JOIN ident_usuario u ON u.id = d.creado_por \
         WHERE u.login LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&interno)
            .execute(pool)
            .await
            .expect("limpia adjuntos");
    }
}

async fn limpiar_extra(e: &Entorno) {
    limpiar_documentos(&e.pool).await;
    sqlx::query("DELETE FROM correo_contacto_confianza WHERE email LIKE ?")
        .bind(format!("{}%@externo.example", e.prefijo))
        .execute(&e.pool)
        .await
        .expect("limpia confianza");
}

/// Programa de correo de prueba: escribe órdenes y lee respuestas, con los literales de IMAP.
struct Cliente {
    lector: BufReader<OwnedReadHalf>,
    escritor: OwnedWriteHalf,
}

impl Cliente {
    async fn conectar(puerto: u16) -> Self {
        let (r, w) = TcpStream::connect(("127.0.0.1", puerto))
            .await
            .expect("conecta")
            .into_split();
        Self {
            lector: BufReader::new(r),
            escritor: w,
        }
    }

    async fn linea(&mut self) -> String {
        let mut l = String::new();
        tokio::time::timeout(
            std::time::Duration::from_secs(20),
            self.lector.read_line(&mut l),
        )
        .await
        .expect("el servidor no responde")
        .expect("lee");
        l
    }

    async fn enviar(&mut self, orden: &str) {
        self.escritor
            .write_all(format!("{orden}\r\n").as_bytes())
            .await
            .expect("escribe");
    }

    /// POP3: una orden y su respuesta de una línea.
    async fn pop3(&mut self, orden: &str) -> String {
        self.enviar(orden).await;
        self.linea().await
    }

    /// POP3: una orden y su respuesta de varias líneas, ya sin los puntos añadidos.
    async fn pop3_lineas(&mut self, orden: &str) -> (String, Vec<u8>) {
        self.enviar(orden).await;
        let primera = self.linea().await;
        let mut datos = Vec::new();
        if primera.starts_with("+OK") {
            loop {
                let l = self.linea().await;
                if l == ".\r\n" {
                    break;
                }
                datos.extend_from_slice(l.strip_prefix('.').unwrap_or(&l).as_bytes());
            }
        }
        (primera, datos)
    }

    /// IMAP: una orden con etiqueta; devuelve todo lo recibido (literales incluidos) y la
    /// línea etiquetada del final.
    async fn imap(&mut self, etiqueta: &str, orden: &str) -> (Vec<u8>, String) {
        self.enviar(&format!("{etiqueta} {orden}")).await;
        let mut todo = Vec::new();
        loop {
            let l = self.linea().await;
            assert!(!l.is_empty(), "conexión cerrada tras {orden}");
            if l.starts_with(&format!("{etiqueta} ")) {
                return (todo, l);
            }
            todo.extend_from_slice(l.as_bytes());
            let recortada = l.trim_end();
            if let Some(n) = recortada
                .strip_suffix('}')
                .and_then(|x| x.rsplit_once('{'))
                .and_then(|(_, n)| n.parse::<usize>().ok())
            {
                let mut literal = vec![0u8; n];
                self.lector.read_exact(&mut literal).await.expect("literal");
                todo.extend_from_slice(&literal);
            }
        }
    }
}

/// Primer literal de una respuesta.
fn literal(respuesta: &[u8]) -> Vec<u8> {
    let texto = String::from_utf8_lossy(respuesta);
    let abre = texto.find('{').expect("literal");
    let cierra = texto[abre..].find('}').expect("literal") + abre;
    let n: usize = texto[abre + 1..cierra].parse().expect("tamaño");
    let inicio = respuesta
        .windows(2)
        .skip(cierra)
        .position(|w| w == b"\r\n")
        .expect("salto")
        + cierra
        + 2;
    respuesta[inicio..inicio + n].to_vec()
}

async fn carpeta_de(e: &Entorno, buzon: &str, message_id: &str) -> String {
    let (c,): (String,) = sqlx::query_as(
        "SELECT CAST(m.carpeta AS CHAR) FROM correo_mensaje m \
         JOIN correo_buzon b ON b.id = m.buzon_id WHERE b.direccion = ? AND m.message_id = ?",
    )
    .bind(buzon)
    .bind(message_id)
    .fetch_one(&e.pool)
    .await
    .expect("correo");
    c
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn adjuntos_de_fuera_y_lectura_por_pop3_e_imap() {
    if let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") {
        let pool = sqlx::MySqlPool::connect(&url).await.expect("BD de pruebas");
        // Antes de `preparar`, que borra los usuarios de la prueba.
        if sqlx::query("SELECT 1 FROM docs_version LIMIT 1")
            .execute(&pool)
            .await
            .is_ok()
        {
            limpiar_documentos(&pool).await;
        }
    }
    let Some(e) = preparar("buzones").await else {
        return;
    };
    assert_eq!(e.prefijo, PREFIJO);
    limpiar_extra(&e).await;
    let directorio = std::env::temp_dir().join(format!("amason-buzones-{}", std::process::id()));
    let almacen = docs::almacen::Almacen::new(&directorio);
    let servicio = ServicioCorreo::new(e.pool.clone());

    let t_raiz = e.raiz().await;
    let ana = e.interno("ana");
    e.alta(&t_raiz, &ana, "interno", "VENTAS", Some("VENT"))
        .await;
    let t_ana = e.entrar(&ana).await;
    let socio = e.externo("socio");
    sqlx::query("INSERT INTO correo_contacto_confianza (email, nombre) VALUES (?, 'Socio')")
        .bind(&socio)
        .execute(&e.pool)
        .await
        .expect("contacto de confianza");

    // --- Adjuntos de fuera: de un contacto de confianza se guardan en la gestión documental.
    let pdf = b"%PDF-1.4 presupuesto ficticio".to_vec();
    let imagen = vec![0x89u8, b'P', b'N', b'G', 0, 1, 2, 3, 255];
    let r = servicio
        .recibir_externo_con_adjuntos(
            &CorreoExterno {
                nombre: "Socio, S.L.",
                email: &socio,
                telefono: None,
                para: &ana,
                asunto: "Presupuesto de envíos",
                cuerpo: "Os mando el presupuesto.\n.\nUn saludo.",
            },
            &Cabeceras {
                message_id: Some("<presupuesto-1@externo.example>".into()),
                referencias: Vec::new(),
            },
            &[
                FicheroAdjunto {
                    nombre: "presupuesto año 2027.pdf",
                    tipo_mime: Some("application/pdf"),
                    contenido: &pdf,
                },
                FicheroAdjunto {
                    nombre: "logo.png",
                    tipo_mime: Some("no es un tipo"),
                    contenido: &imagen,
                },
            ],
            &almacen,
        )
        .await
        .expect("recibe");
    assert_eq!(r, Recepcion::Entregado);
    let r = e
        .pedir(
            Method::GET,
            &format!("{MENSAJES}?carpeta=entrada"),
            Some(&t_ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let recibido = &r.cuerpo["datos"][0];
    let adjuntos = recibido["adjuntos"].as_array().expect("adjuntos");
    assert_eq!(adjuntos.len(), 2, "{recibido}");
    assert_eq!(adjuntos[0]["nombre"], "presupuesto año 2027.pdf");
    assert_eq!(adjuntos[1]["tipo_mime"], "application/octet-stream");

    // Más de 20 adjuntos: se guardan 20 y el texto avisa del resto (PI-88, [PROVISIONAL]).
    let muchos: Vec<Vec<u8>> = (0..22)
        .map(|i| format!("fichero {i}").into_bytes())
        .collect();
    let nombres: Vec<String> = (0..22).map(|i| format!("f{i}.txt")).collect();
    let ficheros: Vec<FicheroAdjunto<'_>> = muchos
        .iter()
        .zip(&nombres)
        .map(|(c, n)| FicheroAdjunto {
            nombre: n,
            tipo_mime: Some("text/plain"),
            contenido: c,
        })
        .collect();
    servicio
        .recibir_externo_con_adjuntos(
            &CorreoExterno {
                nombre: "Socio",
                email: &socio,
                telefono: None,
                para: &ana,
                asunto: "Muchos ficheros",
                cuerpo: "Van todos.",
            },
            &Cabeceras {
                message_id: Some("<muchos@externo.example>".into()),
                referencias: Vec::new(),
            },
            &ficheros,
            &almacen,
        )
        .await
        .expect("recibe");
    let (guardados, cuerpo): (i64, String) = sqlx::query_as(
        "SELECT (SELECT COUNT(*) FROM correo_adjunto a WHERE a.mensaje_id = m.id), m.cuerpo \
         FROM correo_mensaje m WHERE m.message_id = '<muchos@externo.example>'",
    )
    .fetch_one(&e.pool)
    .await
    .expect("correo");
    assert_eq!(guardados, 20);
    assert!(cuerpo.contains("Traía 2 adjunto(s) más"), "{cuerpo}");

    // De un remitente no registrado no se guarda nada: la solicitud dice cuántos traía.
    let desconocido = e.externo("desconocido");
    let r = servicio
        .recibir_externo_con_adjuntos(
            &CorreoExterno {
                nombre: "Tienda Nueva",
                email: &desconocido,
                telefono: None,
                para: &ana,
                asunto: "Queremos colaborar",
                cuerpo: "Os mando nuestro catálogo.",
            },
            &Cabeceras::default(),
            &[FicheroAdjunto {
                nombre: "catalogo.pdf",
                tipo_mime: Some("application/pdf"),
                contenido: &pdf,
            }],
            &almacen,
        )
        .await
        .expect("recibe");
    assert_eq!(r, Recepcion::Solicitud);
    let (texto,): (String,) =
        sqlx::query_as("SELECT texto FROM terceros_solicitud WHERE email = ?")
            .bind(&desconocido)
            .fetch_one(&e.pool)
            .await
            .expect("solicitud");
    assert!(texto.contains("Traía 1 adjunto(s)"), "{texto}");

    // Y un correo interno de la raíz, con acentos y una línea que empieza por punto.
    let raiz = e.interno("root");
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_raiz),
            Some(json!({
                "para": [ana],
                "asunto": "Reunión del lunes",
                "cuerpo": "Hola, Ana:\n.\nNos vemos a las 9.",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);

    // --- Servidor POP3 e IMAP en puertos libres del propio equipo.
    let servidor = ServidorBuzones::new(e.pool.clone(), almacen.clone(), None);
    let oyente_pop3 = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let oyente_imap = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let puerto_pop3 = oyente_pop3.local_addr().expect("dirección").port();
    let puerto_imap = oyente_imap.local_addr().expect("dirección").port();
    tokio::spawn(servidor.clone().servir(oyente_pop3, Protocolo::Pop3, false));
    tokio::spawn(servidor.servir(oyente_imap, Protocolo::Imap, false));

    // --- POP3.
    let mut c = Cliente::conectar(puerto_pop3).await;
    assert!(c.linea().await.starts_with("+OK"));
    let (capa, lista) = c.pop3_lineas("CAPA").await;
    assert!(capa.starts_with("+OK"));
    assert!(String::from_utf8_lossy(&lista).contains("UIDL"));
    assert!(c.pop3(&format!("USER {ana}")).await.starts_with("+OK"));
    let mal = c.pop3("PASS no-es-la-clave").await;
    assert!(mal.starts_with("-ERR [AUTH]"), "{mal}");
    assert!(c.pop3(&format!("USER {ana}")).await.starts_with("+OK"));
    let dentro = c.pop3(&format!("PASS {CLAVE_NUEVA}")).await;
    assert!(dentro.starts_with("+OK"), "{dentro}");
    let stat = c.pop3("STAT").await;
    assert!(stat.starts_with("+OK 3 "), "{stat}");
    let (_, uidl) = c.pop3_lineas("UIDL").await;
    assert_eq!(String::from_utf8_lossy(&uidl).lines().count(), 3);
    let (_, tamanos) = c.pop3_lineas("LIST").await;
    // El correo del presupuesto: con sus adjuntos y del tamaño anunciado.
    let mut encontrado = false;
    for n in 1..=3 {
        let (primera, bruto) = c.pop3_lineas(&format!("RETR {n}")).await;
        assert!(primera.starts_with("+OK"), "{primera}");
        let anunciado: usize = String::from_utf8_lossy(&tamanos)
            .lines()
            .find_map(|l| {
                l.strip_prefix(&format!("{n} "))
                    .and_then(|t| t.parse().ok())
            })
            .expect("tamaño");
        assert_eq!(bruto.len(), anunciado, "tamaño de RETR {n}");
        let correo = MessageParser::default().parse(&bruto).expect("correo");
        if correo.subject() == Some("Presupuesto de envíos") {
            encontrado = true;
            assert_eq!(correo.attachment_count(), 2);
            let a = correo.attachment(0).expect("adjunto");
            assert_eq!(a.attachment_name(), Some("presupuesto año 2027.pdf"));
            assert_eq!(a.contents(), &pdf[..]);
            assert!(
                correo
                    .body_text(0)
                    .is_some_and(|t| t.contains("Os mando el presupuesto.\r\n.\r\n")),
                "{:?}",
                correo.body_text(0)
            );
        }
        if correo.subject() == Some("Reunión del lunes") {
            assert_eq!(
                correo
                    .from()
                    .and_then(|f| f.first())
                    .and_then(|a| a.address()),
                Some(raiz.as_str())
            );
            // Este se borra desde el programa de correo.
            assert!(c.pop3(&format!("DELE {n}")).await.starts_with("+OK"));
        }
    }
    assert!(encontrado);
    let (top, cabecera) = c.pop3_lineas("TOP 1 0").await;
    assert!(top.starts_with("+OK"));
    assert!(String::from_utf8_lossy(&cabecera).contains("Message-ID:"));
    assert!(c.pop3("QUIT").await.starts_with("+OK"));
    // El borrado de POP3 manda a la papelera; nada se borra (RNF-08).
    let (en_papelera,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.direccion = ? AND m.carpeta = 'papelera' AND m.asunto = 'Reunión del lunes'",
    )
    .bind(&ana)
    .fetch_one(&e.pool)
    .await
    .expect("papelera");
    assert_eq!(en_papelera, 1);

    // --- IMAP.
    let mut c = Cliente::conectar(puerto_imap).await;
    let saludo = c.linea().await;
    assert!(saludo.starts_with("* OK [CAPABILITY IMAP4rev1"), "{saludo}");
    let (_, fin) = c.imap("a1", &format!("LOGIN \"{ana}\" \"mala\"")).await;
    assert!(fin.starts_with("a1 NO [AUTHENTICATIONFAILED]"), "{fin}");
    let (_, fin) = c
        .imap("a2", &format!("LOGIN \"{ana}\" \"{CLAVE_NUEVA}\""))
        .await;
    assert!(fin.starts_with("a2 OK"), "{fin}");
    let (lista, _) = c.imap("a3", "LIST \"\" \"*\"").await;
    let lista = String::from_utf8_lossy(&lista);
    assert_eq!(lista.lines().count(), 6, "{lista}");
    assert!(lista.contains("(\\HasNoChildren \\Trash) \"/\" \"Papelera\""));
    let (estado, _) = c.imap("a4", "STATUS INBOX (MESSAGES UNSEEN UIDNEXT)").await;
    assert!(
        String::from_utf8_lossy(&estado).contains("MESSAGES 2"),
        "{estado:?}"
    );
    let (sel, fin) = c.imap("a5", "SELECT INBOX").await;
    assert!(fin.contains("[READ-WRITE]"), "{fin}");
    let sel = String::from_utf8_lossy(&sel);
    assert!(
        sel.contains("* 2 EXISTS") && sel.contains("[UIDVALIDITY "),
        "{sel}"
    );
    let (datos, fin) = c
        .imap(
            "a6",
            "UID FETCH 1:* (UID FLAGS RFC822.SIZE ENVELOPE BODYSTRUCTURE)",
        )
        .await;
    assert!(fin.starts_with("a6 OK"), "{fin}");
    let datos = String::from_utf8_lossy(&datos);
    assert_eq!(datos.matches(" FETCH (").count(), 2, "{datos}");
    assert!(datos.contains("\"APPLICATION\" \"PDF\""), "{datos}");
    assert!(datos.contains("(\"ATTACHMENT\" (\"FILENAME\""), "{datos}");

    // El correo del presupuesto, entero y por partes, sin marcarlo como leído.
    let (busqueda, _) = c.imap("a7", "UID SEARCH SUBJECT \"presupuesto\"").await;
    let uid: u32 = String::from_utf8_lossy(&busqueda)
        .trim()
        .strip_prefix("* SEARCH ")
        .and_then(|t| t.parse().ok())
        .expect("un UID");
    let (todo, _) = c
        .imap("a8", &format!("UID FETCH {uid} (RFC822.SIZE BODY.PEEK[])"))
        .await;
    let bruto = literal(&todo);
    let tamano: usize = String::from_utf8_lossy(&todo)
        .split("RFC822.SIZE ")
        .nth(1)
        .and_then(|t| t.split(' ').next())
        .and_then(|t| t.parse().ok())
        .expect("tamaño");
    assert_eq!(bruto.len(), tamano);
    let correo = MessageParser::default().parse(&bruto).expect("correo");
    assert_eq!(
        correo.attachment(1).expect("imagen").contents(),
        &imagen[..]
    );
    let (parte, _) = c
        .imap("a9", &format!("UID FETCH {uid} (BODY.PEEK[2])"))
        .await;
    assert_eq!(
        String::from_utf8_lossy(&literal(&parte)).trim(),
        "JVBERi0xLjQgcHJlc3VwdWVzdG8gZmljdGljaW8="
    );
    let (cab, _) = c
        .imap(
            "a10",
            &format!("UID FETCH {uid} (BODY.PEEK[HEADER.FIELDS (SUBJECT FROM)])"),
        )
        .await;
    let cab = String::from_utf8_lossy(&literal(&cab)).into_owned();
    assert!(cab.starts_with("From:") && cab.contains("Subject:") && !cab.contains("Date:"));
    let (no_leidos, _) = c.imap("a11", "SEARCH UNSEEN").await;
    assert_eq!(String::from_utf8_lossy(&no_leidos).trim(), "* SEARCH 1 2");

    // Leído y destacado se guardan como en la aplicación.
    let (r, fin) = c
        .imap("a12", &format!("UID STORE {uid} +FLAGS (\\Seen \\Flagged)"))
        .await;
    assert!(fin.starts_with("a12 OK"), "{fin}");
    assert!(String::from_utf8_lossy(&r).contains("FLAGS (\\Seen \\Flagged)"));
    let (leido, destacado): (bool, bool) = sqlx::query_as(
        "SELECT leido, destacado FROM correo_mensaje \
         WHERE message_id = '<presupuesto-1@externo.example>'",
    )
    .fetch_one(&e.pool)
    .await
    .expect("marcas");
    assert!(leido && destacado);

    // Mover al archivo, con las reglas de la aplicación.
    let (r, fin) = c.imap("a13", &format!("UID MOVE {uid} Archivo")).await;
    assert!(fin.starts_with("a13 OK"), "{fin}");
    assert!(String::from_utf8_lossy(&r).contains(" EXPUNGE"));
    assert_eq!(
        carpeta_de(&e, &ana, "<presupuesto-1@externo.example>").await,
        "archivo"
    );
    let (_, fin) = c.imap("a14", "MOVE 1 Enviados").await;
    assert!(fin.starts_with("a14 NO [CANNOT]"), "{fin}");

    // Un correo nuevo aparece con NOOP y con un UID mayor que los anteriores.
    let r = e
        .pedir(
            Method::POST,
            MENSAJES,
            Some(&t_raiz),
            Some(json!({ "para": [ana], "asunto": "Otro", "cuerpo": "Nuevo." })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let (r, _) = c.imap("a15", "NOOP").await;
    assert!(String::from_utf8_lossy(&r).contains("* 2 EXISTS"), "{r:?}");

    // Borrar manda a la papelera; en la papelera no se borra nada (RNF-08).
    let (_, fin) = c.imap("a16", "STORE 2 +FLAGS.SILENT (\\Deleted)").await;
    assert!(fin.starts_with("a16 OK"), "{fin}");
    let (r, fin) = c.imap("a17", "EXPUNGE").await;
    assert!(fin.starts_with("a17 OK"), "{fin}");
    assert!(String::from_utf8_lossy(&r).contains("* 2 EXPUNGE"));
    let (_, fin) = c.imap("a18", "SELECT Papelera").await;
    assert!(fin.starts_with("a18 OK"), "{fin}");
    let (_, fin) = c.imap("a19", "STORE 1:* +FLAGS (\\Deleted)").await;
    assert!(fin.starts_with("a19 OK"), "{fin}");
    let (_, fin) = c.imap("a20", "EXPUNGE").await;
    assert!(fin.starts_with("a20 NO [CANNOT]"), "{fin}");
    let (_, fin) = c.imap("a21", "APPEND Enviados {10}").await;
    assert!(fin.starts_with("a21 NO [CANNOT]"), "{fin}");
    let (_, fin) = c.imap("a22", "LOGOUT").await;
    assert!(fin.starts_with("a22 OK"), "{fin}");

    // --- El cliente IMAP de recogida (AMASON_IMAP_*) contra este mismo servidor: lee la
    // bandeja de entrada de Ana como si fuera la cuenta de fuera. El correo es de un trabajador
    // (se descarta) y, una vez recogido, se marca y se quita del servidor: va a la papelera.
    let cfg = ConfigServidorCorreo {
        servidor: "127.0.0.1".into(),
        puerto: puerto_imap,
        seguridad: SeguridadCorreo::Ninguna,
        usuario: Some(ana.clone()),
        clave: Some(CLAVE_NUEVA.into()),
    };
    let resumen = servicio
        .recoger_imap(&cfg, "INBOX", &almacen, &mut HashSet::new())
        .await
        .expect("recogida por IMAP");
    assert_eq!(resumen.recogidos, 1, "{resumen:?}");
    let (quedan,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.direccion = ? AND m.carpeta = 'entrada'",
    )
    .bind(&ana)
    .fetch_one(&e.pool)
    .await
    .expect("entrada");
    assert_eq!(quedan, 0);

    limpiar_extra(&e).await;
    e.limpiar().await;
    let _ = std::fs::remove_dir_all(&directorio);
}
