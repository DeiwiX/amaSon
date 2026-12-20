//! Casos de correo sobre la API y los servidores SMTP e IMAP reales (MariaDB de pruebas).
//! T-CORREO-D06: qa02_limita_la_entrada_publica_de_correo y
//! qa03_la_entrada_no_revela_si_un_correo_es_de_un_trabajador (qa_defectos_real.rs).
//! T-CORREO-E04: administracion_envia_desde_su_programa_de_correo (correo_smtp_programa_real.rs).
//! T-CORREO-G01: el_correo_interno_de_la_aplicacion_viaja_por_smtp (correo_entrega_smtp_real.rs).
//! T-CORREO-G02 y carpetas de G03: adjuntos_de_fuera_y_lectura_por_pop3_e_imap
//! (correo_pop3imap_real.rs).
//! QA-50: CRLF en los extremos. QA-53: la API de docs oculta el adjunto.
//! QA-54: el exceso de tamaño da 413. QA-55: se admiten .exe y .js.

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};
use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, Utc};
use correo::interna::{ClaveEntrega, EntregaInterna};
use correo::servicio::ServicioCorreo;
use futures_util::FutureExt;
use pop3imap::{Protocolo, ServidorBuzones};
use qa_comun::{CLAVE_NUEVA, Entorno, Respuesta};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
const PREFIJO: &str = "prueba-correo-api-";
const MENSAJES: &str = "/api/v1/correo/mensajes";
const BUZONES: &str = "/api/v1/correo/buzones";
const BORRADORES: &str = "/api/v1/correo/borradores";
const SOLICITUDES: &str = "/api/v1/terceros/solicitudes";
const CUERPO: &str = "Confirmo la reunión del martes.";

async fn limpiar(e: &Entorno) {
    let patron = format!("{PREFIJO}%");
    let claves: Vec<String> = sqlx::query_scalar(
        "SELECT v.clave_objeto FROM docs_version v JOIN docs_documento d ON d.id = v.documento_id \
         WHERE d.nombre LIKE ?",
    )
    .bind(&patron)
    .fetch_all(&e.pool)
    .await
    .expect("ficheros de prueba");
    let almacen = api::docs::almacen();
    for clave in claves {
        almacen.borrar(&clave).await.expect("limpia fichero");
    }
    for sql in [
        // La entrada de un desconocido también puede copiarse a buzones de otros responsables.
        "DELETE m FROM correo_mensaje m JOIN correo_participante p ON p.mensaje_id = m.id \
         WHERE p.tipo = 'de' AND p.email LIKE ?",
        "DELETE m FROM correo_mensaje m JOIN correo_buzon b ON b.id = m.buzon_id WHERE b.direccion LIKE ?",
        "DELETE FROM correo_buzon WHERE direccion LIKE ?",
        "DELETE FROM correo_regla WHERE nombre LIKE ?",
        "DELETE FROM docs_documento WHERE nombre LIKE ?",
        "DELETE h FROM puntos_horario h JOIN puntos_punto p ON p.id = h.punto_id WHERE p.email LIKE ?",
        "DELETE FROM puntos_punto WHERE email LIKE ?",
        "DELETE FROM terceros_solicitud WHERE email LIKE ?",
    ] {
        sqlx::query(sql)
            .bind(&patron)
            .execute(&e.pool)
            .await
            .expect("limpieza de correo");
    }
    e.limpiar().await;
    sqlx::query("DELETE FROM terceros_direccion WHERE linea1 LIKE ?")
        .bind(&patron)
        .execute(&e.pool)
        .await
        .expect("limpieza de direcciones");
}

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    probar_con_entrega(None, caso).await;
}

async fn probar_con_entrega(
    entrega: Option<Arc<EntregaInterna>>,
    caso: impl AsyncFnOnce(&Entorno),
) {
    let _turno = TURNO.lock().await;
    let e = match entrega {
        Some(entrega) => qa_comun::preparar_con_entrega("correo-casos", entrega).await,
        None => qa_comun::preparar("correo-casos").await,
    };
    let Some(mut e) = e else { return };
    e.prefijo = PREFIJO.into();
    api::docs::fijar_almacen(docs::almacen::Almacen::new(
        std::env::temp_dir().join(format!("{PREFIJO}{}", std::process::id())),
    ));
    limpiar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    limpiar(&e).await;
    if let Err(fallo) = resultado {
        resume_unwind(fallo);
    }
}

async fn sesion(
    e: &Entorno,
    raiz: &str,
    nombre: &str,
    rol: &str,
    departamento: Option<&str>,
) -> (String, String) {
    let correo = e.interno(nombre);
    let tipo = if rol == "CLIENTE" {
        "cliente"
    } else {
        "interno"
    };
    e.alta(raiz, &correo, tipo, rol, departamento).await;
    let token = e.entrar(&correo).await;
    (correo, token)
}

fn problema(r: &Respuesta, esperado: StatusCode, codigo: &str, campo: Option<&str>) {
    assert_eq!(r.status, esperado, "{}", r.cuerpo);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["status"], esperado.as_u16());
    assert_eq!(r.cuerpo["codigo"], codigo);
    assert_eq!(
        r.cuerpo["type"],
        format!("https://amason.local/problemas/{codigo}")
    );
    for texto in ["title", "detail"] {
        assert!(r.cuerpo[texto].as_str().is_some_and(|s| !s.is_empty()));
    }
    if let Some(campo) = campo {
        assert_eq!(r.cuerpo["campo"], campo);
    }
}

fn id(fila: &Value) -> &str {
    fila["id"].as_str().expect("identificador")
}

async fn exito(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: &str,
    cuerpo: Option<Value>,
    estado: StatusCode,
) -> Value {
    let r = e.pedir(metodo, ruta, Some(token), cuerpo).await;
    assert_eq!(r.status, estado, "{ruta}: {}", r.cuerpo);
    r.cuerpo
}

fn mensaje(para: &[&str], asunto: &str) -> Value {
    json!({ "para": para, "asunto": asunto, "cuerpo": CUERPO })
}

async fn enviar(e: &Entorno, token: &str, para: &[&str], asunto: &str) -> String {
    let r = exito(
        e,
        Method::POST,
        MENSAJES,
        token,
        Some(mensaje(para, asunto)),
        StatusCode::CREATED,
    )
    .await;
    id(&r).to_owned()
}

async fn carpeta(e: &Entorno, token: &str, nombre: &str, asunto: &str) -> Vec<Value> {
    let ruta = format!("{MENSAJES}?carpeta={nombre}&buscar={asunto}");
    let r = exito(e, Method::GET, &ruta, token, None, StatusCode::OK).await;
    r["datos"].as_array().expect("mensajes").clone()
}

async fn borrador(e: &Entorno, token: &str) -> String {
    let r = exito(
        e,
        Method::POST,
        BORRADORES,
        token,
        Some(json!({})),
        StatusCode::CREATED,
    )
    .await;
    id(&r).to_owned()
}

async fn adjuntar(
    e: &Entorno,
    token: Option<&str>,
    borrador: &str,
    nombre: &str,
    cuerpo: Body,
) -> Respuesta {
    let mut peticion = Request::post(format!("{BORRADORES}/{borrador}/adjuntos?nombre={nombre}"))
        .header(header::HOST, "127.0.0.1:8080")
        .header(header::CONTENT_TYPE, "application/octet-stream");
    if let Some(token) = token {
        peticion = peticion.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    qa_comun::enviar(&e.app, peticion.body(cuerpo).expect("petición")).await
}

async fn alta_buzon(e: &Entorno, raiz: &str, correo: &str) -> String {
    let r = exito(
        e,
        Method::POST,
        BUZONES,
        raiz,
        Some(json!({ "departamento": "VENT", "direccion": correo })),
        StatusCode::CREATED,
    )
    .await;
    id(&r).to_owned()
}

#[tokio::test]
async fn rf95_la_api_rechaza_crlf_en_las_cabeceras() {
    // T-CORREO-A04
    probar(async |e| {
        let raiz = e.raiz().await;
        for (cuerpo, campo) in [
            (
                mensaje(&[&e.interno("luis")], "Una\r\nsegunda línea"),
                "asunto",
            ),
            (
                mensaje(&["prueba-correo-api-luis\r\n@amason.example"], "Prueba"),
                "para",
            ),
        ] {
            let r = e
                .pedir(Method::POST, MENSAJES, Some(&raiz), Some(cuerpo))
                .await;
            problema(
                &r,
                StatusCode::UNPROCESSABLE_ENTITY,
                "validacion",
                Some(campo),
            );
        }
    })
    .await;
}

#[tokio::test]
#[ignore = "QA-50: la API acepta CRLF en los extremos de asunto o destinatario"]
async fn rf95_la_api_rechaza_crlf_en_los_extremos_de_las_cabeceras() {
    // T-CORREO-A04
    probar(async |e| {
        let raiz = e.raiz().await;
        let (correo, _) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let r_asunto = e
            .pedir(
                Method::POST,
                MENSAJES,
                Some(&raiz),
                Some(mensaje(&[&correo], "Prueba\r\n")),
            )
            .await;
        let r_para = e
            .pedir(
                Method::POST,
                MENSAJES,
                Some(&raiz),
                Some(mensaje(&[&format!("\r\n{correo}")], "Prueba")),
            )
            .await;
        problema(
            &r_asunto,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("asunto"),
        );
        problema(
            &r_para,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("para"),
        );
    })
    .await;
}

#[tokio::test]
async fn rf100_cada_trabajador_recibe_su_copia() {
    // T-CORREO-D01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (de, t_de) = sesion(e, &raiz, "ana", "VENTAS", Some("VENT")).await;
        let (para, t_para) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let asunto = "prueba-correo-api-reunion";
        let enviado = enviar(e, &t_de, &[&para], asunto).await;
        let entrada = carpeta(e, &t_para, "entrada", asunto).await;
        let salida = carpeta(e, &t_de, "enviados", asunto).await;
        assert_eq!(entrada.len(), 1);
        assert_eq!(salida.len(), 1);
        assert_eq!(id(&salida[0]), enviado);
        assert_ne!(id(&entrada[0]), enviado);
        assert_eq!(entrada[0]["hilo"], salida[0]["hilo"]);
        assert_eq!(entrada[0]["de"]["correo"], de);
        assert_eq!(entrada[0]["para"][0]["correo"], para);
        assert_eq!(entrada[0]["leido"], false);
        assert_eq!(salida[0]["saliente"], true);
    })
    .await;
}

#[tokio::test]
async fn rf93_edita_adjunta_quita_y_envia_un_borrador() {
    // T-CORREO-D02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (para, t_para) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let borrador = borrador(e, &raiz).await;
        let ruta = format!("{BORRADORES}/{borrador}");
        let detalle = format!("{MENSAJES}/{borrador}");
        let asunto = "prueba-correo-api-borrador";
        exito(
            e,
            Method::PUT,
            &ruta,
            &raiz,
            Some(mensaje(&[&para], asunto)),
            StatusCode::NO_CONTENT,
        )
        .await;

        let mut documentos = Vec::new();
        for nombre in [
            "prueba-correo-api-quitar.txt",
            "prueba-correo-api-conservar.txt",
        ] {
            let r = adjuntar(
                e,
                Some(&raiz),
                &borrador,
                nombre,
                Body::from("Contenido ficticio"),
            )
            .await;
            assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
            documentos.push(id(&r.cuerpo).to_owned());
        }
        let ficha = exito(e, Method::GET, &detalle, &raiz, None, StatusCode::OK).await;
        assert_eq!(ficha["asunto"], asunto);
        assert_eq!(ficha["para"][0]["correo"], para);
        assert_eq!(ficha["adjuntos"].as_array().expect("adjuntos").len(), 2);

        exito(
            e,
            Method::DELETE,
            &format!("{ruta}/adjuntos/{}", documentos[0]),
            &raiz,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let enviado = exito(
            e,
            Method::POST,
            &format!("{ruta}/enviar"),
            &raiz,
            None,
            StatusCode::CREATED,
        )
        .await;
        let r = e.pedir(Method::GET, &detalle, Some(&raiz), None).await;
        problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
        let recibidos = carpeta(e, &t_para, "entrada", asunto).await;
        assert_eq!(recibidos.len(), 1);
        let adjuntos = recibidos[0]["adjuntos"].as_array().expect("adjuntos");
        assert_eq!(adjuntos.len(), 1);
        assert_eq!(id(&adjuntos[0]), documentos[1]);
        let descarga = exito(
            e,
            Method::GET,
            &format!(
                "{MENSAJES}/{}/adjuntos/{}",
                id(&recibidos[0]),
                documentos[1]
            ),
            &t_para,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(descarga, "Contenido ficticio");
        let ficha = exito(
            e,
            Method::GET,
            &format!("{MENSAJES}/{}", id(&enviado)),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(ficha["carpeta"], "enviados");
    })
    .await;
}

#[tokio::test]
async fn rf93_marca_mueve_archiva_y_restaura_un_correo() {
    // T-CORREO-D03
    probar(async |e| {
        let raiz = e.raiz().await;
        let (para, token) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let asunto = "prueba-correo-api-estado";
        enviar(e, &raiz, &[&para], asunto).await;
        let recibidos = carpeta(e, &token, "entrada", asunto).await;
        assert_eq!(recibidos.len(), 1);
        let id = id(&recibidos[0]);
        let ruta = format!("{MENSAJES}/{id}");
        exito(
            e,
            Method::PATCH,
            &ruta,
            &token,
            Some(json!({ "leido": true, "destacado": true })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let detalle = exito(e, Method::GET, &ruta, &token, None, StatusCode::OK).await;
        assert_eq!(detalle["leido"], true);
        assert_eq!(detalle["destacado"], true);
        assert_eq!(detalle["cuerpo"], CUERPO);
        let hilo = exito(
            e,
            Method::GET,
            &format!("{ruta}/hilo"),
            &token,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(hilo[0]["id"], id);
        assert_eq!(hilo[0]["hilo"], detalle["hilo"]);

        for destino in ["archivo", "spam", "entrada"] {
            exito(
                e,
                Method::POST,
                &format!("{ruta}/mover"),
                &token,
                Some(json!({ "carpeta": destino })),
                StatusCode::NO_CONTENT,
            )
            .await;
            let en_carpeta = carpeta(e, &token, destino, asunto).await;
            assert_eq!(en_carpeta.len(), 1);
            assert_eq!(en_carpeta[0]["id"], id);
        }
        exito(
            e,
            Method::DELETE,
            &ruta,
            &token,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let papelera = carpeta(e, &token, "papelera", asunto).await;
        assert_eq!(papelera.len(), 1);
        assert_eq!(papelera[0]["id"], id);
        exito(
            e,
            Method::POST,
            &format!("{ruta}/restaurar"),
            &token,
            None,
            StatusCode::NO_CONTENT,
        )
        .await;
        let restaurados = carpeta(e, &token, "entrada", asunto).await;
        assert_eq!(restaurados.len(), 1);
        assert_eq!(restaurados[0]["id"], id);
    })
    .await;
}

#[tokio::test]
async fn rf93_ventas_lee_su_buzon_de_departamento() {
    // T-CORREO-D04
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, ventas) = sesion(e, &raiz, "ventas", "VENTAS", Some("VENT")).await;
        let (_, compras) = sesion(e, &raiz, "compras", "COMPRAS", Some("COMP")).await;
        let correo = e.interno("buzon-ventas");
        let buzon = alta_buzon(e, &raiz, &correo).await;
        let asunto = "prueba-correo-api-departamento";
        enviar(e, &raiz, &[&correo], asunto).await;
        let ruta = format!("{MENSAJES}?buzon={buzon}&carpeta=entrada&buscar={asunto}");
        let entrada = exito(e, Method::GET, &ruta, &ventas, None, StatusCode::OK).await;
        assert_eq!(entrada["total"], 1);
        assert_eq!(entrada["datos"][0]["asunto"], asunto);
        let r = e.pedir(Method::GET, &ruta, Some(&compras), None).await;
        problema(&r, StatusCode::FORBIDDEN, "prohibido", None);

        exito(
            e,
            Method::PATCH,
            &format!("{BUZONES}/{buzon}"),
            &raiz,
            Some(json!({ "estado": "suspendido" })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let lista = exito(e, Method::GET, BUZONES, &ventas, None, StatusCode::OK).await;
        let ficha = lista
            .as_array()
            .expect("buzones")
            .iter()
            .find(|fila| id(fila) == buzon)
            .expect("buzón de ventas");
        assert_eq!(ficha["departamento"]["codigo"], "VENT");
        assert_eq!(ficha["estado"], "suspendido");
    })
    .await;
}

async fn proveedor(e: &Entorno, raiz: &str) -> String {
    let correo = e.externo("proveedor");
    exito(
        e,
        Method::POST,
        "/api/v1/terceros/proveedores",
        raiz,
        Some(json!({
            "razon_social": "Proveedor ficticio de correo",
            "documento_fiscal": qa_comun::dni(76_543_211),
            "email": correo,
            "telefono": "910000019",
            "direccion": {
                "linea1": format!("{PREFIJO}calle proveedor"),
                "codigo_postal": "28001",
                "localidad": "Madrid",
                "provincia": "Madrid"
            }
        })),
        StatusCode::CREATED,
    )
    .await;
    correo
}

#[tokio::test]
async fn rf96_admite_trabajadores_y_colaboradores_validados() {
    // T-CORREO-D05
    probar(async |e| {
        let raiz = e.raiz().await;
        let (trabajador, _) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let (cliente, _) = sesion(e, &raiz, "cliente", "CLIENTE", None).await;
        let (_, remitente) = sesion(e, &raiz, "ana", "VENTAS", Some("VENT")).await;
        let proveedor = proveedor(e, &raiz).await;
        let encontrados = exito(
            e,
            Method::GET,
            "/api/v1/correo/destinatarios?buscar=prueba-correo-api-luis",
            &remitente,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(encontrados.as_array().expect("destinatarios").len(), 1);
        assert_eq!(encontrados[0]["correo"], trabajador);
        enviar(
            e,
            &remitente,
            &[&trabajador, &proveedor],
            "prueba-correo-api-admitidos",
        )
        .await;

        let r = e
            .pedir(
                Method::POST,
                MENSAJES,
                Some(&remitente),
                Some(mensaje(&[&cliente], "prueba-correo-api-no-admitido")),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("para"),
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "QA-54: un adjunto individual demasiado grande se rechaza con 413"]
async fn pi88_un_adjunto_mayor_que_el_maximo_da_422_con_campo() {
    // T-CORREO-D07
    probar(async |e| {
        let raiz = e.raiz().await;
        let borrador = borrador(e, &raiz).await;
        let tam = api::correo::LIMITE_ADJUNTO + 1;
        let r = adjuntar(
            e,
            Some(&raiz),
            &borrador,
            "prueba-correo-api-grande.txt",
            Body::from(vec![b'x'; tam]),
        )
        .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("adjunto"),
        );
    })
    .await;
}

#[tokio::test]
#[ignore = "QA-55: los adjuntos .exe y .js se aceptan"]
async fn pi88_los_adjuntos_ejecutables_y_scripts_dan_422_con_campo() {
    // T-CORREO-D07
    probar(async |e| {
        let raiz = e.raiz().await;
        let borrador = borrador(e, &raiz).await;
        let mut respuestas = Vec::new();
        for nombre in [
            "prueba-correo-api-inerte.exe",
            "prueba-correo-api-inerte.js",
        ] {
            let r = adjuntar(
                e,
                Some(&raiz),
                &borrador,
                nombre,
                Body::from("Texto de prueba sin código"),
            )
            .await;
            respuestas.push((nombre, r));
        }
        for (nombre, r) in respuestas {
            assert_eq!(
                r.status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{nombre}: {}",
                r.cuerpo
            );
            problema(&r, StatusCode::UNPROCESSABLE_ENTITY, "validacion", None);
            assert!(
                r.cuerpo["campo"].as_str().is_some_and(|c| !c.is_empty()),
                "{nombre}"
            );
        }
    })
    .await;
}

async fn entrada_externa(e: &Entorno, email: &str, para: &str, asunto: &str) -> Respuesta {
    e.pedir(
        Method::POST,
        "/api/v1/correo/entrada",
        None,
        Some(json!({
            "nombre": "Remitente ficticio",
            "email": email,
            "para": para,
            "asunto": asunto,
            "cuerpo": CUERPO,
        })),
    )
    .await
}

async fn solicitudes(e: &Entorno, token: &str, email: &str) -> Value {
    exito(
        e,
        Method::GET,
        &format!("{SOLICITUDES}?buscar={email}"),
        token,
        None,
        StatusCode::OK,
    )
    .await
}

#[tokio::test]
async fn pi114_el_correo_de_un_punto_dado_de_alta_llega_al_buzon() {
    // T-CORREO-C02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (para, destino) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let email = e.externo("punto");
        let inicial = entrada_externa(e, &email, &para, "prueba-correo-api-solicitud-punto").await;
        assert_eq!(inicial.status, StatusCode::ACCEPTED, "{}", inicial.cuerpo);
        let cola = solicitudes(e, &raiz, &email).await;
        assert_eq!(cola["total"], 1);
        let solicitud = id(&cola["datos"][0]);
        let punto = exito(
            e,
            Method::POST,
            "/api/v1/puntos/puntos",
            &raiz,
            Some(json!({
                "solicitud_id": solicitud,
                "nombre_comercio": "Comercio ficticio de correo",
                "documento_fiscal": qa_comun::dni(76_543_212),
                "direccion": {
                    "linea1": format!("{PREFIJO}calle punto"),
                    "codigo_postal": "28001",
                    "localidad": "Madrid",
                    "provincia": "Madrid"
                },
                "capacidad_maxima": 5,
                "horarios": [{ "dia_semana": 1, "apertura": "09:00", "cierre": "14:00" }]
            })),
            StatusCode::CREATED,
        )
        .await;
        let ficha = exito(
            e,
            Method::GET,
            &format!("/api/v1/puntos/puntos/{}", id(&punto)),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(ficha["estado"], "alta");
        assert_eq!(ficha["email"], email);

        let asunto = "prueba-correo-api-correo-del-punto";
        let r = entrada_externa(e, &email, &para, asunto).await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
        let entrada = carpeta(e, &destino, "entrada", asunto).await;
        assert_eq!(entrada.len(), 1);
        assert_eq!(entrada[0]["de"]["correo"], email);
        assert!(carpeta(e, &raiz, "entrada", asunto).await.is_empty());
    })
    .await;
}

#[tokio::test]
#[ignore = "QA-53: la API HTTP de docs devuelve 404 para el documento adjunto sin carpeta"]
async fn rf93_el_documento_adjunto_existe_en_la_api_de_docs() {
    // T-CORREO-C03
    probar(async |e| {
        let raiz = e.raiz().await;
        let borrador = borrador(e, &raiz).await;
        let nombre = "prueba-correo-api-documento.txt";
        let r = adjuntar(
            e,
            Some(&raiz),
            &borrador,
            nombre,
            Body::from("Contenido ficticio"),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        let documento = id(&r.cuerpo);
        let ficha = exito(
            e,
            Method::GET,
            &format!("/api/v1/docs/documentos/{documento}"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(id(&ficha), documento);
        assert_eq!(ficha["nombre"], nombre);
    })
    .await;
}

#[tokio::test]
async fn rf93_ni_superadmin_lee_el_buzon_personal_ajeno() {
    // T-CORREO-E01
    probar(async |e| {
        let raiz = e.raiz().await;
        let (para, titular) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let asunto = "prueba-correo-api-personal";
        enviar(e, &raiz, &[&para], asunto).await;
        let lista = exito(e, Method::GET, BUZONES, &titular, None, StatusCode::OK).await;
        let personal = lista
            .as_array()
            .expect("buzones")
            .iter()
            .find(|fila| fila["direccion"] == para)
            .expect("buzón personal");
        let buzon = id(personal);
        let entrada = carpeta(e, &titular, "entrada", asunto).await;
        assert_eq!(entrada.len(), 1);
        let mensaje = id(&entrada[0]);
        for ruta in [
            format!("{MENSAJES}?buzon={buzon}"),
            format!("{MENSAJES}/{mensaje}?buzon={buzon}"),
            format!("{MENSAJES}/{mensaje}/hilo?buzon={buzon}"),
            format!("/api/v1/correo/carpetas?buzon={buzon}"),
        ] {
            let r = e.pedir(Method::GET, &ruta, Some(&raiz), None).await;
            problema(&r, StatusCode::NOT_FOUND, "no_encontrado", None);
        }
    })
    .await;
}

#[tokio::test]
async fn rn20_solo_los_responsables_ven_el_correo_como_solicitud() {
    // T-CORREO-E02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (para, ventas) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let (_, admin) = sesion(e, &raiz, "admin", "ADMIN", Some("ADM")).await;
        let (_, jefe) = sesion(e, &raiz, "jefa", "JEFE_DEPTO", Some("VENT")).await;
        let (_, administrativo) = sesion(e, &raiz, "auxiliar", "ADMINISTRATIVO", Some("ADM")).await;
        let email = e.externo("remitente");
        let asunto = "prueba-correo-api-solicitud";
        let r = entrada_externa(e, &email, &para, asunto).await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.cuerpo);
        let cola = solicitudes(e, &raiz, &email).await;
        assert_eq!(cola["total"], 1);
        let id = id(&cola["datos"][0]);
        for token in [&raiz, &admin, &jefe] {
            let visibles = solicitudes(e, token, &email).await;
            assert_eq!(visibles["total"], 1);
            assert_eq!(visibles["datos"][0]["id"], id);
            let copias = carpeta(e, token, "entrada", asunto).await;
            assert_eq!(copias.len(), 1);
            assert_eq!(copias[0]["de"]["correo"], email);
        }
        for token in [&ventas, &administrativo] {
            for ruta in [
                format!("{SOLICITUDES}?buscar={email}"),
                format!("{SOLICITUDES}/{id}"),
            ] {
                let r = e.pedir(Method::GET, &ruta, Some(token), None).await;
                problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
            }
            assert!(carpeta(e, token, "entrada", asunto).await.is_empty());
        }
    })
    .await;
}

#[tokio::test]
async fn rn19_un_empleado_no_envia_a_una_direccion_no_registrada() {
    // T-CORREO-E03
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, token) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let asunto = "prueba-correo-api-desconocido";
        let r = e
            .pedir(
                Method::POST,
                MENSAJES,
                Some(&token),
                Some(mensaje(&[&e.externo("desconocido")], asunto)),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("para"),
        );
        assert!(carpeta(e, &token, "enviados", asunto).await.is_empty());
    })
    .await;
}

// T-CORREO-E01, T-CORREO-E02 y T-CORREO-E03: comprobación transversal de rutas privadas.
// POST /entrada es público y se comprueba en T-CORREO-D06.
#[tokio::test]
async fn rnf05_cada_operacion_privada_exige_sesion_y_permiso() {
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, cliente) = sesion(e, &raiz, "cliente", "CLIENTE", None).await;
        let (_, empleado) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let para = e.interno("luis");
        let mensaje = mensaje(&[&para], "prueba-correo-api-permisos");
        let regla = json!({
            "nombre": "prueba-correo-api-filtro",
            "condicion": { "asunto": "prueba-correo-api-filtro" },
            "accion": "archivar"
        });
        let rutas = [
            (Method::GET, "/buzon", None, &cliente),
            (Method::GET, "/destinatarios", None, &cliente),
            (Method::GET, "/mensajes", None, &cliente),
            (Method::POST, "/mensajes", Some(mensaje.clone()), &cliente),
            (Method::GET, "/mensajes/1", None, &cliente),
            (
                Method::PATCH,
                "/mensajes/1",
                Some(json!({ "leido": true })),
                &cliente,
            ),
            (Method::DELETE, "/mensajes/1", None, &cliente),
            (Method::POST, "/mensajes/1/restaurar", None, &cliente),
            (
                Method::POST,
                "/mensajes/1/mover",
                Some(json!({ "carpeta": "archivo" })),
                &cliente,
            ),
            (Method::GET, "/mensajes/1/hilo", None, &cliente),
            (Method::GET, "/carpetas", None, &cliente),
            (Method::GET, "/buzones", None, &cliente),
            (
                Method::POST,
                "/buzones",
                Some(json!({
                    "departamento": "VENT", "direccion": e.interno("buzon-ventas")
                })),
                &empleado,
            ),
            (
                Method::PATCH,
                "/buzones/1",
                Some(json!({ "estado": "suspendido" })),
                &empleado,
            ),
            (Method::POST, "/borradores", Some(mensaje.clone()), &cliente),
            (Method::PUT, "/borradores/1", Some(mensaje), &cliente),
            (Method::POST, "/borradores/1/enviar", None, &cliente),
            (Method::DELETE, "/borradores/1/adjuntos/1", None, &cliente),
            (Method::GET, "/mensajes/1/adjuntos/1", None, &cliente),
            (Method::GET, "/reglas", None, &empleado),
            (Method::POST, "/reglas", Some(regla), &empleado),
            (
                Method::PATCH,
                "/reglas/1",
                Some(json!({ "activa": false })),
                &empleado,
            ),
            (Method::DELETE, "/reglas/1", None, &empleado),
        ];
        for (metodo, ruta, cuerpo, sin_permiso) in rutas {
            let url = format!("/api/v1/correo{ruta}");
            let r = e.pedir(metodo.clone(), &url, None, cuerpo.clone()).await;
            assert_eq!(
                r.status,
                StatusCode::UNAUTHORIZED,
                "{metodo} {url}: {}",
                r.cuerpo
            );
            problema(&r, StatusCode::UNAUTHORIZED, "no_autenticado", None);
            let r = e
                .pedir(metodo.clone(), &url, Some(sin_permiso), cuerpo)
                .await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{metodo} {url}: {}",
                r.cuerpo
            );
            problema(&r, StatusCode::FORBIDDEN, "prohibido", None);
        }
        for (token, estado, codigo) in [
            (None, StatusCode::UNAUTHORIZED, "no_autenticado"),
            (Some(cliente.as_str()), StatusCode::FORBIDDEN, "prohibido"),
        ] {
            let r = adjuntar(
                e,
                token,
                "1",
                "prueba-correo-api-permiso.txt",
                Body::from("Prueba"),
            )
            .await;
            problema(&r, estado, codigo, None);
        }
    })
    .await;
}

#[tokio::test]
async fn rnf08_el_envio_multiple_se_guarda_entero_o_se_deshace() {
    // T-CORREO-F02
    probar(async |e| {
        let raiz = e.raiz().await;
        let (ana, t_ana) = sesion(e, &raiz, "ana", "VENTAS", Some("VENT")).await;
        let (luis, t_luis) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let departamento = e.interno("buzon-ventas");
        let buzon = alta_buzon(e, &raiz, &departamento).await;
        exito(
            e,
            Method::PATCH,
            &format!("{BUZONES}/{buzon}"),
            &raiz,
            Some(json!({ "estado": "suspendido" })),
            StatusCode::NO_CONTENT,
        )
        .await;

        let asunto = "prueba-correo-api-multiple";
        // El buzón suspendido se comprueba al entregar, después de insertar la primera copia.
        let r = e
            .pedir(
                Method::POST,
                MENSAJES,
                Some(&raiz),
                Some(mensaje(&[&ana, &departamento, &luis], asunto)),
            )
            .await;
        problema(&r, StatusCode::CONFLICT, "conflicto", None);
        for (token, nombre) in [
            (&raiz, "enviados"),
            (&t_ana, "entrada"),
            (&t_luis, "entrada"),
        ] {
            assert!(carpeta(e, token, nombre, asunto).await.is_empty());
        }
        let ruta_depto = format!("{MENSAJES}?buzon={buzon}&buscar={asunto}");
        let lista = exito(e, Method::GET, &ruta_depto, &t_ana, None, StatusCode::OK).await;
        assert_eq!(lista["total"], 0);

        exito(
            e,
            Method::PATCH,
            &format!("{BUZONES}/{buzon}"),
            &raiz,
            Some(json!({ "estado": "activo" })),
            StatusCode::NO_CONTENT,
        )
        .await;
        let enviado = enviar(e, &raiz, &[&ana, &departamento, &luis], asunto).await;
        let detalle = exito(
            e,
            Method::GET,
            &format!("{MENSAJES}/{enviado}"),
            &raiz,
            None,
            StatusCode::OK,
        )
        .await;
        for token in [&t_ana, &t_luis] {
            let copias = carpeta(e, token, "entrada", asunto).await;
            assert_eq!(copias.len(), 1);
            assert_eq!(copias[0]["hilo"], detalle["hilo"]);
        }
        let lista = exito(e, Method::GET, &ruta_depto, &t_ana, None, StatusCode::OK).await;
        assert_eq!(lista["total"], 1);
        assert_eq!(lista["datos"][0]["hilo"], detalle["hilo"]);
    })
    .await;
}

struct ServidorDePrueba(JoinHandle<()>);

impl ServidorDePrueba {
    fn arrancar(servidor: ServidorBuzones, oyente: TcpListener, protocolo: Protocolo) -> Self {
        Self(tokio::spawn(servidor.servir(oyente, protocolo, false)))
    }
}

impl Drop for ServidorDePrueba {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn oyente_local() -> TcpListener {
    TcpListener::bind("127.0.0.1:0")
        .await
        .expect("puerto local")
}

async fn leer_linea(c: &mut BufReader<TcpStream>) -> String {
    let mut l = String::new();
    let n = tokio::time::timeout(Duration::from_secs(10), c.read_line(&mut l))
        .await
        .expect("el servidor no responde")
        .expect("leer");
    assert_ne!(n, 0, "conexión cerrada");
    l
}

async fn orden(c: &mut BufReader<TcpStream>, comando: &str) {
    tokio::time::timeout(
        Duration::from_secs(10),
        c.get_mut().write_all(format!("{comando}\r\n").as_bytes()),
    )
    .await
    .expect("el servidor no acepta la orden")
    .expect("escribir");
}

async fn smtp(c: &mut BufReader<TcpStream>) -> String {
    loop {
        let l = leer_linea(c).await;
        if l.as_bytes().get(3) != Some(&b'-') {
            return l;
        }
    }
}

async fn imap(c: &mut BufReader<TcpStream>, etiqueta: &str, comando: &str) -> String {
    orden(c, &format!("{etiqueta} {comando}")).await;
    let mut respuesta = String::new();
    loop {
        let l = leer_linea(c).await;
        if l.split_whitespace().next() == Some(etiqueta) {
            assert_eq!(l.split_whitespace().nth(1), Some("OK"), "{comando}: {l}");
            return respuesta;
        }
        respuesta.push_str(&l);
    }
}

async fn estado_entrega(e: &Entorno, mensaje: u64) -> (String, i16, DateTime<Utc>, Option<String>) {
    sqlx::query_as(
        "SELECT CAST(estado AS CHAR), intentos, proximo_intento, ultimo_error \
         FROM correo_entrega WHERE mensaje_id = ?",
    )
    .bind(mensaje)
    .fetch_one(&e.pool)
    .await
    .expect("cola de entrega interna")
}

#[tokio::test]
async fn rnf08_el_smtp_propio_caido_deja_la_entrega_pendiente_y_se_reintenta() {
    // T-CORREO-F01
    if std::env::var_os("AMASON_BD_URL_PRUEBAS").is_none() {
        return;
    }
    let cerrado = oyente_local().await.local_addr().expect("puerto cerrado");
    let clave = ClaveEntrega::nueva().expect("clave ficticia");
    let almacen = docs::almacen::Almacen::new(std::env::temp_dir());
    let entrega_caida = Arc::new(EntregaInterna::new(cerrado, &clave, almacen.clone()));
    probar_con_entrega(Some(entrega_caida), async |e| {
        let raiz = e.raiz().await;
        let (para, token) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let asunto = "prueba-correo-api-reintento";
        let enviado = enviar(e, &raiz, &[&para], asunto).await;
        let mensaje = enviado.parse::<u64>().expect("id de mensaje");
        let (estado, intentos, proximo, error) =
            tokio::time::timeout(Duration::from_secs(15), async {
                loop {
                    let fila = estado_entrega(e, mensaje).await;
                    if fila.1 > 0 {
                        break fila;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            })
            .await
            .expect("termina el primer intento automático");
        assert_eq!((estado.as_str(), intentos), ("pendiente", 1));
        assert!(proximo > Utc::now());
        assert!(error.is_some_and(|s| !s.is_empty()));
        assert!(carpeta(e, &token, "entrada", asunto).await.is_empty());

        let oyente = oyente_local().await;
        let direccion = oyente.local_addr().expect("SMTP restablecido");
        let servidor =
            ServidorBuzones::new(e.pool.clone(), almacen.clone(), None).con_entrega(clave.clone());
        let _servidor = ServidorDePrueba::arrancar(servidor, oyente, Protocolo::Smtp);
        let servicio = ServicioCorreo::new(e.pool.clone()).con_entrega_interna(Some(Arc::new(
            EntregaInterna::new(direccion, &clave, almacen.clone()),
        )));

        // Se adelanta únicamente la cita de este mensaje para no esperar un minuto.
        sqlx::query(
            "UPDATE correo_entrega SET proximo_intento = UTC_TIMESTAMP(3) WHERE mensaje_id = ?",
        )
        .bind(mensaje)
        .execute(&e.pool)
        .await
        .expect("vence el plazo");
        servicio
            .entregar_cola_interna()
            .await
            .expect("pasada de reintento");
        let (estado, intentos, _, error) = estado_entrega(e, mensaje).await;
        assert_eq!((estado.as_str(), intentos, error), ("entregado", 2, None));
        let recibidos = carpeta(e, &token, "entrada", asunto).await;
        assert_eq!(recibidos.len(), 1);
        let enviados = carpeta(e, &raiz, "enviados", asunto).await;
        assert_eq!(enviados.len(), 1);
        assert_eq!(recibidos[0]["hilo"], enviados[0]["hilo"]);
    })
    .await;
}

#[tokio::test]
async fn rnf17_imap_y_la_aplicacion_comparten_la_marca_de_leido() {
    // T-CORREO-G03
    probar(async |e| {
        let raiz = e.raiz().await;
        let (para, token) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let asunto = "prueba-correo-api-imap";
        enviar(e, &raiz, &[&para], asunto).await;
        let entrada = carpeta(e, &token, "entrada", asunto).await;
        assert_eq!(entrada.len(), 1);
        assert_eq!(entrada[0]["leido"], false);
        let ruta = format!("{MENSAJES}/{}", id(&entrada[0]));

        let oyente = oyente_local().await;
        let direccion = oyente.local_addr().expect("dirección IMAP");
        let servidor = ServidorBuzones::new(e.pool.clone(), api::docs::almacen(), None);
        let _servidor = ServidorDePrueba::arrancar(servidor, oyente, Protocolo::Imap);
        let mut c = BufReader::new(TcpStream::connect(direccion).await.expect("conecta a IMAP"));
        assert!(leer_linea(&mut c).await.starts_with("* OK"));
        imap(&mut c, "a1", &format!("LOGIN \"{para}\" \"{CLAVE_NUEVA}\"")).await;
        imap(&mut c, "a2", "SELECT INBOX").await;
        let encontrados = imap(&mut c, "a3", &format!("UID SEARCH SUBJECT \"{asunto}\"")).await;
        let uid = encontrados
            .trim()
            .strip_prefix("* SEARCH ")
            .expect("UID")
            .parse::<u32>()
            .expect("un único mensaje");

        imap(&mut c, "a4", &format!("UID STORE {uid} +FLAGS (\\Seen)")).await;
        let leido = exito(e, Method::GET, &ruta, &token, None, StatusCode::OK).await;
        assert_eq!(leido["leido"], true);

        exito(
            e,
            Method::PATCH,
            &ruta,
            &token,
            Some(json!({ "leido": false, "destacado": true })),
            StatusCode::NO_CONTENT,
        )
        .await;
        imap(&mut c, "a5", "NOOP").await;
        let flags = imap(&mut c, "a6", &format!("UID FETCH {uid} (FLAGS)")).await;
        assert!(
            flags.contains("\\Flagged") && !flags.contains("\\Seen"),
            "{flags}"
        );

        exito(
            e,
            Method::PATCH,
            &ruta,
            &token,
            Some(json!({ "leido": true })),
            StatusCode::NO_CONTENT,
        )
        .await;
        imap(&mut c, "a7", "NOOP").await;
        let flags = imap(&mut c, "a8", &format!("UID FETCH {uid} (FLAGS)")).await;
        assert!(flags.contains("\\Seen"), "{flags}");
        imap(&mut c, "a9", "LOGOUT").await;
    })
    .await;
}

#[tokio::test]
async fn rnf17_smtp_rechaza_destinatarios_externos_sin_autenticacion() {
    // T-CORREO-G04
    probar(async |e| {
        let oyente = oyente_local().await;
        let direccion = oyente.local_addr().expect("dirección SMTP");
        let servidor = ServidorBuzones::new(e.pool.clone(), api::docs::almacen(), None);
        let _servidor = ServidorDePrueba::arrancar(servidor, oyente, Protocolo::Smtp);
        let mut c = BufReader::new(TcpStream::connect(direccion).await.expect("conecta a SMTP"));
        assert!(smtp(&mut c).await.starts_with("220"));
        orden(&mut c, "EHLO prueba-correo-api.example").await;
        assert!(smtp(&mut c).await.starts_with("250"));
        orden(&mut c, &format!("MAIL FROM:<{}>", e.externo("origen"))).await;
        let remitente = smtp(&mut c).await;
        assert!(remitente.starts_with("530"), "{remitente}");
        orden(&mut c, &format!("RCPT TO:<{}>", e.externo("destino"))).await;
        let respuesta = smtp(&mut c).await;
        assert!(respuesta.starts_with('5'), "{respuesta}");
        orden(&mut c, "QUIT").await;
        assert!(smtp(&mut c).await.starts_with("221"));
    })
    .await;
}

#[tokio::test]
async fn pi86_sin_cuenta_publica_el_correo_exterior_queda_simulado() {
    // T-CORREO-G05
    // qa_comun monta la API con correo_publico: None y sin un trabajador de salida SMTP.
    probar(async |e| {
        let raiz = e.raiz().await;
        let (_, token) = sesion(e, &raiz, "luis", "VENTAS", Some("VENT")).await;
        let validado = proveedor(e, &raiz).await;
        let buzon = exito(
            e,
            Method::GET,
            "/api/v1/correo/buzon",
            &token,
            None,
            StatusCode::OK,
        )
        .await;
        assert!(buzon["direccion_externa"].is_null());
        let asunto = "prueba-correo-api-salida-simulada";
        let enviado = enviar(e, &token, &[&validado], asunto).await;
        let detalle = exito(
            e,
            Method::GET,
            &format!("{MENSAJES}/{enviado}"),
            &token,
            None,
            StatusCode::OK,
        )
        .await;
        assert_eq!(detalle["carpeta"], "enviados");
        assert_eq!(detalle["envio_externo"], "pendiente");
        let (destinos, estado, intentos, enviado_en): (String, String, i16, Option<DateTime<Utc>>) =
            sqlx::query_as(
                "SELECT destinatarios, CAST(estado AS CHAR), intentos, enviado_en \
                            FROM correo_salida WHERE mensaje_id = ?",
            )
            .bind(enviado.parse::<u64>().expect("id"))
            .fetch_one(&e.pool)
            .await
            .expect("cola de salida");
        assert_eq!(
            serde_json::from_str::<Value>(&destinos).expect("destinatarios"),
            json!([validado])
        );
        assert_eq!(
            (estado.as_str(), intentos, enviado_en),
            ("pendiente", 0, None)
        );

        let r = e
            .pedir(
                Method::POST,
                MENSAJES,
                Some(&token),
                Some(mensaje(
                    &[&e.externo("desconocido")],
                    "prueba-correo-api-salida-rechazada",
                )),
            )
            .await;
        problema(
            &r,
            StatusCode::UNPROCESSABLE_ENTITY,
            "validacion",
            Some("para"),
        );
        assert!(
            carpeta(e, &token, "enviados", "prueba-correo-api-salida-rechazada")
                .await
                .is_empty()
        );
    })
    .await;
}
