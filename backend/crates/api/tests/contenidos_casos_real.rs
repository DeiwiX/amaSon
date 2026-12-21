//! Casos de prueba de los contenidos editables contra una MariaDB real (plan de pruebas del
//! bloque de David, `pruebas/modulos/contenidos.md`: RF-139, RF-140, RN-27, RNF-16, PI-115).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Usa claves propias (`prueba_qacont.*`) y
//! las borra al empezar y al terminar.
//!
//! Ya cubiertos por `contenidos_real` (recorrido de principio a fin) y por las unitarias de
//! `nucleo::contenidos`: T-CONT-A01 en el dominio (`claves_e_idiomas`), A03 y B03 (versiones y
//! restauración), A04 en los tipos (`reconoce_las_imagenes_por_su_contenido`,
//! `rechaza_lo_que_no_es_una_imagen_segura`), B02, D01 a D04 y E02. Aquí va lo que faltaba.
//! T-CONT-H (pantallas) es de Juanjo.
//!
//! Defectos (corregidos):
//! - QA-59: si un texto no existe en el idioma pedido no se sirve el castellano (RNF-16).
//! - QA-60: `POST /contenidos/fallos` no tiene límite de peticiones (RN-27).

mod qa_comun;

use std::panic::{AssertUnwindSafe, resume_unwind};

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use futures_util::FutureExt;
use qa_comun::{Entorno, Respuesta};
use serde_json::{Value, json};
use tower::ServiceExt;

/// Las pruebas comparten datos: una cada vez.
static TURNO: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const PANTALLA: &str = "prueba_qacont";
const TEXTO: &str = "prueba_qacont.titulo";
const OTRO: &str = "prueba_qacont.ayuda";
const IMAGEN: &str = "prueba_qacont.logo";
const CONTENIDOS: &str = "/api/v1/contenidos";
const PARAMETRO_MAX: &str = "contenidos.imagen_max_bytes";

/// PNG mínimo con la cabecera de unas medidas dadas y `relleno` bytes más.
fn png(ancho: u32, alto: u32, relleno: usize) -> Vec<u8> {
    let mut d = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    d.extend_from_slice(b"IHDR");
    d.extend_from_slice(&ancho.to_be_bytes());
    d.extend_from_slice(&alto.to_be_bytes());
    d.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    d.extend(std::iter::repeat_n(0, relleno));
    d
}

async fn limpiar(e: &Entorno) {
    for tabla in [
        "nucleo_contenido_texto",
        "nucleo_contenido_imagen",
        "nucleo_contenido_version",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM {tabla} WHERE clave LIKE 'prueba\\_qacont.%'"
        )))
        .execute(&e.pool)
        .await
        .expect("limpieza");
    }
    sqlx::query(
        "DELETE a FROM nucleo_auditoria a JOIN ident_usuario u ON u.id = a.usuario_id \
         WHERE u.login LIKE ?",
    )
    .bind(format!("{}%", e.prefijo))
    .execute(&e.pool)
    .await
    .expect("limpieza de la auditoría");
    e.limpiar().await;
}

async fn sembrar(e: &Entorno) {
    for (clave, valor) in [(TEXTO, "Título de QA"), (OTRO, "Ayuda de QA")] {
        sqlx::query(
            "INSERT INTO nucleo_contenido_texto (clave, pantalla, valor, descripcion) \
             VALUES (?, ?, ?, 'Texto de prueba')",
        )
        .bind(clave)
        .bind(PANTALLA)
        .bind(valor)
        .execute(&e.pool)
        .await
        .expect("texto");
    }
    let icono = png(16, 16, 0);
    sqlx::query(
        "INSERT INTO nucleo_contenido_imagen (clave, pantalla, datos, tipo_mime, tamano_bytes, \
         ancho, alto, huella, texto_alternativo) \
         VALUES (?, ?, ?, 'image/png', ?, 16, 16, SHA2(?, 256), 'Logotipo de QA')",
    )
    .bind(IMAGEN)
    .bind(PANTALLA)
    .bind(&icono)
    .bind(icono.len() as u32)
    .bind(&icono)
    .execute(&e.pool)
    .await
    .expect("imagen");
}

async fn probar(caso: impl AsyncFnOnce(&Entorno)) {
    let _turno = TURNO.lock().await;
    let Some(e) = qa_comun::preparar("contcasos").await else {
        return;
    };
    let maximo: String = sqlx::query_scalar("SELECT valor FROM nucleo_parametro WHERE clave = ?")
        .bind(PARAMETRO_MAX)
        .fetch_one(&e.pool)
        .await
        .expect("parámetro del tamaño máximo");
    limpiar(&e).await;
    sembrar(&e).await;
    let resultado = AssertUnwindSafe(caso(&e)).catch_unwind().await;
    sqlx::query("UPDATE nucleo_parametro SET valor = ? WHERE clave = ?")
        .bind(&maximo)
        .bind(PARAMETRO_MAX)
        .execute(&e.pool)
        .await
        .expect("devuelve el parámetro a su valor");
    limpiar(&e).await;
    if let Err(fallo) = resultado {
        resume_unwind(fallo);
    }
}

fn problema(r: &Respuesta, estado: StatusCode, codigo: &str, campo: Option<&str>) {
    assert_eq!(r.status, estado, "{}", r.cuerpo);
    assert_eq!(r.tipo(), "application/problem+json");
    assert_eq!(r.cuerpo["codigo"], codigo, "{}", r.cuerpo);
    for texto in ["title", "detail"] {
        assert!(r.cuerpo[texto].as_str().is_some_and(|s| !s.is_empty()));
    }
    if let Some(campo) = campo {
        assert_eq!(r.cuerpo["campo"], campo, "{}", r.cuerpo);
    }
}

/// Petición con un cuerpo binario; devuelve estado y cuerpo como JSON (o nulo).
async fn binaria(
    e: &Entorno,
    metodo: Method,
    ruta: &str,
    token: Option<&str>,
    tipo: &str,
    cuerpo: Vec<u8>,
) -> (StatusCode, Value) {
    let mut p = Request::builder()
        .method(metodo)
        .uri(ruta)
        .header(header::HOST, "127.0.0.1:8080")
        .header(header::CONTENT_TYPE, tipo);
    if let Some(t) = token {
        p = p.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let r = e
        .app
        .clone()
        .oneshot(p.body(Body::from(cuerpo)).expect("petición"))
        .await
        .expect("respuesta");
    let status = r.status();
    let bytes = to_bytes(r.into_body(), 1 << 22).await.expect("cuerpo");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn gestor(e: &Entorno) -> String {
    let raiz = e.raiz().await;
    let correo = e.interno("gestora");
    e.alta(&raiz, &correo, "interno", "ADMIN", Some("ADM"))
        .await;
    e.entrar(&correo).await
}

#[tokio::test]
async fn rf139_las_claves_y_pantallas_mal_formadas_dan_422() {
    // T-CONT-A01 (por la API)
    probar(async |e| {
        for pantalla in ["Acceso", "acceso;drop", "../acceso", "acceso..titulo"] {
            let r = e
                .pedir(
                    Method::GET,
                    &format!("{CONTENIDOS}?pantalla={pantalla}"),
                    None,
                    None,
                )
                .await;
            problema(
                &r,
                StatusCode::UNPROCESSABLE_ENTITY,
                "validacion",
                Some("pantalla"),
            );
        }
        for clave in ["sin_punto", "Mayusculas.titulo", "acceso.", ".titulo"] {
            let r = e
                .pedir(
                    Method::POST,
                    &format!("{CONTENIDOS}/fallos"),
                    None,
                    Some(json!({ "claves": [clave] })),
                )
                .await;
            problema(
                &r,
                StatusCode::UNPROCESSABLE_ENTITY,
                "validacion",
                Some("claves"),
            );
        }
    })
    .await;
}

#[tokio::test]
async fn rnf16_si_falta_el_idioma_pedido_se_usa_el_castellano() {
    // T-CONT-A02
    probar(async |e| {
        let r = e
            .pedir(
                Method::GET,
                &format!("{CONTENIDOS}?pantalla={PANTALLA}&idioma=ca"),
                None,
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert_eq!(r.cuerpo["textos"][TEXTO], "Título de QA", "{}", r.cuerpo);
        assert_eq!(r.cuerpo["textos"][OTRO], "Ayuda de QA", "{}", r.cuerpo);
        assert!(r.cuerpo["imagenes"][IMAGEN].is_object(), "{}", r.cuerpo);
        // La imagen de respaldo también se descarga con el idioma pedido.
        let url = r.cuerpo["imagenes"][IMAGEN]["url"]
            .as_str()
            .expect("url")
            .to_string();
        let (s, _) = binaria(e, Method::GET, &url, None, "", Vec::new()).await;
        assert_eq!(s, StatusCode::OK, "{url}");
        // Lo que sí está en el idioma pedido gana al castellano.
        sqlx::query(
            "INSERT INTO nucleo_contenido_texto (clave, pantalla, idioma, valor, descripcion) \
             VALUES (?, ?, 'ca', 'Títol de QA', 'Texto de prueba')",
        )
        .bind(TEXTO)
        .bind(PANTALLA)
        .execute(&e.pool)
        .await
        .expect("texto en catalán");
        let r = e
            .pedir(
                Method::GET,
                &format!("{CONTENIDOS}?pantalla={PANTALLA}&idioma=ca"),
                None,
                None,
            )
            .await;
        assert_eq!(r.cuerpo["textos"][TEXTO], "Títol de QA", "{}", r.cuerpo);
        assert_eq!(r.cuerpo["textos"][OTRO], "Ayuda de QA", "{}", r.cuerpo);
    })
    .await;
}

#[tokio::test]
async fn rf140_una_imagen_mayor_que_el_maximo_da_422() {
    // T-CONT-A04 (tamaño máximo, parámetro contenidos.imagen_max_bytes)
    probar(async |e| {
        let token = gestor(e).await;
        sqlx::query("UPDATE nucleo_parametro SET valor = '200' WHERE clave = ?")
            .bind(PARAMETRO_MAX)
            .execute(&e.pool)
            .await
            .expect("baja el máximo");
        let ruta = format!("{CONTENIDOS}/imagenes/{IMAGEN}?version=1");
        let (s, cuerpo) = binaria(
            e,
            Method::PUT,
            &ruta,
            Some(&token),
            "image/png",
            png(32, 32, 300),
        )
        .await;
        assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY, "{cuerpo}");
        assert_eq!(cuerpo["campo"], "fichero", "{cuerpo}");
        assert!(
            cuerpo["detail"]
                .as_str()
                .is_some_and(|d| d.contains("máximo")),
            "{cuerpo}"
        );
        // Justo por debajo del máximo sí entra.
        let (s, cuerpo) = binaria(
            e,
            Method::PUT,
            &ruta,
            Some(&token),
            "image/png",
            png(32, 32, 100),
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{cuerpo}");
        assert_eq!(cuerpo["version"], 2);
    })
    .await;
}

#[tokio::test]
async fn rf139_una_pantalla_devuelve_todas_sus_claves() {
    // T-CONT-B01
    probar(async |e| {
        for pantalla in [PANTALLA, "acceso", "comun"] {
            let mut esperadas: Vec<String> = sqlx::query_scalar(
                "SELECT clave FROM nucleo_contenido_texto WHERE pantalla = ? AND idioma = 'es'",
            )
            .bind(pantalla)
            .fetch_all(&e.pool)
            .await
            .expect("claves");
            esperadas.sort();
            assert!(!esperadas.is_empty(), "{pantalla} sin textos sembrados");
            let r = e
                .pedir(
                    Method::GET,
                    &format!("{CONTENIDOS}?pantalla={pantalla}"),
                    None,
                    None,
                )
                .await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
            let servidas: Vec<String> = r.cuerpo["textos"]
                .as_object()
                .expect("textos")
                .keys()
                .cloned()
                .collect();
            assert_eq!(servidas, esperadas, "{pantalla}");
        }
        // Varias pantallas a la vez, separadas por comas.
        let r = e
            .pedir(
                Method::GET,
                &format!("{CONTENIDOS}?pantalla={PANTALLA},acceso"),
                None,
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        assert!(r.cuerpo["textos"][TEXTO].is_string());
        assert!(r.cuerpo["textos"]["acceso.boton_entrar"].is_string());
        assert!(r.cuerpo["imagenes"][IMAGEN].is_object());
    })
    .await;
}

#[tokio::test]
async fn rn27_los_avisos_de_claves_que_faltan_tienen_limite() {
    // T-CONT-D05
    probar(async |_e| {
        // Con los límites del servidor, no con los de las pruebas.
        let Some(limitado) =
            qa_comun::preparar_con_limites("contcasos", api::LimitesPeticiones::default()).await
        else {
            return;
        };
        let mut estados = Vec::new();
        for _ in 0..300 {
            let r = limitado
                .pedir(
                    Method::POST,
                    &format!("{CONTENIDOS}/fallos"),
                    None,
                    Some(json!({ "pantalla": PANTALLA, "claves": [TEXTO] })),
                )
                .await;
            estados.push(r.status);
            if r.status == StatusCode::TOO_MANY_REQUESTS {
                assert!(r.cabeceras.contains_key(header::RETRY_AFTER));
                break;
            }
        }
        assert_eq!(
            estados.last(),
            Some(&StatusCode::TOO_MANY_REQUESTS),
            "{} avisos seguidos sin límite",
            estados.len()
        );
    })
    .await;
}

#[tokio::test]
async fn rf140_los_listados_de_gestion_filtran_y_buscan() {
    // T-CONT-D06
    probar(async |e| {
        let token = gestor(e).await;
        let pedir = async |ruta: String| {
            let r = e.pedir(Method::GET, &ruta, Some(&token), None).await;
            assert_eq!(r.status, StatusCode::OK, "{ruta}: {}", r.cuerpo);
            r.cuerpo
        };
        let claves = |v: &Value| -> Vec<String> {
            v["datos"]
                .as_array()
                .expect("datos")
                .iter()
                .map(|t| t["clave"].as_str().expect("clave").to_string())
                .collect()
        };
        let pantallas = pedir(format!("{CONTENIDOS}/gestion/pantallas")).await;
        assert!(
            pantallas["datos"]
                .as_array()
                .expect("pantallas")
                .iter()
                .any(|p| p["pantalla"] == PANTALLA && p["textos"] == 2 && p["imagenes"] == 1),
            "{pantallas}"
        );
        let mut todos =
            claves(&pedir(format!("{CONTENIDOS}/gestion/textos?pantalla={PANTALLA}")).await);
        todos.sort();
        assert_eq!(todos, [OTRO, TEXTO]);
        let por_valor = pedir(format!(
            "{CONTENIDOS}/gestion/textos?pantalla={PANTALLA}&buscar=ayuda"
        ))
        .await;
        assert_eq!(claves(&por_valor), [OTRO]);
        let por_clave = pedir(format!("{CONTENIDOS}/gestion/textos?buscar=qacont.titu")).await;
        assert_eq!(claves(&por_clave), [TEXTO]);
        // Los comodines de SQL se buscan como texto.
        let comodin = pedir(format!(
            "{CONTENIDOS}/gestion/textos?pantalla={PANTALLA}&buscar=%25"
        ))
        .await;
        assert!(claves(&comodin).is_empty(), "{comodin}");
        let imagenes = pedir(format!(
            "{CONTENIDOS}/gestion/imagenes?buscar=logotipo%20de%20qa"
        ))
        .await;
        assert_eq!(claves(&imagenes), [IMAGEN]);
    })
    .await;
}

#[tokio::test]
async fn pi115_cada_ruta_de_gestion_exige_sesion_y_permiso() {
    // T-CONT-E01
    probar(async |e| {
        let raiz = e.raiz().await;
        let correo = e.interno("vendedor");
        e.alta(&raiz, &correo, "interno", "VENTAS", Some("VENT"))
            .await;
        let ventas = e.entrar(&correo).await;
        let rutas: Vec<(Method, String, Option<Value>)> = vec![
            (Method::GET, format!("{CONTENIDOS}/gestion/pantallas"), None),
            (Method::GET, format!("{CONTENIDOS}/gestion/textos"), None),
            (Method::GET, format!("{CONTENIDOS}/gestion/imagenes"), None),
            (
                Method::PUT,
                format!("{CONTENIDOS}/textos/{TEXTO}"),
                Some(json!({ "valor": "Cambiado", "version": 1 })),
            ),
            (
                Method::PATCH,
                format!("{CONTENIDOS}/imagenes/{IMAGEN}"),
                Some(json!({ "texto_alternativo": "Cambiado", "version": 1 })),
            ),
            (
                Method::GET,
                format!("{CONTENIDOS}/textos/{TEXTO}/versiones"),
                None,
            ),
            (
                Method::GET,
                format!("{CONTENIDOS}/imagenes/{IMAGEN}/versiones"),
                None,
            ),
            (
                Method::GET,
                format!("{CONTENIDOS}/imagenes/{IMAGEN}/versiones/1"),
                None,
            ),
            (
                Method::POST,
                format!("{CONTENIDOS}/textos/{TEXTO}/versiones/1/restaurar"),
                Some(json!({ "version": 1 })),
            ),
        ];
        for (metodo, ruta, cuerpo) in rutas {
            let r = e.pedir(metodo.clone(), &ruta, None, cuerpo.clone()).await;
            assert_eq!(
                r.status,
                StatusCode::UNAUTHORIZED,
                "{metodo} {ruta} sin sesión"
            );
            let r = e.pedir(metodo.clone(), &ruta, Some(&ventas), cuerpo).await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{metodo} {ruta} con ventas: {}",
                r.cuerpo
            );
        }
        let (s, _) = binaria(
            e,
            Method::PUT,
            &format!("{CONTENIDOS}/imagenes/{IMAGEN}?version=1"),
            None,
            "image/png",
            png(8, 8, 0),
        )
        .await;
        assert_eq!(s, StatusCode::UNAUTHORIZED);
        let (s, _) = binaria(
            e,
            Method::PUT,
            &format!("{CONTENIDOS}/imagenes/{IMAGEN}?version=1"),
            Some(&ventas),
            "image/png",
            png(8, 8, 0),
        )
        .await;
        assert_eq!(s, StatusCode::FORBIDDEN);
        // Nada ha cambiado.
        let r = e
            .pedir(
                Method::GET,
                &format!("{CONTENIDOS}?pantalla={PANTALLA}"),
                None,
                None,
            )
            .await;
        assert_eq!(r.cuerpo["textos"][TEXTO], "Título de QA");
    })
    .await;
}

#[tokio::test]
async fn rf140_la_auditoria_guarda_el_valor_anterior() {
    // T-CONT-F01
    probar(async |e| {
        let token = gestor(e).await;
        let r = e
            .pedir(
                Method::PUT,
                &format!("{CONTENIDOS}/textos/{TEXTO}"),
                Some(&token),
                Some(json!({ "valor": "Título nuevo de QA", "version": 1, "motivo": "QA F01" })),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        let r = e
            .pedir(
                Method::POST,
                &format!("{CONTENIDOS}/textos/{TEXTO}/versiones/1/restaurar"),
                Some(&token),
                Some(json!({ "version": 2 })),
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
        let raiz_apuntes = e
            .pedir(
                Method::GET,
                "/api/v1/ident/auditoria?entidad=nucleo_contenido_texto&tam=200",
                Some(&token),
                None,
            )
            .await;
        assert_eq!(
            raiz_apuntes.status,
            StatusCode::OK,
            "{}",
            raiz_apuntes.cuerpo
        );
        let apuntes: Vec<&Value> = raiz_apuntes.cuerpo["datos"]
            .as_array()
            .expect("datos")
            .iter()
            .filter(|a| a.to_string().contains(TEXTO))
            .collect();
        assert_eq!(apuntes.len(), 2, "{apuntes:?}");
        let cambio = apuntes
            .iter()
            .find(|a| a["valores_despues"]["valor"] == "Título nuevo de QA")
            .expect("apunte del cambio");
        assert_eq!(cambio["valores_antes"]["valor"], "Título de QA");
        let restauracion = apuntes
            .iter()
            .find(|a| a["valores_antes"]["valor"] == "Título nuevo de QA")
            .expect("apunte de la restauración");
        assert_eq!(restauracion["valores_despues"]["valor"], "Título de QA");
    })
    .await;
}
