//! Envío desde el programa de correo por el SMTP de envío de amaSón, contra una MariaDB real
//! (RNF-17, RF-95, RNF-05).
//!
//! Solo envía quien tiene `correo.programa_enviar` (administración, superadministración y jefes de departamento). El
//! servidor es el de verdad (`pop3imap`), en puertos libres de 127.0.0.1. Solo se ejecuta si
//! existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): usuarios `prueba-qa-envio-…`.

mod qa_comun;

use axum::http::{Method, StatusCode};
use correo::formato::base64;
use pop3imap::{Protocolo, ServidorBuzones};
use qa_comun::{CLAVE_NUEVA, Entorno, preparar};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

const PREFIJO: &str = "prueba-qa-envio-";

/// Los adjuntos enviados son documentos «subidos» por quien envía: se borran antes que él.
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

    async fn escribir(&mut self, datos: &[u8]) {
        self.escritor.write_all(datos).await.expect("escribe");
    }

    /// SMTP: una orden y su respuesta, de una o varias líneas (`250-…`, `250 …`).
    async fn smtp(&mut self, orden: &str) -> String {
        self.escribir(format!("{orden}\r\n").as_bytes()).await;
        self.respuesta().await
    }

    async fn respuesta(&mut self) -> String {
        let mut todo = String::new();
        loop {
            let l = self.linea().await;
            assert!(!l.is_empty(), "conexión cerrada");
            todo.push_str(&l);
            if l.as_bytes().get(3) != Some(&b'-') {
                return todo;
            }
        }
    }

    /// IMAP: una orden con etiqueta; devuelve la línea etiquetada del final.
    async fn imap(&mut self, etiqueta: &str, orden: &str) -> String {
        self.escribir(format!("{etiqueta} {orden}\r\n").as_bytes())
            .await;
        self.etiquetada(etiqueta).await
    }

    async fn etiquetada(&mut self, etiqueta: &str) -> String {
        let mut todo = String::new();
        loop {
            let l = self.linea().await;
            assert!(!l.is_empty(), "conexión cerrada");
            if l.starts_with(&format!("{etiqueta} ")) {
                return format!("{todo}{l}");
            }
            todo.push_str(&l);
        }
    }

    /// IMAP: `APPEND` con su literal, esperando al «+» del servidor.
    async fn append(&mut self, etiqueta: &str, carpeta: &str, correo: &[u8]) -> String {
        self.escribir(
            format!(
                "{etiqueta} APPEND \"{carpeta}\" (\\Seen) {{{}}}\r\n",
                correo.len()
            )
            .as_bytes(),
        )
        .await;
        let l = self.linea().await;
        if !l.starts_with('+') {
            return l;
        }
        self.escribir(correo).await;
        self.escribir(b"\r\n").await;
        self.etiquetada(etiqueta).await
    }
}

fn auth_plain(usuario: &str, clave: &str) -> String {
    format!(
        "AUTH PLAIN {}",
        base64(format!("\0{usuario}\0{clave}").as_bytes())
    )
}

/// Correo como lo arma un programa de correo, con un adjunto.
fn correo(de: &str, para: &str, message_id: &str, asunto: &str) -> String {
    format!(
        "From: QA <{de}>\r\nTo: <{para}>\r\nSubject: {asunto}\r\nMessage-ID: {message_id}\r\n\
         MIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"limite\"\r\n\r\n\
         --limite\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nHola, Ana:\r\n..y un punto.\r\n\
         --limite\r\nContent-Type: text/plain; name=\"notas.txt\"\r\n\
         Content-Disposition: attachment; filename=\"notas.txt\"\r\n\r\nnotas ficticias\r\n\
         --limite--\r\n"
    )
}

async fn enviar_correo(c: &mut Cliente, de: &str, para: &[&str], datos: &str) -> String {
    assert!(
        c.smtp(&format!("MAIL FROM:<{de}>"))
            .await
            .starts_with("250")
    );
    for d in para {
        let r = c.smtp(&format!("RCPT TO:<{d}>")).await;
        assert!(r.starts_with("250"), "{r}");
    }
    assert!(c.smtp("DATA").await.starts_with("354"));
    // Un punto al empezar una línea va doblado (RFC 5321, §4.5.2).
    let con_puntos = datos.replace("\r\n.", "\r\n..");
    c.escribir(con_puntos.as_bytes()).await;
    c.escribir(b".\r\n").await;
    c.respuesta().await
}

async fn contar(e: &Entorno, buzon: &str, carpeta: &str) -> i64 {
    let (n,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id \
         WHERE b.direccion = ? AND CAST(m.carpeta AS CHAR) = ?",
    )
    .bind(buzon)
    .bind(carpeta)
    .fetch_one(&e.pool)
    .await
    .expect("cuenta");
    n
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn administracion_envia_desde_su_programa_de_correo() {
    if let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") {
        let pool = sqlx::MySqlPool::connect(&url).await.expect("BD de pruebas");
        if sqlx::query("SELECT 1 FROM docs_version LIMIT 1")
            .execute(&pool)
            .await
            .is_ok()
        {
            limpiar_documentos(&pool).await;
        }
    }
    let Some(e) = preparar("envio").await else {
        return;
    };
    assert_eq!(e.prefijo, PREFIJO);
    let directorio = std::env::temp_dir().join(format!("amason-envio-{}", std::process::id()));
    let almacen = docs::almacen::Almacen::new(&directorio);

    let t_raiz = e.raiz().await;
    let raiz = e.interno("root");
    let admin = e.interno("admin");
    let ana = e.interno("ana");
    let jefa = e.interno("jefa");
    e.alta(&t_raiz, &admin, "interno", "ADMIN", Some("ADM"))
        .await;
    e.alta(&t_raiz, &ana, "interno", "VENTAS", Some("VENT"))
        .await;
    e.alta(&t_raiz, &jefa, "interno", "JEFE_DEPTO", Some("VENT"))
        .await;
    e.entrar(&jefa).await;
    let t_admin = e.entrar(&admin).await;
    let t_ana = e.entrar(&ana).await;
    // Abrir el buzón en la aplicación lo crea.
    for t in [&t_admin, &t_ana] {
        let r = e
            .pedir(Method::GET, "/api/v1/correo/buzon", Some(t), None)
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    }

    let servidor = ServidorBuzones::new(e.pool.clone(), almacen.clone(), None);
    let oyente_smtp = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let oyente_imap = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto");
    let puerto_smtp = oyente_smtp.local_addr().expect("dirección").port();
    let puerto_imap = oyente_imap.local_addr().expect("dirección").port();
    tokio::spawn(servidor.clone().servir(oyente_smtp, Protocolo::Smtp, false));
    tokio::spawn(servidor.servir(oyente_imap, Protocolo::Imap, false));

    // --- Quien no es de administración no puede enviar desde el programa.
    let mut c = Cliente::conectar(puerto_smtp).await;
    assert!(c.respuesta().await.starts_with("220"));
    let ehlo = c.smtp("EHLO cliente.example").await;
    assert!(ehlo.contains("AUTH PLAIN LOGIN"), "{ehlo}");
    let r = c.smtp("MAIL FROM:<x@amason.example>").await;
    assert!(r.starts_with("530"), "{r}");
    let r = c.smtp(&auth_plain(&ana, CLAVE_NUEVA)).await;
    assert!(r.starts_with("535") && r.contains("escribe desde"), "{r}");
    let r = c.smtp(&auth_plain(&admin, "no-es-la-clave")).await;
    assert!(r.starts_with("535"), "{r}");

    // --- Administración entra (AUTH LOGIN) y solo envía desde su dirección.
    assert!(c.smtp("AUTH LOGIN").await.starts_with("334"));
    assert!(c.smtp(&base64(admin.as_bytes())).await.starts_with("334"));
    let r = c.smtp(&base64(CLAVE_NUEVA.as_bytes())).await;
    assert!(r.starts_with("235"), "{r}");
    let r = c.smtp(&format!("MAIL FROM:<{ana}>")).await;
    assert!(r.starts_with("553"), "{r}");

    // Copia oculta: se rechaza y no se envía nada.
    let datos = correo(
        &admin,
        &ana,
        "<oculta-1@cliente.example>",
        "Con copia oculta",
    );
    let r = enviar_correo(&mut c, &admin, &[&ana, &raiz], &datos).await;
    assert!(r.starts_with("554") && r.contains("CCO"), "{r}");
    assert_eq!(contar(&e, &ana, "entrada").await, 0);

    // Correo con adjunto a una trabajadora: llega con su adjunto y queda en «enviados».
    let mid = "<programa-1@cliente.example>";
    let datos = correo(&admin, &ana, mid, "Notas de la reunión");
    let r = enviar_correo(&mut c, &admin, &[&ana], &datos).await;
    assert!(r.starts_with("250"), "{r}");
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/correo/mensajes?carpeta=entrada",
            Some(&t_ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let recibido = &r.cuerpo["datos"][0];
    assert_eq!(recibido["asunto"], "Notas de la reunión", "{recibido}");
    assert_eq!(recibido["adjuntos"][0]["nombre"], "notas.txt", "{recibido}");
    let id = recibido["id"].to_string().trim_matches('"').to_string();
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/correo/mensajes/{id}"),
            Some(&t_ana),
            None,
        )
        .await;
    assert!(
        r.cuerpo["cuerpo"]
            .as_str()
            .is_some_and(|t| t.contains("..y un punto.")),
        "{}",
        r.cuerpo
    );
    assert_eq!(contar(&e, &admin, "enviados").await, 1);

    // Las reglas de destinatarios son las de la aplicación: a un desconocido de fuera no.
    let fuera = e.externo("desconocido");
    let datos = correo(&admin, &fuera, "<programa-2@cliente.example>", "Hola");
    let r = enviar_correo(&mut c, &admin, &[&fuera], &datos).await;
    assert!(r.starts_with("550"), "{r}");
    assert!(c.smtp("QUIT").await.starts_with("221"));

    // --- El programa guarda su copia en «Enviados» por IMAP: no se duplica.
    let mut i = Cliente::conectar(puerto_imap).await;
    assert!(i.linea().await.starts_with("* OK"));
    let r = i
        .imap("a1", &format!("LOGIN \"{admin}\" \"{CLAVE_NUEVA}\""))
        .await;
    assert!(r.contains("a1 OK"), "{r}");
    let copia = correo(&admin, &ana, mid, "Notas de la reunión");
    let r = i.append("a2", "Enviados", copia.as_bytes()).await;
    assert!(r.contains("a2 OK"), "{r}");
    let otro = correo(&admin, &ana, "<nunca-enviado@cliente.example>", "Otro");
    let r = i.append("a3", "Enviados", otro.as_bytes()).await;
    assert!(r.contains("a3 NO"), "{r}");
    let r = i.append("a4", "INBOX", otro.as_bytes()).await;
    assert!(r.contains("a4 NO"), "{r}");
    assert_eq!(contar(&e, &admin, "enviados").await, 1);
    assert!(i.imap("a5", "LOGOUT").await.contains("a5 OK"));

    // --- La superadministración y los jefes de departamento también pueden.
    for quien in [&raiz, &jefa] {
        let mut c = Cliente::conectar(puerto_smtp).await;
        assert!(c.respuesta().await.starts_with("220"));
        c.smtp("EHLO cliente.example").await;
        let r = c.smtp(&auth_plain(quien, CLAVE_NUEVA)).await;
        assert!(r.starts_with("235"), "{quien}: {r}");
        assert!(c.smtp("QUIT").await.starts_with("221"));
    }

    limpiar_documentos(&e.pool).await;
    e.limpiar().await;
    let _ = std::fs::remove_dir_all(&directorio);
}
