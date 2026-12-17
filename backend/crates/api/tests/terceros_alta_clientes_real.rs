//! Solicitud de alta como cliente del portal de principio a fin, contra una MariaDB real (PI-68,
//! precisión del 17 dic 2026: el cliente no se registra él mismo; pide el alta y se la da
//! administración).
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); lo de prueba se
//! borra al empezar y al terminar.

use std::sync::Arc;

use api::estado::{EstadoApp, InfoModulo};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use ident::ModuloIdent;
use ident::servicio::ServicioIdent;
use nucleo::bd;
use nucleo::config::ConfigBd;
use nucleo::eventos::BusEventos;
use nucleo::registro::RegistroModulos;
use serde_json::{Value, json};
use sqlx::MySqlPool;
use tower::ServiceExt;

const CLAVE_INICIAL: &str = "clave-inicial-de-prueba";
const CLAVE_NUEVA: &str = "otra-clave-bastante-larga";

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-alta-%@amason.example'",
        "DELETE m FROM terceros_solicitud_mensaje m JOIN terceros_solicitud s ON s.id = m.solicitud_id \
         WHERE s.email LIKE 'prueba-alta-%@cliente.example'",
        "DELETE FROM terceros_solicitud WHERE email LIKE 'prueba-alta-%@cliente.example'",
        "UPDATE terceros_cliente SET usuario_id = NULL WHERE email LIKE 'prueba-alta-%@cliente.example'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-alta-%@cliente.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-alta-%@cliente.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-alta-%@amason.example'",
        "DELETE d FROM terceros_direccion d \
         JOIN terceros_cliente_direccion cd ON cd.direccion_id = d.id \
         JOIN terceros_cliente c ON c.id = cd.cliente_id \
         WHERE c.email LIKE 'prueba-alta-%@cliente.example'",
        "DELETE FROM terceros_cliente WHERE email LIKE 'prueba-alta-%@cliente.example'",
        "DELETE FROM terceros_proveedor WHERE email LIKE 'prueba-alta-%@proveedor.example'",
        "DELETE d FROM terceros_direccion d \
         LEFT JOIN terceros_proveedor p ON p.direccion_id = d.id \
         WHERE p.id IS NULL AND d.linea1 LIKE 'Poligono de la Prueba%'",
    ] {
        // La dirección no se puede borrar mientras el cliente la use: se borra después.
        let _ = sqlx::query(sql).execute(pool).await;
    }
    sqlx::query(
        "DELETE d FROM terceros_direccion d \
         LEFT JOIN terceros_cliente_direccion cd ON cd.direccion_id = d.id \
         WHERE cd.id IS NULL AND d.linea1 LIKE 'Calle del Alta%'",
    )
    .execute(pool)
    .await
    .expect("limpieza de direcciones");
}

struct Respuesta {
    status: StatusCode,
    tipo: String,
    cuerpo: Value,
}

/// Cómo se identifica la petición.
enum Con<'a> {
    Nada,
    Bearer(&'a str),
}

async fn pedir(
    app: &Router,
    metodo: Method,
    ruta: &str,
    con: Con<'_>,
    cuerpo: Option<Value>,
) -> Respuesta {
    let mut peticion = Request::builder().method(metodo).uri(ruta);
    peticion = match con {
        Con::Nada => peticion,
        Con::Bearer(t) => peticion.header(header::AUTHORIZATION, format!("Bearer {t}")),
    };
    let peticion = match cuerpo {
        Some(v) => peticion
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string())),
        None => peticion.body(Body::empty()),
    }
    .expect("petición");
    let r = app.clone().oneshot(peticion).await.expect("respuesta");
    let status = r.status();
    let cabecera = |n: header::HeaderName| {
        r.headers()
            .get(n)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    };
    let tipo = cabecera(header::CONTENT_TYPE).unwrap_or_default();
    let bytes = to_bytes(r.into_body(), 1 << 20).await.expect("cuerpo");
    let cuerpo = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("JSON")
    };
    Respuesta {
        status,
        tipo,
        cuerpo,
    }
}

/// Entra desde la aplicación, cambia la contraseña inicial y devuelve el token.
async fn entrar(app: &Router, correo: &str) -> String {
    let r = pedir(
        app,
        Method::POST,
        "/api/v1/ident/sesion",
        Con::Nada,
        Some(json!({ "correo": correo, "contrasena": CLAVE_INICIAL, "tipo": "aplicacion" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let token = r.cuerpo["token"].as_str().expect("token").to_string();
    let r = pedir(
        app,
        Method::POST,
        "/api/v1/ident/sesion/cambiar-contrasena",
        Con::Bearer(&token),
        Some(json!({ "contrasena_actual": CLAVE_INICIAL, "contrasena_nueva": CLAVE_NUEVA })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    token
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn alta_de_cliente_por_solicitud() {
    let Ok(url) = std::env::var("AMASON_BD_URL_PRUEBAS") else {
        eprintln!("AMASON_BD_URL_PRUEBAS no definida: prueba omitida");
        return;
    };
    let pool = bd::crear_pool(&ConfigBd {
        url,
        max_conexiones: 3,
        segundos_espera: 5,
    })
    .expect("pool");
    let mut registro = RegistroModulos::new();
    registro.registrar(ModuloIdent).expect("ident");
    registro.registrar(docs::ModuloDocs).expect("docs");
    registro
        .registrar(terceros::ModuloTerceros)
        .expect("terceros");
    let codigos = ["ident", "docs", "terceros"];
    let activos = registro
        .resolver(&codigos.map(str::to_string))
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;

    let root = "prueba-alta-root@amason.example";
    ServicioIdent::new(pool.clone())
        .crear_primer_superadministrador(root, "Raíz de prueba", CLAVE_INICIAL)
        .await
        .expect("primer superadministrador");
    let estado = || EstadoApp {
        pool: pool.clone(),
        eventos: BusEventos::new(8),
        modulos: Arc::new(
            codigos
                .iter()
                .map(|c| InfoModulo {
                    codigo: (*c).into(),
                    nombre: (*c).into(),
                    version: "0.1.0".into(),
                })
                .collect(),
        ),
        cookies_seguras: true,
        correo_publico: None,
        correo_interno: None,
    };
    let app = api::router_con_limites(estado(), api::LimitesPeticiones::sin_limite());
    let alta = "/api/v1/terceros/solicitudes/alta-cliente";
    let lucia = "prueba-alta-lucia@cliente.example";
    let clave_lucia = "mi-clave-de-cliente-2026";
    let peticion = |email: &str, documento: &str| {
        json!({
            "tipo": "particular",
            "nombre": "Lucía",
            "apellidos": "Prueba Alta",
            "documento_fiscal": documento,
            "email": email,
            "telefono": "600000000",
            "direccion": {
                "linea1": "Calle del Alta 7",
                "codigo_postal": "29001",
                "localidad": "Málaga",
                "provincia": "Málaga"
            },
            "contrasena": clave_lucia,
            "comentario": "Quiero comprar en el Marketplace."
        })
    };

    // --- Sin sesión se puede pedir el alta; queda pendiente y todavía no hay cuenta.
    let r = pedir(
        &app,
        Method::POST,
        alta,
        Con::Nada,
        Some(peticion(lucia, "12345678Z")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id = r.cuerpo["id"].as_str().expect("id").to_string();
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/ident/sesion",
        Con::Nada,
        Some(json!({ "correo": lucia, "contrasena": clave_lucia, "tipo": "aplicacion" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{}", r.cuerpo);
    // La contraseña se guarda solo cifrada.
    let (hash,): (Option<String>,) =
        sqlx::query_as("SELECT cuenta_clave_hash FROM terceros_solicitud WHERE id = ?")
            .bind(id.parse::<u64>().expect("dato"))
            .fetch_one(&pool)
            .await
            .expect("hash");
    let hash = hash.expect("guarda el hash");
    assert!(hash.starts_with("$argon2id$") && !hash.contains(clave_lucia));

    // --- Una segunda solicitud con el mismo correo, 409; datos no válidos, 422 con el campo.
    let r = pedir(
        &app,
        Method::POST,
        alta,
        Con::Nada,
        Some(peticion(lucia, "00000000T")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let mut corta = peticion("prueba-alta-otra@cliente.example", "00000000T");
    corta["contrasena"] = json!("corta");
    let r = pedir(&app, Method::POST, alta, Con::Nada, Some(corta)).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.tipo, "application/problem+json");
    assert_eq!(r.cuerpo["campo"], "contrasena");
    let mut sin_apellidos = peticion("prueba-alta-otra@cliente.example", "00000000T");
    sin_apellidos["apellidos"] = Value::Null;
    let r = pedir(&app, Method::POST, alta, Con::Nada, Some(sin_apellidos)).await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["campo"], "apellidos");

    // --- Quien revisa ve los datos del alta, sin la contraseña.
    let token_root = entrar(&app, root).await;
    let r = pedir(
        &app,
        Method::GET,
        &format!("/api/v1/terceros/solicitudes/{id}"),
        Con::Bearer(&token_root),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["origen"], "alta");
    assert_eq!(r.cuerpo["tipo"], "cliente");
    assert_eq!(r.cuerpo["alta_cliente"]["tipo_cliente"], "particular");
    assert_eq!(r.cuerpo["alta_cliente"]["apellidos"], "Prueba Alta");
    assert_eq!(
        r.cuerpo["alta_cliente"]["direccion"]["codigo_postal"],
        "29001"
    );
    assert!(!r.cuerpo.to_string().contains("argon2"));

    // --- Aceptarla como colaborador por la vía general, 409: tiene su propia ruta.
    let r = pedir(
        &app,
        Method::POST,
        &format!("/api/v1/terceros/solicitudes/{id}/aprobar"),
        Con::Bearer(&token_root),
        Some(json!({
            "tipo": "cliente",
            "documento_fiscal": "12345678Z",
            "direccion": { "linea1": "Calle del Alta 7", "codigo_postal": "29001",
                           "localidad": "Málaga", "provincia": "Málaga" }
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Sin sesión no se acepta.
    let aprobar = format!("/api/v1/terceros/solicitudes/{id}/aprobar-alta");
    let r = pedir(&app, Method::POST, &aprobar, Con::Nada, Some(json!({}))).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // --- Se acepta: ficha y cuenta creadas y vinculadas, y la contraseña se olvida.
    let r = pedir(
        &app,
        Method::POST,
        &aprobar,
        Con::Bearer(&token_root),
        Some(json!({ "motivo": "Datos comprobados" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .expect("dato")
            .starts_with("CLI-")
    );
    let usuario_id: u64 = r.cuerpo["usuario_id"]
        .as_str()
        .expect("dato")
        .parse()
        .expect("dato");
    let ficha_id: u64 = r.cuerpo["ficha_id"]
        .as_str()
        .expect("dato")
        .parse()
        .expect("dato");
    let (vinculada, tipo, comercial, logistico): (Option<u64>, String, bool, bool) =
        sqlx::query_as(
            "SELECT usuario_id, CAST(tipo AS CHAR), es_comercial, es_logistico \
             FROM terceros_cliente WHERE id = ?",
        )
        .bind(ficha_id)
        .fetch_one(&pool)
        .await
        .expect("ficha");
    assert_eq!(vinculada, Some(usuario_id));
    assert_eq!(tipo, "particular");
    assert!(comercial && logistico);
    let (hash,): (Option<String>,) =
        sqlx::query_as("SELECT cuenta_clave_hash FROM terceros_solicitud WHERE id = ?")
            .bind(id.parse::<u64>().expect("dato"))
            .fetch_one(&pool)
            .await
            .expect("hash");
    assert!(hash.is_none());

    // --- El cliente entra con la contraseña que eligió, sin tener que cambiarla, y es CLIENTE.
    let r = pedir(
        &app,
        Method::POST,
        "/api/v1/ident/sesion",
        Con::Nada,
        Some(json!({ "correo": lucia, "contrasena": clave_lucia, "tipo": "aplicacion" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["debe_cambiar_contrasena"], false, "{}", r.cuerpo);
    let token = r.cuerpo["token"].as_str().expect("token").to_string();
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/ident/sesion",
        Con::Bearer(&token),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert!(r.cuerpo.to_string().contains("CLIENTE"), "{}", r.cuerpo);

    // --- Ya resuelta, no se acepta otra vez; con la cuenta creada no se puede pedir de nuevo.
    let r = pedir(
        &app,
        Method::POST,
        &aprobar,
        Con::Bearer(&token_root),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        alta,
        Con::Nada,
        Some(peticion(lucia, "00000000T")),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Una empresa que se rechaza: no se crea nada y la contraseña se olvida.
    let empresa = "prueba-alta-empresa@cliente.example";
    let mut datos_empresa = peticion(empresa, "B12345674");
    datos_empresa["tipo"] = json!("empresa");
    datos_empresa["nombre"] = json!("Empresa de Prueba SL");
    datos_empresa["apellidos"] = Value::Null;
    let r = pedir(&app, Method::POST, alta, Con::Nada, Some(datos_empresa)).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id_empresa = r.cuerpo["id"].as_str().expect("dato").to_string();
    let r = pedir(
        &app,
        Method::POST,
        &format!("/api/v1/terceros/solicitudes/{id_empresa}/rechazar"),
        Con::Bearer(&token_root),
        Some(json!({ "motivo": "No podemos verificar el CIF" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let (hash,): (Option<String>,) =
        sqlx::query_as("SELECT cuenta_clave_hash FROM terceros_solicitud WHERE id = ?")
            .bind(id_empresa.parse::<u64>().expect("dato"))
            .fetch_one(&pool)
            .await
            .expect("hash");
    assert!(hash.is_none());
    let (cuentas,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM ident_usuario WHERE login = ?")
        .bind(empresa)
        .fetch_one(&pool)
        .await
        .expect("cuentas");
    assert_eq!(cuentas, 0);

    // --- El formulario público lleva límite de peticiones por IP (5 por minuto por defecto).
    let con_limite = api::router(estado());
    let mut ultimo = StatusCode::OK;
    for _ in 0..6 {
        ultimo = pedir(&con_limite, Method::POST, alta, Con::Nada, Some(json!({})))
            .await
            .status;
    }
    assert_eq!(ultimo, StatusCode::TOO_MANY_REQUESTS);

    limpiar(&pool).await;
}
