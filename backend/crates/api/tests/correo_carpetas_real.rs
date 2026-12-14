//! Carpetas del buzón, borradores, filtro de spam y sus reglas, contra una MariaDB real
//! (RF-95, RF-98, RF-99, PI-88, QA-03).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06): usuarios
//! `prueba-qa-carpetas-…` y reglas cuyo remitente o dominio son solo de esta prueba.

mod qa_comun;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};
use tower::ServiceExt;

const MENSAJES: &str = "/api/v1/correo/mensajes";
const CARPETAS: &str = "/api/v1/correo/carpetas";
const BORRADORES: &str = "/api/v1/correo/borradores";
const REGLAS: &str = "/api/v1/correo/reglas";
const ENTRADA: &str = "/api/v1/correo/entrada";

async fn limpiar_extra(e: &Entorno) {
    // Los adjuntos son documentos de la gestión documental subidos por los usuarios de la
    // prueba: hay que borrarlos antes que a ellos.
    let interno = format!("{}%@amason.example", e.prefijo);
    for sql in [
        "DELETE a FROM correo_adjunto a JOIN docs_documento d ON d.id = a.documento_id \
         JOIN ident_usuario u ON u.id = d.creado_por WHERE u.login LIKE ?",
        "DELETE d FROM docs_documento d JOIN ident_usuario u ON u.id = d.creado_por \
         WHERE u.login LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&interno)
            .execute(&e.pool)
            .await
            .expect("limpia adjuntos");
    }
    let externo = format!("{}%@externo.example", e.prefijo);
    sqlx::query("DELETE FROM correo_contacto_confianza WHERE email LIKE ?")
        .bind(&externo)
        .execute(&e.pool)
        .await
        .expect("limpia confianza");
    sqlx::query("DELETE FROM correo_regla WHERE nombre LIKE 'prueba-qa-carpetas-%'")
        .execute(&e.pool)
        .await
        .expect("limpia reglas");
}

async fn carpeta(e: &Entorno, token: &str, carpeta: &str) -> Value {
    let r = e
        .pedir(
            Method::GET,
            &format!("{MENSAJES}?carpeta={carpeta}"),
            Some(token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    r.cuerpo
}

fn total(totales: &Value, carpeta: &str) -> (u64, u64) {
    let fila = totales
        .as_array()
        .expect("lista")
        .iter()
        .find(|t| t["carpeta"] == carpeta)
        .unwrap_or_else(|| panic!("falta la carpeta {carpeta}: {totales}"));
    (
        fila["total"].as_u64().expect("total"),
        fila["no_leidos"].as_u64().expect("no leídos"),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn carpetas_borradores_spam_y_reglas() {
    let Some(e) = preparar("carpetas").await else {
        return;
    };
    limpiar_extra(&e).await;
    let directorio = std::env::temp_dir().join(format!("amason-correo-api-{}", std::process::id()));
    api::docs::fijar_almacen(docs::almacen::Almacen::new(&directorio));
    let raiz = e.raiz().await;
    let ana = e.interno("ana");
    let luis = e.interno("luis");
    e.alta(&raiz, &ana, "interno", "VENTAS", Some("VENT")).await;
    e.alta(&raiz, &luis, "interno", "COMPRAS", Some("COMP"))
        .await;
    let t_ana = e.entrar(&ana).await;
    let t_luis = e.entrar(&luis).await;

    // --- Totales: todas las carpetas, también vacías.
    let r = e.pedir(Method::GET, CARPETAS, Some(&t_ana), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo.as_array().map(Vec::len), Some(6));
    assert_eq!(total(&r.cuerpo, "spam"), (0, 0));

    // --- Borradores: se guardan a medias, se modifican y se envían.
    let r = e
        .pedir(
            Method::POST,
            BORRADORES,
            Some(&t_ana),
            Some(json!({ "asunto": "Pedido de enero" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let borrador = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e
        .pedir(
            Method::POST,
            BORRADORES,
            Some(&t_ana),
            Some(json!({ "para": ["sin-arroba"] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    // Sin destinatario ni texto todavía no se puede enviar.
    let enviar = format!("{BORRADORES}/{borrador}/enviar");
    let r = e.pedir(Method::POST, &enviar, Some(&t_ana), None).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let lista = carpeta(&e, &t_ana, "borradores").await;
    assert_eq!(lista["total"], 1);
    assert_eq!(lista["datos"][0]["borrador"], true);
    let r = e
        .pedir(
            Method::PUT,
            &format!("{BORRADORES}/{borrador}"),
            Some(&t_ana),
            Some(json!({
                "para": [luis],
                "asunto": "Pedido de enero",
                "cuerpo": "Hola, Luis: te paso el pedido.",
            })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    // Otro no puede tocar ese borrador.
    let r = e
        .pedir(
            Method::PUT,
            &format!("{BORRADORES}/{borrador}"),
            Some(&t_luis),
            Some(json!({ "cuerpo": "intruso" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    // Adjuntos: se suben al borrador, tal cual, con su tipo y su nombre en la URL.
    let adjuntos = format!("{BORRADORES}/{borrador}/adjuntos");
    let r = e
        .subir(
            &format!("{adjuntos}?nombre=Pedido%20enero.csv"),
            &t_ana,
            "text/csv",
            b"ref;cantidad\nA-1;3\n".to_vec(),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let documento = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e
        .subir(
            &format!("{adjuntos}?nombre=sobra.txt"),
            &t_ana,
            "text/plain",
            b"x".to_vec(),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let sobra = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e
        .subir(
            &format!("{adjuntos}?nombre=vacio.txt"),
            &t_ana,
            "text/plain",
            Vec::new(),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .subir(
            &format!("{adjuntos}?nombre=intruso.txt"),
            &t_luis,
            "text/plain",
            b"x".to_vec(),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{adjuntos}/{sobra}"),
            Some(&t_ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::POST, &enviar, Some(&t_ana), None).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let enviado = r.cuerpo["id"].as_str().expect("id").to_string();
    assert_ne!(enviado, borrador);
    assert_eq!(carpeta(&e, &t_ana, "borradores").await["total"], 0);
    assert_eq!(carpeta(&e, &t_ana, "enviados").await["total"], 1);
    let entrada_luis = carpeta(&e, &t_luis, "entrada").await;
    assert_eq!(entrada_luis["total"], 1);
    assert_eq!(entrada_luis["datos"][0]["asunto"], "Pedido de enero");
    let recibido = entrada_luis["datos"][0]["id"]
        .as_str()
        .expect("id")
        .to_string();
    // Luis recibe el adjunto y lo descarga; Ana, desde «enviados», también.
    let adjuntos_luis = entrada_luis["datos"][0]["adjuntos"].clone();
    assert_eq!(
        adjuntos_luis.as_array().map(Vec::len),
        Some(1),
        "{adjuntos_luis}"
    );
    assert_eq!(adjuntos_luis[0]["nombre"], "Pedido enero.csv");
    assert_eq!(adjuntos_luis[0]["id"], documento.as_str());
    let descarga = format!("{MENSAJES}/{recibido}/adjuntos/{documento}");
    let r = e.bruto(&descarga, &t_luis).await;
    assert_eq!(r.0, StatusCode::OK);
    assert_eq!(r.1, b"ref;cantidad\nA-1;3\n".to_vec());
    let r = e
        .bruto(
            &format!("{MENSAJES}/{enviado}/adjuntos/{documento}"),
            &t_ana,
        )
        .await;
    assert_eq!(r.0, StatusCode::OK);
    // Con el correo de otro, no.
    let r = e.bruto(&descarga, &t_ana).await;
    assert_eq!(r.0, StatusCode::NOT_FOUND);
    let r = e
        .bruto(&format!("{MENSAJES}/{recibido}/adjuntos/{sobra}"), &t_luis)
        .await;
    assert_eq!(r.0, StatusCode::NOT_FOUND);
    let r = e.pedir(Method::POST, &enviar, Some(&t_ana), None).await;
    assert_eq!(
        r.status,
        StatusCode::NOT_FOUND,
        "ya no existe: {}",
        r.cuerpo
    );

    // Un borrador descartado va a la papelera y se restaura como borrador.
    let r = e
        .pedir(
            Method::POST,
            BORRADORES,
            Some(&t_ana),
            Some(json!({ "cuerpo": "Idea a medias" })),
        )
        .await;
    let otro = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e
        .pedir(
            Method::DELETE,
            &format!("{MENSAJES}/{otro}"),
            Some(&t_ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &format!("{MENSAJES}/{otro}/restaurar"),
            Some(&t_ana),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    assert_eq!(carpeta(&e, &t_ana, "borradores").await["total"], 1);

    // --- Archivo: lo recibido va y vuelve; lo enviado, también; los borradores no se mueven.
    let mover = |id: &str| format!("{MENSAJES}/{id}/mover");
    let r = e
        .pedir(
            Method::POST,
            &mover(&recibido),
            Some(&t_luis),
            Some(json!({ "carpeta": "archivo" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    assert_eq!(carpeta(&e, &t_luis, "entrada").await["total"], 0);
    assert_eq!(carpeta(&e, &t_luis, "archivo").await["total"], 1);
    let r = e
        .pedir(
            Method::POST,
            &mover(&recibido),
            Some(&t_luis),
            Some(json!({ "carpeta": "archivo" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &mover(&recibido),
            Some(&t_luis),
            Some(json!({ "carpeta": "enviados" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &mover(&recibido),
            Some(&t_luis),
            Some(json!({ "carpeta": "entrada" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &mover(&enviado),
            Some(&t_ana),
            Some(json!({ "carpeta": "spam" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            &mover(&otro),
            Some(&t_ana),
            Some(json!({ "carpeta": "archivo" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Correo de fuera con el filtro de spam (RF-99). El contacto de confianza cuenta como
    //     registrado: su correo se entrega.
    let socio = e.externo("socio");
    sqlx::query("INSERT INTO correo_contacto_confianza (email, nombre) VALUES (?, 'Socio')")
        .bind(&socio)
        .execute(&e.pool)
        .await
        .expect("contacto de confianza");
    let escribir = |email: &str, asunto: &str, cuerpo: &str| json!({ "nombre": "Socio de QA", "email": email, "para": luis, "asunto": asunto, "cuerpo": cuerpo });
    let spam = (
        "HAS GANADO UN PREMIO!!!",
        "ENHORABUENA, ERES EL GANADOR DE LA LOTERÍA. HAZ CLIC AQUÍ: http://x.example",
    );
    for (asunto, cuerpo) in [("Albarán 7", "Os mando el albarán."), spam] {
        let r = e
            .pedir(
                Method::POST,
                ENTRADA,
                None,
                Some(escribir(&socio, asunto, cuerpo)),
            )
            .await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    }
    let r = e.pedir(Method::GET, CARPETAS, Some(&t_luis), None).await;
    assert_eq!(total(&r.cuerpo, "entrada"), (2, 2));
    assert_eq!(total(&r.cuerpo, "spam"), (1, 1));
    let en_spam = carpeta(&e, &t_luis, "spam").await;
    let id_spam = en_spam["datos"][0]["id"].as_str().expect("id").to_string();
    // «No es spam».
    let r = e
        .pedir(
            Method::POST,
            &mover(&id_spam),
            Some(&t_luis),
            Some(json!({ "carpeta": "entrada" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);

    // Spam de un desconocido: no se entrega ni abre solicitud.
    let desconocido = e.externo("desconocido");
    let r = e
        .pedir(
            Method::POST,
            ENTRADA,
            None,
            Some(escribir(&desconocido, spam.0, spam.1)),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM terceros_solicitud WHERE email = ?")
        .bind(&desconocido)
        .fetch_one(&e.pool)
        .await
        .expect("solicitudes");
    assert_eq!(n, 0, "el spam no entra en la cola de solicitudes (RF-98)");

    // --- Reglas: solo con `correo.reglas_gestionar`.
    let regla = json!({
        "nombre": "prueba-qa-carpetas-bloquear",
        "condicion": { "remitente": socio },
        "accion": "archivar",
        "prioridad": 5,
    });
    let r = e
        .pedir(Method::POST, REGLAS, Some(&t_luis), Some(regla.clone()))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            REGLAS,
            Some(&raiz),
            Some(json!({ "nombre": "prueba-qa-carpetas-vacia", "condicion": {}, "accion": "a_spam" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "condicion");
    let r = e
        .pedir(Method::POST, REGLAS, Some(&raiz), Some(regla))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id_regla = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = e.pedir(Method::GET, REGLAS, Some(&raiz), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let mia = r
        .cuerpo
        .as_array()
        .expect("lista")
        .iter()
        .find(|x| x["id"] == id_regla.as_str())
        .expect("la regla está")
        .clone();
    assert_eq!(mia["accion"], "archivar");
    assert_eq!(mia["condicion"]["remitente"], socio);

    // La regla archiva el correo del socio, aunque parezca spam.
    let r = e
        .pedir(
            Method::POST,
            ENTRADA,
            None,
            Some(escribir(&socio, spam.0, spam.1)),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, CARPETAS, Some(&t_luis), None).await;
    assert_eq!(total(&r.cuerpo, "archivo").0, 1);
    assert_eq!(total(&r.cuerpo, "spam").0, 0);

    // Se bloquea: ya no se entrega.
    let una = format!("{REGLAS}/{id_regla}");
    let r = e
        .pedir(
            Method::PATCH,
            &una,
            Some(&raiz),
            Some(json!({ "accion": "bloquear" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e
        .pedir(
            Method::POST,
            ENTRADA,
            None,
            Some(escribir(&socio, "Hola", "Otro correo")),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
    let r = e.pedir(Method::GET, CARPETAS, Some(&t_luis), None).await;
    assert_eq!(total(&r.cuerpo, "entrada").0, 3, "{}", r.cuerpo);

    let r = e.pedir(Method::DELETE, &una, Some(&raiz), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = e.pedir(Method::DELETE, &una, Some(&raiz), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.cuerpo);

    limpiar_extra(&e).await;
    e.limpiar().await;
    let _ = std::fs::remove_dir_all(&directorio);
}

/// Subidas y descargas binarias, que `Entorno::pedir` no hace.
trait Binario {
    async fn subir(
        &self,
        ruta: &str,
        token: &str,
        tipo: &str,
        contenido: Vec<u8>,
    ) -> qa_comun::Respuesta;
    async fn bruto(&self, ruta: &str, token: &str) -> (StatusCode, Vec<u8>);
}

impl Binario for Entorno {
    async fn subir(
        &self,
        ruta: &str,
        token: &str,
        tipo: &str,
        contenido: Vec<u8>,
    ) -> qa_comun::Respuesta {
        let peticion = Request::builder()
            .method(Method::POST)
            .uri(ruta)
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, tipo)
            .body(Body::from(contenido))
            .expect("petición");
        qa_comun::enviar(&self.app, peticion).await
    }

    async fn bruto(&self, ruta: &str, token: &str) -> (StatusCode, Vec<u8>) {
        let peticion = Request::builder()
            .uri(ruta)
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .expect("petición");
        let r = self.app.clone().oneshot(peticion).await.expect("respuesta");
        let status = r.status();
        let cuerpo = to_bytes(r.into_body(), usize::MAX).await.expect("cuerpo");
        (status, cuerpo.to_vec())
    }
}
