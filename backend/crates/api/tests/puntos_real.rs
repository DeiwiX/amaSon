//! Rutas de `puntos` de principio a fin, contra una MariaDB real.
//!
//! Solo se ejecuta si existe `AMASON_BD_URL_PRUEBAS`. Datos ficticios (RF-06); los usuarios, las
//! solicitudes, los puntos y sus direcciones de prueba se borran al empezar y al terminar.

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
use terceros::servicio::ServicioTerceros;
use terceros::solicitudes::CorreoDeNoRegistrado;
use tower::ServiceExt;

const CLAVE_INICIAL: &str = "clave-inicial-de-prueba";
const CLAVE_NUEVA: &str = "otra-clave-bastante-larga";
const PUNTOS: &str = "/api/v1/puntos/puntos";

async fn limpiar(pool: &MySqlPool) {
    for sql in [
        "DELETE FROM puntos_punto WHERE email LIKE 'prueba-api-%@comercio.example'",
        "DELETE FROM terceros_solicitud WHERE email LIKE 'prueba-api-%@comercio.example'",
        "DELETE FROM terceros_direccion WHERE linea1 LIKE 'Calle del Punto de Prueba%'",
        "DELETE ur FROM ident_usuario_rol ur JOIN ident_usuario u ON u.id = ur.usuario_id \
         WHERE u.login LIKE 'prueba-api-pun-%@amason.example'",
        "DELETE FROM ident_usuario WHERE login LIKE 'prueba-api-pun-%@amason.example'",
    ] {
        sqlx::query(sql).execute(pool).await.expect("limpieza");
    }
}

struct Respuesta {
    status: StatusCode,
    cuerpo: Value,
}

async fn pedir(
    app: &Router,
    metodo: Method,
    ruta: &str,
    token: Option<&str>,
    cuerpo: Option<Value>,
) -> Respuesta {
    let mut peticion = Request::builder().method(metodo).uri(ruta);
    if let Some(t) = token {
        peticion = peticion.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let peticion = match cuerpo {
        Some(v) => peticion
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string())),
        None => peticion.body(Body::empty()),
    }
    .expect("petición");
    let r = app.clone().oneshot(peticion).await.expect("respuesta");
    let status = r.status();
    let bytes = to_bytes(r.into_body(), 1 << 20).await.expect("cuerpo");
    let cuerpo = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("JSON")
    };
    Respuesta { status, cuerpo }
}

/// Entra desde la aplicación, cambia la contraseña inicial y devuelve el token.
async fn entrar(app: &Router, correo: &str) -> String {
    let r = pedir(
        app,
        Method::POST,
        "/api/v1/ident/sesion",
        None,
        Some(json!({ "correo": correo, "contrasena": CLAVE_INICIAL, "tipo": "aplicacion" })),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let token = r.cuerpo["token"].as_str().expect("token").to_string();
    let r = pedir(
        app,
        Method::POST,
        "/api/v1/ident/sesion/cambiar-contrasena",
        Some(&token),
        Some(json!({ "contrasena_actual": CLAVE_INICIAL, "contrasena_nueva": CLAVE_NUEVA })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    token
}

fn alta(solicitud: &str, horarios: Value) -> Value {
    json!({
        "solicitud_id": solicitud,
        "nombre_comercio": "Papelería La Prueba",
        "documento_fiscal": "B12345674",
        "persona_contacto": "Lucía Prueba",
        "direccion": {
            "linea1": "Calle del Punto de Prueba 3",
            "codigo_postal": "29001",
            "localidad": "Málaga",
            "provincia": "Málaga",
        },
        "capacidad_maxima": 40,
        "comision": { "centimos": 50 },
        "horarios": horarios,
        "motivo": "Local céntrico y con buenas reseñas",
    })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn puntos_de_recogida_por_http() {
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
    registro.registrar(puntos::ModuloPuntos).expect("puntos");
    let codigos = ["ident", "docs", "terceros", "puntos"];
    let activos = registro
        .resolver(&codigos.map(str::to_string))
        .expect("resuelve");
    bd::migrar(&pool, &activos).await.expect("migra");
    limpiar(&pool).await;

    let root = "prueba-api-pun-root@amason.example";
    ServicioIdent::new(pool.clone())
        .crear_primer_superadministrador(root, "Raíz de prueba", CLAVE_INICIAL)
        .await
        .expect("primer superadministrador");
    let estado = |modulos: &[&str]| EstadoApp {
        pool: pool.clone(),
        eventos: BusEventos::new(8),
        modulos: Arc::new(
            modulos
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
    let app = api::router(estado(&codigos));

    // --- Sin sesión, 401; la consulta de puntos disponibles es pública; con el módulo
    // inactivo, la ruta no existe (ADR-0005).
    let r = pedir(&app, Method::GET, PUNTOS, None, None).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = pedir(&app, Method::GET, "/api/v1/puntos/disponibles", None, None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    let sin_puntos = api::router(estado(&["ident", "docs", "terceros"]));
    let r = pedir(&sin_puntos, Method::GET, PUNTOS, None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Usuarios: administración, logística, ventas y la cuenta del comercio.
    let token_root = entrar(&app, root).await;
    let mut ids = std::collections::HashMap::new();
    for (correo, tipo, rol, departamento) in [
        (
            "prueba-api-pun-admin@amason.example",
            "interno",
            "ADMIN",
            Some("ADM"),
        ),
        (
            "prueba-api-pun-log@amason.example",
            "interno",
            "LOGISTICA",
            Some("LOG"),
        ),
        (
            "prueba-api-pun-vende@amason.example",
            "interno",
            "VENTAS",
            Some("VENT"),
        ),
        (
            "prueba-api-pun-tienda@amason.example",
            "comercio",
            "COMERCIO",
            None,
        ),
    ] {
        let r = pedir(
            &app,
            Method::POST,
            "/api/v1/ident/usuarios",
            Some(&token_root),
            Some(json!({
                "correo": correo,
                "nombre_visible": "Prueba",
                "tipo": tipo,
                "rol": rol,
                "departamento": departamento,
                "contrasena_inicial": CLAVE_INICIAL,
            })),
        )
        .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
        ids.insert(correo, r.cuerpo["id"].as_str().expect("id").to_string());
    }
    let admin = entrar(&app, "prueba-api-pun-admin@amason.example").await;
    let logistica = entrar(&app, "prueba-api-pun-log@amason.example").await;
    let ventas = entrar(&app, "prueba-api-pun-vende@amason.example").await;
    let tienda = entrar(&app, "prueba-api-pun-tienda@amason.example").await;
    let cuenta_tienda = ids["prueba-api-pun-tienda@amason.example"].clone();

    // --- El comercio escribe y su correo abre una solicitud (RF-61, RF-98).
    let solicitud = ServicioTerceros::new(pool.clone())
        .recibir_correo_de_no_registrado(&CorreoDeNoRegistrado {
            nombre: "Papelería La Prueba",
            email: "prueba-api-tienda@comercio.example",
            telefono: Some("952 123 456"),
            destinatario_usuario_id: None,
            destinatario_email: "info@amason.example",
            asunto: "Queremos ser punto de recogida",
            texto: "Tenemos un local en el centro.",
        })
        .await
        .expect("solicitud")
        .to_string();
    // Desde terceros no se acepta como punto: se hace aquí.
    let r = pedir(
        &app,
        Method::POST,
        &format!("/api/v1/terceros/solicitudes/{solicitud}/aprobar"),
        Some(&admin),
        Some(json!({
            "tipo": "punto_recogida",
            "documento_fiscal": "B12345674",
            "direccion": {
                "linea1": "Calle del Punto de Prueba 3",
                "codigo_postal": "29001",
                "localidad": "Málaga",
                "provincia": "Málaga",
            },
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT, "{}", r.cuerpo);

    // --- Alta: logística no puede (403); datos no válidos (422); solicitud que no existe (404).
    let horario = json!([
        { "dia_semana": 1, "apertura": "09:30", "cierre": "14:00" },
        { "dia_semana": 1, "apertura": "17:00", "cierre": "20:30" },
    ]);
    let r = pedir(
        &app,
        Method::POST,
        PUNTOS,
        Some(&logistica),
        Some(alta(&solicitud, horario.clone())),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        PUNTOS,
        Some(&admin),
        Some(alta(
            &solicitud,
            json!([
                { "dia_semana": 1, "apertura": "09:00", "cierre": "14:00" },
                { "dia_semana": 1, "apertura": "13:00", "cierre": "18:00" },
            ]),
        )),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "horarios");
    let mut sin_capacidad = alta(&solicitud, horario.clone());
    sin_capacidad["capacidad_maxima"] = json!(0);
    let r = pedir(
        &app,
        Method::POST,
        PUNTOS,
        Some(&admin),
        Some(sin_capacidad),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "capacidad_maxima");
    let r = pedir(
        &app,
        Method::POST,
        PUNTOS,
        Some(&admin),
        Some(alta("abc", horario.clone())),
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Alta correcta: 201 con código; la solicitud queda aceptada como punto.
    let r = pedir(
        &app,
        Method::POST,
        PUNTOS,
        Some(&admin),
        Some(alta(&solicitud, horario.clone())),
    )
    .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.cuerpo);
    let id = r.cuerpo["id"].as_str().expect("id").to_string();
    assert!(
        r.cuerpo["codigo"]
            .as_str()
            .is_some_and(|c| c.starts_with("PUN-"))
    );
    let ficha = format!("{PUNTOS}/{id}");
    let r = pedir(
        &app,
        Method::POST,
        PUNTOS,
        Some(&admin),
        Some(alta(&solicitud, horario.clone())),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::GET,
        &format!("/api/v1/terceros/solicitudes/{solicitud}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["estado"], "aprobada");
    assert_eq!(r.cuerpo["tipo"], "punto_recogida");

    // --- Ficha y listado: ventas los ve; el comercio sin vincular, no.
    let r = pedir(&app, Method::GET, &ficha, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["email"], "prueba-api-tienda@comercio.example");
    assert_eq!(r.cuerpo["telefono"], "952123456");
    assert_eq!(r.cuerpo["dias_custodia"], 3);
    assert_eq!(r.cuerpo["comision"]["centimos"], 50);
    assert_eq!(r.cuerpo["comision"]["moneda"], "EUR");
    assert_eq!(r.cuerpo["direccion"]["localidad"], "Málaga");
    assert_eq!(r.cuerpo["horarios"][1]["apertura"], "17:00");
    assert_eq!(r.cuerpo["activo"], true);
    assert_eq!(r.cuerpo["solicitud_id"], solicitud);
    assert!(r.cuerpo.get("usuario_id").is_none());
    let r = pedir(&app, Method::GET, &ficha, Some(&tienda), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{PUNTOS}/x1"),
        Some(&ventas),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::GET,
        &format!("{PUNTOS}?buscar=Papeler%C3%ADa%20La%20Prueba&estado=alta&activo=true"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["total"], 1);
    assert_eq!(r.cuerpo["datos"][0]["id"], id);
    assert_eq!(r.cuerpo["datos"][0]["localidad"], "Málaga");
    let r = pedir(
        &app,
        Method::GET,
        &format!("{PUNTOS}?tam=0"),
        Some(&ventas),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);

    // --- Modificar: logística cambia capacidad y horario; ventas no puede; sin cambios, 422.
    let r = pedir(
        &app,
        Method::PATCH,
        &ficha,
        Some(&logistica),
        Some(json!({
            "capacidad_maxima": 60,
            "telefono": "",
            "horarios": [{ "dia_semana": 6, "apertura": "10:00", "cierre": "13:00" }],
        })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, &ficha, Some(&ventas), None).await;
    assert_eq!(r.cuerpo["capacidad_maxima"], 60);
    assert!(r.cuerpo.get("telefono").is_none());
    assert_eq!(r.cuerpo["horarios"].as_array().map(Vec::len), Some(1));
    assert_eq!(r.cuerpo["horarios"][0]["dia_semana"], 6);
    let r = pedir(
        &app,
        Method::PATCH,
        &ficha,
        Some(&ventas),
        Some(json!({ "capacidad_maxima": 10 })),
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::PATCH,
        &ficha,
        Some(&logistica),
        Some(json!({})),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);

    // --- Desactivar y activar (RF-58): desactivado no se ofrece a los clientes.
    let disponibles = "/api/v1/puntos/disponibles?codigo_postal=29001&localidad=m%C3%A1laga";
    let r = pedir(&app, Method::GET, disponibles, None, None).await;
    assert_eq!(r.status, StatusCode::OK);
    assert!(r.cuerpo["datos"].as_array().is_some_and(|d| {
        d.iter()
            .any(|p| p["nombre_comercio"] == "Papelería La Prueba")
    }));
    assert!(r.cuerpo["datos"][0].get("email").is_none());
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/desactivar"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, disponibles, None, None).await;
    assert!(r.cuerpo["datos"].as_array().is_some_and(|d| {
        d.iter()
            .all(|p| p["nombre_comercio"] != "Papelería La Prueba")
    }));
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/desactivar"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/activar"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    // --- Cuenta del comercio y «mi punto» (P-14).
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/puntos/mi-punto",
        Some(&tienda),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/puntos/mi-punto",
        Some(&ventas),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let interno = ids["prueba-api-pun-vende@amason.example"].clone();
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/cuenta"),
        Some(&admin),
        Some(json!({ "usuario_id": interno })),
    )
    .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.cuerpo["campo"], "usuario_id");
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/cuenta"),
        Some(&admin),
        Some(json!({ "usuario_id": cuenta_tienda })),
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/cuenta"),
        Some(&admin),
        Some(json!({ "usuario_id": cuenta_tienda })),
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::GET,
        "/api/v1/puntos/mi-punto",
        Some(&tienda),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.cuerpo);
    assert_eq!(r.cuerpo["id"], id);
    assert_eq!(r.cuerpo["usuario_id"], cuenta_tienda);

    // --- Baja, reactivación y eliminación definitiva (PI-98, P-08).
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/eliminar"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(&app, Method::DELETE, &ficha, Some(&logistica), None).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::DELETE,
        &format!("{ficha}?motivo=Cierra%20por%20reformas"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, &ficha, Some(&ventas), None).await;
    assert_eq!(r.cuerpo["estado"], "baja");
    assert_eq!(r.cuerpo["motivo_baja"], "Cierra por reformas");
    let r = pedir(&app, Method::DELETE, &ficha, Some(&admin), None).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/reactivar"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(&app, Method::DELETE, &ficha, Some(&admin), None).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/eliminar"),
        Some(&logistica),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    let r = pedir(
        &app,
        Method::POST,
        &format!("{ficha}/eliminar"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.cuerpo);
    let r = pedir(&app, Method::GET, &ficha, Some(&ventas), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // --- Todo queda en la auditoría, también los intentos denegados.
    let (altas, denegados): (i64, i64) = sqlx::query_as(
        "SELECT CAST(SUM(accion = 'alta' AND resultado = 'ok') AS SIGNED), \
                CAST(SUM(resultado = 'denegado') AS SIGNED) \
         FROM nucleo_auditoria WHERE modulo = 'puntos' AND entidad = 'puntos_punto' \
           AND (entidad_id = ? OR entidad_id IS NULL) AND momento > UTC_TIMESTAMP() - INTERVAL 1 HOUR",
    )
    .bind(id.parse::<u64>().expect("id"))
    .fetch_one(&pool)
    .await
    .expect("auditoría");
    assert!(altas >= 1);
    assert!(denegados >= 3);

    limpiar(&pool).await;
}
