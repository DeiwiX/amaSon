//! Pruebas de la API sin base de datos real: el pool apunta a un puerto cerrado.

use std::sync::Arc;
use std::time::Duration;

use api::estado::{EstadoApp, InfoModulo};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use nucleo::eventos::BusEventos;
use sqlx::mysql::MySqlPoolOptions;
use tower::ServiceExt;

fn estado_sin_bd() -> EstadoApp {
    let pool = MySqlPoolOptions::new()
        .acquire_timeout(Duration::from_millis(300))
        .connect_lazy("mysql://nadie:nada@127.0.0.1:9/inexistente")
        .expect("URL válida");
    EstadoApp {
        pool,
        eventos: BusEventos::new(8),
        modulos: Arc::new(vec![InfoModulo {
            codigo: "identidad".into(),
            nombre: "Identidad".into(),
            version: "0.1.0".into(),
        }]),
        cookies_seguras: true,
        correo_publico: None,
        correo_interno: None,
    }
}

async fn pedir(ruta: &str) -> (StatusCode, Option<String>, serde_json::Value) {
    let r = api::router(estado_sin_bd())
        .oneshot(Request::get(ruta).body(Body::empty()).expect("petición"))
        .await
        .expect("respuesta");
    let tipo = r
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    let status = r.status();
    let bytes = to_bytes(r.into_body(), 1 << 20).await.expect("cuerpo");
    (status, tipo, serde_json::from_slice(&bytes).expect("JSON"))
}

#[tokio::test]
async fn salud_sin_bd_responde_503() {
    let (status, _, cuerpo) = pedir("/api/v1/salud").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(cuerpo["bd"], "no_disponible");
    assert_eq!(cuerpo["estado"], "degradado");
}

#[tokio::test]
async fn lista_modulos_activos() {
    let (status, _, cuerpo) = pedir("/api/v1/modulos").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cuerpo[0]["codigo"], "identidad");
}

#[tokio::test]
async fn ruta_inexistente_devuelve_problema() {
    let (status, tipo, cuerpo) = pedir("/api/v1/no-existe").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(tipo.as_deref(), Some("application/problem+json"));
    assert_eq!(cuerpo["codigo"], "no_encontrado");
    assert_eq!(cuerpo["status"], 404);
    // El título va en castellano, no el texto estándar de HTTP en inglés (RNF-01).
    assert_eq!(cuerpo["title"], "No encontrado");
}

#[test]
fn titulos_de_error_en_castellano() {
    use api::error::titulo;
    assert_eq!(titulo(StatusCode::FORBIDDEN), "Sin permiso");
    assert_eq!(titulo(StatusCode::UNPROCESSABLE_ENTITY), "Datos no válidos");
    assert_eq!(titulo(StatusCode::CONFLICT), "Conflicto");
    assert_eq!(titulo(StatusCode::IM_A_TEAPOT), "Petición no válida");
}

#[test]
fn contrato_openapi_incluye_rutas() {
    let json = api::openapi::json();
    assert!(json.contains("/api/v1/salud"));
    assert!(json.contains("Problema"));
}

#[test]
fn estados_http_de_errores() {
    use api::error::estado_http;
    use nucleo::ErrorNucleo as E;
    assert_eq!(
        estado_http(&E::validacion("x", "y")),
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        estado_http(&E::Prohibido {
            permiso: "a.b".into()
        }),
        StatusCode::FORBIDDEN
    );
    assert_eq!(estado_http(&E::NoAutenticado), StatusCode::UNAUTHORIZED);
    assert_eq!(
        estado_http(&E::Interno("x".into())),
        StatusCode::INTERNAL_SERVER_ERROR
    );
}

#[tokio::test]
async fn rutas_de_ident_solo_si_el_modulo_esta_activo() {
    // En `estado_sin_bd` el módulo activo se llama «identidad», no «ident»: sus rutas no existen.
    let (status, _, cuerpo) = pedir("/api/v1/ident/sesion").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(cuerpo["codigo"], "no_encontrado");

    // Con el módulo activo, la ruta existe y sin sesión responde 401 sin tocar la base de datos.
    let mut estado = estado_sin_bd();
    estado.modulos = Arc::new(vec![InfoModulo {
        codigo: "ident".into(),
        nombre: "Identidad y acceso".into(),
        version: "0.1.0".into(),
    }]);
    let r = api::router(estado)
        .oneshot(
            Request::get("/api/v1/ident/sesion")
                .body(Body::empty())
                .expect("petición"),
        )
        .await
        .expect("respuesta");
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
}

/// Límite de peticiones por IP (QA-01, QA-02): cada IP tiene su cupo, el 429 es un problema con
/// `Retry-After` y solo se limitan las rutas públicas sensibles. Sin BD: los cuerpos no válidos
/// dan 422 antes de llegar a ella.
#[tokio::test]
async fn limite_de_peticiones_por_ip() {
    use std::net::SocketAddr;

    use axum::extract::ConnectInfo;
    use axum::http::Method;
    use nucleo::config::ConfigLimites;

    let mut estado = estado_sin_bd();
    estado.modulos = Arc::new(
        ["ident", "correo"]
            .iter()
            .map(|c| InfoModulo {
                codigo: (*c).into(),
                nombre: (*c).into(),
                version: "0.1.0".into(),
            })
            .collect(),
    );
    let app = api::router_con_limites(
        estado,
        api::LimitesPeticiones::new(&ConfigLimites {
            sesion_por_minuto: 2,
            correo_entrada_por_minuto: 1,
            correo_entrada_por_hora: 10,
            ..ConfigLimites::SIN_LIMITE
        }),
    );
    let pedir = |metodo: Method, ruta: &str, ip: &str| {
        let mut peticion = Request::builder()
            .method(metodo)
            .uri(ruta)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .expect("petición");
        let ip: SocketAddr = ip.parse().expect("IP");
        peticion.extensions_mut().insert(ConnectInfo(ip));
        app.clone().oneshot(peticion)
    };
    let sesion = "/api/v1/ident/sesion";
    let entrada = "/api/v1/correo/entrada";

    for _ in 0..2 {
        let r = pedir(Method::POST, sesion, "192.0.2.1:1000")
            .await
            .expect("r");
        assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
    let r = pedir(Method::POST, sesion, "192.0.2.1:1001")
        .await
        .expect("r");
    assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
    let espera: u64 = r.headers()[header::RETRY_AFTER]
        .to_str()
        .expect("texto")
        .parse()
        .expect("segundos");
    assert!((1..=60).contains(&espera), "Retry-After = {espera}");
    assert_eq!(
        r.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
    let cuerpo = to_bytes(r.into_body(), 1 << 20).await.expect("cuerpo");
    let cuerpo: serde_json::Value = serde_json::from_slice(&cuerpo).expect("JSON");
    assert_eq!(cuerpo["codigo"], "demasiadas_peticiones");
    assert_eq!(cuerpo["status"], 429);

    // Otra IP tiene su propio cupo; consultar la sesión no está limitado.
    let r = pedir(Method::POST, sesion, "192.0.2.2:1000")
        .await
        .expect("r");
    assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let r = pedir(Method::GET, sesion, "192.0.2.1:1000")
        .await
        .expect("r");
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);

    // La entrada de correo tiene su propio limitador.
    let r = pedir(Method::POST, entrada, "192.0.2.1:1000")
        .await
        .expect("r");
    assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let r = pedir(Method::POST, entrada, "192.0.2.1:1000")
        .await
        .expect("r");
    assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(r.headers().contains_key(header::RETRY_AFTER));
}

/// Marketplace (RF-142 a RF-144): las lecturas comparten un cupo por IP, las compras y
/// devoluciones tienen otro, y el límite va antes de pedir la sesión. Sin BD: sin sesión, la
/// respuesta es 401 antes de llegar a ella; con el cupo agotado, 429 sin tocarla.
#[tokio::test]
async fn limite_de_peticiones_del_marketplace() {
    use std::net::SocketAddr;

    use axum::extract::ConnectInfo;
    use axum::http::Method;
    use nucleo::config::ConfigLimites;

    let mut estado = estado_sin_bd();
    estado.modulos = Arc::new(
        ["ident", "marketplace"]
            .iter()
            .map(|c| InfoModulo {
                codigo: (*c).into(),
                nombre: (*c).into(),
                version: "0.1.0".into(),
            })
            .collect(),
    );
    let app = api::router_con_limites(
        estado,
        api::LimitesPeticiones::new(&ConfigLimites {
            marketplace_por_minuto: 2,
            marketplace_compras_por_minuto: 1,
            marketplace_compras_por_hora: 10,
            ..ConfigLimites::SIN_LIMITE
        }),
    );
    let pedir = |metodo: Method, ruta: &str, ip: &str, cuerpo: Vec<u8>| {
        let mut peticion = Request::builder()
            .method(metodo)
            .uri(ruta)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(cuerpo))
            .expect("petición");
        let ip: SocketAddr = ip.parse().expect("IP");
        peticion.extensions_mut().insert(ConnectInfo(ip));
        app.clone().oneshot(peticion)
    };
    let mis_compras = "/api/v1/marketplace/mis-compras";
    let compras = "/api/v1/marketplace/compras";
    let ip = "192.168.50.10:1000";

    // Red local: el escaparate solo responde dentro de ella (QA-16).
    // Lecturas: dos por minuto, compartidas entre «Mis compras» y el escaparate.
    for _ in 0..2 {
        let r = pedir(Method::GET, mis_compras, ip, Vec::new())
            .await
            .expect("r");
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    }
    for ruta in [
        mis_compras,
        "/api/v1/marketplace/escaparate",
        "/api/v1/marketplace/escaparate/1",
    ] {
        let r = pedir(Method::GET, ruta, ip, Vec::new()).await.expect("r");
        assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS, "{ruta}");
        assert!(r.headers().contains_key(header::RETRY_AFTER));
    }
    // Otra IP tiene su propio cupo.
    let r = pedir(Method::GET, mis_compras, "192.168.50.11:1000", Vec::new())
        .await
        .expect("r");
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);

    // Compras y devoluciones: su propio cupo, uno por minuto, aunque las lecturas estén agotadas.
    let r = pedir(Method::POST, compras, ip, b"{}".to_vec())
        .await
        .expect("r");
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    for ruta in [compras, "/api/v1/marketplace/compras/1/devolucion"] {
        let r = pedir(Method::POST, ruta, ip, b"{}".to_vec())
            .await
            .expect("r");
        assert_eq!(r.status(), StatusCode::TOO_MANY_REQUESTS, "{ruta}");
    }

    // El aviso de Logística no tiene límite de peticiones, pero sí de tamaño.
    let r = pedir(
        Method::POST,
        "/api/v1/marketplace/logistica/avisos",
        ip,
        vec![b' '; 65 * 1024],
    )
    .await
    .expect("r");
    assert_eq!(r.status(), StatusCode::PAYLOAD_TOO_LARGE);
}
