//! Textos e imágenes de la aplicación de principio a fin, contra una MariaDB real (RF-139,
//! RF-140, RN-27, PI-115; ADR-0012).
//!
//! Lectura pública con `ETag`, imagen con caché y política de seguridad, cambios con control de
//! versión, reglas del texto, sustitución de imágenes, historial, restauración, permisos y
//! auditoría. Usa claves propias (`prueba_contenidos.*`) para no tocar los contenidos reales,
//! y las borra al empezar y al terminar.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`.

mod qa_comun;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use qa_comun::{Entorno, preparar};
use serde_json::{Value, json};
use sqlx::MySqlPool;
use tower::ServiceExt;

const PANTALLA: &str = "prueba_contenidos";
const TEXTO: &str = "prueba_contenidos.saludo";
const IMAGEN: &str = "prueba_contenidos.icono";

/// PNG mínimo con la cabecera de unas medidas dadas (basta para reconocerlo).
fn png(ancho: u32, alto: u32) -> Vec<u8> {
    let mut d = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    d.extend_from_slice(b"IHDR");
    d.extend_from_slice(&ancho.to_be_bytes());
    d.extend_from_slice(&alto.to_be_bytes());
    d.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    d
}

async fn limpiar(pool: &MySqlPool) {
    for tabla in [
        "nucleo_contenido_texto",
        "nucleo_contenido_imagen",
        "nucleo_contenido_version",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM {tabla} WHERE clave LIKE 'prueba\\_contenidos.%'"
        )))
        .execute(pool)
        .await
        .expect("limpieza");
    }
}

async fn sembrar(pool: &MySqlPool, icono: &[u8]) {
    sqlx::query(
        "INSERT INTO nucleo_contenido_texto (clave, pantalla, valor, longitud_max, descripcion) \
         VALUES (?, ?, 'Hola, {nombre}', 30, 'Saludo de prueba')",
    )
    .bind(TEXTO)
    .bind(PANTALLA)
    .execute(pool)
    .await
    .expect("texto");
    sqlx::query(
        "INSERT INTO nucleo_contenido_imagen (clave, pantalla, datos, tipo_mime, tamano_bytes, \
         ancho, alto, huella, texto_alternativo) \
         VALUES (?, ?, ?, 'image/png', ?, 16, 16, SHA2(?, 256), 'Icono de prueba')",
    )
    .bind(IMAGEN)
    .bind(PANTALLA)
    .bind(icono)
    .bind(icono.len() as u32)
    .bind(icono)
    .execute(pool)
    .await
    .expect("imagen");
}

/// Petición sin sesión con cabeceras propias; devuelve estado, cabeceras y bytes.
async fn crudo(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: Option<&str>,
    cabeceras: &[(header::HeaderName, &str)],
    cuerpo: Vec<u8>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let mut p = Request::builder().method(metodo).uri(ruta);
    if let Some(t) = token {
        p = p.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    for (n, v) in cabeceras {
        p = p.header(n, *v);
    }
    let r = e
        .app
        .clone()
        .oneshot(p.body(Body::from(cuerpo)).expect("petición"))
        .await
        .expect("respuesta");
    let status = r.status();
    let h = r.headers().clone();
    let bytes = to_bytes(r.into_body(), 1 << 22).await.expect("cuerpo");
    (status, h, bytes.to_vec())
}

fn cabecera(h: &axum::http::HeaderMap, n: header::HeaderName) -> String {
    h.get(n)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn contenidos_de_principio_a_fin() {
    let Some(e) = preparar("contenidos").await else {
        return;
    };
    limpiar(&e.pool).await;
    let icono = png(16, 16);
    sembrar(&e.pool, &icono).await;

    // --- 1. Lectura pública: lo sembrado por las migraciones y lo de la prueba.
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/contenidos?pantalla=comun,acceso",
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["idioma"], "es");
    assert_eq!(r.cuerpo["textos"]["acceso.boton_entrar"], "Entrar");
    assert_eq!(r.cuerpo["textos"]["comun.cargando"], "Cargando…");
    assert_eq!(
        r.cuerpo["imagenes"]["comun.logotipo"]["texto_alternativo"],
        "Logotipo de amaSón"
    );
    let logo = r.cuerpo["imagenes"]["comun.logotipo"]["url"]
        .as_str()
        .expect("url")
        .to_string();
    let (s, h, datos) = crudo(&e, Method::GET, &logo, None, &[], vec![]).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(cabecera(&h, header::CONTENT_TYPE), "image/png");
    assert!(datos.starts_with(&[0x89, b'P', b'N', b'G']));
    assert!(cabecera(&h, header::CACHE_CONTROL).contains("immutable"));
    assert!(cabecera(&h, header::CONTENT_SECURITY_POLICY).contains("sandbox"));
    assert_eq!(cabecera(&h, header::X_CONTENT_TYPE_OPTIONS), "nosniff");

    let de_la_prueba = format!("/api/v1/contenidos?pantalla={PANTALLA}");
    let r = e.pedir(Method::GET, &de_la_prueba, None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.cuerpo["textos"], json!({ TEXTO: "Hola, {nombre}" }));
    assert_eq!(r.cuerpo["textos"].as_object().map(|o| o.len()), Some(1));
    let etag = cabecera(&r.cabeceras, header::ETAG);
    assert!(etag.starts_with('"') && etag.len() == 66, "{etag}");
    assert_eq!(cabecera(&r.cabeceras, header::CACHE_CONTROL), "no-cache");
    let (s, _, cuerpo) = crudo(
        &e,
        Method::GET,
        &de_la_prueba,
        None,
        &[(header::IF_NONE_MATCH, &etag)],
        vec![],
    )
    .await;
    assert_eq!(s, StatusCode::NOT_MODIFIED);
    assert!(cuerpo.is_empty());

    let r = e
        .pedir(Method::GET, "/api/v1/contenidos?pantalla=Mal", None, None)
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/contenidos/imagenes/prueba_contenidos.no_existe",
            None,
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // Avisos de la copia de respaldo (RN-27).
    let fallos = "/api/v1/contenidos/fallos";
    let r = e
        .pedir(
            Method::POST,
            fallos,
            None,
            Some(
                json!({ "pantalla": "acceso", "claves": ["acceso.no_existe"], "motivo": "falta" }),
            ),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    for malo in [
        json!({ "claves": [] }),
        json!({ "claves": ["<script>"] }),
        json!({ "claves": ["a.b"], "motivo": "otro" }),
    ] {
        let r = e.pedir(Method::POST, fallos, None, Some(malo)).await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    }

    // --- 2. Permisos: el administrador gestiona; ventas, no (PI-115).
    let raiz = e.raiz().await;
    let admin = e.interno("admin");
    let ventas = e.interno("ventas");
    e.alta(&raiz, &admin, "interno", "ADMIN", Some("ADM")).await;
    e.alta(&raiz, &ventas, "interno", "VENTAS", Some("VENT"))
        .await;
    let t_admin = e.entrar(&admin).await;
    let t_ventas = e.entrar(&ventas).await;

    let ruta_texto = format!("/api/v1/contenidos/textos/{TEXTO}");
    let r = e
        .pedir(
            Method::PUT,
            &ruta_texto,
            Some(&t_ventas),
            Some(json!({ "valor": "Hola, {nombre}!", "version": 1 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/contenidos/gestion/textos",
            Some(&t_ventas),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let denegados: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login = ? AND a.entidad = 'nucleo_contenido_texto' AND a.resultado = 'denegado'",
    )
    .bind(&ventas)
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert_eq!(denegados, 1);

    // Listados del editor.
    let r = e
        .pedir(
            Method::GET,
            &format!("/api/v1/contenidos/gestion/textos?pantalla={PANTALLA}"),
            Some(&t_admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["datos"][0]["clave"], TEXTO);
    assert_eq!(r.cuerpo["datos"][0]["marcadores"], json!(["nombre"]));
    assert_eq!(r.cuerpo["datos"][0]["longitud_max"], 30);
    assert_eq!(r.cuerpo["datos"][0]["version"], 1);
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/contenidos/gestion/textos?buscar=Hola,%20{nombre}",
            Some(&t_admin),
            None,
        )
        .await;
    assert!(
        r.cuerpo["datos"]
            .as_array()
            .expect("datos")
            .iter()
            .any(|t| t["clave"] == TEXTO)
    );
    let r = e
        .pedir(
            Method::GET,
            "/api/v1/contenidos/gestion/pantallas",
            Some(&t_admin),
            None,
        )
        .await;
    assert!(
        r.cuerpo["datos"]
            .as_array()
            .expect("datos")
            .iter()
            .any(|p| p["pantalla"] == PANTALLA && p["textos"] == 1 && p["imagenes"] == 1),
        "{}",
        r.cuerpo
    );

    // --- 3. Cambiar un texto: reglas, versión y conflicto.
    let cambiar = |valor: &str, version: u32| json!({ "valor": valor, "version": version, "motivo": "Prueba de QA" });
    for (valor, campo) in [
        ("Hola", "valor"),                               // sin el marcador
        ("Hola, {nombre} {otro}", "valor"),              // marcador de más
        ("Un saludo larguísimo para {nombre}", "valor"), // más de 30 caracteres
        ("   ", "valor"),                                // vacío
    ] {
        let r = e
            .pedir(
                Method::PUT,
                &ruta_texto,
                Some(&t_admin),
                Some(cambiar(valor, 1)),
            )
            .await;
        assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{valor}");
        assert_eq!(r.cuerpo["campo"], campo);
    }
    let r = e
        .pedir(
            Method::PUT,
            &ruta_texto,
            Some(&t_admin),
            Some(cambiar("Buenas, {nombre}", 1)),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["valor"], "Buenas, {nombre}");
    assert_eq!(r.cuerpo["version"], 2);
    // Otra persona que editaba la versión 1 llega tarde.
    let r = e
        .pedir(
            Method::PUT,
            &ruta_texto,
            Some(&t_admin),
            Some(cambiar("Hey, {nombre}", 1)),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    // El cambio se ve al momento y cambia la huella.
    let r = e.pedir(Method::GET, &de_la_prueba, None, None).await;
    assert_eq!(r.cuerpo["textos"][TEXTO], "Buenas, {nombre}");
    assert_ne!(cabecera(&r.cabeceras, header::ETAG), etag);

    // --- 4. Historial y restauración del texto.
    let historial = format!("/api/v1/contenidos/textos/{TEXTO}/versiones");
    let r = e.pedir(Method::GET, &historial, Some(&t_admin), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["version_vigente"], 2);
    assert_eq!(r.cuerpo["anteriores"]["total"], 1);
    assert_eq!(
        r.cuerpo["anteriores"]["datos"][0]["valor"],
        "Hola, {nombre}"
    );
    assert_eq!(r.cuerpo["anteriores"]["datos"][0]["motivo"], "Prueba de QA");
    let r = e
        .pedir(
            Method::POST,
            &format!("{historial}/1/restaurar"),
            Some(&t_admin),
            Some(json!({ "version": 2 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["valor"], "Hola, {nombre}");
    assert_eq!(r.cuerpo["version"], 3);
    let r = e
        .pedir(
            Method::POST,
            &format!("{historial}/9/restaurar"),
            Some(&t_admin),
            Some(json!({ "version": 3 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = e.pedir(Method::GET, &historial, Some(&t_admin), None).await;
    assert_eq!(r.cuerpo["anteriores"]["total"], 2);
    assert_eq!(
        r.cuerpo["anteriores"]["datos"][0]["motivo"],
        "Restaurada la versión 1"
    );

    // --- 5. Imágenes: sustituir, texto alternativo, historial y restaurar.
    let ruta_imagen = format!("/api/v1/contenidos/imagenes/{IMAGEN}");
    let nueva = png(64, 32);
    let (s, _, _) = crudo(
        &e,
        Method::PUT,
        &format!("{ruta_imagen}?version=1"),
        Some(&t_admin),
        &[(header::CONTENT_TYPE, "text/plain")],
        nueva.clone(),
    )
    .await;
    assert_eq!(s, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let (s, _, _) = crudo(
        &e,
        Method::PUT,
        &format!("{ruta_imagen}?version=1"),
        Some(&t_admin),
        &[(header::CONTENT_TYPE, "image/png")],
        b"GIF89a no es un PNG".to_vec(),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _, _) = crudo(
        &e,
        Method::PUT,
        &format!("{ruta_imagen}?version=1"),
        Some(&t_admin),
        &[(header::CONTENT_TYPE, "image/svg+xml")],
        br#"<svg xmlns="http://www.w3.org/2000/svg" onload="alert(1)"></svg>"#.to_vec(),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, _, cuerpo) = crudo(
        &e,
        Method::PUT,
        &format!("{ruta_imagen}?version=1&motivo=Nuevo%20icono"),
        Some(&t_admin),
        &[(header::CONTENT_TYPE, "image/png")],
        nueva.clone(),
    )
    .await;
    let ficha: Value = serde_json::from_slice(&cuerpo).expect("JSON");
    assert_eq!(s, StatusCode::OK, "{ficha}");
    assert_eq!(ficha["version"], 2);
    assert_eq!(ficha["ancho"], 64);
    assert_eq!(ficha["alto"], 32);
    assert_eq!(ficha["texto_alternativo"], "Icono de prueba");
    let r = e
        .pedir(
            Method::PATCH,
            &ruta_imagen,
            Some(&t_admin),
            Some(json!({ "texto_alternativo": "Icono nuevo", "version": 2 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["version"], 3);
    assert_eq!(r.cuerpo["huella"], ficha["huella"]);
    let r = e
        .pedir(
            Method::GET,
            &format!("{ruta_imagen}/versiones"),
            Some(&t_admin),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["anteriores"]["total"], 2);
    let primera = r.cuerpo["anteriores"]["datos"][1]["url"]
        .as_str()
        .expect("url")
        .to_string();
    let (s, h, datos) = crudo(&e, Method::GET, &primera, Some(&t_admin), &[], vec![]).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(datos, icono);
    assert_eq!(cabecera(&h, header::CONTENT_TYPE), "image/png");
    let (s, _, _) = crudo(&e, Method::GET, &primera, Some(&t_ventas), &[], vec![]).await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let r = e
        .pedir(
            Method::POST,
            &format!("{ruta_imagen}/versiones/1/restaurar"),
            Some(&t_admin),
            Some(json!({ "version": 3 })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["version"], 4);
    assert_eq!(r.cuerpo["ancho"], 16);
    assert_eq!(r.cuerpo["texto_alternativo"], "Icono de prueba");
    let r = e.pedir(Method::GET, &de_la_prueba, None, None).await;
    let url = r.cuerpo["imagenes"][IMAGEN]["url"]
        .as_str()
        .expect("url")
        .to_string();
    let (_, _, datos) = crudo(&e, Method::GET, &url, None, &[], vec![]).await;
    assert_eq!(datos, icono);

    // --- 6. Todo queda en la auditoría (RF-106): 2 cambios de texto y 3 de imagen.
    let apuntes: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login = ? AND a.accion = 'modificacion' AND a.resultado = 'ok' \
         AND a.entidad IN ('nucleo_contenido_texto', 'nucleo_contenido_imagen')",
    )
    .bind(&admin)
    .fetch_one(&e.pool)
    .await
    .expect("auditoría");
    assert_eq!(apuntes, 5);

    limpiar(&e.pool).await;
    e.limpiar().await;
}
